//! Operators.
//!
//! Operators on numbers, vectors and matrices do not go through overload resolution. Upstream does the same, so an overload for such types that a program declares is not used.
//! For everything else an operator is a function whose name is its characters.

use crate::check::Fx;
use crate::convert::{EXPLICIT, Shape, Site, literal_cost};
use crate::infer::{LOSSY, number_cost};
use crate::meaning::Wanted;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Name, Span, text};
use slag_ir::{Op, Pass, Scalar, Term, TermId};
use slag_syntax::{BinaryOp, Expr, ExprId, UnaryOp, Word};

/// What is known about the numbers that an element type stands for.
///
/// The constraints of a generic parameter may leave open which of the first three it is.
#[derive(Clone, Copy, Default, Debug)]
struct Family {
    int: bool,
    float: bool,
    bool: bool,
    /// An integer or a floating-point number.
    arithmetic: bool,
    /// An integer or a `bool`.
    logical: bool,
    /// Anything that can be compared.
    builtin: bool,
}

fn instruction(op: BinaryOp) -> Option<Op> {
    Some(match op {
        BinaryOp::Add => Op::Add,
        BinaryOp::Sub => Op::Sub,
        BinaryOp::Mul => Op::Mul,
        BinaryOp::Div => Op::Div,
        BinaryOp::Rem => Op::Rem,
        BinaryOp::Shl => Op::Shl,
        BinaryOp::Shr => Op::Shr,
        BinaryOp::BitAnd => Op::BitAnd,
        BinaryOp::BitOr => Op::BitOr,
        BinaryOp::BitXor => Op::BitXor,
        BinaryOp::Lt => Op::Lt,
        BinaryOp::Le => Op::Le,
        BinaryOp::Gt => Op::Gt,
        BinaryOp::Ge => Op::Ge,
        BinaryOp::Eq => Op::Eq,
        BinaryOp::Ne => Op::Ne,
        BinaryOp::And => Op::And,
        BinaryOp::Or => Op::Or,
        BinaryOp::Comma => return None,
    })
}

/// The part of `left op= right` at which a mistake is told.
#[derive(Clone, Copy, PartialEq)]
enum Blame {
    Left,
    Right,
    Operator,
}

pub(crate) fn is_bitwise(op: BinaryOp) -> bool {
    matches!(op, BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor)
}
fn is_shift(op: BinaryOp) -> bool {
    matches!(op, BinaryOp::Shl | BinaryOp::Shr)
}
fn is_comparison(op: BinaryOp) -> bool {
    matches!(
        op,
        BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge | BinaryOp::Eq | BinaryOp::Ne
    )
}

/// The number type in which two numbers are combined.
///
/// It is one of the two, also where both have the same values, as `intptr_t` and `int64_t` do.
pub(crate) fn common(a: TermId, b: TermId) -> Option<TermId> {
    let (x, y) = (a.as_scalar()?, b.as_scalar()?);
    Some(match (x, y) {
        (Scalar::Bool, _) => b,
        (_, Scalar::Bool) => a,
        _ if x.is_float() != y.is_float() => match x.is_float() {
            true => a,
            false => b,
        },
        // The wider one wins. Of two equally wide ones the unsigned one wins.
        _ if x.bits() != y.bits() => match x.bits() > y.bits() {
            true => a,
            false => b,
        },
        _ if x.is_signed() => b,
        _ => a,
    })
}

