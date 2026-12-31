//! From an expanded program to what the interpreter runs, as itself or in the place of another target.
//!
//! What a run in the place of a target promises is written in `docs/architecture.md`.
//! The target takes the program: its code is made first, and what refuses the code refuses the run, with the same words.
//! The program meets the target where it can tell: it takes the cases of the target, its shared memory lies by the rules of the target, and its groups are divided as the code of the target divides them.
//! The functions of the library are those for the interpreter, so nothing promises that they compute the same bits.
//! After that, only what the interpreter itself cannot do ends a run.
//!
//! Nothing here may decide that a target refuses something.
//! Only the passes and the emitter of the target know that, and a second list would soon say something else.

use crate::output::{self, Output, Reflected};
use crate::{CodeTarget, Job, Runnable, Status, Target};
use slag_base::{Diags, Names, Shared};
use slag_interp::{self as interp, Memory};
use slag_ir::{Lang, Module, Mono, Need, Platform, Room, Rules, Space};
use slag_layout::rules::Family;

/// Makes the program that the interpreter runs, and says where the host finds its parameters.
///
/// For a run in the place of a target, [`Target::judge`] has to have taken the program already.
/// What is refused here is what the interpreter itself cannot run.
pub(crate) fn ready(
    module: &Module<Mono>,
    run: &CodeTarget,
    job: &Job,
    room: &mut Room,
    found: &mut Diags,
) -> Output {
    if !room.takes(module) {
        return Output::empty(Status::Failed);
    }
    let mut module = module.clone();
    let platform = run.platform_to_run();
    let reflection = output::describe(&mut module, &platform, &job.names, found);
    // A program that runs here has to run elsewhere too.
    slag_passes::outside::check(&module, &job.names, room, found);
    slag_passes::atomics::check(&module, module.funcs.ids(), &platform, found);
    let all = module.funcs.ids();
    slag_passes::printed::check(&module, all, Lang::Interp, &job.names, found);
    let mut names = job.names.clone();
    if interp::has_blocks(&module) && !found.has_errors() {
        // The code of a target may be impossible here, but not when nobody needs its result.
        let needed = slag_passes::drop_unused(&mut module, &names);
        let mut own = Names::clone(&names);
        interp::translate(&mut module, &needed, &mut own, found);
        names = Shared::new(own);
    }
    if found.has_errors() {
        return Output::empty(Status::Failed);
    }
    slag_passes::flush(&mut module, &job.request.denormals);
    let division = match &job.judged {
        // Both programs have the entry points of the request in its order, so the same numbers mean the same ones.
        Some(fours) => interp::Division::of_code(run.layout.platform.lang, fours.clone()),
        None => interp::Division::own(&module),
    };
    Output {
        reflection: Some(Reflected {
            reflection,
            names: job.names.clone(),
        }),
        program: Some(Runnable {
            division,
            module,
            names,
            memory: run.memory(),
            sources: job.sources.clone(),
        }),
        ..Output::empty(Status::Ok)
    }
}

impl Target {
    /// The target that has to take the program before the interpreter runs it in the place of that target.
    ///
    /// It has the options of the host, although nobody sees the code. Any of them can decide what the target takes.
    pub(crate) fn judge(&self) -> Option<Target> {
        let Target::Interpreter(t) = self else {
            return None;
        };
        t.stands_for().map(|_| {
            Target::Code(CodeTarget {
                // A run starts one entry point, so it does not matter whether they fit into one file.
                separate: !t.library,
                only_layout: false,
                ..t.clone()
            })
        })
    }
}

impl CodeTarget {
    /// The interpreter as a target of its own. It has the rules of a C compiler, and `raw` for types in raw buffers: [`Rules::Std430`], or [`Rules::Scalar`].
    pub fn interpreter(raw: Rules) -> CodeTarget {
        let mut t = CodeTarget::new(Platform::new(Lang::Interp));
        t.layout.platform.storage_rules = (raw == Rules::Std430).then_some(raw);
        t
    }
    /// What another target has for whom the interpreter runs the program.
    pub(crate) fn stands_for(&self) -> Option<Need> {
        (self.layout.platform.lang != Lang::Interp).then(|| self.offers())
    }
    /// How the program shares memory with the host.
    pub(crate) fn memory(&self) -> Memory {
        let platform = &self.layout.platform;
        let usual = Memory {
            raw: match platform.storage_rules {
                Some(Rules::Std430) => Rules::Std430,
                _ => Rules::Scalar,
            },
            ..Memory::default()
        };
        if platform.lang == Lang::Interp {
            return usual;
        }
        let family = Family::of(platform.lang);
        Memory {
            constants: family.constant(Rules::Target, &self.layout).rules(),
            elements: family.structured(Rules::Target, &self.layout).rules(),
            pointees: family.pointee(Space::Device, &self.layout).rules(),
            filler: platform.lang.filler(),
            ..usual
        }
    }
    /// The platform by which the host finds the places of the parameters.
    pub(crate) fn platform_to_run(&self) -> Platform {
        let memory = self.memory();
        let mut platform = Platform::new(Lang::Interp);
        platform.constant_rules = Some(memory.constants);
        platform.storage_rules = Some(memory.elements);
        platform
    }
}
