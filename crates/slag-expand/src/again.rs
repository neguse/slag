//! Calls through interfaces in functions that depend on the stage of the entry point.
//!
//! What depends on the stage has a copy for each one, and which functions do is decided when the expansion goes on to the next stage.
//! A type that is found after that can bring such a method into a function that all stages share already.
//! Then everything is done again with the types that are known now, until no new one comes late.

use crate::Expansion;
use crate::dynamic::{Dynamic, MAX_ROUNDS};
use slag_base::{List, Map, Set};
use slag_ir::*;
use slag_sema::{Res, World};

impl Dynamic {
    /// Remembers what is known when the first stage is left.
    pub(crate) fn note_types(&mut self) {
        let known = self.known_types().len();
        self.at_first_stage.get_or_insert(known);
    }
    /// Gives a stage the functions that depend on it. The next one needs its own.
    pub(crate) fn bind_to_stage(&mut self, stage: Stage, dependent: &Set<FuncId>) {
        let works = self.works.iter().map(|((work, old), &made)| {
            let is_new = old.is_none() && dependent.contains(&made.func);
            let stage = if is_new { Some(stage) } else { *old };
            ((work.clone(), stage), made)
        });
        self.works = works.collect::<Map<_, _>>();
    }
}

impl Expansion {
    /// Starts from the beginning when types came too late. Gives `false` when the program is complete.
    pub(crate) fn starts_again(&mut self) -> bool {
        let known = self.dynamic.known_types();
        let first = self.dynamic.at_first_stage;
        let is_late = self.uses_stage && first.is_some_and(|n| n != known.len());
        if !is_late || self.dynamic.rounds > MAX_ROUNDS {
            return false;
        }
        self.start_over(known);
        true
    }
    /// Forgets everything that has been made. `expected` is what has to be there from the beginning.
    pub(crate) fn start_over(&mut self, expected: List<(TermId, TermId, TermId)>) {
        let bodies = core::mem::take(&mut self.bodies);
        // The world has the links while this runs.
        *self = Expansion::new(self.program.clone(), bodies);
        self.dynamic.expected = expected;
    }
    /// Adds the types that an earlier attempt found.
    pub(crate) fn expected_members(&mut self, w: &mut World) -> Res<()> {
        for (interface, ty, proof) in self.dynamic.expected.clone() {
            self.add_member(w, interface, ty, proof)?;
        }
        Ok(())
    }
}
