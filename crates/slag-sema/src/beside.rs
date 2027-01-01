//! Structs that declare no constructor themselves, or only generic ones.
//!
//! Such a struct takes a value for each field, and an extension somewhere else must not take that away from the code that uses it.
//! All ways stand next to each other then, and the arguments decide.
//!
//! Upstream chooses among the constructors that are written and one that it writes itself, with a parameter for each field.
//! So its choice depends on what the parameters of that one start with, and [`Fx::asked_values`] is the only place that knows it.
//! slag makes more structs from their fields than upstream, which refuses some that no constructor fits.
//! Whether slag can do that says nothing about the choice, so the two must not share an answer: a constructor would run in only one of the compilers.

use crate::access::Access;
use crate::check::Fx;
use crate::convert::Site;
use crate::init::{Asked, CONSTANT, Given, Parts, Rest};
use crate::tree::{Cand, NodeId, NodeKind};
use crate::world::*;
use slag_base::{List, Set, Span};
use slag_ir::{Sym, Term, TermId};

/// What comes before the other ways to make a struct.
pub(crate) enum First {
    /// A value for each field.
    Fields(Given),
    /// One of these constructors.
    Ctors(List<Cand>),
}

impl Fx<'_> {
    /// Whether a struct says itself how its values are made.
    ///
    /// Like upstream, generic constructors do not count.
    pub(crate) fn declares_ctor(&mut self, ty: TermId) -> Res<bool> {
        let Some((s, _)) = self.w.head(ty) else {
            return Ok(false);
        };
        if self.w.kind(s) == Kind::Enum {
            return Ok(false);
        }
        if let Some(&known) = self.known_parts.get(&(Asked::Own, ty)) {
            return Ok(known);
        }
        let mut own = self.w.children_of(s).iter().copied();
        let found = own.any(|c| {
            self.w.kind(c) == Kind::Ctor && !self.w.has(c, flag::MADE | flag::HAS_GENERICS)
        });
        self.known_parts.insert((Asked::Own, ty), found);
        Ok(found)
    }
    /// Whether a struct has constructors, but still takes a value for each field.
    ///
    /// As a part of another value that nobody gives, it is made from its fields, except where [`Self::takes_ctor_as_part`] says something else.
    /// Like upstream, nothing else looks for the constructors there.
    pub(crate) fn has_ctors_beside(&mut self, ty: TermId) -> Res<bool> {
        let Some((s, _)) = self.w.head(ty) else {
            return Ok(false);
        };
        Ok(self.w.kind(s) == Kind::Struct
            && !self.w.has(s, flag::LIBRARY)
            && self.has_own_ctor(ty)?
            && !self.declares_ctor(ty)?)
    }
    /// Which ways to make a struct come before the others for these arguments. `None` when its constructors are all that counts.
    ///
    /// What fits better comes first.
    /// Where everything fits equally well, an extension of the struct comes before the fields, and they come before what is left.
    /// That is a generic constructor that the struct declares, and one that an extension gives to all types.
    /// The first of these comes before the extension when there are no fields between them, so what the fields beat must not take part any more.
    pub(crate) fn first_way(&mut self, ty: TermId, args: &[NodeId]) -> Res<Option<First>> {
        if !self.has_ctors_beside(ty)? || self.field_in_the_way(ty)?.is_some() {
            return Ok(None);
        }
        let Some(given) = self.given_beside(ty)? else {
            return Ok(None);
        };
        if args.len() < given.least || args.len() > given.types.len() {
            return Ok(None);
        }
        let mut cost = 0u32;
        for (&n, &t) in args.iter().zip(given.types.iter()) {
            match self.cost_of(n, t, Site::Argument)? {
                Some(c) => cost = cost.saturating_add(c),
                None => return Ok(None),
            }
        }
        let fitting = self.costs_of_ctors(ty, args)?;
        if fitting.is_empty() {
            return Ok(Some(First::Fields(given)));
        }
        let asked = self.asked_values(ty, &given)?;
        if asked.is_none_or(|n| args.len() < n) {
            return Ok(None);
        }
        let is_first =
            |c: &Cand| !c.free && self.w.kind(self.w.syms[c.sym].parent) == Kind::Extension;
        let (first, last): (List<_>, List<_>) = fitting.into_iter().partition(|(c, _)| is_first(c));
        let least = |some: &[(Cand, u32)]| some.iter().map(|&(_, cost)| cost).min();
        let (first_cost, last_cost) = (least(&first), least(&last));
        if last_cost.is_some_and(|c| c < cost) {
            return Ok(None);
        }
        Ok(match first_cost {
            Some(c) if c <= cost => Some(First::Ctors(first.into_iter().map(|(c, _)| c).collect())),
            _ => Some(First::Fields(given)),
        })
    }
    /// Makes a struct in the way that comes before the others. `None` when its constructors are all that counts.
    ///
    /// Without arguments, a promise of the struct itself comes first.
    pub(crate) fn construct_first(
        &mut self,
        ty: TermId,
        args: &[NodeId],
        span: Span,
    ) -> Res<Option<NodeId>> {
        if args.is_empty() && self.is_promised(ty)? {
            return self.default_value(ty, span).map(Some);
        }
        match self.first_way(ty, args)? {
            Some(First::Fields(given)) => self.set_fields(ty, &given, args, span).map(Some),
            Some(First::Ctors(cands)) => self.choose(Some(ty), cands, args, span, span).map(Some),
            None => Ok(None),
        }
    }
    /// Makes the base of a struct from the values for its fields.
    ///
    /// Upstream makes it by a call with a value for each of them, and there the constructors of extensions come first, too.
    pub(crate) fn base_with_fields(
        &mut self,
        ty: TermId,
        access: Access,
        values: &mut dyn Iterator<Item = NodeId>,
        rest: &mut Rest,
        span: Span,
    ) -> Res<NodeId> {
        if !self.has_ctors_beside(ty)? {
            return self.with_fields(ty, access, values, rest, span);
        }
        let mut args = List::new();
        self.add_values(ty, access, values, rest, span, &mut args)?;
        match self.first_way(ty, &args)? {
            Some(First::Ctors(cands)) => self.resolve(cands, &args, span, span),
            _ => self.with_fields(ty, access, &mut args.into_iter(), rest, span),
        }
    }
    /// Whether a struct that inherits from this one always makes it with a constructor, whatever its fields get.
    pub(crate) fn is_base_from_ctor(&mut self, ty: TermId) -> Res<bool> {
        if !self.has_ctors_beside(ty)? {
            return Ok(false);
        }
        let Some(given) = self.given_beside(ty)? else {
            return Ok(false);
        };
        // The values have the types of the fields already, so nothing else about them matters.
        let values = given.types.iter();
        let args: List<NodeId> = values
            .map(|&t| self.node(NodeKind::Zero, t, Span::NONE))
            .collect();
        Ok(matches!(self.first_way(ty, &args)?, Some(First::Ctors(_))))
    }

    /// How many values the constructor asks for that upstream writes for a struct. `None` when it writes none.
    ///
    /// A parameter can be left out when it starts with something, and so do all behind it.
    /// `given` has the fields that get a parameter.
    fn asked_values(&mut self, ty: TermId, given: &Given) -> Res<Option<usize>> {
        if self.or_base_says_how(ty)? {
            return Ok(None);
        }
        for (i, &f) in given.fields.iter().enumerate().rev() {
            if !self.starts_alone(f)? {
                return Ok(Some(i + 1));
            }
        }
        // One that would do nothing at all does not stay.
        let has_work = !given.fields.is_empty() || self.sets_hidden_fields(ty)?;
        Ok(has_work.then_some(0))
    }
    /// Whether upstream writes no constructor for a struct, although it says nothing itself about how it is made.
    ///
    /// Then a call and a variable take a generic constructor or that of an extension, but a list never looks for one.
    pub(crate) fn has_no_way(&mut self, ty: TermId) -> Res<bool> {
        if !self.has_ctors_beside(ty)? || self.or_base_says_how(ty)? {
            return Ok(false);
        }
        Ok(match self.given_beside(ty)? {
            Some(given) => self.asked_values(ty, &given)?.is_none(),
            None => false,
        })
    }
    /// Whether a part that nobody gives runs a constructor of its struct, although the struct does not declare it as its own.
    ///
    /// Upstream makes such a part from an empty list, which chooses among all constructors when the one from the fields asks for values.
    pub(crate) fn takes_ctor_as_part(&mut self, ty: TermId) -> Res<bool> {
        if !self.has_ctors_beside(ty)? || !self.is_like_c(ty)? {
            return Ok(false);
        }
        Ok(match self.given_beside(ty)? {
            Some(given) => self.asked_values(ty, &given)?.is_some_and(|n| n > 0),
            None => false,
        })
    }
    /// Whether a struct declares how it is made. A promise that it needs no arguments counts like a constructor.
    fn says_how(&mut self, ty: TermId) -> Res<bool> {
        Ok(self.declares_ctor(ty)? || self.promises(ty)?)
    }
    /// The base of the base does not count, as in upstream.
    fn or_base_says_how(&mut self, ty: TermId) -> Res<bool> {
        let base = self.base_struct(ty)?;
        Ok(self.says_how(ty)? || base.map_or(Ok(false), |b| self.says_how(b))?)
    }
    /// Whether a struct sets a field that nobody can give, because its declaration has a value.
    fn sets_hidden_fields(&mut self, ty: TermId) -> Res<bool> {
        let Parts::Fields(base, fields) = self.parts(ty)? else {
            return Ok(false);
        };
        let is_zeroed = self.asks_for_zeros();
        if fields.iter().any(|&(f, _)| {
            let has_value = is_zeroed || self.w.decl(f).init.is_some();
            self.w.is_shared_by_bits(f) || has_value && !self.w.has(f, CONSTANT)
        }) {
            return Ok(true);
        }
        match base {
            Some(b) => {
                let given = self.given_beside(b)?;
                Ok(given.is_some_and(|g| !g.fields.is_empty()) || self.sets_hidden_fields(b)?)
            }
            None => Ok(false),
        }
    }
    /// Whether upstream knows a value for the parameter of a field.
    pub(crate) fn starts_alone(&mut self, field: Sym) -> Res<bool> {
        if self.w.decl(field).init.is_some() {
            return Ok(true);
        }
        // The declaration knows nothing about the arguments of the struct around it.
        let declared = self.w.type_of(field)?;
        // Upstream finds the attribute only where the type is generic.
        let is_unique = self.w.head(declared).is_some_and(|(s, _)| {
            self.w.has(s, flag::HAS_GENERICS) && self.w.has_attr(s, self.w.attrs.unique)
        });
        Ok(!is_unique && self.is_made_alone(declared)?)
    }
    /// Whether upstream makes a value of a type where nobody gives one, other than by setting everything to zero.
    ///
    /// Generic constructors and those of extensions do not count, and neither does what slag would take instead.
    pub(crate) fn is_made_alone(&mut self, ty: TermId) -> Res<bool> {
        if let Some(&known) = self.known_parts.get(&(Asked::Alone, ty)) {
            return Ok(known);
        }
        let found = self.find_made_alone(ty)?;
        self.known_parts.insert((Asked::Alone, ty), found);
        Ok(found)
    }
    fn find_made_alone(&mut self, ty: TermId) -> Res<bool> {
        if self.is_like_c(ty)? {
            return Ok(true);
        }
        // Only a struct has constructors for upstream, whatever the library declares for other types.
        if self.w.is_class(ty) || matches!(self.parts(ty)?, Parts::Items(_)) {
            return Ok(false);
        }
        if self.promises(ty)? {
            return Ok(true);
        }
        if self.declares_ctor(ty)? {
            let owner = self.w.head(ty).map(|(s, _)| s);
            let ctors = self.members(ty, None, self.w.attrs.ctor)?;
            let own: List<Cand> = ctors
                .into_iter()
                .filter(|c| Some(self.w.syms[c.sym].parent) == owner)
                .filter(|c| !self.w.has(c.sym, flag::HAS_GENERICS))
                .collect();
            return self.any_without_args(&own);
        }
        Ok(match self.given_beside(ty)? {
            Some(given) => self.asked_values(ty, &given)? == Some(0),
            None => false,
        })
    }
    /// Whether a type and everything in it says no more about itself than in C, so that upstream makes it from an empty list.
    ///
    /// [`Self::is_plain`] also holds for types whose lists upstream refuses, and slag reads them.
    fn is_like_c(&mut self, ty: TermId) -> Res<bool> {
        if let Some(&known) = self.known_parts.get(&(Asked::LikeC, ty)) {
            return Ok(known);
        }
        let found = self.find_like_c(ty)?;
        self.known_parts.insert((Asked::LikeC, ty), found);
        Ok(found)
    }
    fn find_like_c(&mut self, ty: TermId) -> Res<bool> {
        // A static variable can have the type of the struct around it, so each type is looked at once.
        let mut seen = Set::new();
        let mut open = List::from([ty]);
        while let Some(t) = open.pop() {
            if !seen.insert(t) {
                continue;
            }
            self.w.meter.work(1);
            if self.has_only_numbers(t) || self.w.pointee(t).is_some() || self.is_abstract(t) {
                continue;
            }
            if let Some((elem, len)) = self.w.as_array(t) {
                if len == TermId::UNSIZED {
                    return Ok(false);
                }
                open.push(elem);
                continue;
            }
            let parts = self.parts(t)?;
            if let Parts::Items(types) = parts {
                open.extend(types);
                continue;
            }
            let is_object = matches!(self.w.terms.get(t), Term::Dyn(_)) && self.ast.version >= 2026;
            if is_object || self.w.is_class(t) || self.w.is_from_outside(t) || self.says_how(t)? {
                return Ok(false);
            }
            match parts {
                Parts::Fields(Some(_), _) => return Ok(false),
                Parts::Fields(None, fields) => {
                    let access = self.access_to(t);
                    let owner = self.w.head(t).map(|(s, _)| s);
                    let statics = owner.map(|s| List::from(self.w.children_of(s)));
                    let statics = statics.unwrap_or_default().into_iter();
                    let statics = statics.filter(|&v| self.w.kind(v) == Kind::Global);
                    let all: List<Sym> = fields.iter().map(|f| f.0).chain(statics).collect();
                    for v in all {
                        if self.w.access_of(v) != access {
                            return Ok(false);
                        }
                        open.push(self.w.type_of(v)?);
                    }
                }
                Parts::Items(_) | Parts::Same(..) | Parts::None => {}
            }
        }
        Ok(true)
    }
}
