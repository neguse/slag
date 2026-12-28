//! How many bytes a session holds.
//!
//! Rust ends the process when an allocation fails, so a host that compiles the shaders of others needs a limit that comes before that.
//! Every table counts itself, and [`Meter`](slag_base::Meter) adds them up.

use crate::checked;
use crate::checking::Checking;
use crate::checks::Checks;
use crate::load::Store;
use crate::{Code, Front, Job, Output, Session};
use slag_base::{Diags, Holder};
use slag_ir::Module;

impl Session {
    /// How many bytes the session holds now, with the files that it was given.
    ///
    /// A host that keeps a session for a long time can make a new one when this has become too much.
    pub fn bytes(&self) -> usize {
        let front = self.front.as_ref().map_or(0, |f| {
            let parts = [
                f.loaded.bytes(),
                f.world.bytes(),
                f.bodies.bytes(),
                f.messages.bytes(),
                f.texts.bytes(),
                f.bases.bytes(),
                f.made_on_the_way(),
            ];
            sum(parts)
        });
        let job = self.job.as_ref().map_or(0, Job::bytes);
        self.store.bytes() + self.checks.bytes() + self.library.bytes() + front + job
    }
}

impl Front {
    /// What is only there until all modules are checked.
    fn made_on_the_way(&self) -> usize {
        self.open.as_ref().map_or(0, Checking::bytes) + checked::bytes_of(&self.found)
    }
    /// Counts everything, where something large has just been added.
    pub(crate) fn weigh(&mut self, store: &Store, checks: &Checks, job: &Job) {
        if !self.world.meter.has_size() {
            return;
        }
        let [sources, world] = self.world.held();
        let open = job.open.as_ref().map_or(0, |x| x.bytes());
        self.world.meter.hold(&[
            (Holder::Store, store.bytes() + checks.bytes()),
            sources,
            (Holder::File, 0),
            (Holder::Files, self.loaded.bytes()),
            (
                Holder::World,
                world.1 + self.messages.bytes() + self.texts.bytes() + self.made_on_the_way(),
            ),
            (Holder::Bodies, self.bodies.bytes()),
            (Holder::Derivatives, 0),
            (Holder::Program, open),
            (Holder::Outputs, job.bytes() - open),
        ]);
    }
}

impl Job {
    fn bytes(&self) -> usize {
        let Job {
            request: _,
            goal: _,
            entries,
            has_wrong_entry: _,
            conformances,
            exports,
            outputs,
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
            open.as_ref().map_or(0, |x| x.bytes()),
            found.bytes(),
            programs,
            names.bytes() / names.owners(),
            sources.bytes() / sources.owners(),
            messages.bytes(),
        ];
        sum(parts)
    }
}

impl Output {
    fn bytes(&self) -> usize {
        let code = [&self.code, &self.descriptions];
        let code = code.map(|l| l.bytes() + sum(l.iter().map(Code::held)));
        let program = self.program.as_ref().map_or(0, |p| p.module.bytes());
        let reflection = self.reflection.as_ref().map_or(0, |r| {
            r.reflection.bytes() + r.names.bytes() / r.names.owners()
        });
        sum(code) + program + reflection
    }
}

fn sum(parts: impl IntoIterator<Item = usize>) -> usize {
    parts.into_iter().sum()
}
