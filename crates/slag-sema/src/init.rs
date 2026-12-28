//! Initial values: `{ ... }`, and what a variable gets when nothing is written.
//!
//! `{a, b}` for a struct means `S(a, b)` if the values fit the fields in this way.
//! Otherwise a list is read like in C: braces inside may be left out, and what is missing becomes the default of its field, or zero.

use crate::access::Access;
use crate::check::Fx;
use crate::convert::{EXPLICIT, Site};
use crate::shader_types::Role;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Range, Span, text};
use slag_ir::{Scalar, Sym, Term, TermId};
use slag_syntax::{Expr, ExprId};

/// How many parts may get a value that a list does not mention. Each of them is written out.
const MAX_FILLED: u32 = 1 << 16;

/// What is left of a list whose values are given to the parts of a type one after the other.
#[derive(Default)]
pub(crate) struct Rest<'a> {
    args: &'a [NodeId],
    at: usize,
    /// How many parts have got a value that the list does not mention.
    extra: u32,
    /// Whether the list has a value for every component of a vector.
    is_complete: bool,
}

impl Rest<'_> {
    fn next(&self) -> Option<NodeId> {
        self.args.get(self.at).copied()
    }
}

/// The parts of a type that `{ ... }` fills one after the other.
pub(crate) enum Parts {
    /// The same type a number of times.
    Same(TermId, i64),
    /// The struct that this one inherits from, and the fields with their types.
    Fields(Option<TermId>, List<(Sym, TermId)>),
    /// The elements of a tuple.
    Items(List<TermId>),
    /// The type has no parts that a list could fill.
    None,
}

/// What makes a struct without constructors: a value for each field that everybody who sees the struct sees too, with those of its base first.
#[derive(Default)]
pub(crate) struct Given {
    pub(crate) types: List<TermId>,
    /// How many of them nobody can leave out.
    pub(crate) least: usize,
}

/// A question about a type and all its parts. Structs can contain the same ones very often, so the answers are kept.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Asked {
    Empty,
    Defaults,
    Plain,
    Own,
}

