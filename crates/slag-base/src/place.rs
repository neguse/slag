//! What code may ask about places when it does not know whether there are any.
//!
//! A module that was read from text says nothing about its source, and everything behind the front half has to work on it as on any other.
//! There, a place only says where a message points and which messages are one.
//! So the passes and the emitters neither compare places nor ask whether there is one.
//! They ask what is here.
//!
//! One rule holds for all of it: **what has no place is never the same as anything else.**
//! Then a message may come twice.
//! Those that say the same about several places become one, because nothing else tells them apart.

use crate::{Diag, Loc, Set, Span, Text};
use core::hash::Hash;

impl From<Loc> for Span {
    fn from(at: Loc) -> Span {
        Span::at(at, 1)
    }
}

impl Loc {
    /// The place, or the one of what is around it if it is not known.
    pub fn or(self, around: Span) -> Span {
        Span::from(self).or(around)
    }
    /// Two places in the order of the source.
    pub fn in_order(self, other: Loc) -> [Loc; 2] {
        [self.min(other), self.max(other)]
    }
}

impl Span {
    /// The place, or the one of what is around it if it is not known.
    pub fn or(self, around: Span) -> Span {
        if self.is_unknown() { around } else { self }
    }
    /// Whether both are known and the same.
    pub fn is_same(self, other: Span) -> bool {
        !self.is_unknown() && self == other
    }
    /// The place, if it is known and not the same as another one.
    pub fn apart_from(self, other: Span) -> Option<Span> {
        (!self.is_unknown() && self != other).then_some(self)
    }
    /// The first place that is known.
    pub fn first<T: Into<Span>>(places: impl IntoIterator<Item = T>) -> Option<Span> {
        let mut known = places.into_iter().map(T::into).filter(|s| !s.is_unknown());
        known.next()
    }
}

impl Diag {
    /// Adds what is to say about another place than the first one.
    /// Without such a place there is nothing to add.
    pub fn elsewhere(self, span: Span, text: impl Into<Text>) -> Diag {
        match span.apart_from(self.span()) {
            Some(span) => self.label(span, text),
            None => self,
        }
    }
    /// Gives the reason at the place where it is, which can be the first one.
    /// The first one also has it when nobody knows where it is.
    pub fn because(self, span: Span, text: impl Into<Text>) -> Diag {
        match span.apart_from(self.span()) {
            Some(span) => self.label(span, text),
            None => self.here(text),
        }
    }
}

/// Lets one mistake in the source give one message.
///
/// One place can stand for many things: a function has copies, and a declaration becomes several globals.
#[derive(Debug)]
pub struct OncePerPlace<K = ()>(Set<(Span, K)>);

impl<K: Hash + Eq> OncePerPlace<K> {
    pub fn new() -> Self {
        Self::default()
    }
    /// Whether nobody has asked this about the place before.
    /// `what` tells the messages apart that one place can get.
    ///
    /// The answer is always yes for what has no place.
    pub fn is_first(&mut self, at: impl Into<Span>, what: K) -> bool {
        let at = at.into();
        at.is_unknown() || self.0.insert((at, what))
    }
}

impl<K> Default for OncePerPlace<K> {
    fn default() -> Self {
        OncePerPlace(Set::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_has_no_place_is_never_the_same() {
        let (a, b) = (Loc(3), Loc(8));
        let mut once = OncePerPlace::new();
        assert!(once.is_first(a, 1) && once.is_first(b, 1) && once.is_first(a, 2));
        assert!(!once.is_first(a, 1));
        assert!(once.is_first(Loc::NONE, 1) && once.is_first(Loc::NONE, 1));
        assert!(Span::from(a).is_same(Span::at(a, 1)));
        assert!(!Span::from(a).is_same(b.into()));
        assert!(!Span::NONE.is_same(Span::NONE));
    }
    #[test]
    fn a_place_that_is_not_known_gives_way_to_others() {
        let (a, b) = (Span::at(Loc(3), 2), Span::at(Loc(8), 2));
        assert_eq!((a.or(b), Span::NONE.or(b)), (a, b));
        assert_eq!((Loc(3).or(b), Loc::NONE.or(b)), (Span::at(Loc(3), 1), b));
        assert_eq!(Span::first([Span::NONE, b, a]), Some(b));
        assert_eq!(Span::first([Loc::NONE]), None);
        assert_eq!(a.apart_from(b), Some(a));
        assert_eq!(a.apart_from(Span::NONE), Some(a));
        assert_eq!((a.apart_from(a), Span::NONE.apart_from(a)), (None, None));
    }
    #[test]
    fn a_message_shows_only_places_that_are_known() {
        let (a, b) = (Span::from(Loc(3)), Span::from(Loc(8)));
        let new = || Diag::error(1, a, "wrong");
        assert_eq!(new().elsewhere(b, "here").labels.len(), 2);
        assert_eq!(new().because(b, "here").labels.len(), 2);
        for other in [a, Span::NONE] {
            assert_eq!(new().elsewhere(other, "here"), new());
            assert_eq!(new().because(other, "here"), new().here("here"));
        }
    }
}
