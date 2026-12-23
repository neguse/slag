//! From an expanded program to the code for one target.

use crate::Profile;
use crate::{Runnable, Status};
use slag_base::{Diags, List, Name, Names, Shared, Sources, Text};
use slag_emit::{dxil, spirv, text};
use slag_ir::{Cap, EntryId, Lang, Module, Mono, Platform, Rules, Target as Fit};
use slag_layout::reflect::Reflection;
use slag_passes::Calls;

/// What to make of the program.
#[derive(Clone, PartialEq, Debug)]
pub enum Target {
    /// Nothing. The program is only checked.
    None,
    /// The form that the interpreter runs. The rules are those for types in raw buffers: [`Rules::Std430`], or [`Rules::Scalar`].
    Interpreter(Rules),
    /// Code in the language of a platform.
    Code(CodeTarget),
}

impl Target {
    /// The name that `slagc -target` has for it.
    pub fn name(&self) -> &'static str {
        match self {
            Target::None => "none",
            Target::Interpreter(_) => "interpreter",
            Target::Code(t) => t.layout.platform.lang.name(),
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct CodeTarget {
    /// The language with its newest version, the layout rules, and how bindings get their numbers.
    pub layout: slag_layout::Options,
    /// A code for each entry point, instead of one for all.
    pub separate: bool,
    /// Only the reflection is wanted.
    pub only_layout: bool,
    /// The compiler after this one may not fuse or reorder any arithmetic, as if all variables were `precise`.
    pub is_exact: bool,
    pub lines: Lines,
    /// How far apart the descriptors in the heaps of SPIR-V are.
    pub heap_strides: spirv::HeapStrides,
    /// How the entry points are called in the code. Without it they keep their names, if the language allows them.
    pub entry_name: Option<Text>,
    /// What the target has besides its language, as one name for a version and as single features.
    ///
    /// With any of these, a program that needs more is refused.
    pub profile: Option<Profile>,
    pub capabilities: List<Cap>,
}

impl CodeTarget {
    pub fn new(platform: Platform) -> CodeTarget {
        CodeTarget {
            layout: slag_layout::Options::new(platform),
            separate: false,
            only_layout: false,
            is_exact: false,
            lines: Lines::None,
            heap_strides: spirv::HeapStrides::default(),
            entry_name: None,
            profile: None,
            capabilities: List::new(),
        }
    }
}

/// How much the code tells about its source.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lines {
    #[default]
    None,
    /// Files and lines.
    Lines,
    /// Also the texts of the files, the functions and the variables, where the language has a form for them.
    Full,
}

/// The code for one or all entry points.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Code {
    Spirv(List<u32>),
    Text(Text),
    /// A container with DXIL, as Direct3D 12 takes it.
    Dxil(List<u8>),
}

impl Code {
    /// The bytes of a file with this code. SPIR-V has the least significant byte first.
    pub fn bytes(&self) -> List<u8> {
        match self {
            Code::Spirv(words) => words.iter().flat_map(|w| w.to_le_bytes()).collect(),
            Code::Text(t) => t.as_str().bytes().collect(),
            Code::Dxil(bytes) => bytes.clone(),
        }
    }
}

/// The parameters of the program and where they are bound.
#[derive(Clone)]
pub struct Reflected {
    pub reflection: Reflection,
    pub names: Shared<Names>,
}

impl Reflected {
    /// The same JSON as that of `slangc -reflection-json`. `None` when it would be larger than hosts can take.
    pub fn json(&self) -> Option<Text> {
        slag_layout::json::write(&self.reflection, &self.names, &mut Diags::new())
    }
}

/// What came out for one target.
#[derive(Clone)]
pub struct Output {
    pub status: Status,
    /// For the interpreter.
    pub program: Option<Runnable>,
    /// One code for all entry points, or one for each in the order of the request.
    pub code: List<Code>,
    pub reflection: Option<Reflected>,
}

impl Output {
    pub(crate) fn empty(status: Status) -> Output {
        Output {
            status,
            program: None,
            code: List::new(),
            reflection: None,
        }
    }
}

