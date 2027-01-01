//! Conversions between types, and what they cost.
//!
//! The costs decide between overloads, so they have to be those of upstream.
//! Conversions do not follow each other on their own: a value either becomes the wanted type in one step or not at all.

use crate::check::Fx;
use crate::infer::{Infer, LENGTH, number_cost};
use crate::init::Rest;
use crate::tree::*;
use crate::world::*;
use slag_base::{Code, Diag, List, Set, Severity, Span, Text, text};
use slag_ir::{ListId, Op, Scalar, Swizzle, Sym, Term, TermId};
use slag_syntax::{Expr, ExprId, ModKind, Radix, Word};

/// A number is cast to a struct or an array, which means something else in HLSL.
const ONLY_FIRST: Code = Code::own(206);
/// A cast of a number that upstream takes for a cast of zero.
const READ_AS_ZERO: Code = Code::own(209);

/// Conversions that cost this much only happen when the program asks for them.
pub const EXPLICIT: u32 = 90000;
/// An implicit conversion from this cost on is worth a warning, because it can lose something.
const DOUBTFUL: u32 = 500;

/// Where a conversion happens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Site {
    Implicit,
    Argument,
    Explicit,
    /// `int x = { y }`, which is as explicit as `int(y)`, but leaves out no conversion between.
    Listed,
}

impl Site {
    /// Whether the program asks for the conversion, so that it may lose something.
    pub(crate) fn is_explicit(self) -> bool {
        matches!(self, Site::Explicit | Site::Listed)
    }
}

/// How the elements of a number type are arranged.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Shape {
    Scalar,
    Vector(TermId),
    Matrix(TermId, TermId),
}

impl World {
    /// The shape and the element type of a number, vector or matrix. The element may be a parameter.
    pub(crate) fn shape(&self, t: TermId) -> Option<(Shape, TermId)> {
        if let Some((e, n)) = self.as_vector(t) {
            Some((Shape::Vector(n), e))
        } else if let Some([e, r, c, _]) = self.as_matrix(t) {
            Some((Shape::Matrix(r, c), e))
        } else {
            t.as_scalar().map(|_| (Shape::Scalar, t))
        }
    }
    /// What the library says an implicit call of this constructor costs. `None` when it has to be written.
    pub(crate) fn implicit_cost(&self, ctor: Sym) -> Option<u32> {
        let d = &self.syms[ctor];
        let ast = &self.units[d.unit].ast;
        ast.mods(d.decl).iter().find_map(|m| match m.kind {
            ModKind::Word(Word::ImplicitConversion) => {
                match ast.args(m.args).first().map(|&e| ast.exprs[e]) {
                    Some(Expr::Int(n, ..)) => Some(n as u32),
                    _ => Some(DOUBTFUL),
                }
            }
            _ => None,
        })
    }
}

/// The value of a number in another type, as a program computes it.
///
/// `None` when an integer type does not have the number, because each target makes something else of it then.
pub(crate) fn cast_bits(from: Scalar, to: Scalar, bits: u64) -> Option<u64> {
    let float = match from {
        s if s.is_float() => s.float_value(bits),
        _ if from.is_signed() => bits as i64 as f64,
        _ => bits as f64,
    };
    Some(match to {
        _ if to.is_float() => to.float_bits(float),
        _ if from.is_float() => return slag_ir::fold::scalar(Op::Cast, from, to, &[bits]),
        _ => to.wrap(bits),
    })
}

/// Whether a member can be taken from an expression with this text as it is, such as `a[i].b` or `f(x)`.
pub(crate) fn is_postfix(text: &str) -> bool {
    let (mut depth, mut last) = (0, ' ');
    for c in text.chars() {
        let is_word = c.is_alphanumeric() || c == '_';
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ if depth > 0 => {}
            // What follows a parenthesis in this way makes it a cast.
            _ if is_word && last != ')' => {}
            '.' | ':' => {}
            _ => return false,
        }
        last = c;
    }
    true
}