impl Fx<'_> {
    pub(crate) fn parts(&mut self, ty: TermId) -> Res<Parts> {
        if let Some((e, n)) = self.w.as_vector(ty) {
            return Ok(match self.w.terms.as_int(n) {
                Some(n) => Parts::Same(e, n),
                None => Parts::None,
            });
        }
        if let Some([e, r, c, _]) = self.w.as_matrix(ty) {
            let row = self.w.vector(e, c);
            return Ok(match self.w.terms.as_int(r) {
                Some(n) => Parts::Same(row, n),
                None => Parts::None,
            });
        }
        if let Some((e, n)) = self.w.as_array(ty) {
            return Ok(match self.w.terms.as_int(n) {
                Some(n) => Parts::Same(e, n),
                None => Parts::None,
            });
        }
        let Some((sym, args)) = self.w.head(ty) else {
            return Ok(Parts::None);
        };
        if sym == self.w.known.tuple {
            let items = self
                .w
                .terms
                .list(args)
                .first()
                .map(|&t| self.w.terms.get(t));
            return Ok(match items {
                Some(Term::Pack(items)) => Parts::Items(List::from(self.w.terms.list(items))),
                _ => Parts::None,
            });
        }
        // What the library calls a struct may be a buffer or a texture, which has no parts.
        if self.w.kind(sym) != Kind::Struct || self.w.magic.contains_key(&sym) {
            return Ok(Parts::None);
        }
        if self.w.is_endless(ty)? {
            return Ok(Parts::None);
        }
        let base = self.base_struct(ty)?;
        let mut fields = List::new();
        for f in self.w.fields_of(sym)? {
            let t = self.w.type_of(f)?;
            fields.push((f, self.w.fill(t, args)?));
        }
        Ok(Parts::Fields(base, fields))
    }

    /// Makes a value of a type from the elements of a list. `None` when this type cannot be made from a list.
    pub(crate) fn fill_from_list(
        &mut self,
        items: Range<RefId>,
        to: TermId,
        span: Span,
    ) -> Res<Option<NodeId>> {
        let args = List::from(self.t.args(items));
        if args.iter().any(|&n| self.is_error(n)) {
            return Ok(Some(self.error_node(span)));
        }
        if let Term::Norm { ty, .. } = self.w.terms.get(to) {
            let made = self.fill_from_list(items, ty, span)?;
            return Ok(made.map(|n| self.place_as(n, to)));
        }
        if self.w.is_class(to) {
            return self.needs_new(to, span).map(Some);
        }
        if self.w.role_of(to) == Some(Role::Table) || self.is_from_host(to) {
            return Ok((!self.quiet).then(|| self.report_from_host(to, span)));
        }
        if let &[n] = &args[..]
            && self.w.optional_content(to).is_some()
        {
            return self.convert(n, to, Site::Implicit).map(Some);
        }
        if let Some((sym, _)) = self.w.head(to)
            && self.w.shape(to).is_none()
            && self.w.as_array(to).is_none()
            && sym != self.w.known.tuple
        {
            // What the compiler knows by itself, such as a texture, has no parts that a list could fill.
            let is_magic = self.w.magic.contains_key(&sym);
            let ctors: List<Cand> = self
                .members(to, None, self.w.attrs.ctor)?
                .into_iter()
                .filter(|c| c.proof.is_none())
                .filter(|c| !is_magic || !self.w.has(c.sym, flag::LIBRARY))
                .collect();
            if !ctors.is_empty()
                && let Some(given) = self.fields_before_ctors(to, &args)?
            {
                return self.set_fields(to, &given, &args, span).map(Some);
            }
            if !ctors.is_empty() || is_magic && !args.is_empty() || self.needs_content(to) {
                return self.list_to_constructor(to, &args, span);
            }
        }
        if self.has_base_with_ctor(to)? {
            return self.report_base_with_ctor(to, span).map(Some);
        }
        if let Some(f) = self.field_in_the_way(to)? {
            return Ok((!self.quiet).then(|| self.report_field_in_the_way(to, f, span)));
        }
        if let Some(given) = self.given(to)?
            && (self.takes(&given, &args)? || !self.is_plain(to)?)
            // For these there is a message about the field.
            && !(args.is_empty() && self.needs_reference(to)?)
        {
            return self.set_fields(to, &given, &args, span).map(Some);
        }
        if args.is_empty() {
            if let Parts::Items(types) = self.parts(to)? {
                for t in types {
                    if !self.has_empty_value(t)? {
                        return Ok((!self.quiet).then(|| self.report_part_to_give(to, t, span)));
                    }
                }
            }
            return self.default_value(to, span).map(Some);
        }
        if self.is_abstract(to) {
            // The interface says which constructors every type has.
            return self.list_to_constructor(to, &args, span);
        }
        if self.w.shape(to).is_some() && to.as_scalar().is_none() {
            // `{x}` means `float4(x)`, and only a list without a matching constructor is read part by part.
            let made = match &args[..] {
                &[n] if !matches!(self.t.nodes[n].kind, NodeKind::List(_)) => {
                    let quiet = core::mem::replace(&mut self.quiet, true);
                    let made = self.try_convert(n, to, Site::Explicit);
                    self.quiet = quiet;
                    made?.map(|(n, _)| n)
                }
                [_] => None,
                _ => self.try_construct(to, &args, span)?,
            };
            if made.is_some() {
                return Ok(made);
            }
        }
        let length = self.w.as_vector(to).and_then(|v| self.w.terms.as_int(v.1));
        let mut rest = Rest {
            args: &args,
            is_complete: length == Some(args.len() as i64),
            ..Rest::default()
        };
        let made = match self.parts(to)? {
            Parts::None => {
                let is_scalar = to.as_scalar().is_some();
                let has_parts =
                    !is_scalar && self.w.shape(to).is_some() || self.w.as_array(to).is_some();
                if let &[n] = &args[..]
                    && (!has_parts || self.cost_of(n, to, Site::Implicit)?.is_some())
                {
                    return self.convert(n, to, Site::Implicit).map(Some);
                }
                if has_parts {
                    let t = self.show(to);
                    self.error(
                        30523,
                        span,
                        text!("a list cannot fill '{t}', because it is not known here how many values it takes"),
                    );
                    return Ok(Some(self.error_node(span)));
                }
                if !is_scalar {
                    let first = self.span(args[0]);
                    return Ok(Some(self.report_no_list(to, first, span)));
                }
                rest.at = 1;
                self.convert(args[0], to, Site::Implicit)?
            }
            parts => self.flat_part(to, parts, &mut rest, span)?,
        };
        let at = rest.at;
        if at < args.len() && self.is_hidden(to) {
            return self.report_hidden(to, span).map(Some);
        }
        if at < args.len() && !self.is_error(made) {
            let (t, extra) = (self.show(to), self.span(args[at]));
            let d = Diag::error(
                30523,
                span,
                text!(
                    "the list has {} values, but '{t}' takes only {at}",
                    args.len()
                ),
            );
            let d = d.label(extra, "this value is left over");
            let d = self.hint_at_bits(d, to)?;
            self.report(d);
            return Ok(Some(self.error_node(span)));
        }
        Ok(Some(made))
    }
    /// Reports values for a type that only stands for another one, so that nothing here knows what it is made of.
    pub(crate) fn report_hidden(&mut self, t: TermId, span: Span) -> Res<NodeId> {
        let name = self.show(t);
        let help = match self.members(t, None, self.w.attrs.ctor)?.is_empty() {
            true => text!(
                "give an interface of '{name}' a constructor, or make the value in a function of the interface"
            ),
            false => text!("'{name}(...)' calls the constructor of its interface"),
        };
        self.report(
            Diag::error(
                30523,
                span,
                text!("'{name}' stands for another type, so nothing is known here about the values that it takes"),
            )
            .help(help),
        );
        Ok(self.error_node(span))
    }
    /// `Type(...)` for a struct without constructors, which takes a value for each field. `None` for other types.
    pub(crate) fn construct_from_fields(
        &mut self,
        ty: TermId,
        args: &[NodeId],
        span: Span,
    ) -> Res<Option<NodeId>> {
        // Without arguments all fields have their defaults, whether they can be seen or not.
        if args.is_empty() {
            return Ok(None);
        }
        let Some(given) = self.given(ty)? else {
            return Ok(None);
        };
        if let Some(f) = self.field_in_the_way(ty)? {
            return Ok(Some(self.report_field_in_the_way(ty, f, span)));
        }
        self.set_fields(ty, &given, args, span).map(Some)
    }
    pub(crate) fn set_fields(
        &mut self,
        ty: TermId,
        given: &Given,
        args: &[NodeId],
        span: Span,
    ) -> Res<NodeId> {
        if args.len() < given.least || args.len() > given.types.len() {
            self.report_field_count(ty, given, args.len(), span)?;
            return Ok(self.error_node(span));
        }
        self.note_filled(ty, span);
        if args.is_empty() {
            return self.default_value(ty, span);
        }
        let mut values = List::new();
        for (&n, &t) in args.iter().zip(given.types.iter()) {
            values.push(self.part_value(n, t, Site::Argument)?);
        }
        if values.iter().any(|&n| self.is_error(n)) {
            return Ok(self.error_node(span));
        }
        let access = self.access_to(ty);
        let mut next = values.into_iter();
        let rest = &mut Rest::default();
        self.with_fields(ty, access, &mut next, rest, span)
    }
    /// Who sees a struct.
    pub(crate) fn access_to(&self, ty: TermId) -> Access {
        let head = self.w.head_read(ty);
        head.map_or(Access::Public, |(sym, _)| self.w.access_of(sym))
    }
    /// What a call or a list gives to a struct. `None` for other types, and when the struct or its base has a constructor, which then decides that.
    pub(crate) fn given(&mut self, ty: TermId) -> Res<Option<Given>> {
        let mut given = Given::default();
        let access = self.access_to(ty);
        let is_all = self.add_fields::<false>(ty, access, &mut given)?;
        Ok(is_all.then_some(given))
    }
    /// The same for a struct to which only extensions give constructors.
    pub(crate) fn given_beside(&mut self, ty: TermId) -> Res<Option<Given>> {
        let mut given = Given::default();
        let access = self.access_to(ty);
        let is_all = self.add_fields::<true>(ty, access, &mut given)?;
        Ok(is_all.then_some(given))
    }
    fn add_fields<const BESIDE: bool>(
        &mut self,
        ty: TermId,
        access: Access,
        out: &mut Given,
    ) -> Res<bool> {
        let is_made_otherwise = match BESIDE {
            true => self.declares_ctor(ty)?,
            false => self.has_own_ctor(ty)?,
        };
        if is_made_otherwise {
            return Ok(false);
        }
        let Parts::Fields(base, fields) = self.parts(ty)? else {
            return Ok(false);
        };
        // What an extension adds to the base does not take away how the base itself is made.
        if let Some(b) = base
            && !self.add_fields::<true>(b, access, out)?
        {
            return Ok(false);
        }
        for (f, t) in fields {
            if self.w.access_of(f) >= access && !self.w.is_shared_by_bits(f) {
                out.types.push(t);
                if self.w.decl(f).init.is_none() && !self.has_empty_value(t)? {
                    out.least = out.types.len();
                }
            }
        }
        Ok(true)
    }
    /// Whether each value of a list can become the field at its place, as in a call.
    pub(crate) fn takes(&mut self, given: &Given, args: &[NodeId]) -> Res<bool> {
        if args.len() < given.least || args.len() > given.types.len() {
            return Ok(false);
        }
        for (&n, &t) in args.iter().zip(given.types.iter()) {
            if self.cost_of(n, t, Site::Argument)?.is_none() {
                return Ok(false);
            }
        }
        Ok(true)
    }
    /// Whether a type is a number, vector or matrix. How a format holds it does not matter.
    fn has_only_numbers(&self, ty: TermId) -> bool {
        match self.w.terms.get(ty) {
            Term::Norm { ty, .. } => self.has_only_numbers(ty),
            _ => self.w.shape(ty).is_some(),
        }
    }
    /// Whether a list may give the values of a type one after the other, without regard to where its fields begin.
    ///
    /// Types that say more about themselves than what they consist of can only be made as a call would make them.
    fn is_plain(&mut self, ty: TermId) -> Res<bool> {
        if self.has_only_numbers(ty)
            || self.w.is_enum(ty).is_some()
            || self.w.pointee(ty).is_some()
            || self.is_abstract(ty)
        {
            return Ok(true);
        }
        if let Some(&known) = self.known_parts.get(&(Asked::Plain, ty)) {
            return Ok(known);
        }
        let found = self.find_plain(ty)?;
        self.known_parts.insert((Asked::Plain, ty), found);
        Ok(found)
    }
    fn find_plain(&mut self, ty: TermId) -> Res<bool> {
        if self.w.is_class(ty) || self.w.holds_resources(ty)? {
            return Ok(false);
        }
        if let Some((e, n)) = self.w.as_array(ty) {
            return Ok(n != TermId::UNSIZED && self.is_plain(e)?);
        }
        if let Term::Dyn(_) = self.w.terms.get(ty) {
            return Ok(self.ast.version < 2026);
        }
        match self.parts(ty)? {
            Parts::Items(types) => self.all(&types, Fx::is_plain),
            Parts::Fields(None, fields) => {
                let types: List<TermId> = fields.iter().map(|f| f.1).collect();
                Ok(!self.declares_ctor(ty)?
                    && self.has_one_access(ty)
                    && self.all(&types, Fx::is_plain)?)
            }
            Parts::Fields(Some(_), _) => Ok(false),
            Parts::Same(..) | Parts::None => Ok(!self.has_own_ctor(ty)?),
        }
    }
    fn all(&mut self, types: &[TermId], holds: fn(&mut Self, TermId) -> Res<bool>) -> Res<bool> {
        for &t in types {
            if !holds(self, t)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    /// Whether everybody who sees a struct sees all variables in it, also the static ones.
    fn has_one_access(&mut self, ty: TermId) -> bool {
        let access = self.access_to(ty);
        let vars = self.w.head(ty).map(|(sym, _)| self.w.children_of(sym));
        vars.unwrap_or_default().iter().all(|&v| {
            !matches!(self.w.kind(v), Kind::Field | Kind::Global)
                || self.w.is_shared_by_bits(v)
                || self.w.access_of(v) == access
        })
    }
    /// Whether a struct has no constructor, but inherits from one that has some. Nothing says what these get, so there is no way to make it.
    pub(crate) fn has_base_with_ctor(&mut self, ty: TermId) -> Res<bool> {
        let has_base = matches!(self.parts(ty)?, Parts::Fields(Some(_), _));
        Ok(has_base && !self.has_own_ctor(ty)? && self.given(ty)?.is_none())
    }
    pub(crate) fn report_base_with_ctor(&mut self, ty: TermId, span: Span) -> Res<NodeId> {
        let t = self.show(ty);
        let what = text!("nothing makes a value of '{t}', because only its base has constructors");
        let help = text!("give '{t}' a constructor of its own, or set its fields one by one");
        self.report(Diag::error(30513, span, what).help(help));
        Ok(self.error_node(span))
    }
    fn report_part_to_give(&mut self, to: TermId, part: TermId, span: Span) -> NodeId {
        let (to, part) = (self.show(to), self.show(part));
        let what = text!("'{to}' needs its values, because nothing else makes one of '{part}'");
        let help = "write them between the braces, one for each part";
        self.report(Diag::error(39999, span, what).help(help));
        self.error_node(span)
    }
    /// Whether there is a value of the type that nobody has to give, as there is none of a texture.
    fn has_empty_value(&mut self, ty: TermId) -> Res<bool> {
        if self.has_only_numbers(ty) || self.w.is_enum(ty).is_some() || self.is_abstract(ty) {
            return Ok(true);
        }
        if let Some(&known) = self.known_parts.get(&(Asked::Empty, ty)) {
            return Ok(known);
        }
        let found = self.find_empty_value(ty)?;
        self.known_parts.insert((Asked::Empty, ty), found);
        Ok(found)
    }
    fn find_empty_value(&mut self, ty: TermId) -> Res<bool> {
        // The elements of a tuple make it, whatever constructors the library gives it.
        if let Parts::Items(types) = self.parts(ty)? {
            return self.all(&types, Fx::has_empty_value);
        }
        if self.has_base_with_ctor(ty)? || self.field_in_the_way(ty)?.is_some() {
            return Ok(false);
        }
        let ctors = self.members(ty, None, self.w.attrs.ctor)?;
        let mut has_ctor = false;
        for c in ctors.iter().filter(|c| c.proof.is_none()) {
            let sig = self.w.sig(c.sym)?;
            if self.w.sig_table[sig].params.iter().all(|p| p.has_default) {
                return Ok(true);
            }
            has_ctor = true;
        }
        Ok(match self.parts(ty)? {
            _ if has_ctor => false,
            Parts::Same(e, _) => self.has_empty_value(e)?,
            Parts::Fields(base, fields) => {
                if let Some(b) = base
                    && !self.has_empty_value(b)?
                {
                    return Ok(false);
                }
                for (f, t) in fields {
                    if self.w.decl(f).init.is_none() && !self.has_empty_value(t)? {
                        return Ok(false);
                    }
                }
                true
            }
            Parts::None if matches!(self.w.terms.get(ty), Term::Dyn(_)) => self.ast.version < 2026,
            Parts::Items(_) | Parts::None => {
                self.w.pointee(ty).is_some() || self.w.optional_content(ty).is_some()
            }
        })
    }
    fn with_fields(
        &mut self,
        ty: TermId,
        access: Access,
        values: &mut dyn Iterator<Item = NodeId>,
        rest: &mut Rest,
        span: Span,
    ) -> Res<NodeId> {
        let Parts::Fields(base, fields) = self.parts(ty)? else {
            return Ok(self.error_node(span));
        };
        let mut out = List::new();
        if let Some(b) = base {
            out.push(self.with_fields(b, access, values, rest, span)?);
        }
        for (f, t) in fields {
            let given = match self.w.access_of(f) >= access && !self.w.is_shared_by_bits(f) {
                true => values.next(),
                false => None,
            };
            out.push(match given {
                Some(n) => n,
                None => self.field_default(ty, f, t, rest, span)?,
            });
        }
        let parts = self.refs(&out);
        Ok(self.node(NodeKind::Make(parts), ty, span))
    }
    fn list_to_constructor(
        &mut self,
        to: TermId,
        args: &[NodeId],
        span: Span,
    ) -> Res<Option<NodeId>> {
        if args.is_empty()
            && !self.needs_content(to)
            && (self.has_empty_ctor(to)? || !self.asks_for_arguments(to)?)
        {
            return self.default_value(to, span).map(Some);
        }
        if self.quiet {
            return self.try_construct(to, args, span);
        }
        let any = self.is_abstract(to);
        let cands = self
            .members(to, None, self.w.attrs.ctor)?
            .into_iter()
            .filter(|c| any || c.proof.is_none())
            .collect::<List<Cand>>();
        if cands.is_empty() {
            let first = args.first().map_or(span, |&n| self.span(n));
            return Ok(Some(self.report_no_list(to, first, span)));
        }
        self.resolve(cands, args, span, span).map(Some)
    }
    /// Whether a struct says itself that its values are made from arguments.
    ///
    /// Like upstream, constructors from extensions and generic ones do not count, so an empty list still makes a value of zeros.
    fn asks_for_arguments(&mut self, ty: TermId) -> Res<bool> {
        // A tuple is made from what its elements are made of.
        if let Parts::Items(types) = self.parts(ty)? {
            return Ok(!self.all(&types, Fx::has_empty_value)?);
        }
        self.declares_ctor(ty)
    }
    fn report_no_list(&mut self, to: TermId, first: Span, span: Span) -> NodeId {
        let t = self.show(to);
        let what = text!("a value of type '{t}' cannot be made from a list");
        self.report(Diag::error(30019, span, what).token(first));
        self.error_node(span)
    }
    /// Reads the parts of a type from a list whose braces may enclose more than this type.
    fn read_parts(&mut self, ty: TermId, parts: Parts, rest: &mut Rest, span: Span) -> Res<NodeId> {
        let mut out = List::new();
        match parts {
            Parts::Same(elem, n) => {
                for _ in 0..n {
                    if self.is_too_much(rest, span) {
                        return Ok(self.error_node(span));
                    }
                    if let Some(value) = rest.next()
                        && self.is_vector_in_vector(value, ty)
                    {
                        rest.at += 1;
                        return Ok(self.report_vector_in_vector(value, ty));
                    }
                    let part = self.read_value(elem, rest, span)?;
                    out.push(part);
                    if self.is_error(part) && self.is_shifted(rest) {
                        return Ok(self.error_node(span));
                    }
                }
            }
            Parts::Fields(base, fields) => {
                if let Some(base) = base {
                    out.push(self.read_value(base, rest, span)?);
                }
                for (f, t) in fields {
                    let is_wrong = out.last().is_some_and(|&n| self.is_error(n));
                    if is_wrong && self.is_shifted(rest) || self.is_too_much(rest, span) {
                        return Ok(self.error_node(span));
                    }
                    out.push(if rest.next().is_some() && !self.w.is_shared_by_bits(f) {
                        self.read_value(t, rest, span)?
                    } else {
                        self.field_default(ty, f, t, rest, span)?
                    });
                }
            }
            Parts::Items(types) => {
                for t in types {
                    let part = self.read_value(t, rest, span)?;
                    out.push(part);
                    if self.is_error(part) && self.is_shifted(rest) {
                        break;
                    }
                }
            }
            Parts::None => return Ok(self.error_node(span)),
        }
        if out.iter().any(|&n| self.is_error(n)) {
            return Ok(self.error_node(span));
        }
        let parts = self.refs(&out);
        Ok(self.node(NodeKind::Make(parts), ty, span))
    }
    fn is_vector_in_vector(&self, value: NodeId, ty: TermId) -> bool {
        self.w.as_vector(ty).is_some() && self.w.as_vector(self.ty(value)).is_some()
    }
    /// Other languages join the vectors and numbers of a list, so it helps most to say how that is written here.
    fn report_vector_in_vector(&mut self, value: NodeId, ty: TermId) -> NodeId {
        let (given, ty) = (self.show(self.ty(value)), self.show(ty));
        let what = text!("a list fills '{ty}' number by number, but this is a '{given}'");
        let help = text!("'{ty}(...)' joins vectors and numbers");
        let span = self.span(value);
        self.report(Diag::error(30019, span, what).help(help));
        self.error_node(span)
    }
    /// Whether a wrong value makes it unclear what those behind it are for, so that messages about them would only repeat the first one.
    /// Braces of its own keep a value apart from the others.
    fn is_shifted(&self, rest: &Rest) -> bool {
        let last = rest.at.checked_sub(1).and_then(|i| rest.args.get(i));
        let is_apart = |&n: &NodeId| matches!(self.t.nodes[n].kind, NodeKind::List(_));
        !rest.is_complete && last.is_some_and(|n| !is_apart(n))
    }
    /// Whether a type has too many parts that the list does not mention. Structs that contain each other several times can have more than anybody could compile.
    fn is_too_much(&mut self, rest: &mut Rest, span: Span) -> bool {
        if rest.next().is_some() {
            return false;
        }
        rest.extra += 1;
        if rest.extra == MAX_FILLED {
            self.unsupported(span, "an initial value with so many parts");
        }
        rest.extra >= MAX_FILLED
    }
    /// Fills a type with values from the middle of a list, without a constructor.
    fn flat_part(&mut self, ty: TermId, parts: Parts, rest: &mut Rest, span: Span) -> Res<NodeId> {
        let n = self.read_parts(ty, parts, rest, span)?;
        self.t.nodes[n].hidden = true;
        Ok(n)
    }
    fn read_value(&mut self, ty: TermId, rest: &mut Rest, span: Span) -> Res<NodeId> {
        if let Term::Norm { ty: inner, .. } = self.w.terms.get(ty) {
            let n = self.read_value(inner, rest, span)?;
            return Ok(self.place_as(n, ty));
        }
        let Some(next) = rest.next() else {
            return self.empty_part(ty, rest, span);
        };
        let is_single = |w: &World, t: TermId| t.as_scalar().is_some() || w.is_enum(t).is_some();
        // A scalar is an element of a vector, matrix or array here, although it could become all of them.
        let is_element = is_single(self.w, self.ty(next))
            && (self.w.shape(ty).is_some() || self.w.as_array(ty).is_some());
        let whole = matches!(self.t.nodes[next].kind, NodeKind::List(_))
            || is_single(self.w, ty)
            || !is_element
                && self
                    .cost_of(next, ty, Site::Implicit)?
                    .is_some_and(|c| c < EXPLICIT);
        if !whole {
            let parts = self.parts(ty)?;
            if !matches!(parts, Parts::None) {
                return self.flat_part(ty, parts, rest, span);
            }
        }
        rest.at += 1;
        self.part_value(next, ty, Site::Implicit)
    }
    /// Converts a value that becomes a part of a larger one.
    ///
    /// No other thread sees the whole before it is there, so an `Atomic<T>` in it just starts with a `T`.
    fn part_value(&mut self, n: NodeId, ty: TermId, site: Site) -> Res<NodeId> {
        match self.w.held_by_atomic(ty) {
            Some(held) if self.ty(n) != ty => {
                let n = self.convert(n, held, site)?;
                Ok(self.place_as(n, ty))
            }
            _ => self.convert(n, ty, site),
        }
    }
    /// What a field gets when a list does not mention it.
    pub(crate) fn field_default(
        &mut self,
        owner: TermId,
        field: Sym,
        ty: TermId,
        rest: &mut Rest,
        span: Span,
    ) -> Res<NodeId> {
        if self.w.decl(field).init.is_none() {
            if !self.quiet && self.w.has_classes && self.needs_reference(ty)? {
                return self.missing_field(owner, field, span);
            }
            // The declaration of the field says best why a list that does not mention it is wrong.
            let is_missing = self.needs_object(ty)?;
            let at = if is_missing {
                self.w.type_place(field)
            } else {
                span
            };
            return self.empty_part(ty, rest, at);
        }
        let Some((_, args)) = self.w.head(owner) else {
            return Ok(self.error_node(span));
        };
        let func = self.w.terms.add(Term::Ref { sym: field, args });
        Ok(self.node(NodeKind::DefaultArg { func, index: 0 }, ty, span))
    }
    /// The value of `T()` and `{}`.
    pub(crate) fn default_value(&mut self, ty: TermId, span: Span) -> Res<NodeId> {
        self.make_empty(ty, &mut Rest::default(), span)
    }
    /// The same for a part of a value, behind the end of the list.
    fn empty_part(&mut self, ty: TermId, rest: &mut Rest, span: Span) -> Res<NodeId> {
        let n = self.make_empty(ty, rest, span)?;
        self.t.nodes[n].hidden = true;
        Ok(n)
    }
    fn make_empty(&mut self, ty: TermId, rest: &mut Rest, span: Span) -> Res<NodeId> {
        if self.w.terms.has_error(ty) {
            return Ok(self.error_node(span));
        }
        if let Some(n) = self.call_empty_ctor(ty, 39999, span)? {
            return Ok(n);
        }
        if !self.quiet
            && let Some(ctor) = self.hidden_empty_ctor(ty)?
        {
            self.not_visible(ctor, self.token_of(span));
            return Ok(self.error_node(span));
        }
        if !self.quiet && self.needs_object(ty)? && self.no_object(ty, span)? {
            return Ok(self.error_node(span));
        }
        // Reading the type part by part finds the reference that is missing.
        let is_missing = !self.quiet && self.w.has_classes && self.needs_reference(ty)?;
        if is_missing && self.w.is_class(ty) {
            return self.no_reference(ty, span);
        }
        if !is_missing && !self.has_defaults(ty)? {
            return Ok(self.node(NodeKind::Zero, ty, span));
        }
        let parts = self.parts(ty)?;
        if let (Parts::None, Some((elem, _))) = (&parts, self.w.as_array(ty)) {
            let each = self.empty_part(elem, rest, span)?;
            return Ok(match self.is_error(each) {
                true => each,
                false => self.node(NodeKind::Fill(each), ty, span),
            });
        }
        self.read_parts(ty, parts, rest, span)
    }
    /// What `T()` gives for a struct without constructors. `None` when it has some.
    pub(crate) fn empty_value(&mut self, ty: TermId, span: Span) -> Res<Option<NodeId>> {
        let ctors = self.members(ty, None, self.w.attrs.ctor)?;
        if ctors.iter().any(|c| c.proof.is_none()) {
            return Ok(None);
        }
        self.fill_from_list(Range::EMPTY, ty, span)
    }
    /// Whether a type declares a constructor that needs no arguments.
    pub(crate) fn has_empty_ctor(&mut self, ty: TermId) -> Res<bool> {
        let cands = self.members(ty, None, self.w.attrs.ctor)?;
        self.any_without_args(&cands)
    }
    /// Calls the constructor without parameters that a program declares for a type.
    fn call_empty_ctor(&mut self, ty: TermId, code: u32, span: Span) -> Res<Option<NodeId>> {
        if self.w.shape(ty).is_some() || self.w.as_array(ty).is_some() {
            return Ok(None);
        }
        let mut empty = List::new();
        for c in self.members(ty, None, self.w.attrs.ctor)? {
            let sig = self.w.sig(c.sym)?;
            if self.w.sig_table[sig].params.iter().all(|p| p.has_default) {
                empty.push(c);
            }
        }
        if empty.is_empty() {
            return Ok(None);
        }
        let made = self.try_construct(ty, &[], span)?;
        if made.is_some() || self.quiet {
            return Ok(made);
        }
        // Without a call the value would be undefined, although the type says twice how it starts.
        self.report_several_empty(ty, &empty, code, span)
    }
    /// The constructor without parameters of a type if it may not be called here. Zero in its place would be a value that the type does not want to have.
    fn hidden_empty_ctor(&mut self, ty: TermId) -> Res<Option<Sym>> {
        if self.w.shape(ty).is_some() || self.w.as_array(ty).is_some() {
            return Ok(None);
        }
        for c in self.members(ty, None, self.w.attrs.ctor)? {
            if self.any_without_args(&[c])? && !self.w.is_visible(c.sym, self.scope, self.unit)? {
                return Ok(Some(c.sym));
            }
        }
        Ok(None)
    }
    /// Whether some part of the type has an initial value of its own.
    pub(crate) fn has_defaults(&mut self, ty: TermId) -> Res<bool> {
        if self.has_only_numbers(ty) {
            return Ok(false);
        }
        if let Some(&known) = self.known_parts.get(&(Asked::Defaults, ty)) {
            return Ok(known);
        }
        let found = self.find_defaults(ty)?;
        self.known_parts.insert((Asked::Defaults, ty), found);
        Ok(found)
    }
    fn find_defaults(&mut self, ty: TermId) -> Res<bool> {
        let parts = match (self.parts(ty)?, self.w.as_array(ty)) {
            // The number of the elements does not matter here.
            (Parts::None, Some((e, n))) if n != TermId::UNSIZED => Parts::Same(e, 1),
            (parts, _) => parts,
        };
        Ok(match parts {
            Parts::Items(_) | Parts::None => false,
            Parts::Same(e, _) => {
                if self.w.shape(e).is_some() {
                    return Ok(false);
                }
                self.has_defaults(e)?
                    || !self
                        .members(e, None, self.w.attrs.ctor)?
                        .iter()
                        .all(|c| c.proof.is_some())
            }
            Parts::Fields(base, fields) => {
                for t in base.into_iter().chain(fields.iter().map(|f| f.1)) {
                    if self.has_defaults(t)? || self.has_empty_ctor(t)? {
                        return Ok(true);
                    }
                }
                fields.iter().any(|f| self.w.decl(f.0).init.is_some())
            }
        })
    }
    /// What a variable without an initial value starts with. `None` leaves it undefined.
    pub(crate) fn implicit_value(&mut self, ty: TermId, span: Span) -> Res<Option<NodeId>> {
        // An interface can ask for a constructor too, which then belongs to a type that is not known yet.
        if self.w.terms.has_error(ty) || self.w.head(ty).is_none() && !self.is_abstract(ty) {
            return Ok(None);
        }
        if let Some(n) = self.call_empty_ctor(ty, 30622, span)? {
            return Ok(Some(n));
        }
        match self.starts_empty(ty)? {
            true => self.empty_value(ty, span),
            false => Ok(None),
        }
    }
    /// Whether a struct promises that its variables start with a value. What its base struct promises is only true for the base.
    fn starts_empty(&mut self, ty: TermId) -> Res<bool> {
        let interface = self.w.known.default_initializable;
        let mut starts = false;
        // Most programs do not use the interface, and then there is nothing to look for.
        if !interface.is_none()
            && let Some((sym, args)) = self.w.head(ty)
            && self.w.kind(sym) == Kind::Struct
            && !self.w.has(sym, flag::LIBRARY)
        {
            let wanted = self.w.interface(interface);
            starts = self.w.find_proof(self.cx, ty, wanted)?.is_some();
            if starts && let Some(base) = self.w.struct_base(sym)? {
                let base = self.w.type_of(base)?;
                let base = self.w.fill(base, args)?;
                starts = self.w.find_proof(self.cx, base, wanted)?.is_none();
            }
        }
        Ok(starts)
    }

    /// Takes the length of `T a[] = { ... }` from the list.
    pub(crate) fn complete_array(&mut self, ty: TermId, e: ExprId) -> Res<TermId> {
        let Some((elem, TermId::UNSIZED)) = self.w.as_array(ty) else {
            return Ok(ty);
        };
        let n = match self.ast.exprs[e] {
            Expr::List { .. } => {
                let n = self.aside(|fx| fx.expr(e))?;
                match self.t.nodes[n].kind {
                    NodeKind::List(items) => self.count_elements(elem, items)?,
                    _ => return Ok(ty),
                }
            }
            _ => {
                let n = self.aside(|fx| fx.value(e))?;
                return Ok(match self.w.as_array(self.ty(n)) {
                    Some((_, len)) => self.w.array(elem, len),
                    None => ty,
                });
            }
        };
        Ok(self.w.array(elem, n))
    }
    /// How many elements of a type a list makes.
    pub(crate) fn count_elements(&mut self, elem: TermId, items: Range<RefId>) -> Res<TermId> {
        let args = List::from(self.t.args(items));
        let mut rest = Rest {
            args: &args,
            ..Rest::default()
        };
        let mut count = 0;
        let quiet = core::mem::replace(&mut self.quiet, true);
        while rest.next().is_some() {
            let before = rest.at;
            self.read_value(elem, &mut rest, Span::NONE)?;
            if rest.at == before {
                break;
            }
            count += 1;
        }
        self.quiet = quiet;
        Ok(self.w.terms.value(TermId::scalar(Scalar::I32), count))
    }
}
