//! Structs that get constructors only from extensions.
//!
//! A struct that declares no constructor itself takes a value for each field, and an extension somewhere else must not take that away from the code that uses it.
//! Both ways stand next to each other then, and the arguments decide.

use crate::check::Fx;
use crate::convert::Site;
use crate::init::{Asked, Given};
use crate::tree::NodeId;
use crate::world::*;
use slag_ir::TermId;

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
    /// What the fields of a struct take, if they fit the arguments better than the constructors that extensions give it.
    pub(crate) fn fields_before_ctors(
        &mut self,
        ty: TermId,
        args: &[NodeId],
    ) -> Res<Option<Given>> {
        let Some((s, _)) = self.w.head(ty) else {
            return Ok(None);
        };
        if args.is_empty()
            || self.w.kind(s) != Kind::Struct
            || self.w.has(s, flag::LIBRARY)
            || !self.has_own_ctor(ty)?
            || self.declares_ctor(ty)?
            || self.field_in_the_way(ty)?.is_some()
        {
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
        // Where both fit equally well, the extension has the last word, unless it only fits because it takes any type.
        let is_better = match self.cost_of_ctor(ty, args)? {
            Some((other, is_generic)) => cost < other || cost == other && is_generic,
            None => true,
        };
        Ok(is_better.then_some(given))
    }
}
