//! How many bytes a session holds.
//!
//! Rust ends the process when an allocation fails, so a host that compiles the shaders of others needs a limit that comes before that.
//! Every table counts itself, and [`Meter`](slag_base::Meter) adds them up.

use crate::checked;
use crate::checking::Checking;
use crate::checks::Checks;
#[cfg(feature = "editor")]
use crate::editor;
use crate::load::Store;
use crate::{Code, Front, Job, Output, Runnable, Session};
use slag_base::{Diags, Holder, Names, Sources, Table, Text};
use slag_ir::Module;

impl Session {
    /// How many bytes the session holds now, counted as for [`Limits::bytes_per_session`](crate::Limits::bytes_per_session).
    ///
    /// A host that keeps a session for a long time can make a new one when this has become too much.
    /// While a request is on its way, its program and its outputs come on top, and they are gone when it ends. So a limit has to be larger than what this says then.
    pub fn bytes(&self) -> usize {
        let Session {
            store,
            checks,
            front,
            job,
            // These are around the others.
            library: _,
            #[cfg(feature = "editor")]
                look: _,
        } = self;
        let front = front.as_ref().map_or([0; 4], |f| f.held().map(|h| h.1));
        let job = job.as_ref().map_or(0, Job::bytes);
        store.bytes() + checks.bytes() + self.around() + sum(front) + job
    }
    /// What there is besides, which no request changes.
    pub(crate) fn around(&self) -> usize {
        let Session {
            store: _,
            checks: _,
            library,
            front: _,
            job: _,
            #[cfg(feature = "editor")]
            look,
        } = self;
        #[cfg(feature = "editor")]
        let look = look.as_ref().map_or(0, editor::Look::bytes);
        #[cfg(not(feature = "editor"))]
        let look = 0;
        library.bytes() + look
    }
}

impl Front {
    /// Who has how many bytes, without what belongs to a single request.
    fn held(&self) -> [(Holder, usize); 4] {
        let Front {
            // The host has given these, and has the same itself.
            reading: _,
            modules: _,
            warnings: _,
            world,
            loaded,
            main,
            bodies,
            checked: _,
            open,
            is_broken: _,
            has_holes: _,
            texts,
            messages,
            bases,
            trusts: _,
            is_checked: _,
            was_spent: _,
            unspent,
            found,
            has_rivals: _,
            around: _,
        } = self;
        let [sources, (who, known)] = world.held();
        let parts = [
            known,
            main.bytes(),
            open.as_ref().map_or(0, Checking::bytes),
            texts.bytes(),
            messages.bytes(),
            bases.bytes(),
            checked::bytes_of(found),
            unspent.as_ref().map_or(0, |(w, b)| w.bytes() + b.bytes()),
        ];
        [
            sources,
            (Holder::Files, loaded.bytes()),
            (who, sum(parts)),
            (Holder::Bodies, bodies.bytes()),
        ]
    }
    /// Counts everything, where something large has just been added.
    pub(crate) fn weigh(&mut self, store: &Store, checks: &Checks, job: &Job) {
        if !self.world.meter.has_size() {
            return;
        }
        let [sources, files, world, bodies] = self.held();
        let open = job.open.as_ref().map_or(0, |x| x.bytes());
        self.world.meter.hold(&[
            (Holder::Store, store.bytes() + checks.bytes() + self.around),
            sources,
            (Holder::File, 0),
            files,
            world,
            bodies,
            (Holder::Derivatives, 0),
            (Holder::Program, open),
            (Holder::Outputs, job.bytes() - open),
        ]);
    }
}

impl Job {
    fn bytes(&self) -> usize {
        let Job {
            // The host has given it, and has the same itself.
            request: _,
            goal: _,
            entries,
            has_wrong_entry: _,
            conformances,
            exports,
            outputs,
            begun: _,
            judged,
            open,
            found,
            programs,
            names,
            sources,
            messages,
        } = self;
        let programs = programs.bytes()
            + sum(programs.iter().map(|p| {
                let messages = [&p.messages, &p.refused].map(Diags::bytes);
                let module = p.module.as_ref().map_or(0, Module::bytes);
                module + sum(messages) + p.disputed.bytes() + p.exports.bytes()
            }));
        let parts = [
            entries.bytes(),
            conformances.bytes(),
            exports.bytes(),
            outputs.bytes() + sum(outputs.iter().map(Output::bytes)),
            judged.as_ref().map_or(0, Table::bytes),
            open.as_ref().map_or(0, |x| x.bytes()),
            found.bytes(),
            programs,
            names.bytes(Names::bytes),
            sources.bytes(Sources::bytes),
            messages.bytes(),
        ];
        sum(parts)
    }
}

impl Output {
    fn bytes(&self) -> usize {
        let Output {
            status: _,
            program,
            code,
            is_blank: _,
            descriptions,
            reflection,
            fours,
            mono,
        } = self;
        let code = [code, descriptions];
        let code = code.map(|l| l.bytes() + sum(l.iter().map(Code::held)));
        let program = program.as_ref().map_or(0, Runnable::bytes);
        let reflection = reflection
            .as_ref()
            .map_or(0, |r| r.reflection.bytes() + r.names.bytes(Names::bytes));
        let mono = mono.as_ref().map_or(0, Text::bytes);
        sum(code) + program + reflection + fours.bytes() + mono
    }
}

impl Runnable {
    fn bytes(&self) -> usize {
        let Runnable {
            module,
            names,
            memory,
            layout,
            division,
            sources,
        } = self;
        module.bytes()
            + names.bytes(Names::bytes)
            + memory.bytes(slag_interp::Memory::bytes)
            + layout.shifts.bytes()
            + division.bytes()
            + sources.bytes(Sources::bytes)
    }
}

fn sum(parts: impl IntoIterator<Item = usize>) -> usize {
    parts.into_iter().sum()
}