impl Fx<'_> {
    /// What it costs to convert a value of one type to another, without reporting anything.
    pub(crate) fn conversion_cost(
        &mut self,
        from: TermId,
        to: TermId,
        implicit: bool,
    ) -> Res<Option<u32>> {
        let n = self.node(NodeKind::Current, from, Span::NONE);
        let site = if implicit {
            Site::Implicit
        } else {
            Site::Explicit
        };
        self.cost_of(n, to, site)
    }
    /// The same for an expression, which may be a literal or a list.
    ///
    /// The lists in a list are tried before the list itself is made, so the answers for lists are kept.
    pub(crate) fn cost_of(&mut self, n: NodeId, to: TermId, site: Site) -> Res<Option<u32>> {
        let is_list = matches!(self.t.nodes[n].kind, NodeKind::List(_));
        let is_cast = site == Site::Explicit;
        if is_list && let Some(fits) = self.answers.fits(n, to, is_cast) {
            return Ok(fits.then_some(0));
        }
        let quiet = core::mem::replace(&mut self.quiet, true);
        let marks = (self.t.nodes.len(), self.t.refs.len());
        let r = self.try_convert(n, to, site);
        self.t.nodes.truncate(marks.0);
        self.t.refs.truncate(marks.1);
        self.answers.truncate(marks.0);
        self.quiet = quiet;
        if is_list && let Ok(r) = &r {
            self.answers.keep_fits(n, to, is_cast, r.is_some());
        }
        let limit = match site.is_explicit() {
            true => u32::MAX,
            false => EXPLICIT,
        };
        Ok(r?.map(|(_, c)| c).filter(|&c| c < limit))
    }

    /// Converts an expression and says so when that is not possible.
    pub(crate) fn convert(&mut self, n: NodeId, to: TermId, site: Site) -> Res<NodeId> {
        if self.ty(n) == to {
            return Ok(n);
        }
        let span = self.span(n);
        if self.is_error(n) || self.w.terms.has_error(to) {
            return Ok(self.error_node(span));
        }
        if let Some((r, cost)) = self.try_convert(n, to, site)?
            && (cost < EXPLICIT || site.is_explicit())
        {
            if !site.is_explicit() && !self.quiet {
                self.warn_about_loss(n, to, cost)?;
                self.warn_about_double(n, to, site);
            }
            // The conversion is not in the source, so what goes wrong in it belongs to what is converted.
            if r != n && self.span(r) == span {
                self.t.nodes[r].at = self.t.nodes[n].at;
            }
            return Ok(r);
        }
        self.mismatch(n, to)?;
        Ok(self.error_node(span))
    }
    /// Reports a value that cannot have a type, when nobody has tried to convert it.
    pub(crate) fn refuse(&mut self, n: NodeId, to: TermId) -> Res<()> {
        match self.t.nodes[n].kind {
            // What is wrong with a list only shows when its values get their places.
            NodeKind::List(_) => self.convert(n, to, Site::Argument).map(|_| ()),
            _ => self.mismatch(n, to),
        }
    }
    fn mismatch(&mut self, n: NodeId, to: TermId) -> Res<()> {
        // The attempt to convert a list has reported what is wrong in it.
        if matches!(self.t.nodes[n].kind, NodeKind::List(_)) || self.settled(n)? != n {
            return Ok(());
        }
        // A type that contains itself has no values, and that has been reported.
        if self.w.is_endless(to)? {
            return Ok(());
        }
        let (wanted, what) = match self.ty(n) {
            TermId::NONE | TermId::NULL | TermId::OVERLOAD => (self.show(to), self.describe(n)),
            t => {
                let (wanted, what) = self.show_two(to, t);
                (wanted, text!("'{what}'"))
            }
        };
        let mut d = Diag::error(
            30019,
            self.span(n),
            text!("a value of type '{wanted}' is needed here, but this is {what}"),
        );
        if let NodeKind::Op { op: Op::Asm, .. } = self.t.nodes[n].kind
            && self.ty(n) == TermId::VOID
        {
            let to = self.show(to);
            d = d.help(text!(
                "the last instruction of a block gives its value, as in 'result:$${to} = OpCopyObject %x'"
            ));
        }
        if self.w.is_function(to)
            && let Some(name) = self.taken_by(self.ty(n))
        {
            d = d.help(text!(
                "a function cannot take '{name}' with it, but a parameter of the type 'IFunc<...>' takes such a lambda"
            ));
        }
        let from = self.ty(n);
        if from != TermId::OVERLOAD {
            d = match self.show(from) == self.show(to) {
                true => self.say_what_differs(from, to, d),
                false => self.say_how_to_fit(n, to, d)?,
            };
        }
        if let (Term::Opened { interface: a, .. }, Term::Opened { interface: b, .. }) =
            (self.w.terms.get(self.ty(n)), self.w.terms.get(to))
            && a == b
        {
            let i = self.show(a);
            let why = text!(
                "two values of the interface '{i}' can have different types, so nothing says that these are equal"
            );
            d = d.note_code(30021, Span::NONE, why).help(text!(
                "write a generic function with the constraint '{i}', in which both values have the same type"
            ));
        } else if self.w.terms.has_opened(from)
            && self.w.terms.has_opened(to)
            && self.show(from) == self.show(to)
        {
            let why = "each of them belongs to another value of an interface, and those values can have different types";
            d = d.note_code(30021, Span::NONE, why).help(
                "write a generic function with the interface as a constraint, in which both values have the same type",
            );
        }
        self.report(d);
        Ok(())
    }
    /// Tells two types apart that are written alike.
    fn say_what_differs(&self, from: TermId, to: TermId, d: Diag) -> Diag {
        let Some((given, wanted)) = self.namesakes(from, to) else {
            return d;
        };
        let name = text!("{}", self.w.sym_name(wanted));
        let at = |s: Sym| self.w.syms[s].span;
        let d = d
            .note(at(wanted), text!("this '{name}' is needed"))
            .note(at(given), text!("this '{name}' is given"));
        match self.w.has(wanted, flag::EXTERN) {
            true => d.help(text!(
                "only the program as a whole says what the 'extern' type stands for. Where the module with its definition is not imported, '{name}' means the 'extern' one"
            )),
            false => d,
        }
    }
    /// Two different declarations with one name at the same place in two types.
    fn namesakes(&self, a: TermId, b: TermId) -> Option<(Sym, Sym)> {
        let terms = &self.w.terms;
        // Types can contain the same type many times on every level, so each pair is looked at once.
        let (mut open, mut seen) = (List::from([(a, b)]), Set::default());
        while let Some((a, b)) = open.pop() {
            if a == b || !seen.insert((a, b)) {
                continue;
            }
            let (a, b) = (terms.get(a), terms.get(b));
            match (a, b) {
                (Term::Ref { sym: s, .. }, Term::Ref { sym: t, .. }) if s != t => {
                    if self.w.sym_name(s) == self.w.sym_name(t) {
                        return Some((s, t));
                    }
                }
                _ => open.extend(terms.parts(a).zip(terms.parts(b))),
            }
        }
        None
    }
    /// Says what to write to get a value of the needed type, if that is clear.
    pub(crate) fn say_how_to_fit(&mut self, n: NodeId, to: TermId, d: Diag) -> Res<Diag> {
        let wanted = self.show(to);
        if to == TermId::VOID {
            return Ok(d.note(self.span(n), "'(void)' before a value throws it away"));
        }
        if self.cost_of(n, to, Site::Explicit)?.is_some() {
            return Ok(d.help(text!("'{wanted}(...)' converts it")));
        }
        if to == TermId::BOOL
            && let Some(help) = self.how_to_ask(n)?
        {
            return Ok(d.help(help));
        }
        let count = |w: &World, t| match w.shape(t)? {
            (Shape::Scalar, elem) => Some((1, elem)),
            (Shape::Vector(n), elem) => Some((usize::try_from(w.terms.as_int(n)?).ok()?, elem)),
            _ => None,
        };
        let shapes = (count(self.w, self.ty(n)), count(self.w, to));
        let (Some((has, from)), Some((needs, elem))) = shapes else {
            return Ok(d);
        };
        let Some(cost) = self.conversion_cost(from, elem, false)? else {
            return Ok(d);
        };
        // Nothing can be added to a vector without components, and no letters reach behind the fourth one.
        if !(1..=4).contains(&has) || !(1..=4).contains(&needs) {
            return Ok(d);
        }
        if has < needs {
            let zeros = ["", ", 0", ", 0, 0", ", 0, 0, 0"][needs - has];
            let missing = match needs - has {
                1 => text!("the missing component"),
                k => text!("the {k} missing components"),
            };
            return Ok(d.help(text!("add {missing}, as in '{wanted}(...{zeros})'")));
        }
        let taken = &".xyzw"[..needs + 1];
        let first = match needs {
            1 => text!("component"),
            k => text!("{k} components"),
        };
        let span = self.span(n);
        let d = d.help(text!("'{taken}' takes the first {first}"));
        // Nothing can be put behind an operation without parentheses, or behind the call of a macro.
        let is_written = self.w.sources.visible(span) == span;
        // An edit after which the next message comes is none that solves the problem.
        let is_clean = is_written && cost < DOUBTFUL;
        Ok(match is_clean && is_postfix(self.w.sources.text(span)) {
            true => d.fix(Span::new(span.end, span.end), taken),
            false => d,
        })
    }
    /// Warns when a conversion that nobody wrote may change the value.
    pub(crate) fn warn_about_loss(&mut self, n: NodeId, to: TermId, cost: u32) -> Res<()> {
        if let Some(d) = self.loss_of(n, to, cost)? {
            self.report(d);
        }
        Ok(())
    }
    /// The warning about what a conversion that nobody wrote loses.
    pub(crate) fn loss_of(&mut self, n: NodeId, to: TermId, cost: u32) -> Res<Option<Diag>> {
        if self.w.units[self.unit].options.library {
            return Ok(None);
        }
        if let Some(s) = to.as_scalar()
            && (s.is_int() || s == Scalar::F16)
            && let Some(v) = self.fold(n)?.and_then(|v| self.w.terms.as_int(v))
        {
            // All bits of a number may be given, as in `int x = 0xffffffff`.
            let is_cut = match v < 0 {
                true => s.bits() < 64 && v < -(1i64 << (s.bits() - 1)),
                false => value_bits(v) > s.bits(),
            };
            if s.is_int() && is_cut {
                let (t, left) = (s.name(), s.wrap(v as u64) as i64);
                let d = Diag::warning(
                    40016,
                    self.span(n),
                    text!("{v} does not fit into '{t}', which makes it {left}"),
                )
                .help("choose a larger type, or write the number that is meant");
                return Ok(Some(d));
            }
            let fits = match s {
                Scalar::F16 => v.unsigned_abs() <= 2048,
                _ => s.wrap(v as u64) == v as u64,
            };
            if fits {
                return Ok(None);
            }
        }
        if cost < DOUBTFUL {
            return Ok(None);
        }
        let (from, to) = (self.show(self.ty(n)), self.show(to));
        let d = Diag::warning(
            30081,
            self.span(n),
            text!("this conversion from '{from}' to '{to}' may lose something"),
        )
        .help(text!("write '{to}(...)' if that is what you want"));
        Ok(Some(d))
    }

    /// Warns when a `float` becomes a `double` that nobody wrote, because many machines compute with it far more slowly.
    pub(crate) fn warn_about_double(&mut self, n: NodeId, to: TermId, site: Site) {
        let is_float = self.ty(n).as_scalar() == Some(Scalar::F32);
        if site == Site::Argument
            && is_float
            && to.as_scalar() == Some(Scalar::F64)
            && !matches!(self.t.nodes[n].kind, NodeKind::Const(_))
            && !self.w.units[self.unit].options.library
        {
            let d = Diag::warning(
                30082,
                self.span(n),
                "this 'float' becomes a 'double', which can be slow",
            );
            self.report(d.help("write 'double(...)' if that is what you want"));
        }
    }

    /// What it costs that an array stands where nobody says how long it has to be, or `None` if it cannot.
    fn cost_to_forget_length(&mut self, from: TermId, to: TermId, site: Site) -> Res<Option<u32>> {
        let (Some((elem, have)), Some((wanted, asked))) =
            (self.w.as_array(from), self.w.as_array(to))
        else {
            return Ok(None);
        };
        // The program writes `T[]` for the type of a parameter, and does not see that it has a length.
        let is_hidden = |length: TermId| match self.w.terms.get(length) {
            Term::Param(i) => {
                let params = &self.w.generics_table[self.cx].params;
                params[i as usize].kind == ParamKind::Length
            }
            _ => false,
        };
        let cost = match (
            asked == TermId::UNSIZED || is_hidden(asked),
            is_hidden(have),
        ) {
            (true, true) => 0,
            (true, false) if asked == TermId::UNSIZED && site == Site::Argument => LENGTH,
            _ => return Ok(None),
        };
        Ok(self.w.equal(self.cx, elem, wanted)?.then_some(cost))
    }

    /// Converts an expression in one step. `None` when there is no way, about which nothing has been said.
    pub(crate) fn try_convert(
        &mut self,
        n: NodeId,
        to: TermId,
        site: Site,
    ) -> Res<Option<(NodeId, u32)>> {
        let node = self.t.nodes[n];
        let (from, span) = (node.ty, node.span);
        if from == to {
            return Ok(Some((n, 0)));
        }
        if self.w.terms.has_error(from) || self.w.terms.has_error(to) {
            return Ok(Some((self.error_node(span), 0)));
        }
        if let NodeKind::List(items) = node.kind {
            let r = self.fill_from_list(items, to, site, span)?;
            // While candidates are only tried, a list with a mistake is one that does not fit.
            let fits = r.filter(|&n| !self.quiet || !self.is_error(n));
            return Ok(fits.map(|n| (n, 0)));
        }
        let known = self.w.canon(self.cx, to)?;
        if known != to {
            let r = self.try_convert(n, known, site)?;
            return Ok(r.map(|(n, cost)| (self.place_as(n, to), cost)));
        }
        let retype = |fx: &mut Self, cost: u32| {
            Ok(Some((
                fx.placed(NodeKind::Retype(n), to, span, node.place),
                cost,
            )))
        };
        if self.w.same_type(from, to) {
            return retype(self, 0);
        }
        if let Some(cost) = self.cost_to_forget_length(from, to, site)? {
            return retype(self, cost);
        }
        if let NodeKind::Overload(set) = node.kind {
            return self.choose_function(set, to, span);
        }
        if self.w.is_function(to)
            && let Some(f) = self.call_as_function(n, to)?
        {
            return Ok(Some(f));
        }
        if self.w.terms.is_pack_type(from) && self.w.terms.is_pack_type(to) {
            return self.convert_pack(n, to, site);
        }
        if let Some(only) = self.only_element(n)? {
            let r = self.try_convert(only, to, site)?;
            return Ok(r.map(|(n, cost)| (n, cost + 200)));
        }
        if let Term::Norm { ty, .. } = self.w.terms.get(from) {
            let inner = self.placed(NodeKind::Retype(n), ty, span, node.place);
            return self.try_convert(inner, to, site);
        }
        if let Term::Norm { ty, .. } = self.w.terms.get(to) {
            let Some((n, cost)) = self.try_convert(n, ty, site)? else {
                return Ok(None);
            };
            let place = self.t.nodes[n].place;
            return Ok(Some((
                self.placed(NodeKind::Retype(n), to, span, place),
                cost,
            )));
        }
        if from == TermId::NULL && self.w.pointee(to).is_some() {
            return Ok(Some((self.node(NodeKind::Zero, to, span), 150)));
        }
        if let Some(inner) = self.w.optional_content(to) {
            if from == TermId::NONE {
                let n = match self.can_be_absent(to, span)? {
                    true => self.node(NodeKind::Zero, to, span),
                    false => self.error_node(span),
                };
                return Ok(Some((n, 150)));
            }
            if let Some(content) = self.w.optional_content(from)
                && !self.w.equal(self.cx, from, inner)?
            {
                // What is inside is converted, if there is something.
                let (l, once) = self.hidden_local(n);
                let index = 0;
                let value = self.node(NodeKind::Part { base: once, index }, content, span);
                let Some((v, cost)) = self.try_convert(value, inner, site)? else {
                    return Ok(None);
                };
                let index = 1;
                let cond = self.node(NodeKind::Part { base: once, index }, TermId::BOOL, span);
                let yes = self.w.terms.bool(true);
                let yes = self.constant_node(yes, TermId::BOOL, span);
                let parts = self.refs(&[v, yes]);
                let yes = self.node(NodeKind::Make(parts), to, span);
                let no = self.node(NodeKind::Zero, to, span);
                let r = self.node(NodeKind::Select { cond, yes, no }, to, span);
                let r = self.node(NodeKind::Bind(l, n, r), to, span);
                return Ok(Some((r, cost + 1)));
            }
            if let Some((v, _)) = self.try_convert(n, inner, site)? {
                let yes = self.w.terms.bool(true);
                let yes = self.constant_node(yes, TermId::BOOL, span);
                let parts = self.refs(&[v, yes]);
                return Ok(Some((self.node(NodeKind::Make(parts), to, span), 150)));
            }
        }
        if let Some(e) = self.w.is_enum(from) {
            let tag = self.w.tag_type(e)?;
            if tag == to {
                return retype(self, 150);
            }
            if let Some((_, elem)) = self.w.shape(to) {
                // Without being asked, an enum becomes nothing but the type that stores it, and `bool`.
                let is_hlsl = self.w.units[self.unit].options.hlsl;
                let fits = site.is_explicit()
                    || elem == tag
                    || elem == TermId::BOOL
                    || is_hlsl && elem == to && self.w.is_unscoped(e);
                if !fits {
                    return Ok(None);
                }
                let as_tag = self.node(NodeKind::Retype(n), tag, span);
                let r = self.try_convert(as_tag, to, site)?;
                return Ok(r.map(|(r, cost)| match elem {
                    TermId::BOOL if to == elem => (r, 450),
                    // A function that takes one `bool` is nearer than one that takes several.
                    TermId::BOOL => (r, 452),
                    _ => (r, cost + 150),
                }));
            }
        }
        if site.is_explicit()
            && let Some(e) = self.w.is_enum(to)
        {
            let tag = self.w.tag_type(e)?;
            if let Some((v, cost)) = self.try_convert(n, tag, site)? {
                return Ok(Some((
                    self.node(NodeKind::Retype(v), to, span),
                    cost + EXPLICIT,
                )));
            }
        }
        // A type parameter that stands for an enum fills a vector with its value, as an enum does.
        if self.is_abstract(from)
            && let Some((Shape::Vector(_), elem)) = self.w.shape(to)
            && self.stands_for_enum(from)?
            && let Some((v, cost)) = self.try_convert(n, elem, site)?
        {
            return Ok(Some((self.node(NodeKind::Splat(v), to, span), cost + 2)));
        }
        if self.differs_in_layout(from, to) {
            return retype(self, 5);
        }
        if let Some(n) = self.make_dyn(n, to)? {
            return Ok(Some((n, 50)));
        }
        if self.w.head(to).is_some()
            && self.w.head(from).is_some()
            && from.as_scalar().is_none()
            && let Some(up) = self.base_steps(from, to)?
        {
            let mut r = n;
            for _ in 0..up {
                let Some(t) = self.base_struct(self.ty(r))? else {
                    return Ok(None);
                };
                r = self.placed(NodeKind::Super(r), t, span, node.place);
            }
            return Ok(Some((r, 50)));
        }
        if let Some(inner) = self.opened(n, span) {
            return Ok(self
                .try_convert(inner, to, site)?
                .map(|(n, cost)| (n, cost + 10)));
        }
        if let Some(r) = self.convert_number(n, to, site)? {
            return Ok(Some(r));
        }
        if let Some(r) = self.convert_by_constructor(n, to, site)? {
            return Ok(Some(r));
        }
        self.convert_pointer(n, to, site)
    }
    fn stands_for_enum(&mut self, t: TermId) -> Res<bool> {
        let interface = self.w.library_type("enum", |k| k.enum_type);
        if interface.is_none() {
            return Ok(false);
        }
        let interface = self.w.terms.reference(interface, &[]);
        Ok(self.w.find_proof(self.cx, t, interface)?.is_some())
    }
    /// How many times one has to go from a struct to the one it inherits from, to come to another type.
    pub(crate) fn base_steps(&mut self, from: TermId, to: TermId) -> Res<Option<u32>> {
        let facets = self.w.facets(self.cx, from)?;
        let base = facets
            .iter()
            .find(|f| f.up > 0 && f.proof.is_none() && f.term == to);
        Ok(base.map(|f| f.up))
    }
    pub(crate) fn base_struct(&mut self, t: TermId) -> Res<Option<TermId>> {
        Ok(self
            .w
            .facets(self.cx, t)?
            .iter()
            .find(|f| f.up == 1 && f.proof.is_none() && self.w.kind(f.scope) != Kind::Extension)
            .map(|f| f.term))
    }

    /// Conversions between numbers, vectors and matrices.
    fn convert_number(&mut self, n: NodeId, to: TermId, site: Site) -> Res<Option<(NodeId, u32)>> {
        let from = self.ty(n);
        let span = self.span(n);
        let Some((t, b)) = self.w.shape(to) else {
            return Ok(None);
        };
        // Whatever the elements of a vector are, one of them can be repeated.
        let single = self.w.same_type(from, b).then_some((Shape::Scalar, from));
        let Some((s, a)) = self.w.shape(from).or(single) else {
            return Ok(None);
        };
        let explicit = site.is_explicit();
        let elem = match (a.as_scalar(), b.as_scalar()) {
            _ if self.w.same_type(a, b) => Some(0),
            (Some(_), Some(_)) => number_cost(a, b),
            _ => self.conversion_cost(a, b, !explicit)?,
        };
        let Some(elem) = elem else { return Ok(None) };
        let cast = |fx: &mut Self, n: NodeId, t: TermId| fx.cast_node(n, t);
        let one = self.w.terms.int(1);
        Ok(match (s, t) {
            (Shape::Scalar, Shape::Scalar) => {
                let written = match self.t.nodes[n].kind {
                    NodeKind::Const(v) if self.t.nodes[n].literal => self.w.terms.as_int(v),
                    _ => None,
                };
                let cost = written.and_then(|v| literal_cost(a, b, v)).unwrap_or(elem);
                Some((cast(self, n, to), cost))
            }
            (Shape::Vector(x), Shape::Vector(y)) if x == y => Some((cast(self, n, to), elem)),
            (Shape::Matrix(r, c), Shape::Matrix(p, q)) if (r, c) == (p, q) => {
                Some((cast(self, n, to), elem))
            }
            (Shape::Scalar, Shape::Vector(_)) => {
                let v = cast(self, n, b);
                Some((self.node(NodeKind::Splat(v), to, span), elem + 2))
            }
            (Shape::Vector(x), Shape::Scalar) if x == one && (elem == 0 || explicit) => {
                let place = self.t.nodes[n].place;
                let mask = Swizzle::new(&[0]);
                let v = self.placed(NodeKind::Swizzle { base: n, mask }, a, span, place);
                Some((cast(self, v, to), elem + 1))
            }
            (Shape::Vector(x), Shape::Vector(_)) if x == one && (elem == 0 || explicit) => {
                let mask = Swizzle::new(&[0]);
                let v = self.node(NodeKind::Swizzle { base: n, mask }, a, span);
                let v = cast(self, v, b);
                Some((self.node(NodeKind::Splat(v), to, span), elem + 3))
            }
            (Shape::Scalar, Shape::Matrix(..)) => {
                let cost = match a.as_scalar() {
                    _ if a == b => 10,
                    Some(Scalar::I32) if b.as_scalar().is_none_or(Scalar::is_float) => 410,
                    Some(Scalar::F32) if b.as_scalar().is_none_or(Scalar::is_float) => 10,
                    _ if explicit => elem + 10,
                    _ => return Ok(None),
                };
                let v = cast(self, n, b);
                Some((self.node(NodeKind::Splat(v), to, span), cost))
            }
            _ => None,
        })
    }
    /// Converts numbers in the same shape. Constants are converted right away.
    pub(crate) fn cast_node(&mut self, n: NodeId, to: TermId) -> NodeId {
        let node = self.t.nodes[n];
        if node.ty == to {
            return n;
        }
        if let NodeKind::Const(v) = node.kind
            && let (Some(from), Some(s)) = (node.ty.as_scalar(), to.as_scalar())
            && let Term::Value { bits, .. } = self.w.terms.get(v)
            && let Some(bits) = cast_bits(from, s, bits)
        {
            let v = self.w.terms.value(to, bits);
            return self.constant_from(n, v, to, node.span);
        }
        // The place stays known, because some conversions are possible for places that are written.
        let cast = self.placed(NodeKind::Cast(n), to, node.span, Place::Value);
        self.t.nodes[cast].at = node.at;
        cast
    }

    /// Reports a number that has no value in the integer type that it is converted to.
    fn warn_about_range(&mut self, given: NodeId, cast: NodeId, to: TermId, span: Span) {
        if !self.is_float_constant(given) || !matches!(self.t.nodes[cast].kind, NodeKind::Cast(_)) {
            return;
        }
        let NodeKind::Const(v) = self.t.nodes[given].kind else {
            return;
        };
        let (written, t) = (self.written_float(given), self.show(to));
        let what =
            text!("'{t}' has no value for {written}, so each target makes something else of it");
        let mut d = Diag::warning(30036, span, what);
        // A number that the type seems to have can be another one after rounding, such as the largest `int`.
        let digits = written.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        if let Term::Value { bits, .. } = self.w.terms.get(v)
            && let Some(from) = self.ty(given).as_scalar()
            && let Ok(exact) = digits.parse::<f64>()
            && let Some(s) = to.as_scalar()
            && cast_bits(Scalar::F64, s, exact.to_bits()).is_some()
        {
            let near = from.float_value(bits);
            let from = self.show(self.ty(given));
            d = d.note(Span::NONE, text!("the nearest '{from}' is {near}"));
        }
        self.report(d.help(text!("write a number that '{t}' has")));
    }
    pub(crate) fn is_float_constant(&self, n: NodeId) -> bool {
        let node = self.t.nodes[n];
        matches!(node.kind, NodeKind::Const(_)) && node.ty.as_scalar().is_some_and(Scalar::is_float)
    }
    /// A number with a point as the source has it, because the digits of the nearest value would be others.
    pub(crate) fn written_float(&self, n: NodeId) -> Text {
        match (self.w.sources.text(self.span(n)), self.t.nodes[n].kind) {
            ("", NodeKind::Const(v)) => self.show(v),
            (text, _) => text.into(),
        }
    }
    /// Whether two types are the same matrix, or arrays of it with the same length, stored in another order.
    pub(crate) fn differs_in_layout(&self, a: TermId, b: TermId) -> bool {
        if let (Some((a, n)), Some((b, m))) = (self.w.as_array(a), self.w.as_array(b)) {
            return n == m && self.w.terms.as_int(n).is_some() && self.differs_in_layout(a, b);
        }
        match (self.w.as_matrix(a), self.w.as_matrix(b)) {
            (Some([a, b, c, _]), Some([e, f, g, _])) => (a, b, c) == (e, f, g),
            _ => false,
        }
    }

    /// Conversions that a constructor of the target type declares.
    fn convert_by_constructor(
        &mut self,
        n: NodeId,
        to: TermId,
        site: Site,
    ) -> Res<Option<(NodeId, u32)>> {
        if self.w.head(to).is_none() && !self.is_abstract(to) || self.w.is_class(to) {
            return Ok(None);
        }
        if site.is_explicit() {
            let (args, span) = (&[n], self.span(n));
            let mut made = self.try_construct(to, args, span)?;
            if made.is_none()
                && let Some(given) = self.given(to)?
                && self.takes(&given, args)?
            {
                made = self
                    .construct_from_fields(to, args, span)?
                    .filter(|&n| !self.is_error(n));
            }
            if made.is_none() && site == Site::Explicit {
                made = self.construct_from_converted(to, n, span)?;
            }
            return Ok(made.map(|n| (n, EXPLICIT)));
        }
        let from = self.ty(n);
        let cands = self.members(to, None, self.w.attrs.ctor)?;
        let mut best = u32::MAX;
        let mut fitting: List<(Cand, ListId)> = List::new();
        for c in cands {
            let Some(cost) = self.w.implicit_cost(c.sym).filter(|&c| c <= best) else {
                continue;
            };
            let sig = self.w.sig(c.sym)?;
            if self.w.sig_table[sig].params.len() == 1
                && let Some(args) = self.takes_exactly(&c, from)?
            {
                if cost < best {
                    fitting.clear();
                }
                best = cost;
                fitting.push((c, args));
            }
        }
        let Some((c, args)) = self.one_of(n, to, &fitting)? else {
            return Ok(None);
        };
        let func = self.member_ref(c, args)?;
        let args = self.refs(&[n]);
        let span = self.span(n);
        Ok(Some((
            self.node(NodeKind::Call { func, args }, to, span),
            best,
        )))
    }
    /// The generic arguments with which a constructor makes its value from one of exactly this type.
    fn takes_exactly(&mut self, c: &Cand, from: TermId) -> Res<Option<ListId>> {
        let sig = self.w.sig(c.sym)?;
        let params = &self.w.sig_table[sig].params;
        let is_needed = |p: &Param| !p.has_default && !self.w.terms.is_pack_type(p.ty);
        let Some(first) = params
            .first()
            .filter(|_| !params.iter().skip(1).any(is_needed))
        else {
            return Ok(None);
        };
        let first = first.ty;
        let mut args = c.outer;
        if self.has_own_params(c.sym)? {
            let g = self.w.generics(c.sym)?;
            let mut infer = Infer::new(self.w, g);
            infer.exact = true;
            for (i, &t) in List::from(self.w.terms.list(c.outer)).iter().enumerate() {
                infer.give(i, t);
            }
            if !infer.unify(self.w, self.cx, first, from)? {
                return Ok(None);
            }
            let Ok(s) = infer.solve(self.w, self.cx)? else {
                return Ok(None);
            };
            args = s.args;
        }
        let first = self.w.fill(first, args)?;
        let fits = match self.w.terms.is_pack_type(first) {
            true => self.w.terms.entries(first)[..] == [from],
            false => first == from,
        };
        Ok(fits.then_some(args))
    }
    /// `A(x)` for an `A` that is made from a `B`, when exactly such an `x` makes a `B`. A cast may leave out one conversion in this way.
    fn construct_from_converted(
        &mut self,
        to: TermId,
        n: NodeId,
        span: Span,
    ) -> Res<Option<NodeId>> {
        let (from, is_number) = (self.ty(n), self.w.shape(to).is_some());
        // What becomes a number does so in its own way. A pointer goes through `bool`, although it could also become its address.
        if is_number && self.w.pointee(from).is_some() {
            return Ok(None);
        }
        let mut between = List::new();
        // The library does not declare how numbers become each other and addresses, because the compiler knows it.
        if to.as_scalar().is_some() {
            between.extend(Scalar::ALL.iter().map(|&s| TermId::scalar(s)));
        } else if self.w.pointee(to).is_some() {
            between.push(TermId::scalar(Scalar::U64));
        }
        // The constructor that takes a matrix for four components takes it in every order, and only the value has one.
        if let (Some((elem, count)), Some([_, _, _, order])) =
            (self.w.as_vector(to), self.w.as_matrix(from))
            && count == self.w.terms.int(4)
        {
            let (matrix, two) = (self.w.known.matrix, self.w.terms.int(2));
            between.push(self.w.terms.reference(matrix, &[elem, two, two, order]));
        }
        for c in self.members(to, None, self.w.attrs.ctor)? {
            let sig = self.w.sig(c.sym)?;
            let mut params = self.w.sig_table[sig].params.iter();
            if let Some(&first) = params.next()
                && params.all(|p| p.has_default)
                && !self.is_unsolved(c)?
                && self.w.is_visible(c.sym, self.scope, self.unit)?
            {
                let first = self.w.fill(first.ty, c.outer)?;
                let is_pack = self.w.terms.is_pack_type(first);
                let first = match is_pack.then(|| self.w.terms.entries(first)) {
                    Some(only) if only.len() == 1 => only[0],
                    _ => first,
                };
                match c.proof {
                    None => between.push(first),
                    // A constructor that a constraint promises may take the value as it is.
                    Some(_) if self.cost_of(n, first, Site::Argument)?.is_some() => {
                        return Ok(None);
                    }
                    Some(_) => {}
                }
            }
        }
        if let Some(given) = self.given(to)?.filter(|g| g.least <= 1) {
            between.extend(given.types.first().copied());
        }
        let mut found = None;
        for t in between {
            // Through the type itself it would be the same question again.
            if self.w.same_type(t, to) {
                continue;
            }
            if self.cost_of(n, t, Site::Argument)?.is_some() {
                return Ok(None);
            }
            // With two of them, nothing says which one was meant.
            let is_one = self.could_be_made_from(t, n)?
                || self.w.shape(t).is_some() && self.has_exact_ctor(t, from)?;
            if is_one && found.replace(t).is_some_and(|other| other != t) {
                return Ok(None);
            }
        }
        let Some(t) = found else {
            return Ok(None);
        };
        // Only one conversion may be left out, so nothing here looks for another one.
        let inner = match self.construct_directly(t, n, span)? {
            Some(inner) => inner,
            // An address has no constructor, and an enum has two that take its number. Anything else would ask here again, and that could go on forever.
            None if self.w.pointee(t).is_some()
                || self.w.shape(t).is_some()
                || self.w.is_enum(t).is_some() =>
            {
                self.convert(n, t, Site::Explicit)?
            }
            None => return Ok(None),
        };
        // The constructors of a number take an `int`, which a longer number would be cut to first.
        if to.as_scalar().is_some() || self.w.pointee(to).is_some() {
            return self.convert(inner, to, Site::Explicit).map(Some);
        }
        let made = self.construct_directly(to, inner, span)?;
        if made.is_none() && self.cost_of(inner, to, Site::Implicit)?.is_some() {
            return self.convert(inner, to, Site::Implicit).map(Some);
        }
        Ok(made)
    }
    /// A vector or a matrix of one number that is made from `n`, which is no number itself.
    fn repeat_made(&mut self, to: TermId, n: NodeId, span: Span) -> Res<Option<NodeId>> {
        let from = self.ty(n);
        let Some((Shape::Vector(_) | Shape::Matrix(..), elem)) = self.w.shape(to) else {
            return Ok(None);
        };
        let is_made = self.w.shape(from).is_none()
            && (self.w.pointee(from).is_some() || self.has_exact_ctor(elem, from)?);
        if !is_made {
            return Ok(None);
        }
        let made = self.try_convert(n, elem, Site::Explicit)?;
        Ok(made.map(|(v, _)| self.node(NodeKind::Splat(v), to, span)))
    }
    /// `ty(value)` by a constructor or through the first field, without another conversion in it.
    fn construct_directly(&mut self, to: TermId, n: NodeId, span: Span) -> Res<Option<NodeId>> {
        match self.try_construct(to, &[n], span)? {
            None => self.construct_from_fields(to, &[n], span),
            made => Ok(made),
        }
    }
    /// Whether the program could write this conversion without another one in it.
    ///
    /// `slangc` prefers a function whose arguments could be converted in this way to those that they cannot reach at all.
    pub(crate) fn could_be_made_from(&mut self, to: TermId, n: NodeId) -> Res<bool> {
        let from = self.ty(n);
        let is_address = |t: TermId| matches!(t.as_scalar(), Some(Scalar::I64 | Scalar::U64));
        let is_pointer = |w: &World, t| w.pointee(t).is_some();
        if is_pointer(self.w, from) && (is_address(to) || is_pointer(self.w, to))
            || is_address(from) && is_pointer(self.w, to)
        {
            return Ok(true);
        }
        if self.w.shape(to).is_some() || self.w.is_class(to) || self.w.head(to).is_none() {
            return Ok(false);
        }
        if self.has_exact_ctor(to, from)? {
            return Ok(true);
        }
        let given = self.given(to)?;
        Ok(given.is_some_and(|g| g.least <= 1 && g.types.first() == Some(&from)))
    }
    fn has_exact_ctor(&mut self, to: TermId, from: TermId) -> Res<bool> {
        for c in self.members(to, None, self.w.attrs.ctor)? {
            if c.proof.is_none()
                && self.w.is_visible(c.sym, self.scope, self.unit)?
                && self.takes_exactly(&c, from)?.is_some()
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// The conversion that is meant when several of them cost the same.
    fn one_of(
        &mut self,
        n: NodeId,
        to: TermId,
        fitting: &[(Cand, ListId)],
    ) -> Res<Option<(Cand, ListId)>> {
        let mut counts = List::new();
        for (c, _) in fitting {
            counts.push(self.w.required_params(c.sym)?);
        }
        let Some(&least) = counts.iter().min() else {
            return Ok(None);
        };
        let mut with_least = (0..).zip(&counts).filter(|(_, c)| **c == least);
        let (first, second) = (with_least.next().map_or(0, |(i, _)| i), with_least.next());
        let (c, args) = fitting[first];
        if self.quiet || fitting.len() < 2 {
            return Ok(Some((c, args)));
        }
        if second.is_none() {
            let other = if first == 0 { 1 } else { 0 };
            self.warn_about_count(self.span(n), c, fitting[other].0)?;
            return Ok(Some((c, args)));
        }
        let (from, name) = (self.show(self.ty(n)), self.show(to));
        let what = text!("more than one conversion makes a '{name}' of a '{from}'");
        let mut d = Diag::error(30080, self.span(n), what);
        for (c, _) in fitting.iter().take(2) {
            let sig = self.w.signature(c.sym, c.outer)?;
            d = d.note(self.w.syms[c.sym].span, text!("this one fits: {sig}"));
        }
        self.report(d.help(text!(
            "give one of them a lower cost, as in '__implicit_conversion(50)'"
        )));
        Ok(Some((c, args)))
    }

    /// Whether this is a zero that the source writes as a number.
    fn is_zero(&self, n: NodeId) -> bool {
        let node = self.t.nodes[n];
        match node.kind {
            NodeKind::Const(v) => node.literal && self.w.terms.as_int(v) == Some(0),
            _ => false,
        }
    }
    /// Whether `(ty)0` and `ty(0)` mean a value whose parts nobody writes, as for an array or a struct of the user.
    fn starts_from_zero(&mut self, to: TermId) -> Res<bool> {
        let Some((sym, _)) = self.w.head(to) else {
            return Ok(false);
        };
        // No number becomes one of these, but both have an empty value.
        let is_empty = matches!(&*self.w.magic_of(to), "atomic" | "block");
        if is_empty || self.has_length(to) {
            return Ok(true);
        }
        Ok(self.w.kind(sym) == Kind::Struct
            && self.w.shape(to).is_none()
            && !self.w.has(sym, flag::LIBRARY)
            && !self.w.is_endless(to)?)
    }
    pub(crate) fn has_own_ctor(&mut self, ty: TermId) -> Res<bool> {
        let ctors = self.members(ty, None, self.w.attrs.ctor)?;
        Ok(ctors.iter().any(|c| c.proof.is_none()))
    }
    /// Whether a type is an array whose length was written.
    fn has_length(&self, ty: TermId) -> bool {
        let len = self.w.as_array(ty).map(|(_, len)| len);
        len.is_some_and(|n| n != TermId::UNSIZED)
    }
    /// Warns about `(S)x`, which gives a number to all parts of the struct or array in HLSL.
    ///
    /// Upstream gives it to the first one only, and shaders that come from there rely on what they see.
    fn warn_about_rest(&mut self, to: TermId, n: NodeId, span: Span) -> Res<()> {
        let is_zero = match self.t.nodes[n].kind {
            NodeKind::Const(v) => matches!(self.w.terms.get(v), Term::Value { bits: 0, .. }),
            _ => false,
        };
        if !self.w.units[self.unit].options.hlsl
            || is_zero
            || self.ty(n).as_scalar().is_none()
            || self.has_one_part(to)?
        {
            return Ok(());
        }
        let t = self.show(to);
        let what =
            text!("only the first part of '{t}' gets this value, and the others their defaults");
        let d = Diag::new(Severity::Warning, ONLY_FIRST, span, what);
        self.report(d.help(
            "HLSL gives it to all of them, so write a list with all values if you want that",
        ));
        Ok(())
    }
    /// Whether a number that is converted to a type reaches everything in it.
    fn has_one_part(&mut self, ty: TermId) -> Res<bool> {
        if self.w.shape(ty).is_some() {
            return Ok(true);
        }
        if let Some((elem, len)) = self.w.as_array(ty) {
            return Ok(self.w.terms.as_int(len) == Some(1) && self.has_one_part(elem)?);
        }
        // Constructors and the types of the library say themselves what a number means for them.
        let Some((s, _)) = self.w.head(ty).filter(|h| !self.w.has(h.0, flag::LIBRARY)) else {
            return Ok(true);
        };
        if self.w.kind(s) != Kind::Struct {
            return Ok(true);
        }
        match self.given(ty)? {
            Some(given) if given.types.len() == 1 => self.has_one_part(given.types[0]),
            given => Ok(given.is_none()),
        }
    }
    /// `ty(value)`
    pub(crate) fn cast_by_call(&mut self, to: TermId, n: NodeId, span: Span) -> Res<NodeId> {
        // A constructor of the type gets the zero. Without one the first field is made from it.
        if self.is_zero(n) && self.starts_from_zero(to)? && !self.has_own_ctor(to)? {
            let given = self.given(to)?.unwrap_or_default();
            let first = match given.types.first() {
                Some(&t) if self.w.as_array(t).is_none() => self.cast_by_call(t, n, span)?,
                _ => n,
            };
            let first = self.refs(&[first]);
            let list = self.node(NodeKind::List(first), TermId::INIT_LIST, span);
            return self.convert(list, to, Site::Explicit);
        }
        self.warn_about_diagonal(to, n, span);
        self.cast_value(to, n, span)
    }
    /// `(ty)value`
    pub(crate) fn cast(&mut self, to: TermId, n: NodeId, value: ExprId, span: Span) -> Res<NodeId> {
        if !self.has_digits_of_zero(n, value) {
            return self.cast_from(to, n, false, span);
        }
        // Where the number itself is of no use, only the reading of `slangc` is left.
        let is_zero = self.is_zero(n)
            || self.starts_from_zero(to)? && self.cost_of(n, to, Site::Explicit)?.is_none();
        if !is_zero && !self.is_error(n) {
            self.warn_about_digits(to, self.ast.expr_spans[value], span);
        }
        let made = self.cast_from(to, n, is_zero, span)?;
        // It is what the type starts with, and no number that stands in the source.
        let node = &mut self.t.nodes[made];
        node.literal = false;
        node.from_one = false;
        Ok(made)
    }
    /// Whether the source writes this number with zeros, whatever the signs in front of them make of it.
    ///
    /// Upstream looks at nothing else to know whether `(ty)value` is `(ty)0`, and in a character it finds no digits.
    fn has_digits_of_zero(&self, n: NodeId, mut e: ExprId) -> bool {
        if !self.t.nodes[n].literal {
            return false;
        }
        loop {
            e = match self.ast.exprs[e] {
                Expr::Int(n, _, radix) => return n == 0 || radix == Radix::Character,
                Expr::Unary { arg, .. } => arg,
                // `int(0)` is still the number that stands there.
                Expr::Call { args, .. } => match self.ast.args(args) {
                    &[number] => number,
                    _ => return false,
                },
                _ => return false,
            };
        }
    }
    fn warn_about_digits(&mut self, to: TermId, number: Span, span: Span) {
        let t = self.show(to);
        let what = text!("'slangc' reads this as '({t})0', because it only looks at the digits");
        let d = Diag::new(Severity::Warning, READ_AS_ZERO, span, what);
        let d = d.help("put the number into parentheses, so that both compilers use its value");
        let d = d.fix(Span::new(number.start, number.start), "(");
        self.report(d.fix(Span::new(number.end, number.end), ")"));
    }
    fn cast_from(&mut self, to: TermId, n: NodeId, is_zero: bool, span: Span) -> Res<NodeId> {
        if is_zero && self.starts_from_zero(to)? {
            // Slang 202c has no special rule for the zero, so it is a value like any other.
            let version = self.w.version_of(self.scope);
            if version >= 2027 {
                return self.cast_by_call(to, n, span);
            }
            if version >= 2026 && !self.has_length(to) {
                let t = self.show(to);
                let what = text!(
                    "'({t})0' gives every field its default here, but only sets the first field from language version 202c on"
                );
                let d = Diag::warning(30087, span, what).token(self.token_of(span));
                self.report(d.help(text!("write '{t}()' for the defaults")));
            }
            // It gives every part what the part starts with, so the type may not say itself how to make it.
            if self.declares_ctor(to)? {
                let t = self.show(to);
                let d = Diag::error(
                    30513,
                    span,
                    text!(
                        "'({t})0' gives every field its default, but '{t}' has constructors that make its values"
                    ),
                );
                self.report(d.help(text!("write '{t}(...)' with what a constructor needs")));
                return Ok(self.error_node(span));
            }
            let empty = self.refs(&[]);
            let list = self.node(NodeKind::List(empty), TermId::INIT_LIST, span);
            if self.fits(list, to)? {
                self.note_filled(to, span);
                // Upstream fills only plain data part by part. Everything else it makes as a whole.
                let is_filled = self.is_plain(to)? || self.w.as_array(to).is_some();
                return match is_filled {
                    true => self.left_out(to, None, &mut Rest::default(), span),
                    false => self.default_value(to, span),
                };
            }
            return self.convert(list, to, Site::Explicit);
        }
        if let Some(made) = self.construct_from_list(to, n, span)? {
            return Ok(made);
        }
        if let Some(made) = self.construct_first(to, &[n], span)? {
            return Ok(made);
        }
        let made = self.cast_value(to, n, span)?;
        if !self.is_error(made) {
            self.warn_about_rest(to, n, span)?;
        }
        Ok(made)
    }
    fn cast_value(&mut self, to: TermId, n: NodeId, span: Span) -> Res<NodeId> {
        let from_one = self.makes_of_one(to, n)?;
        // A cast to the type that it has already leaves a written integer as it is.
        let literal = self.t.nodes[n].literal && self.ty(n) == to;
        let made = self.cast_to(to, n, span)?;
        let node = &mut self.t.nodes[made];
        node.from_one = from_one;
        node.literal = literal;
        Ok(made)
    }
    /// Whether a cast makes a vector of one number for which it needs a constructor of the vector.
    fn makes_of_one(&mut self, to: TermId, n: NodeId) -> Res<bool> {
        let (from, was) = (self.ty(n), self.t.nodes[n].from_one);
        let Some((Shape::Vector(count), elem)) = self.w.shape(to) else {
            return Ok(false);
        };
        if let Some(e) = self.w.is_enum(from) {
            return Ok(self.w.tag_type(e)? == elem);
        }
        Ok(match self.w.shape(from) {
            Some((Shape::Scalar, t)) => t != elem,
            // A vector with one component is no number, but it is repeated like one.
            Some((Shape::Vector(n), t)) if t == elem => match n == count {
                true => was,
                false => n == self.w.terms.int(1),
            },
            _ => false,
        })
    }
    fn cast_to(&mut self, to: TermId, n: NodeId, span: Span) -> Res<NodeId> {
        if to.is_error() || self.is_error(n) {
            return Ok(self.error_node(span));
        }
        if to == TermId::VOID {
            // The value is not needed, only what happens while it is calculated.
            return Ok(self.node(NodeKind::Cast(n), to, span));
        }
        if self.w.is_class(to) {
            return match self.w.same_type(self.ty(n), to) {
                true => Ok(self.node(NodeKind::Retype(n), to, span)),
                false => self.needs_new(to, span),
            };
        }
        let (is_list, to) = match self.t.nodes[n].kind {
            NodeKind::List(items) => (true, self.with_length_of(to, items)?),
            _ => (false, to),
        };
        let any = self.is_hidden(to);
        if !any && self.cost_of(n, to, Site::Implicit)?.is_none() {
            if self.has_base_with_ctor(to)? {
                return self.report_base_with_ctor(to, span);
            }
            if let Some(n) = self.repeat_made(to, n, span)? {
                return Ok(n);
            }
            if let Some(n) = self.construct_from_converted(to, n, span)? {
                return Ok(n);
            }
            if let Some(given) = self.given(to)?
                && self.takes(&given, &[n])?
            {
                // The program asks for the conversion, so nothing has to be said about what it loses.
                let first = given.types[0];
                let site = match self.cost_of(n, first, Site::Explicit)? {
                    Some(_) => Site::Explicit,
                    // Only an argument can forget its length.
                    None => Site::Argument,
                };
                let first = self.convert(n, first, site)?;
                return self.set_fields(to, &given, &[first], span);
            }
            // Where nothing takes the value as it is, `slangc` reads it as the list `{x}`.
            if self.cost_of(n, to, Site::Explicit)?.is_none() {
                let items = self.refs(&[n]);
                let to = self.with_length_of(to, items)?;
                let list = self.node(NodeKind::List(items), TermId::INIT_LIST, span);
                if self.fits(list, to)? {
                    return self.convert(list, to, Site::Explicit);
                }
            }
            if let Some(n) = self.construct_from_fields(to, &[n], span)? {
                return Ok(n);
            }
        }
        // A list gives a number or an enum its value without a constructor.
        let is_number = self.w.shape(to).is_some() || is_list && self.w.is_enum(to).is_some();
        if !is_number && self.cost_of(n, to, Site::Explicit)?.is_none() {
            let ctors = self.members(to, None, self.w.attrs.ctor)?;
            let ctors = ctors.into_iter().filter(|c| any || c.proof.is_none());
            let ctors: slag_base::List<Cand> = ctors.collect();
            if !ctors.is_empty() {
                // Its constructors say best what it can be made from.
                return self.resolve(ctors, &[n], span, span);
            }
            if any {
                return self.report_hidden(to, span);
            }
        }
        let given = n;
        let n = self.convert(n, to, Site::Explicit)?;
        if self.is_error(n) {
            return Ok(n);
        }
        self.warn_about_range(given, n, to, span);
        let node = self.t.nodes[n];
        Ok(match node.kind {
            NodeKind::Const(v) => self.constant_from(n, v, to, span),
            // Nothing was converted, so this still names what is stored there, or the part of it that has the inherited type.
            _ if node.place != Place::Value => {
                self.placed(NodeKind::Retype(n), to, span, node.place)
            }
            _ => {
                self.t.nodes[n].span = span;
                // What an operator does wrong is told at the operator.
                if !matches!(node.kind, NodeKind::Op { .. }) {
                    self.t.nodes[n].at = self.start_in(span);
                }
                n
            }
        })
    }
}

/// How many bits a number needs without its sign.
fn value_bits(v: i64) -> u32 {
    64 - v.unsigned_abs().leading_zeros()
}

/// What it costs to give an integer that stands in the source another integer type, if that has enough bits.
pub(crate) fn literal_cost(from: TermId, to: TermId, v: i64) -> Option<u32> {
    let (x, y) = (from.as_scalar()?, to.as_scalar()?);
    if !y.is_int() || value_bits(v) > y.bits() {
        return None;
    }
    Some(match (x.is_signed(), y.is_signed()) {
        _ if from == to => 0,
        (true, false) => 32,
        (false, true) => 81,
        _ => 23,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_keep_their_value_or_the_nearest() {
        use Scalar::*;
        let f = |x: f32| x.to_bits() as u64;
        assert_eq!(cast_bits(I32, F32, -3i64 as u64), Some(f(-3.0)));
        assert_eq!(cast_bits(F32, I32, f(-2.9)), Some(-2i64 as u64));
        assert_eq!(cast_bits(F32, Bool, f(0.5)), Some(1));
        assert_eq!(cast_bits(I32, U32, -1i64 as u64), Some(u32::MAX as u64));
        assert_eq!(
            cast_bits(U64, F64, u64::MAX),
            Some((u64::MAX as f64).to_bits())
        );
        assert_eq!(cast_bits(F32, F16, f(1.0)), Some(0x3c00));
        assert_eq!(value_bits(255), 8);
        assert_eq!(value_bits(-256), 9);
        assert_eq!(value_bits(0), 0);
    }
}
