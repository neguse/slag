//! From an expanded program to what an emitter gets.
//!
//! The compiler and the tests of the emitters both go this way, so these tests check the form that the emitters get in the compiler.
//! A change that a program needs before it is written belongs in here. At one of the callers, the others would not have it.

use crate::legalize::{Wishes, legalize};
use crate::obfuscate::{Hidden, hide_names};
use crate::{blocks, called, precise, wrapped};
use slag_base::{Diags, Names};
use slag_ir::*;
use slag_layout::{Layouts, Options, assign_with, reflect::Reflection};

/// An expanded program in the form that is written.
pub struct Prepared {
    /// What the emitter gets.
    pub module: Module<Target>,
    /// Where the host finds the parameters, and which of them each entry point uses.
    pub reflection: Reflection,
    /// The names of the source, if the host wished them hidden. What the emitter says about the module has the hidden ones.
    pub hidden: Option<Hidden>,
}

/// Turns an expanded program into what the emitter for a target gets, and does what the host wishes on the way.
///
/// Gives `None` when the target cannot express the program. The diagnostics then say what and where, unless there was no room for it.
pub fn prepare(
    mut module: Module<Mono>,
    options: &Options,
    wishes: &Wishes,
    room: &mut Room,
    names: &mut Names,
    diags: &mut Diags,
) -> Option<Prepared> {
    let platform = &options.platform;
    let (layouts, mut reflection) = place(&mut module, options, names, diags)?;
    if wishes.tells_types && platform.lang == Lang::Spirv {
        called::note_types(&mut module, names);
    }
    if wishes.is_exact {
        precise::mark_all(&mut module, platform, diags);
    }
    let mut module = legalize(module, &layouts, platform, wishes, room, names, diags)?;
    for (id, e) in module.entries.iter() {
        for f in [Some(e.func), e.setup.patch].into_iter().flatten() {
            reflection.record_uses(id, &module, f);
        }
    }
    let hides = wishes.hides_names;
    let hidden = hides.then(|| hide_names(&mut module, names));
    Some(Prepared {
        module,
        reflection,
        hidden,
    })
}

/// Says where the host finds the parameters, for a host that wants no code.
/// It does not say what an entry point uses, because only the finished code shows that.
///
/// Gives `None` when the diagnostics say why a parameter has no place.
pub fn reflect(
    mut module: Module<Mono>,
    options: &Options,
    names: &Names,
    diags: &mut Diags,
) -> Option<Reflection> {
    let (_, reflection) = place(&mut module, options, names, diags)?;
    Some(reflection)
}

/// Brings the parameters into the form that has places on the target, and gives each its own.
///
/// The layouts are those of the module as it is now. The reflection has the types of the source.
/// The interpreter asks here too, so a run in the place of a target finds its parameters where the code does.
pub fn place(
    module: &mut Module<Mono>,
    options: &Options,
    names: &Names,
    diags: &mut Diags,
) -> Option<(Layouts, Reflection)> {
    let before = diags.errors();
    let lang = options.platform.lang;
    blocks::replace(module, lang, diags);
    let wrapped = wrapped::wrap(module, lang);
    let layouts = assign_with(module, options, names, diags);
    let mut reflection = Reflection::new(module, layouts.clone(), names);
    reflection.unwrap(&wrapped);
    (diags.errors() == before).then_some((layouts, reflection))
}
