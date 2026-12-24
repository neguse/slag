//! Questions about packs: whether one has elements, what stands at its ends, and what is left without them.
//!
//! An element at an end only exists when the pack is not empty.
//! For a pack that is not known, a constraint of the declaration around has to say so, or the branch of `__packBranch` that is only taken then.

use crate::check::Fx;
use crate::infer::Unsolved;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Span, Text, text};
use slag_ir::{BadShape, Calc, Scalar, Shape, Sym, Term, TermId};
use slag_syntax::{ExprId, Special, Where, WhereKind};

impl World {
    /// Whether a pack has elements. `None` when it depends on what it is.
    pub(crate) fn has_elements(&self, cx: GenericsId, pack: TermId) -> Option<bool> {
        match self.terms.get(pack) {
            Term::Pack(items) => {
                let mut all_empty = true;
                for &t in self.terms.list(items) {
                    if !self.terms.is_pack_type(t) {
                        return Some(true);
                    }
                    match self.has_elements(cx, t) {
                        Some(true) => return Some(true),
                        Some(false) => {}
                        None => all_empty = false,
                    }
                }
                return all_empty.then_some(false);
            }
            Term::Expand { over, .. } => return self.has_elements(cx, over),
            _ => {}
        }
        let is_promised = self.generics_table[cx].params.iter().any(|p| {
            p.subject == pack
                && match p.kind {
                    ParamKind::NonEmpty => true,
                    ParamKind::Count => self.terms.as_int(p.ty).is_some_and(|n| n > 0),
                    _ => false,
                }
        });
        // What is left when something is taken away has not been empty before.
        let is_assumed = self.filled_packs.iter().any(|&(c, mut t)| {
            while c == cx && t != pack {
                match self.terms.get(t) {
                    Term::Trim { pack, .. } => t = pack,
                    _ => return false,
                }
            }
            c == cx
        });
        (is_promised || is_assumed).then_some(true)
    }
    /// What a constraint on the size of a pack needs. The error says why it does not hold.
    pub(crate) fn check_size(
        &mut self,
        cx: GenericsId,
        kind: ParamKind,
        pack: TermId,
        wanted: TermId,
    ) -> Res<Result<(), Unsolved>> {
        if kind == ParamKind::NonEmpty {
            return Ok(match self.has_elements(cx, pack) {
                Some(true) => Ok(()),
                Some(false) => Err(Unsolved::Empty),
                None => Err(Unsolved::MaybeEmpty),
            });
        }
        let count = self
            .terms
            .calc(Calc::Count, TermId::scalar(Scalar::I32), &[pack]);
        if count == wanted {
            return Ok(Ok(()));
        }
        // A pattern that is repeated for a pack has the size of that one.
        let pack = match self.terms.get(pack) {
            Term::Expand { over, .. } => over,
            _ => pack,
        };
        // A constraint says something about the pack on its left side only.
        for i in 0..self.generics_table[cx].params.len() {
            let p = self.generics_table[cx].params[i];
            if p.kind == ParamKind::Count && p.subject == pack && self.equal(cx, p.ty, wanted)? {
                return Ok(Ok(()));
            }
        }
        let known = (self.terms.as_int(wanted), self.terms.as_int(count));
        Ok(Err(match known {
            (Some(wanted), Some(is)) => Unsolved::OtherCount { wanted, is },
            _ => Unsolved::AnyCount,
        }))
    }
    /// What an element at an end, or one of those that are left, is equal to when a constraint says that for all elements.
    pub(crate) fn best_of_end(
        &mut self,
        cx: GenericsId,
        t: TermId,
        is_asked: bool,
    ) -> Res<Option<TermId>> {
        let mut pack = match self.terms.get(t) {
            Term::Each { pack, .. } | Term::End { pack, .. } => pack,
            _ => return Ok(None),
        };
        let mut cuts = List::new();
        while let Term::Trim { pack: whole, last } = self.terms.get(pack) {
            cuts.push(last);
            pack = whole;
        }
        let element = self.terms.each(pack, 0);
        if element == t {
            return Ok(None);
        }
        let known = self.best_name(cx, element, is_asked)?;
        if known == element {
            return Ok(None);
        }
        let mut all = self.terms.expand(known, pack);
        for last in cuts.into_iter().rev() {
            all = self.terms.trim(all, last);
        }
        Ok(Some(match self.terms.get(t) {
            Term::Each { out, .. } => self.terms.each(all, out),
            Term::End { last, .. } => self.terms.end(all, last),
            _ => t,
        }))
    }
    /// The interfaces to which all elements of a pack conform because a constraint says so, each with the pack of the proofs.
    pub(crate) fn promises_about(
        &mut self,
        cx: GenericsId,
        pack: TermId,
    ) -> List<(TermId, TermId)> {
        if let Term::Trim { pack: whole, last } = self.terms.get(pack) {
            let all = self.promises_about(cx, whole);
            return all
                .into_iter()
                .map(|(interface, proofs)| (interface, self.terms.trim(proofs, last)))
                .collect();
        }
        let mut out = List::new();
        for (i, p) in (0..).zip(self.generics_table[cx].params.iter()) {
            if p.kind == (ParamKind::Conforms { optional: false }) && p.subject == pack {
                out.push((p.ty, i));
            }
        }
        out.into_iter()
            .map(|(interface, i)| (interface, self.terms.param(i)))
            .collect()
    }
    /// Reads `nonempty(T)` and `countof(T) == N` into the proof with this number. `right` is the `N`.
    pub(crate) fn read_size_constraint(
        &mut self,
        s: Sym,
        id: GenericsId,
        at: usize,
        w: Where,
        right: ExprId,
    ) -> Res<()> {
        let ast = self.ast_of(s);
        let is_count = w.kind == WhereKind::SameCount;
        let (word, first) = match is_count {
            true => ("countof", 30430),
            false => ("nonempty", 30413),
        };
        let place = ast.expr_spans[w.left];
        let mut fx = Fx::for_decl(self, s)?;
        let left = fx.expr(w.left)?;
        let left = match fx.t.nodes[left].kind {
            NodeKind::Type(t) | NodeKind::Const(t) => t,
            NodeKind::Error => return Ok(()),
            _ => TermId::VOID,
        };
        let params = &self.generics_table[id].params;
        let subject = match self.terms.get(left) {
            Term::Param(i) if params[i as usize].kind.is_pack() => Some(i),
            _ => None,
        };
        let Some(i) = subject else {
            let name = self.show_in(left, Some(&self.generics_table[id]));
            let d = Diag::error(
                first,
                place,
                text!(
                    "'{word}' in a constraint needs a generic parameter that is a pack, but this is '{name}'"
                ),
            );
            self.diags.push(d);
            return Ok(());
        };
        if i < self.generics_table[id].outer {
            let number = if is_count { 30431 } else { 30416 };
            self.diags.push(
                Diag::error(
                    number,
                    place,
                    "this pack is a parameter of a declaration further out, which has its arguments already",
                )
                .help("write the constraint there"),
            );
            return Ok(());
        }
        if w.optional {
            let number = if is_count { 30434 } else { 30415 };
            self.diags.push(
                Diag::error(
                    number,
                    place,
                    text!("'optional' has no meaning for '{word}'"),
                )
                .help("remove 'optional'"),
            );
        }
        if is_count {
            let mut fx = Fx::for_decl(self, s)?;
            let quiet = core::mem::replace(&mut fx.quiet, true);
            let n = fx.value(right)?;
            let is_number = fx.is_whole_number(n);
            let n = match is_number || fx.is_error(n) {
                true => fx.constant_of(n, TermId::scalar(Scalar::I32))?,
                false => TermId::ERROR,
            };
            fx.quiet = quiet;
            if n.is_error() {
                let span = ast.expr_spans[right];
                fx.error(
                    30432,
                    span,
                    "the size of a pack is an integer that is known while the program is compiled",
                );
                return Ok(());
            }
            self.generics_table[id].params[at].ty = n;
        } else {
            self.generics_table[id].params[at].ty = TermId::VOID;
        }
        self.generics_table[id].params[at].subject = left;
        self.end_drafts();
        Ok(())
    }
    /// The number of a message about a constraint on the size of a pack, and its text.
    pub(crate) fn size_message(&self, e: Unsolved) -> Option<(u32, Text)> {
        Some(match e {
            Unsolved::Empty => (30414, "a constraint asks for a pack that is not empty".into()),
            Unsolved::MaybeEmpty => (
                30412,
                "a constraint asks for a pack that is not empty, but this one can be".into(),
            ),
            Unsolved::OtherCount { wanted, is } => (
                30433,
                text!("a constraint asks for a pack with {wanted} elements, but this one has {is}"),
            ),
            Unsolved::AnyCount => (
                30435,
                "a constraint asks for a pack of a certain size, and nothing says that this one has it"
                    .into(),
            ),
            _ => return None,
        })
    }
    /// Whether a constraint can say that a type conforms to an interface.
    ///
    /// What is made from a pack conforms when the pack does, and what does not depend on a parameter conforms or does not.
    pub(crate) fn can_be_promised(&self, t: TermId) -> bool {
        let t = match self.terms.get(t) {
            Term::Pack(items) => match self.terms.list(items) {
                &[one] => one,
                _ => return true,
            },
            _ => t,
        };
        match self.terms.get(t) {
            Term::Error => true,
            Term::Expand { pattern, over } => {
                matches!(self.terms.get(pattern), Term::Each { pack, .. } if pack == over)
                    && self.can_be_promised(over)
            }
            Term::Trim { .. } | Term::End { .. } | Term::Branch { .. } => false,
            _ => self.terms.has_params(t),
        }
    }
    /// What is wrong with an operation on shapes inside of a type, as an error at a place.
    pub fn check_shapes(&mut self, t: TermId, at: Span) -> Option<Diag> {
        let (op, bad) = self.terms.bad_shape(t)?;
        let name = match op {
            Shape::Concat => "__shapeConcat",
            Shape::Permute => "__shapePermute",
            Shape::Swap => "__shapeSwap",
            Shape::Reduce => "__shapeReduce",
        };
        let (number, text) = match bad {
            BadShape::Ranks(a, b) => (
                30418,
                text!(
                    "'{name}' needs two shapes with the same number of dimensions, but these have {a} and {b}"
                ),
            ),
            BadShape::Axis(axis, rank) => (
                30419,
                text!(
                    "'{name}' uses the axis {axis}, but the shape has {rank} dimensions, counted from 0"
                ),
            ),
            BadShape::Dimension { axis, at } => (
                30420,
                text!(
                    "'{name}' joins two shapes along the axis {axis}, but they differ in the dimension {at} too"
                ),
            ),
            BadShape::NoAxis(_) => (
                30425,
                text!("'{name}' cannot join these two shapes along any axis"),
            ),
            BadShape::OrderLength(is, rank) => (
                30421,
                text!(
                    "'{name}' needs an axis for each of the {rank} dimensions, but the order has {is}"
                ),
            ),
            BadShape::OrderRange { axis, at, rank } => (
                30422,
                text!(
                    "the order for '{name}' has the axis {axis} at the place {at}, but the shape has {rank} dimensions, counted from 0"
                ),
            ),
            BadShape::OrderTwice(Some(axis), a, b) => (
                30423,
                text!(
                    "the order for '{name}' has the axis {axis} twice, at the places {a} and {b}"
                ),
            ),
            BadShape::OrderTwice(None, a, b) => (
                30426,
                text!("the order for '{name}' has the same axis twice, at the places {a} and {b}"),
            ),
        };
        Some(Diag::error(number, at, text))
    }
}