impl Fx<'_> {
    fn family(&mut self, t: TermId) -> Res<Family> {
        if let Some(s) = t.as_scalar() {
            return Ok(Family {
                int: s.is_int(),
                float: s.is_float(),
                bool: s == Scalar::Bool,
                arithmetic: s != Scalar::Bool,
                logical: !s.is_float(),
                builtin: true,
            });
        }
        if !self.is_abstract(t) {
            return Ok(Family::default());
        }
        let facets = self.w.facets(self.cx, t)?;
        let has = |sym| facets.iter().any(|f| f.scope == sym && f.proof.is_some());
        Ok(Family {
            int: has(self.w.known.integer),
            float: has(self.w.known.float),
            bool: false,
            arithmetic: has(self.w.known.arithmetic),
            logical: has(self.w.known.logical),
            builtin: has(self.w.known.builtin),
        })
    }
    /// The operator function with this name, for operands that are not plain numbers.
    pub(crate) fn operator_call(
        &mut self,
        name: &str,
        args: &[NodeId],
        span: Span,
        fixity: u32,
    ) -> Res<NodeId> {
        if args.iter().any(|&n| self.is_error(n)) {
            return Ok(self.error_node(span));
        }
        let name = self.w.names.add(name);
        let mut cands = self.visible_functions(name)?;
        // `-a` and `a - b` share a name, as do `++a` and `a++`.
        cands.retain(|c| match fixity {
            flag::PREFIX => !self.w.has(c.sym, flag::POSTFIX),
            flag::POSTFIX => self.w.has(c.sym, flag::POSTFIX),
            _ => true,
        });
        if cands.is_empty() {
            let name = text!("{}", self.w.name(name));
            let d = self.no_operator(&name, fixity == flag::POSTFIX, args, span)?;
            self.report(d);
            return Ok(self.error_node(span));
        }
        self.resolve(cands, args, span, span)
    }
    /// What a check gives when it finds nothing wrong. Nothing is reported.
    pub(crate) fn try_quietly(
        &mut self,
        check: impl FnOnce(&mut Self) -> Res<NodeId>,
    ) -> Res<Option<NodeId>> {
        let quiet = core::mem::replace(&mut self.quiet, true);
        let n = check(self);
        self.quiet = quiet;
        Ok(Some(n?).filter(|&n| !self.is_error(n)))
    }
    fn visible_functions(&mut self, name: Name) -> Res<List<Cand>> {
        let mut out = List::new();
        let mut s = self.scope;
        while !s.is_none() {
            let outer = {
                let g = self.w.inner_generics(s)?;
                let n = self.w.generics_table[g].params.len() as u32;
                self.w.terms.identity(n)
            };
            self.named(s, name, outer, &mut out)?;
            s = self.w.syms[s].parent;
        }
        self.named_in_library(name, &mut out);
        Ok(out)
    }
    /// Converts the elements of a number, and leaves its shape.
    fn elements_as(&mut self, n: NodeId, elem: TermId) -> NodeId {
        let to = self.w.with_element(self.ty(n), elem);
        self.cast_node(n, to)
    }
    /// Asks every element whether it is true, for an operator that gives `result`.
    ///
    /// An operator that only knows `bool` converts what it gets, which warns like every conversion that nobody wrote.
    fn truths(&mut self, n: NodeId, result: TermId) -> Res<NodeId> {
        let to = self.w.with_element(self.ty(n), TermId::BOOL);
        if self.ty(n) != to && result == TermId::BOOL {
            self.warn_about_loss(n, to, LOSSY)?;
        }
        Ok(self.cast_node(n, to))
    }
    /// Repeats a scalar so that it has the shape of the other operand, and gives a matrix the order in memory of the other one.
    fn shaped_like(&mut self, n: NodeId, ty: TermId) -> NodeId {
        let from = self.ty(n);
        if self.differs_in_layout(from, ty) {
            return self.cast_node(n, ty);
        }
        let shape = self.w.shape(from).map(|(s, _)| s);
        if (shape == Some(Shape::Scalar) || self.is_abstract(from))
            && self.w.shape(ty).is_some_and(|(s, _)| s != Shape::Scalar)
        {
            let to = self.w.with_element(ty, from);
            return self.node(NodeKind::Splat(n), to, self.span(n));
        }
        n
    }
    /// Makes a number of a vector with one component when the other operand has more of them or is a matrix.
    ///
    /// The number then decides which type the other operand gets, so `int1 + float3` loses the fractions, although `int + float3` does not.
    /// Upstream calculates like that, and a shader that comes from there must not change without a word.
    fn settle_lone(&mut self, l: NodeId, r: NodeId) -> Res<(NodeId, NodeId)> {
        let one = Shape::Vector(self.w.terms.int(1));
        let shape = |n: NodeId| self.w.shape(self.ty(n)).map(|(s, _)| s);
        let is_larger = |n| shape(n).is_some_and(|s| s != Shape::Scalar && s != one);
        let (lone, other) = match (shape(l) == Some(one), shape(r) == Some(one)) {
            (true, false) if is_larger(r) => (l, r),
            (false, true) if is_larger(l) => (r, l),
            _ => return Ok((l, r)),
        };
        let elem = self.w.element(self.ty(lone));
        let to = self.w.with_element(self.ty(other), elem);
        if let Some(cost) = self.cost_of(other, to, Site::Argument)?
            && let Some(d) = self.loss_of(other, to, cost)?
        {
            let (small, large) = (self.show(self.ty(lone)), self.show(self.ty(other)));
            let why = text!("'{small}' has one component and decides the type of both");
            let help = text!("take the '.x' of the '{small}' to calculate with '{large}'");
            self.report(d.label(self.span(lone), why).help(help));
        }
        let number = self.convert(lone, elem, Site::Argument)?;
        let other = self.cast_node(other, to);
        Ok(match lone == l {
            true => (number, other),
            false => (other, number),
        })
    }
    /// The type in which a vector that a cast makes of one number meets an integer that stands in the source.
    ///
    /// Everywhere else the wider type of the two operands wins.
    /// Here upstream asks for each type what it costs to convert both of them, and a written integer goes into every type that has enough bits for almost nothing.
    /// So `uint16_t2(i) * 300` keeps 16 bits, while `v * 300` has 32 for a variable `v`.
    ///
    /// Where several types cost the same, upstream refuses the operator.
    fn cheapest_type(&self, l: NodeId, r: NodeId) -> Option<TermId> {
        let node = |n: NodeId| self.t.nodes[n];
        let (vector, number) = match (node(l), node(r)) {
            (a, b) if a.from_one && b.literal => (a, b),
            (a, b) if a.literal && b.from_one => (b, a),
            _ => return None,
        };
        let NodeKind::Const(v) = number.kind else {
            return None;
        };
        let (from, v) = (self.w.element(vector.ty), self.w.terms.as_int(v)?);
        if from.as_scalar()?.is_float() {
            return None;
        }
        let numbers = Scalar::ALL.into_iter().filter(|s| s.is_int());
        let addresses = [TermId::INT_PTR, TermId::UINT_PTR];
        let mut best = None;
        for to in numbers.map(TermId::scalar).chain(addresses) {
            let written = literal_cost(number.ty, to, v).or(number_cost(number.ty, to))?;
            let cost = number_cost(from, to)? + written;
            match best {
                Some((_, least)) if least < cost => {}
                Some((_, least)) if least == cost => best = Some((None, cost)),
                _ => best = Some((Some(to), cost)),
            }
        }
        best?.0
    }
    /// The shape of the result of an operator, if the two operands go together.
    fn common_shape(&self, a: TermId, b: TermId) -> Option<TermId> {
        let shape = |t: TermId| {
            self.w
                .shape(t)
                .map(|(s, _)| s)
                .or_else(|| self.is_abstract(t).then_some(Shape::Scalar))
        };
        match (shape(a)?, shape(b)?) {
            (Shape::Scalar, Shape::Scalar) => Some(a),
            (Shape::Scalar, _) => Some(b),
            (_, Shape::Scalar) => Some(a),
            (x, y) => (x == y).then_some(a),
        }
    }
    pub(crate) fn is_abstract(&self, t: TermId) -> bool {
        matches!(
            self.w.terms.get(t),
            Term::Param(_)
                | Term::Proj { .. }
                | Term::Each { .. }
                | Term::End { .. }
                | Term::Branch { .. }
        )
    }
    /// Whether a type is only a name for another one, which nothing here can look into.
    pub(crate) fn is_hidden(&self, t: TermId) -> bool {
        matches!(self.w.terms.get(t), Term::Ref { sym, .. } if self.w.hides_type(sym))
    }

    pub(crate) fn binary(&mut self, op: BinaryOp, l: NodeId, r: NodeId, span: Span) -> Res<NodeId> {
        if op == BinaryOp::Comma {
            return self.comma(l, r, span);
        }
        if self.is_error(l) || self.is_error(r) {
            return Ok(self.error_node(span));
        }
        let (l, r) = (self.content(l), self.content(r));
        let (l, r) = (self.plain(l), self.plain(r));
        let (a, b) = (self.ty(l), self.ty(r));
        if matches!(op, BinaryOp::And | BinaryOp::Or) {
            return self.logical(op, l, r, span);
        }
        if is_shift(op) && (self.w.is_enum(a).is_some() || self.w.is_enum(b).is_some()) {
            // Only integers can be shifted, and an enum is none before the program says so.
            return self.operator_call(op.text(), &[l, r], span, 0);
        }
        if let Some((l, r)) = self.stored_enums(op, l, r)? {
            return self.binary(op, l, r, span);
        }
        if let Some((l, r)) = self.as_flags(op, l, r, span)? {
            return self.binary(op, l, r, span);
        }
        if is_comparison(op)
            && let Some((l, r)) = self.compared_with_list(l, r)?
        {
            return self.binary(op, l, r, span);
        }
        if self.is_glsl_operator(op, a, b)? {
            return self.operator_call(op.text(), &[l, r], span, 0);
        }
        let mut is_float = |t| self.family(self.w.element(t)).map(|f| f.float);
        // The bits of a float are no number, so nothing may turn it into an integer without a word.
        let is_mistake = (is_bitwise(op) || is_shift(op)) && (is_float(a)? || is_float(b)?);
        let (l, r) = if is_mistake {
            (l, r)
        } else {
            self.settle_lone(l, r)?
        };
        let (a, b) = (self.ty(l), self.ty(r));
        let Some(shape) = self.common_shape(a, b) else {
            return self.operator_call(op.text(), &[l, r], span, 0);
        };
        let (x, y) = (self.w.element(a), self.w.element(b));
        let (fx, fy) = (self.family(x)?, self.family(y)?);
        if is_mistake {
            let bad = if fx.float { l } else { r };
            return Ok(self.not_for_floats(op.text(), bad, span));
        }
        let mut elem = match common(x, y) {
            // The amount does not change the type of the result.
            _ if x == y || is_shift(op) => x,
            Some(t) => self.cheapest_type(l, r).unwrap_or(t),
            _ => return self.operator_call(op.text(), &[l, r], span, 0),
        };
        let family = self.family(elem)?;
        if is_shift(op) {
            if !fx.int && !fx.bool || !fy.int && !fy.bool {
                return self.operator_call(op.text(), &[l, r], span, 0);
            }
            if fx.bool {
                elem = TermId::scalar(Scalar::I32);
            }
            if op == BinaryOp::Shl && !self.w.units[self.unit].options.library {
                self.warn_about_narrow_shift(x, y, r, span);
            }
        }
        let known = match op {
            BinaryOp::Eq | BinaryOp::Ne => family.builtin,
            BinaryOp::Rem => family.int || family.float || family.bool,
            _ if is_bitwise(op) => family.int || family.logical,
            _ if is_shift(op) => true,
            _ => family.arithmetic || family.bool,
        };
        if !known {
            return self.operator_call(op.text(), &[l, r], span, 0);
        }
        if family.bool && !matches!(op, BinaryOp::Eq | BinaryOp::Ne) && !is_bitwise(op) {
            // `bool` has no arithmetic of its own.
            elem = TermId::scalar(Scalar::I32);
        }
        let mut code = instruction(op).unwrap_or(Op::Add);
        if family.bool && is_bitwise(op) {
            code = match op {
                BinaryOp::BitAnd => Op::And,
                BinaryOp::BitOr => Op::Or,
                _ => Op::Ne,
            };
        }
        let operand = self.w.with_element(shape, elem);
        self.warn_about_double(l, operand, Site::Argument);
        self.warn_about_double(r, operand, Site::Argument);
        for (n, t) in [(l, x), (r, y)] {
            // Numbers meet in a type that has all of their values, except where one is as wide as an address.
            if !is_shift(op) && (t.is_address_number() || elem.is_address_number()) {
                self.warn_about_loss(n, operand, number_cost(t, elem).unwrap_or(0))?;
            }
        }
        let (l, r) = (self.elements_as(l, elem), self.elements_as(r, elem));
        let (l, r) = (self.shaped_like(l, operand), self.shaped_like(r, operand));
        let ty = if is_comparison(op) {
            self.w.with_element(shape, TermId::BOOL)
        } else {
            operand
        };
        let result = self.op(code, &[l, r], ty, span);
        let is_vector = |t| matches!(self.w.shape(t), Some((Shape::Vector(_), _)));
        // Upstream compares whole vectors when it knows about their elements only that they are integers, or floating-point numbers.
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne)
            && self.is_abstract(elem)
            && (family.int || family.float)
            && is_vector(a)
            && is_vector(b)
        {
            let whole = if op == BinaryOp::Eq { Op::All } else { Op::Any };
            return Ok(self.op(whole, &[result], TermId::BOOL, span));
        }
        Ok(result)
    }
    /// The operands of a comparison of a vector or a matrix with a list, which gets the type of the other side.
    ///
    /// The operators of the library that would take the list compare wholes and give one `bool`, while everybody else compares elements.
    fn compared_with_list(&mut self, l: NodeId, r: NodeId) -> Res<Option<(NodeId, NodeId)>> {
        let is_list = |n: NodeId| self.ty(n) == TermId::INIT_LIST;
        let (list, other) = match (is_list(l), is_list(r)) {
            (true, false) => (l, r),
            (false, true) => (r, l),
            _ => return Ok(None),
        };
        let to = self.ty(other);
        let has_elements = !matches!(self.w.shape(to), None | Some((Shape::Scalar, _)));
        if !has_elements || self.cost_of(list, to, Site::Argument)?.is_none() {
            return Ok(None);
        }
        let made = self.convert(list, to, Site::Argument)?;
        Ok(Some(match list == l {
            true => (made, r),
            false => (l, made),
        }))
    }
    /// Warns where C would make a small number an `int` before it shifts it, and Slang does not.
    ///
    /// A constant amount says itself how many bits are lost.
    fn warn_about_narrow_shift(&mut self, of: TermId, by: TermId, amount: NodeId, span: Span) {
        let (Some(of), Some(by)) = (of.as_scalar(), by.as_scalar()) else {
            return;
        };
        let is_known = matches!(self.t.nodes[amount].kind, NodeKind::Const(_));
        if of == Scalar::Bool || of.bits() >= 32 || by.bits() <= of.bits() || is_known {
            return;
        }
        let (ty, bits) = (of.name(), of.bits());
        let wide = if of.is_signed() { "int" } else { "uint" };
        let what = text!("the result of this shift is a '{ty}' too, so it keeps only {bits} bits");
        let help = text!(
            "write '{wide}(...)' around the left side to keep more bits, or a cast to '{ty}' around the amount"
        );
        let d = Diag::warning(41034, span, what).token(self.token_of(span));
        self.report(d.help(help));
    }
    /// Whether the module with the names of GLSL has the function for an operator: a product of linear algebra, or a comparison of whole vectors.
    ///
    /// Like upstream, matrices that do not go together in a product are multiplied element by element.
    fn is_glsl_operator(&mut self, op: BinaryOp, a: TermId, b: TermId) -> Res<bool> {
        if !self.w.modules[self.w.units[self.unit].module].glsl_operators {
            return Ok(false);
        }
        let (Some((a, x)), Some((b, y))) = (self.w.shape(a), self.w.shape(b)) else {
            return Ok(false);
        };
        Ok(match (op, a, b) {
            (BinaryOp::Eq | BinaryOp::Ne, Shape::Vector(n), Shape::Vector(m)) => n == m,
            // The rows are what GLSL calls columns.
            (BinaryOp::Mul, Shape::Matrix(n, _), Shape::Matrix(_, m) | Shape::Vector(m))
            | (BinaryOp::Mul, Shape::Vector(n), Shape::Matrix(_, m)) => {
                n == m && self.family(x)?.float && self.family(y)?.float
            }
            _ => false,
        })
    }
    pub(crate) fn warn_about_comma(&mut self, span: Span) {
        // Since 2026 a comma in parentheses makes a tuple, so only older programs can mean something else.
        if !self.wants_commas && self.w.version_of(self.scope) < 2026 {
            self.report(
                Diag::warning(41024, span, "this comma drops the value on its left side")
                    .help("write two statements if both sides matter"),
            );
        }
    }
    fn comma(&mut self, l: NodeId, r: NodeId, span: Span) -> Res<NodeId> {
        self.warn_about_comma(span);
        if let Some(name) = self.w.names.lookup(BinaryOp::Comma.text()) {
            let mut own = self.visible_functions(name)?;
            // What the library says about the operator is what happens without a function.
            own.retain(|c| !self.w.has(c.sym, flag::LIBRARY));
            if !own.is_empty() {
                return self.resolve(own, &[l, r], span, span);
            }
        }
        let ty = self.ty(r);
        Ok(self.node(NodeKind::Comma(l, r), ty, span))
    }
    /// The operands as numbers, when one is an enum and no operator for enums fits them.
    ///
    /// The other operand becomes the type that stores the enum, also when that loses something.
    fn stored_enums(
        &mut self,
        op: BinaryOp,
        l: NodeId,
        r: NodeId,
    ) -> Res<Option<(NodeId, NodeId)>> {
        let (a, b) = (self.ty(l), self.ty(r));
        let Some(e) = self.w.is_enum(a).or(self.w.is_enum(b)) else {
            return Ok(None);
        };
        if a == b && (matches!(op, BinaryOp::Eq | BinaryOp::Ne) || is_bitwise(op)) {
            return Ok(None);
        }
        let tag = self.w.tag_type(e)?;
        let mut out = [l, r];
        for n in &mut out {
            let t = self.ty(*n);
            let to = match self.w.shape(t) {
                Some(_) => self.w.with_element(t, tag),
                None => tag,
            };
            if self.try_convert(*n, to, Site::Argument)?.is_none() {
                return Ok(None);
            }
            *n = self.convert(*n, to, Site::Argument)?;
        }
        Ok(Some((out[0], out[1])))
    }
    /// Looks through a buffer that holds a single value, which can itself be such a buffer.
    fn content(&mut self, mut n: NodeId) -> NodeId {
        while let Some(inside) = self.opened(n, self.span(n)) {
            n = inside;
        }
        n
    }
    fn logical(&mut self, op: BinaryOp, l: NodeId, r: NodeId, span: Span) -> Res<NodeId> {
        let (a, b) = (self.ty(l), self.ty(r));
        let scalar = |t: TermId| t.as_scalar().is_some();
        if scalar(a) && scalar(b) {
            return self.first_decides(op, l, r, span);
        }
        let (l, r) = self.settle_lone(l, r)?;
        let (a, b) = (self.ty(l), self.ty(r));
        // On vectors both sides are always computed.
        let shapes = (self.w.shape(a).is_some(), self.w.shape(b).is_some());
        if let (true, true) = shapes
            && let Some(shape) = self.common_shape(a, b)
        {
            let (x, y) = (self.w.element(a), self.w.element(b));
            let elem = if x == y { Some(x) } else { common(x, y) };
            let elem = self.truth_type(shape, elem.unwrap_or(TermId::BOOL))?;
            let ty = self.w.with_element(shape, TermId::BOOL);
            let (l, r) = (self.truths(l, elem)?, self.truths(r, elem)?);
            let (l, r) = (self.shaped_like(l, ty), self.shaped_like(r, ty));
            let code = if op == BinaryOp::And { Op::And } else { Op::Or };
            let result = self.op(code, &[l, r], ty, span);
            return Ok(self.elements_as(result, elem));
        }
        if self.w.is_enum(a).is_some() || self.w.is_enum(b).is_some() {
            let call = |fx: &mut Self| fx.operator_call(op.text(), &[l, r], span, 0);
            if self.try_quietly(call)?.is_some() {
                return call(self);
            }
        }
        // Something that converts to `bool` is used like one.
        if self.fits(l, TermId::BOOL)? && self.fits(r, TermId::BOOL)? {
            return self.first_decides(op, l, r, span);
        }
        // Beside a vector it counts for each element.
        if shapes.0 != shapes.1
            && let Some((l, r)) = self.both_as_flags(l, r)?
        {
            return self.logical(op, l, r, span);
        }
        self.operator_call(op.text(), &[l, r], span, 0)
    }
    /// Both operands as `bool`, element by element. `None` if one of them does not become that by itself.
    pub(crate) fn both_as_flags(&mut self, l: NodeId, r: NodeId) -> Res<Option<(NodeId, NodeId)>> {
        let flags = [l, r].map(|n| match self.w.shape(self.ty(n)) {
            Some(_) => self.w.with_element(self.ty(n), TermId::BOOL),
            None => TermId::BOOL,
        });
        if !self.fits(l, flags[0])? || !self.fits(r, flags[1])? {
            return Ok(None);
        }
        let l = self.convert(l, flags[0], Site::Argument)?;
        let r = self.convert(r, flags[1], Site::Argument)?;
        Ok(Some((l, r)))
    }
    /// The type of the elements that `!`, `&&` or `||` gives for operands with such elements.
    ///
    /// The library declares them with one type for the operands and the result, so an integer says it with 1 and 0.
    /// It has none for matrices and floating-point numbers, which become `bool` first.
    fn truth_type(&mut self, shape: TermId, elem: TermId) -> Res<TermId> {
        let is_matrix = matches!(self.w.shape(shape), Some((Shape::Matrix(..), _)));
        let family = self.family(elem)?;
        let has_own = !is_matrix && (family.logical || family.int);
        Ok(if has_own { elem } else { TermId::BOOL })
    }
    /// `&&` and `||` that compute the second operand only when the first does not give the result, unless the host wants it always.
    fn first_decides(&mut self, op: BinaryOp, l: NodeId, r: NodeId, span: Span) -> Res<NodeId> {
        let l = self.convert(l, TermId::BOOL, Site::Argument)?;
        let l = self.decided(l)?;
        let r = self.convert(r, TermId::BOOL, Site::Argument)?;
        // The library is written for the usual meaning.
        if self.w.evaluates_both && !self.w.units[self.unit].options.library {
            let code = if op == BinaryOp::And { Op::And } else { Op::Or };
            return Ok(self.op(code, &[l, r], TermId::BOOL, span));
        }
        let kind = if op == BinaryOp::And {
            NodeKind::And(l, r)
        } else {
            NodeKind::Or(l, r)
        };
        Ok(self.node(kind, TermId::BOOL, span))
    }

    pub(crate) fn unary(&mut self, op: UnaryOp, arg: ExprId, span: Span) -> Res<NodeId> {
        if op == UnaryOp::Neg
            && let Expr::Int(n, suffix, radix) = self.ast.exprs[arg]
            && let Some(n) = self.smallest_literal(n, suffix, radix, span)
        {
            return Ok(n);
        }
        let n = self.expr(arg)?;
        if matches!(self.ast.exprs[arg], Expr::Int(..) | Expr::Unary { .. })
            && let Some(n) = self.signed_literal(op, n, span)
        {
            return Ok(n);
        }
        self.unary_of(op, n, span)
    }
    pub(crate) fn unary_of(&mut self, op: UnaryOp, n: NodeId, span: Span) -> Res<NodeId> {
        // `*` after a type is read as a pointer by the parser, so only values get here.
        let n = self.need_value(n)?;
        let n = self.settled(n)?;
        let n = self.plain(n);
        if self.is_error(n) {
            return Ok(self.error_node(span));
        }
        if op == UnaryOp::AddressOf {
            return self.address_of(n, span);
        }
        if op == UnaryOp::Deref {
            let ty = self.ty(n);
            let Some((t, place)) = self.w.points_to(ty) else {
                if self.w.shape(ty).is_none() {
                    return self.operator_call(op.text(), &[n], span, flag::PREFIX);
                }
                let t = self.show(ty);
                self.error(39999, span, text!("'*' needs a pointer, but this is '{t}'"));
                return Ok(self.error_node(span));
            };
            return Ok(self.placed(NodeKind::Deref(n), t, span, place));
        }
        if matches!(
            op,
            UnaryOp::PreInc | UnaryOp::PreDec | UnaryOp::PostInc | UnaryOp::PostDec
        ) {
            return self.increment(op, n, span);
        }
        let mut n = self.content(n);
        if matches!(op, UnaryOp::Neg | UnaryOp::Plus)
            && let Some(e) = self.w.is_enum(self.ty(n))
        {
            let tag = self.w.tag_type(e)?;
            n = self.convert(n, tag, Site::Argument)?;
        }
        let ty = self.ty(n);
        let elem = self.w.element(ty);
        let known = self.w.shape(ty).is_some() || self.is_abstract(ty);
        let f = self.family(elem)?;
        if known {
            let int = TermId::scalar(Scalar::I32);
            match op {
                UnaryOp::Plus if f.arithmetic => {
                    return Ok(self.node(NodeKind::Retype(n), ty, span));
                }
                UnaryOp::Neg | UnaryOp::Plus if f.bool => {
                    let n = self.elements_as(n, int);
                    let ty = self.ty(n);
                    return Ok(match op {
                        UnaryOp::Neg => self.op(Op::Neg, &[n], ty, span),
                        _ => n,
                    });
                }
                UnaryOp::Neg if f.arithmetic => return Ok(self.negate(n, span)),
                UnaryOp::Not if elem.as_scalar().is_some() => {
                    let elem = self.truth_type(ty, elem)?;
                    let n = self.truths(n, elem)?;
                    let ty = self.ty(n);
                    let result = self.op(Op::Not, &[n], ty, span);
                    return Ok(self.elements_as(result, elem));
                }
                UnaryOp::BitNot if f.int => return Ok(self.op(Op::BitNot, &[n], ty, span)),
                // `~true` is `false`. As a number it would be -2, which is `true` again.
                UnaryOp::BitNot if f.bool => return Ok(self.op(Op::Not, &[n], ty, span)),
                UnaryOp::BitNot if f.logical => return Ok(self.op(Op::BitNot, &[n], ty, span)),
                UnaryOp::BitNot if f.float => {
                    return Ok(self.not_for_floats("~", n, span));
                }
                _ => {}
            }
        }
        if op == UnaryOp::Not && self.w.is_enum(ty).is_none() && self.fits(n, TermId::BOOL)? {
            let n = self.convert(n, TermId::BOOL, Site::Argument)?;
            return Ok(self.op(Op::Not, &[n], TermId::BOOL, span));
        }
        self.operator_call(op.text(), &[n], span, flag::PREFIX)
    }
    /// Reports an operator on bits that got a floating-point number.
    fn not_for_floats(&mut self, op: &str, n: NodeId, span: Span) -> NodeId {
        let t = self.show(self.ty(n));
        let at = self.token_of(span);
        let d = Diag::error(39999, at, text!("'{op}' works on integers")).token(at);
        let d = d.label(self.span(n), text!("this is '{t}'"));
        self.report(d.help(self.how_to_get_bits(n)));
        self.error_node(span)
    }
    fn how_to_get_bits(&self, n: NodeId) -> &'static str {
        match self.w.element(self.ty(n)).as_scalar() {
            Some(Scalar::F32) => "convert it with 'int(...)', or take its bits with 'asint(...)'",
            _ => "convert it with 'int(...)'",
        }
    }
    /// What is to blame when `left op= right` has no meaning for numbers, or for an enum on the right.
    ///
    /// `slangc` has functions with one type for both sides, so where one side decides the type, the other one is wrong.
    fn blame(&mut self, op: BinaryOp, l: NodeId, r: NodeId) -> Res<Option<Blame>> {
        let (to, from) = (self.ty(l), self.ty(r));
        let given = self.w.shape(from);
        if self.w.pointee(to).is_some() {
            let counts = self.family(from)?;
            return Ok(match op {
                _ if !counts.int && !counts.bool => Some(Blame::Operator),
                BinaryOp::Add | BinaryOp::Sub => None,
                BinaryOp::Mul | BinaryOp::Div | BinaryOp::Rem => Some(Blame::Left),
                _ => Some(Blame::Operator),
            });
        }
        if self.is_abstract(to) && !is_shift(op) {
            let fits = self.cost_of(r, to, Site::Argument)?.is_some();
            return Ok((!fits).then_some(Blame::Operator));
        }
        let Some((shape, elem)) = self.w.shape(to) else {
            return Ok(None);
        };
        let f = self.family(elem)?;
        if let Some(e) = self.w.is_enum(from) {
            let is_same = self.w.tag_type(e)? == elem || is_bitwise(op) && f.bool;
            return Ok(match is_same {
                _ if is_shift(op) => Some(Blame::Operator),
                true => None,
                // An enum becomes the integer behind it, and nothing else.
                false if f.int => Some(Blame::Right),
                false => Some(Blame::Operator),
            });
        }
        if is_shift(op) {
            return Ok(None);
        }
        if is_bitwise(op) && f.float {
            let has_bits = match given {
                Some((Shape::Scalar, e)) => !self.family(e)?.float,
                _ => false,
            };
            return Ok(Some(if has_bits {
                Blame::Left
            } else {
                Blame::Operator
            }));
        }
        let is_number = matches!(given, Some((Shape::Scalar, _)));
        if f.bool && !is_bitwise(op) {
            return Ok(Some(match op {
                BinaryOp::Add | BinaryOp::Sub if is_number => Blame::Left,
                _ => Blame::Operator,
            }));
        }
        if self.is_abstract(elem) {
            let knows = f.arithmetic || f.logical || f.int;
            return Ok((is_number && !knows).then_some(Blame::Left));
        }
        Ok(match (shape, given) {
            (Shape::Matrix(..), _) => None,
            (_, Some((Shape::Matrix(..), _))) => Some(Blame::Right),
            _ => None,
        })
    }
    fn report_update(
        &mut self,
        blame: Blame,
        op: BinaryOp,
        (l, r): (NodeId, NodeId),
        span: Span,
    ) -> Res<()> {
        let to = self.ty(l);
        if blame == Blame::Right {
            return self.refuse(r, to);
        }
        let name = text!("{}=", op.text());
        let f = self.family(self.w.element(to))?;
        let (what, help) = if is_bitwise(op) && f.float {
            let what = text!(
                "'{name}' works on integers, but this is '{}'",
                self.show(to)
            );
            (what, Some(self.how_to_get_bits(l).into()))
        } else if f.bool {
            let shown = self.show(to);
            let what = text!("'{name}' computes with numbers, but this is '{shown}'");
            (
                what,
                Some("'|=', '&=' and '^=' work with truth values".into()),
            )
        } else {
            self.explain_operator(&name, false, &[l, r], span)?
        };
        let d = match blame {
            Blame::Left => Diag::error(30019, self.span(l), what),
            _ => Diag::error(39999, span, what).token(self.token_of(span)),
        };
        self.report(match help {
            Some(help) => d.help(help),
            None => d,
        });
        Ok(())
    }
    /// `-1`, `+1` and `~1` are literals like `1`.
    fn signed_literal(&mut self, op: UnaryOp, n: NodeId, span: Span) -> Option<NodeId> {
        let node = self.t.nodes[n];
        let v = match node.kind {
            NodeKind::Const(v) if node.literal => self.w.terms.as_int(v)?,
            _ => return None,
        };
        let v = match op {
            UnaryOp::Neg => v.wrapping_neg(),
            UnaryOp::Plus => v,
            UnaryOp::BitNot => !v,
            _ => return None,
        };
        Some(self.literal_node(v as u64, node.ty, span))
    }
    fn negate(&mut self, n: NodeId, span: Span) -> NodeId {
        let node = self.t.nodes[n];
        if let NodeKind::Const(v) = node.kind
            && let Term::Value { bits, .. } = self.w.terms.get(v)
            && let Some(s) = node.ty.as_scalar().filter(|s| s.is_float())
        {
            let v = self
                .w
                .terms
                .value(node.ty, s.float_bits(-s.float_value(bits)));
            return self.constant_from(n, v, node.ty, span);
        }
        self.op(Op::Neg, &[n], node.ty, span)
    }
    /// `++` and `--`
    fn increment(&mut self, op: UnaryOp, n: NodeId, span: Span) -> Res<NodeId> {
        let node = self.t.nodes[n];
        let post = matches!(op, UnaryOp::PostInc | UnaryOp::PostDec);
        let f = {
            let e = self.w.element(node.ty);
            self.family(e)?
        };
        if !f.arithmetic && self.w.pointee(node.ty).is_none() {
            let fixity = if post { flag::POSTFIX } else { flag::PREFIX };
            return self.operator_call(op.text(), &[n], span, fixity);
        }
        if node.place != Place::Var {
            self.not_a_place(n, span, 30047, op.text());
            return Ok(self.error_node(span));
        }
        self.check_shared_write(n, None);
        let up = matches!(op, UnaryOp::PreInc | UnaryOp::PostInc);
        let current = self.node(NodeKind::Current, node.ty, span);
        let (by, value) = if self.w.pointee(node.ty).is_some() {
            let by = self.w.terms.int(if up { 1 } else { -1 });
            let by = self.constant_node(by, TermId::scalar(Scalar::I32), span);
            (by, self.op(Op::PtrOffset, &[current, by], node.ty, span))
        } else {
            let one = self.w.terms.int(1);
            let one = self.constant_node(one, TermId::scalar(Scalar::I32), span);
            let elem = self.w.element(node.ty);
            let one = if elem.as_scalar().is_some() {
                self.cast_node(one, elem)
            } else {
                self.convert(one, elem, Site::Explicit)?
            };
            let one = self.shaped_like(one, node.ty);
            let code = if up { Op::Add } else { Op::Sub };
            (one, self.op(code, &[current, one], node.ty, span))
        };
        let kind = NodeKind::Update {
            place: n,
            by,
            value,
            post,
        };
        Ok(self.node(kind, node.ty, span))
    }
    /// Says that something cannot be written to, and why if that is known.
    pub(crate) fn not_a_place(&mut self, n: NodeId, span: Span, code: u32, what: &str) {
        let node = self.t.nodes[n];
        let mut d = Diag::error(
            code,
            node.span,
            text!("the left side of '{what}' cannot be changed"),
        )
        .token(self.token_of(span));
        if code == 30047 && what.ends_with('=') {
            // Like for `++`, the variable is an argument of the operator.
            d = Diag::error(
                code,
                node.span,
                text!("the left side of '{what}' cannot be changed"),
            );
        } else if code == 30047 {
            d = Diag::error(code, node.span, text!("'{what}' needs a variable"));
        }
        if let Some((name, at)) = self.read_only_part(n) {
            let d = d.note(at, text!("'{name}' is declared as 'readonly' here"));
            return self.report(d.help("remove 'readonly'"));
        }
        d = self.explain_root(d, n);
        if d.notes.is_empty() && d.help.is_empty() {
            d = self.explain_fixed(d, n);
        }
        self.report(d)
    }
    /// Adds to a message what keeps the variable from being changed that an expression selects a part of.
    pub(crate) fn explain_root(&mut self, mut d: Diag, n: NodeId) -> Diag {
        let node = self.t.nodes[n];
        let root = self.t.root_of(self.w, n);
        match self.t.nodes[root].kind {
            NodeKind::This if root == n && self.w.is_class(node.ty) => {
                d = self.fixed_reference(d, n, "this");
            }
            NodeKind::This if !self.lambdas.is_empty() => {
                let at = self.w.sources.word_at(node.at);
                d = d.note_code(30049, at, "the lambda has its own copy of this");
                d = d.help("a lambda works with copies of the variables around it, so let it return the new value");
            }
            NodeKind::This if node.place == Place::Fixed => {
                let at = self.w.sources.word_at(node.at);
                d = d.note_code(
                    30049,
                    at,
                    "this belongs to 'this', which the function cannot change",
                );
                let what = match self.w.kind(self.scope).is_accessor() {
                    true => "accessor",
                    false => "function",
                };
                d = d.help(text!(
                    "mark the {what} with [mutating] if it should change its value"
                ));
            }
            NodeKind::Local(l) => {
                let v = self.t.locals[l];
                let name = text!("{}", self.w.name(v.name));
                if root == n && v.pass == Some(slag_ir::Pass::In) && self.w.is_class(v.ty) {
                    d = self.fixed_reference(d, n, &name);
                } else if v.place == Place::Fixed {
                    d = d.note(
                        v.span,
                        text!("'{name}' is declared here and cannot be changed"),
                    );
                }
            }
            NodeKind::Global(t) => {
                if let Some((s, _)) = self.w.head(t) {
                    let (name, at) = (text!("{}", self.w.sym_name(s)), self.w.syms[s].span);
                    let why = if self.w.has(s, flag::STATIC) {
                        "is a constant"
                    } else if self.w.ast_of(s).has(self.w.syms[s].decl, Word::In) {
                        "is an input of the shader, which can only read it"
                    } else {
                        "is set by the host, and a shader can only read it"
                    };
                    d = d.note(at, text!("'{name}' {why}"));
                }
            }
            _ => {}
        }
        d
    }

    /// What `place = value` does.
    pub(crate) fn store(&mut self, place: NodeId, value: NodeId, span: Span) -> Res<NodeId> {
        let node = self.t.nodes[place];
        if let Some(held) = self.w.held_by_atomic(node.ty) {
            let v = self.convert(value, held, Site::Implicit)?;
            return self.operator_call("__assignAtomic", &[place, v], span, 0);
        }
        let value = self.convert(value, node.ty, Site::Implicit)?;
        if self.is_error(value) {
            return Ok(self.error_node(span));
        }
        if node.place != Place::Var {
            self.not_a_place(place, span, 30011, "=");
            return Ok(self.error_node(span));
        }
        self.check_shared_write(place, None);
        let kind = NodeKind::Assign { place, value };
        Ok(self.placed(kind, node.ty, span, Place::Var))
    }
    pub(crate) fn assign(
        &mut self,
        op: Option<BinaryOp>,
        left: ExprId,
        right: ExprId,
        span: Span,
    ) -> Res<NodeId> {
        if op.is_none() && self.assigns_function(left, span) {
            return Ok(self.error_node(span));
        }
        let l = self.value(left)?;
        let r = match op {
            None => self.value_for(right, self.ty(l))?,
            Some(_) => self.value(right)?,
        };
        if self.is_error(l) || self.is_error(r) {
            return Ok(self.error_node(span));
        }
        self.check_readable(r);
        match op {
            None => self.store(l, r, span),
            Some(op) => self.update(op, l, r, span),
        }
    }

    /// What `place += value` does.
    // `x = x = x` comes through `assign` once for each `=`, and what only this part needs would lie on the stack each time.
    #[inline(never)]
    fn update(&mut self, op: BinaryOp, l: NodeId, r: NodeId, span: Span) -> Res<NodeId> {
        let l = self.plain(l);
        let node = self.t.nodes[l];
        let text = text!("{}=", op.text());
        let elem = self.w.element(node.ty);
        let f = self.family(elem)?;
        let plain = (f.int || f.float || f.bool)
            && (self.w.shape(self.ty(r)).is_some() || self.is_abstract(self.ty(r)));
        let is_own = !plain && self.w.pointee(node.ty).is_none();
        // A type may define `+=` itself, or only `+`.
        let call = |fx: &mut Self| fx.operator_call(&text, &[l, r], span, 0);
        if is_own && self.try_quietly(call)?.is_some() {
            return call(self);
        }
        if !self.is_glsl_operator(op, node.ty, self.ty(r))?
            && let Some(blame) = self.blame(op, l, r)?
        {
            self.report_update(blame, op, (l, r), span)?;
            return Ok(self.error_node(span));
        }
        let meets = self.common_shape(node.ty, self.ty(r)).is_some();
        let is_strange = is_own || plain && !meets;
        // The place on the left keeps its type, so both sides cannot become flags as for a plain `&`.
        let sees_flags = self.sees_flags(op, node.ty, self.ty(r))?;
        if is_strange && (sees_flags || self.try_quietly(|fx| fx.binary(op, l, r, span))?.is_none())
        {
            let name = self.w.names.add(&text);
            let cands = self.visible_functions(name)?;
            if cands.iter().any(|c| !self.w.has(c.sym, flag::LIBRARY)) {
                return call(self);
            }
            let from = self.ty(r);
            let is_other = self.w.shape(from).is_none() && !self.is_abstract(from) && !is_shift(op);
            if self.w.shape(node.ty).is_some() && is_other {
                self.refuse(r, node.ty)?;
            } else {
                let d = self.no_operator(&text, false, &[l, r], span)?;
                self.report(d);
            }
            return Ok(self.error_node(span));
        }
        if node.place != Place::Var {
            self.not_a_place(l, span, 30047, &text);
            return Ok(self.error_node(span));
        }
        self.check_shared_write(l, None);
        let current = self.node(NodeKind::Current, node.ty, node.span);
        let value = if self.w.pointee(node.ty).is_some() {
            let by = self.convert(r, TermId::scalar(Scalar::I64), Site::Argument)?;
            let by = if op == BinaryOp::Sub {
                self.op(Op::Neg, &[by], TermId::scalar(Scalar::I64), span)
            } else {
                by
            };
            self.op(Op::PtrOffset, &[current, by], node.ty, span)
        } else {
            // The right side takes the element type of the left side before the operation.
            let right = if plain && meets && !is_shift(op) {
                let to = self.w.with_element(self.ty(r), elem);
                self.convert(r, to, Site::Argument)?
            } else {
                r
            };
            let v = self.binary(op, current, right, span)?;
            if !self.is_error(v)
                && self
                    .cost_of(v, node.ty, Site::Implicit)?
                    .is_none_or(|cost| cost >= EXPLICIT)
            {
                let (is, holds) = (self.show(self.ty(v)), self.show(node.ty));
                let what = text!(
                    "the result of '{}' is '{is}', which does not fit into this '{holds}'",
                    op.text()
                );
                // Beside a number an enum becomes one, too, and then the function has no place to write to.
                let is_number = self.w.is_enum(node.ty).is_some() && self.ty(r) != node.ty;
                let d = match is_own && !is_number {
                    true => Diag::error(39999, span, what).token(self.token_of(span)),
                    false => Diag::error(30047, node.span, what),
                };
                let d = self.say_how_to_fit(v, node.ty, d)?;
                let at = self.token_of(node.span);
                let d = self.note_cast(d, at, node.ty, self.ty(v), Pass::InOut);
                self.report(d);
                return Ok(self.error_node(span));
            }
            self.convert(v, node.ty, Site::Implicit)?
        };
        if self.is_error(value) {
            return Ok(self.error_node(span));
        }
        let kind = NodeKind::Update {
            place: l,
            by: r,
            value,
            post: false,
        };
        Ok(self.node(kind, node.ty, span))
    }

    pub(crate) fn select(
        &mut self,
        cond: ExprId,
        yes: ExprId,
        no: ExprId,
        span: Span,
    ) -> Res<NodeId> {
        let c = self.value(cond)?;
        let y = self.expr_as(yes, Wanted::Value)?;
        let n = self.expr_as(no, Wanted::Value)?;
        // Between twice the same type there is nothing to choose, and `slangc` takes it for the type.
        if let (NodeKind::Type(a), NodeKind::Type(b)) = (self.t.nodes[y].kind, self.t.nodes[n].kind)
            && self.w.same_type(a, b)
        {
            return Ok(self.node(NodeKind::Type(a), TermId::TYPE, span));
        }
        let (y, n) = (self.need_value(y)?, self.need_value(n)?);
        self.select_value(c, y, n, span)
    }

    /// What `cond ? yes : no` gives for values that are known.
    // Choices nest like assignments do, see `update`.
    #[inline(never)]
    fn select_value(&mut self, c: NodeId, y: NodeId, n: NodeId, span: Span) -> Res<NodeId> {
        let (y, n) = (self.with_function_type(y)?, self.with_function_type(n)?);
        if self.is_error(c) || self.is_error(y) || self.is_error(n) {
            return Ok(self.error_node(span));
        }
        let (a, b) = (self.ty(y), self.ty(n));
        let ct = self.ty(c);
        let mut ty = if self.w.same_type(a, b) {
            Some(a)
        } else {
            self.w.join(a, b)
        };
        if ty.is_none() {
            // One side may become the type of the other one.
            if self.fits(n, a)? {
                ty = Some(a);
            } else if self.fits(y, b)? {
                ty = Some(b);
            }
        }
        let Some(mut ty) = ty else {
            let (s, t) = self.show_two(a, b);
            self.error(
                39999,
                span,
                text!("the two results have the types '{s}' and '{t}', which have no common type"),
            );
            return Ok(self.error_node(span));
        };
        if let Some(shape) = self.chooses_parts(ct, ty) {
            let bools = self.w.with_element(ct, TermId::BOOL);
            let c = self.convert(c, bools, Site::Argument)?;
            match self.w.shape(ty) {
                Some((Shape::Scalar, _)) if matches!(shape, Shape::Vector(_)) => {
                    ty = self.w.with_element(ct, ty);
                }
                Some((s, _)) if s == shape => {}
                _ => {
                    let is_none = [a, b].contains(&TermId::NONE);
                    let d = self.no_choice(self.span(c), span, [ct, ty], is_none);
                    self.report(d);
                    return Ok(self.error_node(span));
                }
            }
            let y = self.convert(y, ty, Site::Argument)?;
            let n = self.convert(n, ty, Site::Argument)?;
            let what = "'?:' with a vector as its condition computes both results";
            let d = match self.differentiable {
                true => Diag::error(30055, span, what),
                false => Diag::warning(30056, span, what),
            };
            self.report(d.help("write 'select(...)' to say that this is intended"));
            return Ok(self.op(Op::Select, &[c, y, n], ty, span));
        }
        if self.w.shape(ty).is_some() && !self.fits(c, TermId::BOOL)? {
            // There is one such operator for each type of numbers, so `slangc` cannot say which one was meant.
            let what = match self.ty(c) {
                TermId::NONE | TermId::NULL | TermId::OVERLOAD => self.describe(c),
                t => text!("'{}'", self.show(t)),
            };
            let what = text!("a value of type 'bool' has to choose, but this is {what}");
            let d = Diag::error(39999, span, what).token(self.token_of(span));
            let d = self.say_how_to_fit(c, TermId::BOOL, d)?;
            self.report(d);
            return Ok(self.error_node(span));
        }
        let c = self.convert(c, TermId::BOOL, Site::Argument)?;
        let c = self.decided(c)?;
        let y = self.convert(y, ty, Site::Argument)?;
        let n = self.convert(n, ty, Site::Argument)?;
        if self.is_error(c) || self.is_error(y) || self.is_error(n) {
            return Ok(self.error_node(span));
        }
        Ok(self.node(
            NodeKind::Select {
                cond: c,
                yes: y,
                no: n,
            },
            ty,
            span,
        ))
    }
    /// The shape of a condition that chooses each component of values of the type `ty` by itself.
    fn chooses_parts(&self, cond: TermId, ty: TermId) -> Option<Shape> {
        let (shape, elem) = self.w.shape(cond)?;
        // One component is one `bool` for everything but values with one component.
        let is_one = |n| self.w.terms.as_int(n) == Some(1) && elem == TermId::BOOL;
        match shape {
            Shape::Scalar => None,
            Shape::Vector(n) if is_one(n) => (self.w.shape(ty)?.0 == shape).then_some(shape),
            _ => Some(shape),
        }
    }
    /// Says that a condition with several components, which stands at `at`, cannot choose between such values.
    fn no_choice(&self, at: Span, span: Span, types: [TermId; 2], is_none: bool) -> Diag {
        let [c, t] = types.map(|t| self.show(t));
        let what = text!(
            "a condition of type '{c}' chooses each component by itself, but the results have the type '{t}'"
        );
        let [cond, ty] = types.map(|t| self.w.as_matrix(t).is_some());
        // For these `slangc` finds no operator at all. For everything else it wants one 'bool'.
        let d = match is_none || self.w.shape(types[1]).is_some() && cond != ty {
            true => Diag::error(39999, span, what),
            false => Diag::error(30019, at, what),
        };
        d.help("write 'any(...)' or 'all(...)' around the condition to get one 'bool'")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_meet_in_a_common_type() {
        use Scalar::*;
        let of = |a, b| common(TermId::scalar(a), TermId::scalar(b)).and_then(TermId::as_scalar);
        assert_eq!(of(I32, F16), Some(F16));
        assert_eq!(of(I64, F32), Some(F32));
        assert_eq!(of(I32, U32), Some(U32));
        assert_eq!(of(I64, U32), Some(I64));
        assert_eq!(of(Bool, U8), Some(U8));
        assert_eq!(of(F16, F64), Some(F64));
        let (int, address) = (TermId::scalar(I64), TermId::INT_PTR);
        assert_eq!(common(int, address), Some(address));
        assert_eq!(common(address, int), Some(int));
    }
}