/// Says where the interpreter finds the parameters.
pub(crate) fn describe(module: &mut Module<Mono>, names: &Names, diags: &mut Diags) -> Reflection {
    let platform = Platform::new(Lang::Interp);
    slag_passes::blocks::replace(module, platform.lang, diags);
    let layouts = slag_layout::assign(module, &platform, names, diags);
    Reflection::new(module, layouts, names)
}

/// Writes the program for one target. The size of what was done is that of the module, which the caller counts.
///
/// Gives `None` when the diagnostics say why there is no code.
pub(crate) fn write(
    mut module: Module<Mono>,
    target: &CodeTarget,
    names: &mut Names,
    sources: &Sources,
    diags: &mut Diags,
) -> Option<(List<Code>, Reflection)> {
    let before = diags.errors();
    let platform = &target.layout.platform;
    slag_passes::blocks::replace(&mut module, platform.lang, diags);
    let layouts = slag_layout::assign_with(&mut module, &target.layout, names, diags);
    let mut reflection = Reflection::new(&module, layouts.clone(), names);
    if diags.errors() > before {
        return None;
    }
    if target.only_layout {
        return Some((List::new(), reflection));
    }
    if target.is_exact {
        slag_passes::precise::mark_all(&mut module, platform, diags);
    }
    let calls = match target.lines {
        Lines::Full => Calls::All,
        Lines::None | Lines::Lines => Calls::Needed,
    };
    let mut module = slag_passes::legalize(module, &layouts, platform, calls, names, diags)?;
    debug_assert_eq!(slag_ir::verify(&module, names), List::new());
    for (id, e) in module.entries.iter() {
        for f in [Some(e.func), e.setup.patch].into_iter().flatten() {
            reflection.record_uses(id, &module, f);
        }
    }
    if let Some(name) = &target.entry_name {
        let name = names.add(name);
        rename(&mut module, name);
    }
    let all: List<EntryId> = module.entries.ids().collect();
    let groups: List<&[EntryId]> = match target.separate {
        true => all.chunks(1).collect(),
        false => List::from([&all[..]]),
    };
    let mut out = List::new();
    let has = |name| Cap::find(name).is_some_and(|c| target.offers().mentions(c));
    for entries in groups {
        out.push(match platform.lang {
            Lang::Spirv => {
                let debug = match target.lines {
                    Lines::None => spirv::Debug::None,
                    Lines::Lines => spirv::Debug::Lines(sources),
                    Lines::Full => spirv::Debug::Full(sources),
                };
                let options = spirv::Options {
                    debug,
                    can_demote: has("SPV_EXT_demote_to_helper_invocation"),
                    has_vulkan_memory: has("spvVulkanMemoryModelDeviceScopeKHR"),
                    heap_strides: target.heap_strides,
                    has_nv_hits: has("spvShaderInvocationReorderNV"),
                };
                let words = spirv::emit(&module, platform, entries, &options, names, diags)?;
                Code::Spirv(words)
            }
            Lang::Dxil => {
                let mut platform = *platform;
                let mut oldest = platform.version.1;
                if !target.is_limited(false) || platform.version < (6, 0) {
                    // Nobody chose a shader model, so it is the oldest one that has everything.
                    platform.version = (6, dxil::NEWEST);
                    oldest = 0;
                }
                let options = dxil::Options {
                    debug: target.lines != Lines::None,
                    oldest,
                };
                let p = dxil::emit(&module, &platform, entries, &options, names, diags)?;
                Code::Dxil(p.container)
            }
            _ => {
                let lines = (target.lines != Lines::None).then_some(sources);
                let options = text::Options {
                    lines,
                    has_nv_hits: has("_GL_NV_shader_invocation_reorder"),
                };
                Code::Text(text::emit(
                    &module, platform, entries, &options, names, diags,
                )?)
            }
        });
    }
    (diags.errors() == before).then_some((out, reflection))
}

fn rename(module: &mut Module<Fit>, name: Name) {
    for id in module.entries.ids().collect::<List<_>>() {
        module.entries[id].name = name;
    }
}
