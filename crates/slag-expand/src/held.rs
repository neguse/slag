//! How many bytes a program holds while it is put together.

use crate::Expansion;
use slag_base::{Holder, bytes_in};
use slag_sema::{Links, Res, World};

impl Expansion {
    /// Called where a function of the program is complete. The next call goes on with the next one.
    pub(crate) fn cut(&self, w: &mut World) -> Res<()> {
        if w.meter.is_due() {
            self.weigh(w, 0);
        }
        w.meter.cut()
    }
    /// Counts everything, with the bytes of a function that is not complete yet.
    pub(crate) fn weigh(&self, w: &mut World, open: usize) {
        let (bodies, derivatives) = (self.bodies.bytes(), self.diff.bytes());
        let [sources, world] = w.held();
        w.meter.hold(&[
            (Holder::Program, self.bytes() - bodies - derivatives + open),
            (Holder::Bodies, bodies),
            (Holder::Derivatives, derivatives),
            sources,
            world,
        ]);
    }
    /// The bytes in all tables.
    ///
    /// Every field has to be named here, because in a table that is forgotten a program could take any amount of memory.
    pub fn bytes(&self) -> usize {
        let Expansion {
            // Tables, with what their elements own.
            program,
            links,
            module,
            bodies,
            diff,
            instances,
            waiting,
            dynamic,
            mapped,
            // Tables whose elements own nothing.
            types,
            structs,
            open_structs,
            optionals,
            refused,
            asked_by,
            silent,
            globals,
            late,
            without_packs,
            depths,
            starts,
            copies,
            exchanged,
            stage_dependent,
            without_return,
            demands,
            sites,
            uneven,
            disputed,
            assertions,
            // No tables.
            major: _,
            at: _,
            owner: _,
            has_unknown_function: _,
            has_bad_shape: _,
            is_too_high: _,
            is_too_long: _,
            left_out: _,
            has_singles: _,
            has_text_addresses: _,
            has_no_vectors: _,
            struct_depth: _,
            holder: _,
            is_for_host: _,
            has_begun: _,
            entries_done: _,
            exports_done: _,
            stage: _,
            current: _,
            uses_stage: _,
            uses_target: _,
        } = self;
        let keys = || instances.keys().chain(waiting.iter().map(|w| &w.1));
        let with_lists = [
            program.modules.bytes() + program.entries.bytes() + program.exports.bytes(),
            program.conformances.bytes() + program.texts.bytes(),
            links.as_ref().map_or(0, Links::bytes),
            module.bytes(),
            bodies.bytes(),
            diff.bytes(),
            instances.bytes() + waiting.bytes(),
            bytes_in(keys().map(|i| &i.spaces)) + bytes_in(keys().map(|i| &i.consts)),
            dynamic.bytes(),
            mapped.bytes() + bytes_in(mapped.iter().map(|m| m.given())),
        ];
        let flat = [
            types.bytes(),
            structs.bytes(),
            open_structs.bytes(),
            optionals.bytes(),
            refused.bytes(),
            asked_by.bytes(),
            silent.bytes(),
            globals.bytes(),
            late.bytes(),
            without_packs.bytes(),
            depths.bytes(),
            starts.bytes(),
            copies.bytes(),
            exchanged.bytes(),
            stage_dependent.bytes(),
            without_return.bytes(),
            demands.bytes(),
            sites.bytes(),
            uneven.bytes(),
            disputed.bytes(),
            assertions.bytes(),
        ];
        with_lists.into_iter().chain(flat).sum()
    }
}
