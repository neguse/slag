//! Structs that declare no constructor themselves, or only generic ones.
//!
//! Such a struct takes a value for each field, and an extension somewhere else must not take that away from the code that uses it.
//! All ways stand next to each other then, and the arguments decide.

use crate::access::Access;
use crate::check::Fx;
use crate::convert::Site;
use crate::init::{Asked, Given, Rest};
use crate::tree::{Cand, NodeId, NodeKind};
use crate::world::*;
use slag_base::{List, Span};
use slag_ir::TermId;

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
    /// As a part of another value that nobody gives, it is always made from its fields.
    /// Like upstream, nothing looks for the constructors there.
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
}
