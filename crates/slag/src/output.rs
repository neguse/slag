//! From an expanded program to the code for one target.

use crate::{Profile, Request};
use crate::{Runnable, Status};
use slag_base::{Diags, List, Name, Names, Shared, Sources, Text};
use slag_emit::{dxil, spirv, text};
use slag_ir::{Cap, EntryId, Lang, Module, Mono, Platform, Room, Target as Fit};
use slag_layout::reflect::Reflection;
use slag_passes::{Calls, Wishes};

/// What to make of the program.
#[derive(Clone, PartialEq, Debug)]
pub enum Target {
    /// Nothing. The program is only checked.
    None,
    /// The tokens of each file of the request after preprocessing, as a text. With it, nothing else is done with the program.
    Preprocessed,
    /// The form that the interpreter runs: as itself, which [`CodeTarget::interpreter`] gives, or as if it were another target.
    /// Then the program takes the way that it has for this target, and its buffers lie by the rules of the target.
    Interpreter(CodeTarget),
    /// Code in the language of a platform.
    Code(CodeTarget),
}

impl Target {
    /// The name that `slagc -target` has for it.
    pub fn name(&self) -> &'static str {
        match self {
            Target::None => "none",
            Target::Preprocessed => "preprocessed",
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
    /// A library of Direct3D, even for a single entry point. One code for several entry points of DXIL always is one.
    pub library: bool,
    /// Only the reflection is wanted.
    pub only_layout: bool,
    /// The compiler after this one may not fuse or reorder any arithmetic, as if all variables were `precise`.
    pub is_exact: bool,
    pub lines: Lines,
    /// How `#line` names the files.
    pub files: text::Files,
    /// Parameters, and the members of constant buffers, are called as in the source where the language allows it.
    ///
    /// Without it every name has a number behind it, so that no name is a word of any language.
    pub keeps_names: bool,
    /// HLSL gets the members of constant buffers without a struct around them, unless something takes the whole buffer.
    pub spreads_buffers: bool,
    /// The output declares the parameters of the program that nothing uses. DXIL has no place for them.
    pub keeps_params: bool,
    /// Vertices for Vulkan and OpenGL get the position with the other sign in `y`, so that a viewport of Direct3D fits.
    ///
    /// Every stage before the fragment shader does it, so only the last of them should be compiled with it.
    pub turns_y: bool,
    /// Fragment shaders for Vulkan and OpenGL read `w` of the position as in Direct3D, where it is not `1/w`.
    pub inverts_w: bool,
    /// SPIR-V names the types and the semantics that the source has for parameters, as tools for reflection want it.
    pub tells_types: bool,
    /// SPIR-V with [`Lines::Lines`] also has the texts of the files. With [`Lines::Full`] it always has them.
    pub has_sources: bool,
    /// SPIR-V tells about its source only in a second module, which is in [`Output::descriptions`].
    pub separates_debug: bool,
    /// The output has other names than the source, except for entry points and semantics.
    /// The host learns from the reflection what the source calls a parameter. Nothing tells about the source then, whatever `lines` says.
    pub hides_names: bool,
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
            library: false,
            only_layout: false,
            is_exact: false,
            lines: Lines::None,
            files: text::Files::Usual,
            keeps_names: false,
            spreads_buffers: false,
            keeps_params: false,
            turns_y: false,
            inverts_w: false,
            tells_types: false,
            has_sources: false,
            separates_debug: false,
            hides_names: false,
            heap_strides: spirv::HeapStrides::default(),
            entry_name: None,
            profile: None,
            capabilities: List::new(),
        }
    }
    /// What the code tells about its source, which is nothing when the names of the source are hidden.
    fn told(&self) -> Lines {
        match self.hides_names {
            true => Lines::None,
            false => self.lines,
        }
    }
    /// Whether the code describes the variables of the program for a debugger.
    pub(crate) fn shows_variables(&self) -> bool {
        let lang = self.layout.platform.lang;
        self.told() == Lines::Full && matches!(lang, Lang::Spirv | Lang::Dxil)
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
    /// How much memory it takes here.
    pub(crate) fn held(&self) -> usize {
        match self {
            Code::Spirv(words) => words.bytes(),
            Code::Text(text) => Text::bytes(text),
            Code::Dxil(bytes) => bytes.bytes(),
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
    /// Whether there is nothing in the code, because the program has neither an entry point nor a function for others.
    pub is_blank: bool,
    /// For each code the same one with what it tells about its source, if [`CodeTarget::separates_debug`] asks for it.
    pub descriptions: List<Code>,
    pub reflection: Option<Reflected>,
}

impl Output {
    pub(crate) fn empty(status: Status) -> Output {
        Output {
            status,
            program: None,
            code: List::new(),
            is_blank: false,
            descriptions: List::new(),
            reflection: None,
        }
    }
}

/// Says where the interpreter finds the parameters.
pub(crate) fn describe(
    module: &mut Module<Mono>,
    platform: &Platform,
    names: &Names,
    diags: &mut Diags,
) -> Reflection {
    slag_passes::blocks::replace(module, platform.lang, diags);
    let layouts = slag_layout::assign(module, platform, names, diags);
    Reflection::new(module, layouts, names)
}

/// What there is for a target when everything went well.
pub(crate) struct Written {
    pub code: List<Code>,
    pub is_blank: bool,
    pub descriptions: List<Code>,
    pub reflection: Reflection,
}

/// How a program is written.
#[derive(Clone, Copy)]
pub(crate) struct Writing<'a> {
    pub request: &'a Request,
    pub target: &'a CodeTarget,
    pub sources: &'a Sources,
    /// Whether the code tells a debugger about variables. It cannot hold everything that a debugger could show.
    pub shows_variables: bool,
}

/// Writes the program for one target. The size of what was done is that of the module, which the caller counts.
///
/// Gives `None` when the diagnostics say why there is no code, or when there was no room for it.
pub(crate) fn write(
    module: &Module<Mono>,
    how: Writing,
    room: &mut Room,
    names: &mut Names,
    diags: &mut Diags,
) -> Option<Written> {
    if !room.takes(module) {
        return None;
    }
    let Writing {
        request,
        target,
        sources,
        shows_variables,
    } = how;
    let mut module = module.clone();
    let before = diags.errors();
    let platform = &target.layout.platform;
    slag_passes::blocks::replace(&mut module, platform.lang, diags);
    let wrapped = slag_passes::wrapped::wrap(&mut module, platform.lang);
    let layouts = slag_layout::assign_with(&mut module, &target.layout, names, diags);
    let mut reflection = Reflection::new(&module, layouts.clone(), names);
    reflection.unwrap(&wrapped);
    if diags.errors() > before {
        return None;
    }
    if target.only_layout {
        return Some(Written {
            code: List::new(),
            is_blank: false,
            descriptions: List::new(),
            reflection,
        });
    }
    if target.tells_types && platform.lang == Lang::Spirv {
        slag_passes::called::note_types(&mut module, names);
    }
    if target.is_exact {
        slag_passes::precise::mark_all(&mut module, platform, diags);
    }
    let wishes = Wishes {
        calls: match target.told() {
            Lines::Full => Calls::All,
            Lines::None | Lines::Lines => Calls::Needed,
        },
        keeps_params: target.keeps_params,
        turns_y: target.turns_y,
        inverts_w: target.inverts_w,
        shows_variables,
        reports_kept: request.reports_kept.then_some(sources),
    };
    let mut module =
        slag_passes::legalize(module, &layouts, platform, &wishes, room, names, diags)?;
    for (id, e) in module.entries.iter() {
        for f in [Some(e.func), e.setup.patch].into_iter().flatten() {
            reflection.record_uses(id, &module, f);
        }
    }
    let hides = target.hides_names;
    let hidden = hides.then(|| slag_passes::obfuscate::hide_names(&mut module, names));
    let entry_name = target.entry_name.as_ref().map(|name| names.add(name));
    // Functions for others are a program without any entry point.
    let has_only_exports = module.entries.is_empty() && !module.roots().is_empty();
    let said = diags.len();
    let codes = codes(
        &module,
        how,
        has_only_exports,
        entry_name,
        room,
        names,
        diags,
    );
    if let Some(hidden) = hidden {
        let mut found = diags.split_off(said);
        found.change(|d| hidden.show(names, d));
        diags.append(&mut found);
    }
    let (code, descriptions) = codes?;
    (diags.errors() == before).then_some(Written {
        code,
        is_blank: module.entries.is_empty() && !has_only_exports,
        descriptions,
        reflection,
    })
}

/// The code of a program in as many parts as the host asks for, and the descriptions that were taken out of them.
fn codes(
    module: &Module<Fit>,
    how: Writing,
    has_only_exports: bool,
    entry_name: Option<Name>,
    room: &mut Room,
    names: &Names,
    diags: &mut Diags,
) -> Option<(List<Code>, List<Code>)> {
    let Writing {
        request,
        target,
        sources,
        shows_variables: _,
    } = how;
    let (told, platform) = (target.told(), &target.layout.platform);
    let all: List<EntryId> = module.entries.ids().collect();
    let groups: List<&[EntryId]> = match target.separate && !has_only_exports {
        true => all.chunks(1).collect(),
        false => List::from([&all[..]]),
    };
    let mut out = List::new();
    let mut descriptions = List::new();
    let has = |name| Cap::find(name).is_some_and(|c| target.offers().mentions(c));
    for entries in groups {
        // The entry points can have most of their code in common, and each file has all that it needs.
        if !room.keep(out.last().map_or(0, Code::held)) {
            return None;
        }
        out.push(match platform.lang {
            Lang::Spirv => {
                let debug = match told {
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
                    has_nv_partitions: has("spvGroupNonUniformPartitionedNV"),
                    denormals: request.denormals,
                    has_sources: target.has_sources,
                    is_separate: target.separates_debug,
                    entry_name,
                };
                let mut words =
                    spirv::emit(module, platform, entries, &options, room, names, diags)?;
                if target.separates_debug {
                    let program = spirv::separate(&mut words);
                    descriptions.push(Code::Spirv(words));
                    words = program;
                }
                Code::Spirv(words)
            }
            Lang::Dxil => {
                // The tools for DXIL know only one form, which has everything.
                let lines = (told != Lines::None).then_some(sources);
                let library = !target.separate && (target.library || entries.len() > 1);
                let options = dxil::Options {
                    library,
                    lines,
                    denormals: request.denormals.f32,
                    entry_name,
                };
                let p = dxil::emit(module, platform, entries, &options, room, names, diags)?;
                Code::Dxil(p.container)
            }
            _ => {
                let lines = (told != Lines::None).then_some(sources);
                let options = text::Options {
                    lines,
                    files: target.files,
                    keeps_names: target.keeps_names,
                    spreads_buffers: target.spreads_buffers,
                    has_nv_hits: has("_GL_NV_shader_invocation_reorder"),
                    entry_name,
                };
                Code::Text(text::emit(
                    module, platform, entries, &options, room, names, diags,
                )?)
            }
        });
    }
    Some((out, descriptions))
}
