//! How many bytes a session holds in what it knows.

use crate::knowledge::Knowledge;
use crate::notes::Notes;
use crate::tree::Checked;
use crate::uses::{Use, What};
use crate::world::*;
use slag_base::{Holder, List, bytes_in};
use slag_ir::Need;

impl World {
    /// Ends the work when a limit is reached. Whoever makes something has `open` bytes of it so far, because a single function can be as long as its file.
    ///
    /// This never pauses. Whoever asked would begin again in the next call, and what it has left behind until now would be there twice.
    pub fn check(&mut self, open: impl FnOnce() -> usize) -> Res<()> {
        if self.meter.is_due() {
            let [sources, (who, bytes)] = self.held();
            self.meter.hold(&[sources, (who, bytes + open())]);
        }
        self.meter.check()
    }
    /// Who has how many bytes here.
    pub fn held(&self) -> [(Holder, usize); 2] {
        let texts = self.names.bytes() + self.sources.bytes();
        [
            (Holder::Sources, texts),
            (Holder::World, self.bytes() - texts),
        ]
    }
    /// The bytes in all tables.
    ///
    /// Every field has to be named here, because in a table that is forgotten a program could take any amount of memory.
    pub fn bytes(&self) -> usize {
        let World {
            // Tables, with what their elements own.
            names,
            sources,
            terms,
            diags,
            settled,
            units,
            modules,
            children,
            named,
            usings,
            opened,
            generics_table,
            sig_table,
            facets,
            open_facets,
            around,
            hidden,
            lambda_bodies,
            knowledge,
            variants,
            offers,
            extensions,
            uses,
            read_ahead,
            need_table,
            packed,
            drafts,
            kept,
            links,
            overlooked,
            notes,
            // Tables whose elements own nothing.
            disputed,
            taken,
            syms,
            magic,
            roles,
            semantics,
            ops,
            stopped,
            asked,
            circles,
            followed,
            builtin,
            generics,
            inner,
            filling,
            sigs,
            types,
            values,
            elements,
            nesting,
            storages,
            unread_claims,
            failed_claims,
            norms,
            bare,
            claims,
            comparisons,
            inside,
            syms_inside,
            blocks_inside,
            first_runs,
            roots,
            never_set,
            left_out,
            lambdas,
            lambda_numbers,
            filled,
            callers,
            filled_packs,
            answers,
            made,
            firsts,
            value_functions,
            derived,
            given,
            through,
            needy,
            customs,
            new_extensions,
            needs,
            fulfilled,
            given_by_ref,
            hidden_changes,
            bits,
            // No tables.
            meter: _,
            searched: _,
            known: _,
            depth: _,
            waiting: _,
            is_left_open: _,
            has_too_many_bases: _,
            partial_reads: _,
            open_claims: _,
            open_answers: _,
            news: _,
            failed_inside: _,
            equal_constraints: _,
            reading: _,
            looking: _,
            in_use: _,
            has_classes: _,
            is_linked: _,
            unsorted: _,
            checking: _,
            attrs: _,
            ignores_needs: _,
            evaluates_both: _,
            packing: _,
        } = self;
        let with_lists = [
            names.bytes(),
            sources.bytes(),
            terms.bytes(),
            diags.bytes(),
            settled.bytes(),
            units.bytes() + sum(units.iter().map(|(_, u)| u.bytes())),
            modules.bytes() + sum(modules.iter().map(|(_, m)| m.bytes())),
            children.bytes() + bytes_in(children.values()),
            named.bytes() + bytes_in(named.values()),
            usings.bytes() + bytes_in(usings.values()),
            opened.bytes() + bytes_in(opened.values().flatten()),
            generics_table.bytes() + bytes_in(generics_table.iter().map(|(_, g)| &g.params)),
            sig_table.bytes() + bytes_in(sig_table.iter().map(|(_, s)| &s.params)),
            facets.bytes() + bytes_in(facets.values().map(|f| &*f.list)),
            open_facets.bytes() + bytes_in(open_facets.iter().map(|f| &f.facets)),
            around.bytes() + bytes_in(around.values()),
            hidden.bytes() + bytes_in(hidden.values()),
            lambda_bodies.bytes() + sum(lambda_bodies.values().map(Checked::bytes)),
            knowledge.bytes() + sum(knowledge.values().map(Knowledge::bytes)),
            variants.bytes() + sum(variants.values().flatten().map(|v| v.bytes())),
            offers.bytes() + bytes_in(offers.values()),
            extensions.bytes() + bytes_in(extensions.values()),
            uses.bytes() + sum(uses.values().map(|l| of_uses(l))),
            read_ahead.bytes() + sum(read_ahead.values().flatten().map(Checked::bytes)),
            need_table.bytes() + sum(need_table.iter().map(Need::bytes)),
            packed.bytes() + bytes_in(packed.values()),
            drafts.facets.bytes() + bytes_in(drafts.facets.values().map(|l| &**l)),
            kept.bytes(),
            links.bytes(),
            overlooked.bytes(),
            notes.as_ref().map_or(0, Notes::bytes),
        ];
        let flat = [
            disputed.bytes(),
            taken.bytes(),
            syms.bytes(),
            magic.bytes(),
            roles.bytes(),
            semantics.bytes(),
            ops.bytes(),
            stopped.bytes(),
            asked.bytes(),
            circles.bytes(),
            followed.bytes(),
            builtin.bytes(),
            generics.bytes(),
            inner.bytes(),
            filling.bytes(),
            sigs.bytes(),
            types.bytes(),
            values.bytes(),
            elements.bytes(),
            nesting.bytes(),
            storages.bytes(),
            unread_claims.bytes(),
            failed_claims.bytes(),
            norms.bytes(),
            bare.bytes(),
            claims.bytes(),
            comparisons.bytes(),
            inside.bytes(),
            syms_inside.bytes(),
            blocks_inside.bytes(),
            first_runs.bytes(),
            roots.bytes(),
            never_set.bytes(),
            left_out.bytes(),
            lambdas.bytes(),
            lambda_numbers.bytes(),
            filled.bytes(),
            callers.bytes(),
            filled_packs.bytes(),
            answers.bytes(),
            made.bytes(),
            firsts.bytes(),
            value_functions.bytes(),
            derived.bytes(),
            given.bytes(),
            through.bytes(),
            needy.bytes(),
            customs.bytes(),
            new_extensions.bytes(),
            needs.bytes(),
            fulfilled.bytes(),
            given_by_ref.bytes(),
            hidden_changes.bytes(),
            bits.bytes(),
        ];
        sum(with_lists) + sum(flat)
    }
}

fn sum(parts: impl IntoIterator<Item = usize>) -> usize {
    parts.into_iter().sum()
}

/// A choice between targets has the uses of every case in it.
fn of_uses(uses: &List<Use>) -> usize {
    let inside = uses.iter().map(|u| match &u.what {
        What::Choice(c) => {
            c.labels.bytes() + c.bodies.bytes() + sum(c.bodies.iter().map(|(_, l)| of_uses(l)))
        }
        _ => 0,
    });
    uses.bytes() + sum(inside)
}

impl Unit {
    fn bytes(&self) -> usize {
        self.ast.bytes() + self.tokens.bytes()
    }
}

impl Module {
    fn bytes(&self) -> usize {
        self.imports.bytes() + self.exports.bytes()
    }
}

impl Notes {
    fn bytes(&self) -> usize {
        let calls = self.calls.bytes() + bytes_in(self.calls.iter().map(|c| &c.given));
        let choices = self.choices.bytes() + bytes_in(self.choices.iter().map(|c| &c.given));
        let offer = self.offer.as_ref().map_or(0, |o| o.items.bytes());
        self.names.bytes() + calls + choices + self.inferred.bytes() + self.lets.bytes() + offer
    }
}
