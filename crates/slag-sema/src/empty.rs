//! What a value starts with that nobody gives: `T()`, `{}`, what a list leaves out, and variables without an initial value.
//!
//! Upstream has two rules for this, and shaders rely on what they see.
//! A value that is made as a whole runs the constructor of its type, or else its fields start with what their declarations say, whatever the arguments of a generic struct are.
//! What a list leaves out, as the elements in `T a[4] = {}`, never runs a constructor of its own type.
//!
//! A struct that conforms to `IDefaultInitializable` can always be made without arguments, and all of its fields start with something.
//!
//! Constructors in extensions, and generic ones, say less about a struct than those that it declares itself.
//! They run for a value and a variable of their own type, but not for a field that nobody gives when its struct is made, and not for the zeros that a program asks for.

use crate::beside::First;
use crate::check::Fx;
use crate::init::{Asked, Parts, Rest};
use crate::tree::*;
use crate::world::*;
use slag_base::{Code, Diag, List, Set, Severity, Span, text};
use slag_ir::{ListId, Sym, Term, TermId};

/// An array with more parts than this is filled in a loop, because the code would only repeat itself.
const MAX_LISTED: i64 = 64;
/// Values that do not start as their type says.
const NOT_AS_DECLARED: Code = Code::own(208);

impl Fx<'_> {
    /// Whether there is a value of the type that nobody has to give, as there is none of a texture.
    pub(crate) fn has_empty_value(&mut self, ty: TermId) -> Res<bool> {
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
        if self.is_promised(ty)? {
            return Ok(true);
        }
        if self.has_base_with_ctor(ty)? || self.field_in_the_way(ty)?.is_some() {
            return Ok(false);
        }
        let is_from_fields = self.has_ctors_beside(ty)?;
        if !is_from_fields && self.has_empty_ctor(ty)? {
            return Ok(true);
        }
        let has_ctor = !is_from_fields && self.has_own_ctor(ty)?;
        Ok(match self.parts(ty)? {
            _ if has_ctor => false,
            Parts::Same(e, _) => self.has_empty_value(e)?,
            Parts::Fields(base, fields) => {
                if let Some(b) = base
                    && !self.is_skipped_base(b)?
                    && !self.has_empty_value(b)?
                {
                    return Ok(false);
                }
                for (f, t) in fields {
                    if !self.can_be_left_out(f, t)? {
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
    /// Whether a field gets a value when nobody gives it one.
    pub(crate) fn can_be_left_out(&mut self, field: Sym, ty: TermId) -> Res<bool> {
        if self.w.decl(field).init.is_some() {
            return Ok(true);
        }
        // The declaration knows nothing about an argument of the struct, so that is no obstacle.
        let declared = self.w.type_of(field)?;
        Ok(self.has_empty_value(declared)?
            || self.has_empty_value(ty)?
            || self.is_made_by_call(ty)?)
    }
    /// Whether a call without arguments makes a struct.
    ///
    /// It can give only the fields that are as visible as the struct, so nobody asks for the others.
    fn is_made_by_call(&mut self, ty: TermId) -> Res<bool> {
        if let Some(&known) = self.known_parts.get(&(Asked::Call, ty)) {
            return Ok(known);
        }
        let given = match self.has_ctors_beside(ty)? {
            true => self.given_beside(ty)?,
            false => self.given(ty)?,
        };
        let found = given.is_some_and(|g| g.least == 0 && !g.types.is_empty());
        self.known_parts.insert((Asked::Call, ty), found);
        Ok(found)
    }
    /// Whether a type declares a constructor that needs no arguments.
    pub(crate) fn has_empty_ctor(&mut self, ty: TermId) -> Res<bool> {
        Ok(!self.empty_ctors(ty)?.is_empty())
    }
    fn empty_ctors(&mut self, ty: TermId) -> Res<List<Cand>> {
        let mut empty = List::new();
        // What a struct promises about itself comes before all that an extension adds.
        if self.has_ctors_beside(ty)? && self.promises(ty)? {
            return Ok(empty);
        }
        // What an interface asks for says something only about a type that nobody knows yet.
        let is_open = self.is_abstract(ty);
        for c in self.members(ty, None, self.w.attrs.ctor)? {
            if (is_open || c.proof.is_none()) && self.any_without_args(&[c])? {
                empty.push(c);
            }
        }
        if !empty.is_empty() {
            match self.first_way(ty, &[])? {
                Some(First::Fields(_)) => empty.clear(),
                Some(First::Ctors(cands)) => empty = cands,
                None => {}
            }
        }
        Ok(empty)
    }
    /// Whether a struct promises that its variables start with a value.
    pub(crate) fn promises(&mut self, ty: TermId) -> Res<bool> {
        // When the program asks for zeros, a struct that names a base or an interface promises this too.
        if self.asks_for_zeros()
            && let Some((sym, _)) = self.w.head(ty)
            && self.w.kind(sym) == Kind::Struct
            && !self.w.has(sym, flag::LIBRARY)
        {
            let mut children = self.w.children_of(sym).iter();
            if children.any(|&c| self.w.kind(c) == Kind::Base) {
                return Ok(true);
            }
        }
        self.claims_default(ty)
    }
    /// Whether a struct conforms to `IDefaultInitializable` itself. What its base struct claims is only true for the base.
    fn claims_default(&mut self, ty: TermId) -> Res<bool> {
        let interface = self.w.known.default_initializable;
        let Some((sym, args)) = self.w.head(ty) else {
            return Ok(false);
        };
        if interface.is_none() || self.w.kind(sym) != Kind::Struct || self.w.has(sym, flag::LIBRARY)
        {
            return Ok(false);
        }
        let facets = self.w.facets(self.cx, ty)?;
        match facets.iter().find(|f| f.scope == interface) {
            None => return Ok(false),
            Some(claim) if claim.up == 0 => return Ok(true),
            // The claim of the base hides that of the struct.
            Some(_) => {}
        }
        for b in List::from(self.w.children_of(sym)) {
            if self.w.kind(b) != Kind::Base {
                continue;
            }
            let claimed = self.w.type_of(b)?;
            let proof = self.w.terms.add(Term::Ref { sym: b, args });
            let all = self.w.inherited(claimed, ty, proof)?;
            if all.iter().any(|p| p.scope == interface) {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Whether a struct that inherits from this one takes no values for it, and leaves it as it is.
    ///
    /// Neither the struct nor its base says how it is made, because only the base of the base has constructors.
    pub(crate) fn is_skipped_base(&mut self, base: TermId) -> Res<bool> {
        Ok(!self.declares_ctor(base)? && self.given_beside(base)?.is_none())
    }
    /// Whether some part of a struct starts with a value although nobody can give it one.
    ///
    /// Such a struct can be made without arguments. The warning about hidden fields names those that start with nothing.
    pub(crate) fn starts_by_itself(&mut self, ty: TermId) -> Res<bool> {
        let Parts::Fields(mut base, fields) = self.parts(ty)? else {
            return Ok(false);
        };
        if !fields.is_empty() && self.asks_for_zeros() {
            return Ok(true);
        }
        for &(f, _) in fields.iter() {
            // The type of a field can say how it starts, too.
            if self.w.start_function(f)?.is_some() {
                return Ok(true);
            }
        }
        if let Some(b) = base
            && !self.has_empty_value(b)?
        {
            return Ok(false);
        }
        // Bases without any field start with nothing either.
        while let Some(b) = base {
            match self.parts(b)? {
                Parts::Fields(next, fields) if fields.is_empty() => base = next,
                _ => return Ok(true),
            }
        }
        Ok(false)
    }
    /// Whether a struct can be made without arguments only because it promises that.
    pub(crate) fn is_promised(&mut self, ty: TermId) -> Res<bool> {
        Ok(self.keeps_promise(ty)? && !self.has_empty_ctor(ty)?)
    }
    /// Whether a struct promises that it can be made without arguments, and its fields allow that.
    fn keeps_promise(&mut self, ty: TermId) -> Res<bool> {
        if !self.promises(ty)? {
            return Ok(false);
        }
        // Nothing can take the place of a texture.
        let Parts::Fields(_, fields) = self.parts(ty)? else {
            return Ok(false);
        };
        for (f, t) in fields {
            if !self.has_only_numbers(t) && self.w.start_function(f)?.is_none() {
                return Ok(false);
            }
        }
        Ok(true)
    }
    pub(crate) fn asks_for_zeros(&self) -> bool {
        self.w.units[self.unit].options.dialect.zeroed_variables
    }
    /// Whether a field that has no value of its own starts with one because of its struct.
    pub(crate) fn is_given_by_struct(&mut self, field: Sym) -> Res<bool> {
        if self.w.kind(field) != Kind::Field {
            return Ok(false);
        }
        let owner = self.w.syms[field].parent;
        let owner = self.w.this_type(owner)?;
        Ok(self.asks_for_zeros() || self.promises(owner)?)
    }
    /// Calls the constructor without parameters that a program declares for a type.
    fn call_empty_ctor(&mut self, ty: TermId, code: u32, span: Span) -> Res<Option<NodeId>> {
        if self.w.shape(ty).is_some() || self.w.as_array(ty).is_some() {
            return Ok(None);
        }
        let empty = self.empty_ctors(ty)?;
        if empty.is_empty() {
            return Ok(None);
        }
        if let Some(First::Ctors(cands)) = self.first_way(ty, &[])? {
            return self.resolve(cands, &[], span, span).map(Some);
        }
        let made = self.try_construct(ty, &[], span)?;
        if made.is_some() {
            return Ok(made);
        }
        // Whoever knows the interface may ask for a value, also where the constructor itself cannot be seen.
        if let &[c] = &empty[..]
            && self.claims_default(ty)?
        {
            return self.construct_with(c, span);
        }
        if self.quiet {
            return Ok(None);
        }
        // Without a call the value would be undefined, although the type says twice how it starts.
        self.report_several_empty(ty, &empty, code, span)
    }
    /// The constructor without parameters of a type if it may not be called here. Zero in its place would be a value that the type does not want to have.
    fn hidden_empty_ctor(&mut self, ty: TermId) -> Res<Option<Sym>> {
        if self.w.shape(ty).is_some() || self.w.as_array(ty).is_some() {
            return Ok(None);
        }
        for c in self.empty_ctors(ty)? {
            if !self.w.is_visible(c.sym, self.scope, self.unit)? {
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
        let types = match self.parts(ty)? {
            Parts::Items(types) => types,
            Parts::Same(e, _) => List::from([e]),
            Parts::Fields(base, fields) => {
                if fields.iter().any(|f| self.w.decl(f.0).init.is_some()) {
                    return Ok(true);
                }
                if let Some(b) = base
                    && self.is_base_from_ctor(b)?
                {
                    return Ok(true);
                }
                let fields = fields.iter().map(|f| f.1);
                base.into_iter().chain(fields).collect()
            }
            // The number of the elements does not matter here.
            Parts::None => match self.w.as_array(ty) {
                Some((e, n)) if n != TermId::UNSIZED => List::from([e]),
                _ => return Ok(false),
            },
        };
        for t in types {
            if self.is_more_than_zero(t)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Whether a variable of the type would start with something else than zeros if it said so itself.
    fn is_more_than_zero(&mut self, ty: TermId) -> Res<bool> {
        Ok(self.has_defaults(ty)? || self.w.shape(ty).is_none() && self.has_empty_ctor(ty)?)
    }

    /// The value of `T()` and `{}`.
    pub(crate) fn default_value(&mut self, ty: TermId, span: Span) -> Res<NodeId> {
        self.make_empty(ty, &mut Rest::default(), span)
    }
    /// What a struct gives to a function that knows only its promise.
    ///
    /// Like upstream, a constructor whose parameters all have a default does not count there.
    pub(crate) fn promised_value(&mut self, ty: TermId, span: Span) -> Res<NodeId> {
        match self.keeps_promise(ty)? {
            true => self.make_without_ctor(ty, &mut Rest::default(), span),
            false => self.construct(ty, &[], span),
        }
    }
    /// What a part of a value starts with that nobody gives.
    fn make_part(&mut self, ty: TermId, rest: &mut Rest, span: Span) -> Res<NodeId> {
        match self.has_ctors_beside(ty)? {
            true => self.make_without_ctor(ty, rest, span),
            false => self.make_empty(ty, rest, span),
        }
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
        self.make_without_ctor(ty, rest, span)
    }
    fn make_without_ctor(&mut self, ty: TermId, rest: &mut Rest, span: Span) -> Res<NodeId> {
        if !self.quiet && self.needs_object(ty)? && self.no_object(ty, span)? {
            return Ok(self.error_node(span));
        }
        // Reading the type part by part finds the reference that is missing.
        let is_missing = !self.quiet && self.w.has_classes && self.needs_reference(ty)?;
        if is_missing && self.w.is_class(ty) {
            return self.no_reference(ty, span);
        }
        if !is_missing && !self.has_defaults(ty)? {
            self.note_all_filled(ty, span)?;
            return Ok(self.node(NodeKind::Zero, ty, span));
        }
        let Parts::Fields(base, fields) = self.parts(ty)? else {
            return self.left_out(ty, None, rest, span);
        };
        // Structs that contain others twice have more parts than anybody can write down.
        if self.is_too_much(1, rest, span) {
            return Ok(self.error_node(span));
        }
        if !self.keeps_promise(ty)? {
            self.note_filled(ty, span);
            let access = self.access_to(ty);
            return self.with_fields(ty, access, &mut core::iter::empty(), rest, span);
        }
        let mut out = List::new();
        if let Some(b) = base {
            // Where the struct is declared, there is a warning about a base whose constructors need arguments.
            let n = match self.starts_itself(b)? {
                true => self.make_empty(b, rest, span)?,
                false => self.node(NodeKind::Zero, b, span),
            };
            self.t.nodes[n].hidden = true;
            out.push(n);
        }
        for (f, t) in fields {
            out.push(self.field_default(ty, f, t, rest, span)?);
        }
        let parts = self.refs(&out);
        Ok(self.node(NodeKind::Make(parts), ty, span))
    }
    /// What a field gets that nobody gives a value, in a struct that is made as a whole.
    ///
    /// Only the declaration counts, which does not know the arguments of the struct.
    /// So a field `T value;` is zero, unless a constraint promises a value.
    /// Then it has what the argument gives for that promise, which can be something else than what its own variables start with.
    pub(crate) fn field_default(
        &mut self,
        owner: TermId,
        field: Sym,
        ty: TermId,
        rest: &mut Rest,
        span: Span,
    ) -> Res<NodeId> {
        let Some((_, args)) = self.w.head(owner) else {
            return Ok(self.error_node(span));
        };
        let is_given = self.w.decl(field).init.is_some()
            || !self.has_only_numbers(ty)
                && self.is_given_by_struct(field)?
                && self.w.start_function(field)?.is_some();
        if is_given {
            if self.is_open_field(field, ty)? {
                self.warn_about_zeros(field, ty, rest, span);
            }
            return self.own_value(field, args, ty, span);
        }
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
        let declared = self.w.type_of(field)?;
        if self.is_abstract(declared)
            && !self.has_only_numbers(ty)
            && self.w.start_function(field)?.is_some()
        {
            return self.own_value(field, args, ty, span);
        }
        let is_open = declared != ty && !matches!(self.parts(declared)?, Parts::Fields(..));
        match is_open {
            true => self.left_out(declared, Some((field, args)), rest, at),
            false => {
                let n = self.make_part(ty, rest, at)?;
                self.t.nodes[n].hidden = true;
                Ok(n)
            }
        }
    }
    /// Whether a field without a value starts with zeros only because its declaration does not know the argument of the struct.
    fn is_open_field(&mut self, field: Sym, ty: TermId) -> Res<bool> {
        if self.quiet || self.w.decl(field).init.is_some() || !self.is_more_than_zero(ty)? {
            return Ok(false);
        }
        let mut declared = self.w.type_of(field)?;
        while let Some((e, _)) = self.w.as_array(declared) {
            declared = e;
        }
        // A constraint can promise a constructor, which then runs.
        let mut fx = Fx::for_decl(self.w, field)?;
        Ok(fx.is_abstract(declared) && !fx.has_empty_ctor(declared)?)
    }
    /// The value that the declaration of a field gives it.
    fn own_value(&mut self, field: Sym, args: ListId, ty: TermId, span: Span) -> Res<NodeId> {
        // A constructor needs no function around its call, unless only the declaration can see it or knows less about the type.
        if self.w.decl(field).init.is_none()
            && self.w.type_of(field)? == ty
            && !self.is_zeroed_beside_ctors(ty)?
            && self.has_empty_ctor(ty)?
            && let Some(n) = self.try_construct(ty, &[], span)?
        {
            self.t.nodes[n].hidden = true;
            return Ok(n);
        }
        let func = self.w.terms.add(Term::Ref { sym: field, args });
        Ok(self.node(NodeKind::DefaultArg { func, index: 0 }, ty, span))
    }

    /// What a part gets that a list leaves out.
    ///
    /// The type can be that of a field in a generic struct, which then comes with the arguments of the struct.
    pub(crate) fn left_out(
        &mut self,
        ty: TermId,
        within: Option<(Sym, ListId)>,
        rest: &mut Rest,
        span: Span,
    ) -> Res<NodeId> {
        let n = self.leave_out(ty, within, rest, span)?;
        self.t.nodes[n].hidden = true;
        Ok(n)
    }
    fn leave_out(
        &mut self,
        ty: TermId,
        within: Option<(Sym, ListId)>,
        rest: &mut Rest,
        span: Span,
    ) -> Res<NodeId> {
        let whole = match within {
            Some((_, args)) => self.w.fill(ty, args)?,
            None => ty,
        };
        if let Term::Norm { ty: inner, .. } = self.w.terms.get(ty) {
            let n = self.leave_out(inner, within, rest, span)?;
            return Ok(self.place_as(n, whole));
        }
        if self.is_too_much(1, rest, span) {
            return Ok(self.error_node(span));
        }
        let is_missing = !self.quiet && self.w.has_classes && self.needs_reference(whole)?;
        if !is_missing && !self.is_more_than_zero(whole)? {
            return Ok(self.node(NodeKind::Zero, whole, span));
        }
        if self.is_abstract(ty) {
            if let Some((field, _)) = within {
                self.warn_about_zeros(field, whole, rest, span);
            }
            return Ok(self.node(NodeKind::Zero, whole, span));
        }
        if let Some((elem, _)) = self.w.as_array(ty) {
            let before = rest.extra;
            let each = self.leave_out(elem, within, rest, span)?;
            let kind = match self.t.nodes[each].kind {
                NodeKind::Error => return Ok(each),
                NodeKind::Zero => NodeKind::Zero,
                _ => self.repeated(each, whole, rest.extra - before, rest, span)?,
            };
            return Ok(self.node(kind, whole, span));
        }
        let mut out = List::new();
        match (self.parts(ty)?, self.w.head(ty)) {
            (Parts::Items(types), _) => {
                for t in types {
                    out.push(self.leave_out(t, within, rest, span)?);
                }
            }
            (Parts::Fields(base, fields), Some((sym, _))) if !self.w.is_library(sym) => {
                if self.has_empty_ctor(whole)? {
                    self.warn_about_ctor(whole, rest, span);
                }
                if let Some(b) = base {
                    out.push(self.leave_out(b, within, rest, span)?);
                }
                for (f, _) in fields {
                    out.push(self.left_out_field(ty, f, within, rest, span)?);
                }
            }
            _ => return self.make_empty(whole, rest, span),
        }
        if out.iter().any(|&n| self.is_error(n)) {
            return Ok(self.error_node(span));
        }
        let is_zero = |&n: &NodeId| matches!(self.t.nodes[n].kind, NodeKind::Zero);
        if out.iter().all(is_zero) {
            return Ok(self.node(NodeKind::Zero, whole, span));
        }
        let parts = self.refs(&out);
        Ok(self.node(NodeKind::Make(parts), whole, span))
    }
    /// An array whose elements are all made in the same way, each from this many parts.
    fn repeated(
        &mut self,
        each: NodeId,
        array: TermId,
        parts: i64,
        rest: &mut Rest,
        span: Span,
    ) -> Res<NodeKind> {
        let len = self
            .w
            .as_array(array)
            .and_then(|a| self.w.terms.as_int(a.1));
        let Some(n) = len.filter(|&n| n > 0) else {
            return Ok(NodeKind::Fill(each));
        };
        let more = parts.saturating_mul(n - 1);
        // A loop would use the array before all of it is there, which no array of references allows.
        let has_reference = self.w.has_classes && self.w.holds_reference(array)?;
        if parts.saturating_add(more) > MAX_LISTED && !has_reference {
            return Ok(NodeKind::Fill(each));
        }
        if self.is_too_much(more, rest, span) {
            return Ok(NodeKind::Error);
        }
        let all: List<NodeId> = (0..n).map(|_| each).collect();
        Ok(NodeKind::Make(self.refs(&all)))
    }
    /// What a field gets in a struct that a list leaves out, or in one that a list begins without braces.
    pub(crate) fn left_out_field(
        &mut self,
        owner: TermId,
        field: Sym,
        within: Option<(Sym, ListId)>,
        rest: &mut Rest,
        span: Span,
    ) -> Res<NodeId> {
        let Some((_, args)) = self.w.head(owner) else {
            return Ok(self.error_node(span));
        };
        let declared = self.w.type_of(field)?;
        let ty = self.w.fill(declared, args)?;
        let (whole, all) = match within {
            Some((_, outer)) => (self.w.fill(ty, outer)?, self.w.fill_list(args, outer)?),
            None => (ty, args),
        };
        // The bits of a field without a value are zero.
        let has_value = self.w.decl(field).init.is_some()
            || !self.has_only_numbers(whole)
                && !self.w.is_shared_by_bits(field)
                && self.w.start_function(field)?.is_some();
        if has_value {
            if self.is_open_field(field, whole)? {
                self.warn_about_zeros(field, whole, rest, span);
            }
            return self.own_value(field, all, whole, span);
        }
        if !self.quiet && self.w.has_classes && self.needs_reference(whole)? {
            return self.missing_field(owner, field, span);
        }
        self.leave_out(ty, within, rest, span)
    }
    /// Warns that a constructor does not run, although every variable of the type starts with it.
    fn warn_about_ctor(&mut self, ty: TermId, rest: &mut Rest, span: Span) {
        if self.quiet || rest.is_told {
            return;
        }
        rest.is_told = true;
        let t = self.show(ty);
        let what =
            text!("the constructor of '{t}' does not run for the values that are left out here");
        let help = "write '{}' for each of them, or set them one by one";
        self.report(Diag::new(Severity::Warning, NOT_AS_DECLARED, span, what).help(help));
    }
    /// Warns that a field starts with zeros, although every variable of its type starts with something else.
    fn warn_about_zeros(&mut self, field: Sym, ty: TermId, rest: &mut Rest, span: Span) {
        if self.quiet || rest.is_told {
            return;
        }
        rest.is_told = true;
        let (name, t) = (text!("{}", self.w.sym_name(field)), self.show(ty));
        let what = text!("'{name}' starts with zeros here, not with what '{t}' says");
        let help = text!("give '{name}' a value here, where its type is known, such as '{{}}'");
        let d = Diag::new(Severity::Warning, NOT_AS_DECLARED, span, what).help(help);
        let why =
            "its declaration leaves the type open, so nothing is known there about its values";
        self.report(d.note(self.w.syms[field].span, why));
    }

    /// What a variable without an initial value starts with. `None` leaves it undefined.
    pub(crate) fn implicit_value(&mut self, ty: TermId, span: Span) -> Res<Option<NodeId>> {
        self.start_value(ty, self.asks_for_zeros(), span)
    }
    /// `is_zeroed` says that something else than the type asks for a value.
    pub(crate) fn start_value(
        &mut self,
        ty: TermId,
        is_zeroed: bool,
        span: Span,
    ) -> Res<Option<NodeId>> {
        if self.w.terms.has_error(ty) {
            return Ok(None);
        }
        // An interface can ask for a constructor too, which then belongs to a type that is not known yet.
        if !is_zeroed && self.w.head(ty).is_none() && !self.is_abstract(ty) {
            return Ok(None);
        }
        if is_zeroed && self.is_zeroed_beside_ctors(ty)? {
            return self.zeroed_value(ty, span);
        }
        if let Some(n) = self.call_empty_ctor(ty, 30622, span)? {
            return Ok(Some(n));
        }
        if is_zeroed {
            return self.zeroed_value(ty, span);
        }
        match self.is_promised(ty)? {
            true => self.default_value(ty, span).map(Some),
            false => Ok(None),
        }
    }
    /// Whether the program asks for zeros, and the constructors that a struct has do not run for that.
    fn is_zeroed_beside_ctors(&mut self, ty: TermId) -> Res<bool> {
        Ok(self.asks_for_zeros() && self.has_ctors_beside(ty)?)
    }
    /// What a variable starts with that needs a value, whatever its type says. `None` when the type has nothing that can be zero, as a texture.
    ///
    /// Upstream makes such a value only as a whole.
    /// When one field cannot say how it starts, because its type has a constructor that needs arguments, all of them start with zeros.
    fn zeroed_value(&mut self, ty: TermId, span: Span) -> Res<Option<NodeId>> {
        if !self.quiet
            && !self.has_ctors_beside(ty)?
            && let Some(ctor) = self.hidden_empty_ctor(ty)?
        {
            self.not_visible(ctor, self.token_of(span));
            return Ok(Some(self.error_node(span)));
        }
        let is_object = matches!(self.w.terms.get(ty), Term::Dyn(_));
        let is_reference = self.w.has_classes && self.needs_reference(ty)?;
        if is_object || is_reference || !self.w.storage(ty)?.has_data || self.w.is_endless(ty)? {
            return Ok(None);
        }
        match self.part_starts_itself(ty)? {
            true => self.make_part(ty, &mut Rest::default(), span).map(Some),
            false => Ok(Some(self.node(NodeKind::Zero, ty, span))),
        }
    }
    /// Whether something says what the base of a struct starts with.
    pub(crate) fn starts_itself(&mut self, ty: TermId) -> Res<bool> {
        Ok(self.has_empty_ctor(ty)? || self.part_starts_itself(ty)?)
    }
    /// Whether everything in a type says what a part of it starts with that nobody gives.
    fn part_starts_itself(&mut self, ty: TermId) -> Res<bool> {
        if self.is_plain(ty)?
            || self.is_promised(ty)?
            || !self.has_ctors_beside(ty)? && self.has_empty_ctor(ty)?
        {
            return Ok(true);
        }
        let Parts::Fields(base, fields) = self.parts(ty)? else {
            return Ok(false);
        };
        // A base with constructors takes away the way to make the struct from its fields.
        if self.declares_ctor(ty)? || base.is_some() && self.given_beside(ty)?.is_none() {
            return Ok(false);
        }
        let access = self.access_to(ty);
        let mut open = List::new();
        if let Some(b) = base
            && !self.is_skipped_base(b)?
        {
            open.push(b);
        }
        for (f, _) in fields {
            let is_needed = self.w.decl(f).init.is_none() && self.w.access_of(f) >= access;
            // The declaration does not know the arguments of the struct.
            let declared = self.w.type_of(f)?;
            if is_needed && !self.is_abstract(declared) {
                open.push(declared);
            }
        }
        self.all(&open, Fx::part_starts_itself)
    }
}

impl World {
    /// Warns about a variable of a group that does not start as its type says, when no function sets all of it. `parts` are the fields that some function can set.
    ///
    /// The threads would all make the value when they begin, and so undo what another one has written already.
    pub fn check_shared_start(&mut self, s: Sym, parts: &Set<u32>) -> Res<()> {
        if !self.has(s, flag::SHARED) || self.decl(s).init.is_some() {
            return Ok(());
        }
        let ty = self.type_of(s)?;
        let span = self.syms[s].span;
        let mut fx = Fx::for_decl(self, s)?;
        fx.quiet = true;
        if fx.start_value(ty, false, span)?.is_none() {
            return Ok(());
        }
        if let Parts::Fields(base, fields) = fx.parts(ty)?
            && parts.len() == fields.len() + usize::from(base.is_some())
        {
            return Ok(());
        }
        let (name, t) = (self.sym_name(s), self.show(ty));
        let what = text!(
            "'{name}' does not start as '{t}' says, because the threads of a group share the variable"
        );
        let help = text!(
            "let one thread set all of '{name}', and let the others wait for it with 'GroupMemoryBarrierWithGroupSync()'"
        );
        let d = Diag::new(Severity::Warning, NOT_AS_DECLARED, span, what);
        self.diags.push(d.help(help));
        Ok(())
    }
    /// Warns about a base that nothing sets in a struct which promises that its variables start with a value.
    pub(crate) fn check_promise(&mut self, s: Sym) -> Res<()> {
        let Some(part) = self.struct_base(s)? else {
            return Ok(());
        };
        let (ty, base) = (self.this_type(s)?, self.type_of(part)?);
        let mut fx = Fx::for_decl(self, s)?;
        if !fx.is_promised(ty)? || fx.starts_itself(base)? {
            return Ok(());
        }
        let (t, b) = (fx.show(ty), fx.show(base));
        let what =
            text!("nothing sets the fields of '{b}' in a '{t}' that is made without arguments");
        let help = text!("give '{t}' a constructor '__init()' that sets them, or give '{b}' one");
        let at = self.syms[part].span;
        self.diags.push(Diag::warning(41020, at, what).help(help));
        Ok(())
    }
}