impl Fx<'_> {
    fn is_whole_number(&self, n: NodeId) -> bool {
        self.ty(n)
            .as_scalar()
            .is_some_and(|s| !s.is_float() && s != Scalar::Bool)
    }
    /// `__first`, `__last`, `__trimFirst` and `__trimLast` of a type or a value.
    pub(crate) fn end_of(&mut self, what: Special, e: ExprId, span: Span) -> Res<NodeId> {
        let (take, word) = match what {
            Special::First => (Take::First, "__first"),
            Special::Last => (Take::Last, "__last"),
            Special::TrimFirst => (Take::WithoutFirst, "__trimFirst"),
            _ => (Take::WithoutLast, "__trimLast"),
        };
        let mut n = self.expr(e)?;
        if self.is_error(n) {
            return Ok(self.error_node(span));
        }
        let is_type = self.names_type(n);
        let of = if is_type {
            self.as_type(n)?
        } else {
            n = self.need_value(n)?;
            n = self.auto_deref(n)?;
            self.ty(n)
        };
        if of.is_error() {
            return Ok(self.error_node(span));
        }
        let of = self.w.canon(self.cx, of)?;
        let Some(pack) = self.pack_in(of) else {
            let what = self.show(of);
            self.error(
                30410,
                span,
                text!("'{word}' needs a pack or a tuple, but this is '{what}'"),
            );
            return Ok(self.error_node(span));
        };
        let result = match take {
            Take::First | Take::Last => {
                match self.w.has_elements(self.cx, pack) {
                    Some(true) => {}
                    Some(false) => {
                        let message = text!("'{word}' needs an element, but this pack is empty");
                        self.error(30411, span, message);
                        return Ok(self.error_node(span));
                    }
                    None => {
                        self.report(
                            Diag::error(
                                30412,
                                span,
                                text!("'{word}' needs an element, but this pack can be empty"),
                            )
                            .help("add 'where nonempty(...)' with the pack to the declaration"),
                        );
                        return Ok(self.error_node(span));
                    }
                }
                let end = self.w.terms.end(pack, take == Take::Last);
                self.w.canon(self.cx, end)?
            }
            _ => {
                let rest = self.w.terms.trim(pack, take == Take::WithoutLast);
                match self.w.tuple_pack(of) {
                    Some(_) => self.tuple_of(&[rest]).unwrap_or(TermId::ERROR),
                    None => {
                        let entries = self.w.terms.entries(rest);
                        self.w.terms.pack_type(&entries)
                    }
                }
            }
        };
        if is_type {
            // The rest of a pack of types is an argument for a pack, as its name is.
            let t = match self.w.terms.is_pack_type(result) {
                true => self.w.terms.pack(&[result]),
                false => result,
            };
            return Ok(self.node(NodeKind::Type(t), TermId::TYPE, span));
        }
        Ok(self.node(NodeKind::Take(take, n), result, span))
    }
    /// `__packBranch(pack, type, type)`
    pub(crate) fn pack_branch(&mut self, args: [ExprId; 3], span: Span) -> Res<NodeId> {
        let [pack, empty, filled] = args;
        let Some(pack) = self.pack_term(pack)? else {
            self.error(30410, span, "'__packBranch' needs a pack or a tuple first");
            return Ok(self.error_node(span));
        };
        let empty = self.value_type(empty)?;
        self.w.filled_packs.push((self.cx, pack));
        let filled = self.value_type(filled);
        self.w.filled_packs.pop();
        let t = self.w.terms.branch(pack, empty, filled?);
        Ok(self.node(NodeKind::Type(t), TermId::TYPE, span))
    }
    /// The pack that an expression stands for, if it is a type or known while the program is compiled.
    fn pack_term(&mut self, e: ExprId) -> Res<Option<TermId>> {
        let n = self.expr(e)?;
        if self.is_error(n) {
            return Ok(Some(TermId::ERROR));
        }
        if self.names_type(n) {
            let t = self.as_type(n)?;
            return Ok(self.pack_in(t));
        }
        let n = self.need_value(n)?;
        if self.pack_in(self.ty(n)).is_none() {
            return Ok(None);
        }
        self.fold(n)
    }
    /// `__shapeConcat` and the others, which calculate with packs of integers.
    pub(crate) fn shape_of(&mut self, what: Special, args: &[ExprId], span: Span) -> Res<NodeId> {
        let (op, packs) = match what {
            Special::ShapeConcat => (Shape::Concat, 2),
            Special::ShapePermute => (Shape::Permute, 2),
            Special::ShapeSwap => (Shape::Swap, 1),
            _ => (Shape::Reduce, 1),
        };
        let mut terms = List::new();
        let mut ty = TermId::scalar(Scalar::I32);
        for (i, &e) in args.iter().enumerate() {
            let n = self.value(e)?;
            if self.is_error(n) {
                return Ok(self.error_node(span));
            }
            let term = if i >= packs {
                match self.is_whole_number(n) {
                    true => self.fold(n)?,
                    false => None,
                }
            } else {
                match self.dimension_type(n) {
                    Some(t) => {
                        ty = if i == 0 { t } else { ty };
                        self.fold(n)?
                    }
                    None => None,
                }
            };
            let Some(term) = term else {
                let needs = match i < packs {
                    true => "a pack or a tuple of integers",
                    false => "an integer",
                };
                self.error(
                    30417,
                    span,
                    text!("the argument {} has to be {needs} that is known while the program is compiled", i + 1),
                );
                return Ok(self.error_node(span));
            };
            terms.push(term);
        }
        let shape = self.w.terms.shape(op, &terms);
        if self.is_bad_shape(shape, span) {
            return Ok(self.error_node(span));
        }
        let types = self.w.terms.expand(ty, shape);
        // Known dimensions are a tuple, like those that were written as one.
        let is_known = match self.w.terms.get(types) {
            Term::Pack(items) => {
                let items = self.w.terms.list(items);
                !items.iter().any(|&t| self.w.terms.is_pack_type(t))
            }
            _ => false,
        };
        let ty = match is_known {
            true => self.tuple_of(&[types]).unwrap_or(TermId::ERROR),
            false => types,
        };
        Ok(self.constant_node(shape, ty, span))
    }
    /// The type of the elements of a value that can be a shape.
    fn dimension_type(&mut self, n: NodeId) -> Option<TermId> {
        let pack = self.pack_in(self.ty(n))?;
        let types = self.w.terms.entries(pack);
        let mut out = TermId::scalar(Scalar::I32);
        for (i, t) in types.into_iter().enumerate() {
            let t = match self.w.terms.get(t) {
                Term::Expand { pattern, .. } => pattern,
                _ => t,
            };
            let is_whole = t
                .as_scalar()
                .is_some_and(|s| !s.is_float() && s != Scalar::Bool);
            if !is_whole {
                return None;
            }
            out = if i == 0 { t } else { out };
        }
        Some(out)
    }
    /// Reports a mistake in a shape inside of a type.
    pub(crate) fn is_bad_shape(&mut self, t: TermId, span: Span) -> bool {
        let Some(d) = self.w.check_shapes(t, span) else {
            return false;
        };
        self.report(d);
        true
    }
}
