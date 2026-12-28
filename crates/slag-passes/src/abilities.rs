//! What the threads of a stage cannot do.
//!
//! The table of needs says a part of this about the library, and the checker reports that part.
//! The rest would become code that the compiler or the driver behind this one refuses, without a word about the source.
//! So this looks at the code that really runs, after the branches for other stages are gone.

use crate::entry::innermost;
use crate::resources::writes;
use crate::{calls, versions};
use slag_base::{Diag, Diags, List, Loc, Set, Span, Table, Text, text};
use slag_ir::*;

/// What only some stages can do. An instruction needs at most one of these.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Ability {
    /// The difference to neighbouring threads.
    Slopes,
    /// The level of a texture that such a difference chooses.
    Level,
    /// The same with a number that is added to the level, or with a smallest level.
    ShiftedLevel,
    /// Such a level for a note about what a sample reads.
    NotedLevel,
    /// The number of such a level.
    AskedLevel,
    /// The values of the other threads in a square of four.
    Quads,
    /// The size of a wave, and the own place in it.
    Lanes,
    /// Anything else about the threads of a wave.
    Waves,
    /// Waiting for the threads of a group.
    Wait,
    /// The same in a branch or in a function that others call.
    WaitInside,
    /// An order for the memory of a group, and for nothing else.
    SharedOrder,
    /// An order for the memory of a group and for that of the device.
    AllOrder,
    /// An order for the memory of the device.
    DeviceOrder,
    /// Variables that the threads of a group share.
    Shared,
    /// The samples of the texture that a fragment shader draws to.
    Samples,
    Atomics,
    /// Matrices whose numbers are spread over several threads.
    CoopMatrices,
    /// The numbers of vertices and primitives of a mesh.
    MeshSize,
    /// Starting mesh shaders.
    MeshStart,
    /// The order in which the threads of a pixel run a part of the shader.
    PixelOrder,
    /// A buffer or a texture that shaders can write to, also when it is only read.
    Written,
}

/// An ability that some code needs, and the first place that needs it.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Needed {
    ability: Ability,
    at: Loc,
}

impl Needed {
    /// Where to point: at the code, or at the shader when the code has no place in the source.
    fn place(&self, shader: Span) -> Span {
        match self.at.is_none() {
            true => shader,
            false => Span::at(self.at, 1),
        }
    }
}

impl Ability {
    /// Whether it needs threads that run beside each other in a square.
    fn is_of_neighbours(self) -> bool {
        use Ability::*;
        matches!(
            self,
            Slopes | Level | ShiftedLevel | NotedLevel | AskedLevel
        )
    }
    /// Whether a stage has it on a target.
    fn is_there(self, lang: Lang, stage: Stage) -> bool {
        use Stage::*;
        if lang == Lang::Interp {
            return true;
        }
        let has_groups = stage.has_groups();
        let is_shading = matches!(stage, Fragment | Compute);
        let (is_d3d, is_khronos) = (lang.is_d3d(), lang.is_khronos());
        let (is_metal, is_wgsl) = (lang == Lang::Metal, lang == Lang::Wgsl);
        match self {
            // Outside of these stages, GLSL and Metal read the largest level.
            Ability::Level if lang == Lang::Glsl => true,
            Ability::NotedLevel if is_d3d => stage == Fragment,
            Ability::Slopes if is_metal => stage == Fragment,
            Ability::Slopes
            | Ability::Level
            | Ability::ShiftedLevel
            | Ability::NotedLevel
            | Ability::AskedLevel => match lang {
                Lang::Metal => true,
                Lang::Wgsl => stage == Fragment,
                _ if is_d3d => has_groups || stage == Fragment,
                _ => is_shading,
            },
            Ability::Samples => stage == Fragment,
            Ability::Quads if is_d3d => has_groups || stage == Fragment,
            Ability::Quads | Ability::Lanes if is_metal => stage != Vertex,
            Ability::Quads | Ability::Lanes | Ability::Waves => !is_wgsl || is_shading,
            // The points of a patch can wait for each other, but all of them have to reach the place.
            Ability::Wait if is_khronos => has_groups || stage == Hull,
            Ability::Wait | Ability::WaitInside if is_metal => has_groups || stage == Fragment,
            Ability::AllOrder if is_khronos || is_metal => true,
            Ability::DeviceOrder => !is_wgsl || has_groups,
            Ability::Wait
            | Ability::WaitInside
            | Ability::SharedOrder
            | Ability::AllOrder
            | Ability::Shared => has_groups,
            Ability::Atomics | Ability::Written => !is_wgsl || stage != Vertex,
            Ability::CoopMatrices => !is_d3d || stage == Compute,
            Ability::MeshSize => stage == Mesh,
            Ability::MeshStart => stage == Amplification,
            Ability::PixelOrder => stage == Fragment,
        }
    }
    /// Whether only the function of the shader itself has it, so that an exported one has not.
    fn is_of_entry(self, lang: Lang) -> bool {
        match self {
            // The mesh is a parameter of the shader, whose type tells how large it can be.
            Ability::MeshSize | Ability::MeshStart => lang == Lang::Metal,
            Ability::PixelOrder => lang.is_khronos(),
            _ => false,
        }
    }
    /// What a shader cannot do without it, and what to write instead.
    fn said(self, lang: Lang) -> (&'static str, &'static str) {
        // In WGSL also a barrier for buffers alone waits for the threads of a group.
        let order = match lang {
            Lang::Wgsl => "leave it out, or do this work in a compute shader",
            _ => "use 'DeviceMemoryBarrier' to order the accesses to buffers and textures",
        };
        match self {
            Ability::Slopes => (
                "compare neighbours for a derivative",
                "compute it from the numbers themselves, or in a fragment shader",
            ),
            Ability::Level | Ability::ShiftedLevel => (
                "compare neighbours for the level of a texture",
                "name the level, for example with 'SampleLevel' or 'SampleGrad'",
            ),
            Ability::AskedLevel => (
                "compare neighbours for the level of a texture",
                "compute it from the numbers themselves, or in a fragment shader",
            ),
            Ability::NotedLevel => (
                "find the level of a texture for sampler feedback",
                "name the level with 'WriteSamplerFeedbackLevel', or give the slopes to 'WriteSamplerFeedbackGrad'",
            ),
            Ability::Quads => (
                "read from its neighbours in a quad",
                match lang {
                    // Where it has no quads there, it has no waves either.
                    Lang::Wgsl => "do this work in a fragment or compute shader",
                    _ => "use a function for all threads of a wave, such as 'WaveReadLaneAt'",
                },
            ),
            Ability::Lanes => (
                "ask for its place in a wave or for the size of the wave",
                "do this work in a fragment or compute shader",
            ),
            Ability::Waves => (
                "work with the other threads of its wave",
                "do this work in a fragment or compute shader",
            ),
            Ability::Wait => ("wait for the other threads of a group", order),
            Ability::WaitInside => (
                "wait for the other threads of a group here",
                match lang.is_khronos() {
                    true => {
                        "call this in the function of the shader itself, and outside of every branch"
                    }
                    false => order,
                },
            ),
            Ability::SharedOrder | Ability::AllOrder => {
                ("order the accesses to memory that a group shares", order)
            }
            Ability::DeviceOrder => ("order its accesses to memory", order),
            Ability::Shared => (
                "use the 'groupshared' variables of a group",
                "use a 'static' variable or a buffer",
            ),
            Ability::Samples => (
                "ask for the samples of the render target",
                "hand the numbers over in a constant buffer",
            ),
            Ability::Atomics => (
                "use atomic operations",
                "do this work in a fragment or compute shader",
            ),
            Ability::CoopMatrices => (
                "use cooperative matrices",
                "do this work in a compute shader",
            ),
            Ability::MeshSize => (
                "say how large a mesh is",
                "call 'SetMeshOutputCounts' in the mesh shader",
            ),
            Ability::MeshStart => (
                "start mesh shaders",
                "call 'DispatchMesh' in an amplification shader",
            ),
            Ability::Written => (
                "use a resource that shaders can write to",
                "declare it as one that is only read, such as 'StructuredBuffer', or do this work in a compute shader",
            ),
            Ability::PixelOrder => (
                "make the threads of a pixel wait for each other",
                "call 'beginInvocationInterlock' and 'endInvocationInterlock' in a fragment shader",
            ),
        }
    }
}

/// The functions that have to be put in the place of their calls, because of a barrier with which not every shader that uses them can do the same. `order` has callees first.
///
/// One without groups has to leave a part of it out, and the points of a patch can wait only outside of functions.
pub fn users(m: &Module<Mono>, order: &[FuncId]) -> Table<FuncId, bool> {
    let used = |is_meant: fn(Stage) -> bool| {
        let entries = m.entries.iter().filter(|(_, e)| is_meant(e.stage));
        let starts = entries.flat_map(|(_, e)| [Some(e.func), e.setup.patch]);
        m.reached(starts.flatten()).0
    };
    let alone = used(|s| !s.has_groups());
    let in_groups = used(Stage::has_groups);
    let in_patches = used(|s| s == Stage::Hull);
    let is_exported = |f: &FuncId| m.funcs[*f].inline.is_exported();
    let (by_others, _) = m.reached(m.funcs.ids().filter(is_exported));

    let having = |is_meant: fn(Barrier) -> bool| {
        calls::reaching(&m.funcs, order, |f| {
            let mut all = f.body.order.as_slice().iter().map(|&i| &f.body.insts[i]);
            all.any(|i| i.op == Op::Barrier && is_meant(Barrier::from_bits(i.data)))
        })
    };
    let shares = having(is_partly_shared);
    let waits = having(|b| b.sync);
    let all = m.funcs.ids().map(|f| {
        let is_in_both = alone.contains(&f) && (in_groups.contains(&f) || by_others.contains(&f));
        is_in_both && shares[f] || in_patches.contains(&f) && waits[f]
    });
    all.collect()
}

/// Whether a barrier would still say something without the memory of a group.
fn is_partly_shared(b: Barrier) -> bool {
    b.shared && (b.sync || b.buffers || b.images)
}

/// Refuses what the stages of the entry points cannot do. `order` has callees first.
pub fn settle(m: &mut Module<Mono>, order: &[FuncId], platform: &Platform, diags: &mut Diags) {
    let lang = platform.lang;
    let since =
        |a: Ability, stage| versions::of_neighbours(lang, stage).filter(|_| a.is_of_neighbours());
    forget_shared_memory(m, order);
    let mut all: Table<FuncId, List<Needed>> = m.funcs.iter().map(|_| List::new()).collect();
    for &f in order {
        let b = &m.funcs[f].body;
        let mut list: List<Needed> = List::new();
        let mut add = |one: Needed| {
            if !list.iter().any(|n| n.ability == one.ability) {
                list.push(one);
            }
        };
        let outside: Set<InstId> = b.insts_of(b.root).iter().copied().collect();
        for &id in b.order.as_slice() {
            let i = &b.insts[id];
            let own = needed(m, b, id).map(|ability| Needed { ability, at: i.loc });
            let is_called = i.op.names_function();
            let called = is_called.then(|| all[FuncId(i.data)].iter().copied());
            for mut one in own.into_iter().chain(called.into_iter().flatten()) {
                if one.ability == Ability::Wait && (is_called || !outside.contains(&id)) {
                    one.ability = Ability::WaitInside;
                }
                add(one);
            }
        }
        all[f] = list;
    }
    refuse_exported(m, &all, lang, diags);
    let mut told = Set::new();
    for (_, e) in m.entries.iter() {
        for f in [Some(e.func), e.setup.patch].into_iter().flatten() {
            for &(mut n) in all[f].iter() {
                if n.ability == Ability::WaitInside && !Ability::Wait.is_there(lang, e.stage) {
                    // Outside of the branch or the function it could not wait either.
                    n.ability = Ability::Wait;
                }
                let is_there = n.ability.is_there(lang, e.stage);
                let has_atomics = || all[f].iter().any(|n| n.ability == Ability::Atomics);
                if !is_there && n.ability == Ability::Written && has_atomics() {
                    // That these are missing says it already, and only memory that shaders can write to has them.
                    continue;
                }
                let version = since(n.ability, e.stage).filter(|v| !platform.allows(*v));
                if is_there && version.is_none() || !told.insert((n.at, n.ability, e.stage)) {
                    continue;
                }
                let shader = m.funcs[e.func].span;
                diags.push(match version.filter(|_| is_there) {
                    None => refusal(&n, lang, e.stage, shader),
                    Some(version) => {
                        let what = match n.ability {
                            Ability::Slopes => "a derivative",
                            _ => "finding the level of a texture",
                        };
                        let what = text!("{what} in {}", e.stage.title());
                        platform.too_old(version, &what, n.place(shader))
                    }
                });
            }
        }
    }
}

/// Refuses what an exported function cannot do, whatever shader calls it.
fn refuse_exported(
    m: &Module<Mono>,
    all: &Table<FuncId, List<Needed>>,
    lang: Lang,
    diags: &mut Diags,
) {
    let own = "this is the exported function";
    for (f, func) in m.funcs.iter() {
        let Inline::Exported(stages) = func.inline else {
            continue;
        };
        for n in all[f].iter().filter(|n| n.ability.is_of_entry(lang)) {
            let (what, help) = n.ability.said(lang);
            let what = text!("an exported function cannot {what} in {}", device(lang));
            let d = Diag::error(55204, n.place(func.span), what);
            diags.push(
                d.here("only the function of the shader itself can do this")
                    .label(func.span, own)
                    .help(help),
            );
        }
        // The checker has found these stages by what the function calls, and each may lack something else.
        let mut lacking = List::new();
        let known = Stage::ALL.iter().filter(|&&s| stages >> s as u32 & 1 != 0);
        for &stage in known {
            let mut needs = all[f].iter();
            match needs.find(|n| !n.ability.is_there(lang, stage)) {
                Some(n) => lacking.push((stage, n)),
                None => {
                    lacking.clear();
                    break;
                }
            }
        }
        if let Some((stage, n)) = lacking.first() {
            let (what, help) = n.ability.said(lang);
            let what = text!(
                "{} cannot {what}, and this function can run in no other stage",
                stage.title()
            );
            let d = Diag::error(36107, n.place(func.span), what);
            diags.push(d.label(func.span, own).help(help));
        }
    }
}

fn refusal(n: &Needed, lang: Lang, stage: Stage, shader: Span) -> Diag {
    let (what, help) = n.ability.said(lang);
    let is_known = |&l: &Lang| n.ability.is_there(l, stage) && l != Lang::Interp;
    let where_: Text = match Lang::ALL.iter().any(is_known) {
        // Then the next target may do it.
        true => text!(" in {}", device(lang)),
        false => "".into(),
    };
    let what = text!("{} cannot {what}{where_}", stage.title());
    let at = n.place(shader);
    // Only what reads the text later knows these rules, and upstream writes such a text.
    // Some hosts of WGSL outside of browsers let vertex shaders write.
    let is_warning = matches!(
        (lang, n.ability),
        (Lang::Hlsl, Ability::NotedLevel) | (Lang::Wgsl, Ability::Written)
    );
    let d = match is_warning {
        true => Diag::warning(36107, at, what),
        false => Diag::error(36107, at, what),
    };
    d.label(shader, text!("this is the {} shader", stage.name()))
        .help(help)
}

/// What sets the limits for a target.
fn device(lang: Lang) -> &'static str {
    match lang {
        Lang::Spirv | Lang::Glsl => "Vulkan",
        Lang::Hlsl | Lang::Dxil => "Direct3D",
        Lang::Metal => "Metal",
        Lang::Wgsl => "WebGPU",
        Lang::Interp => "the interpreter",
    }
}

fn needed(m: &Module<Mono>, b: &Body<Mono>, id: InstId) -> Option<Ability> {
    let i = &b.insts[id];
    let global = |v: &Val| match v.as_const().map(|c| m.consts.get(c)) {
        Some(Const::Global(g)) => Some(&m.globals[*g]),
        _ => None,
    };
    let is_shared = |v: &Val| global(v).is_some_and(|g| g.space == Space::Shared);
    let is_written = |v: &Val| global(v).is_some_and(|g| writes(m.ty(innermost(&m.types, g.ty))));
    Some(match i.op {
        Op::MeshCounts => Ability::MeshSize,
        // Its data is shared, but nothing is wrong with that if the shader may start meshes.
        Op::DispatchMesh => Ability::MeshStart,
        Op::Interlock => Ability::PixelOrder,
        _ if b.args(id).iter().any(is_shared) => Ability::Shared,
        Op::TexSample | Op::TexFeedback => {
            let s = Sample::from_bits(i.data);
            match (s.level, i.op) {
                (Level::Implicit | Level::Bias, Op::TexFeedback) => Ability::NotedLevel,
                (Level::Implicit, _) if !s.min_level => Ability::Level,
                (Level::Implicit | Level::Bias, _) => Ability::ShiftedLevel,
                _ => return None,
            }
        }
        Op::TexLod => Ability::AskedLevel,
        _ if i.has_slopes() => Ability::Slopes,
        Op::Wave => match Wave::from_bits(i.data) {
            w if w.is_of_quad() => Ability::Quads,
            Wave::LaneCount | Wave::LaneIndex => Ability::Lanes,
            _ => Ability::Waves,
        },
        Op::Barrier => {
            let b = Barrier::from_bits(i.data);
            match (b.sync, b.shared, b.buffers || b.images) {
                _ if b.wave => Ability::Waves,
                (true, ..) => Ability::Wait,
                (_, true, false) => Ability::SharedOrder,
                (_, true, true) => Ability::AllOrder,
                (_, false, _) => Ability::DeviceOrder,
            }
        }
        Op::UniformLoad => Ability::Wait,
        Op::Atomic | Op::TexAtomic => Ability::Atomics,
        _ if b.args(id).iter().any(is_written) => Ability::Written,
        Op::TargetSamples | Op::SamplePosition => Ability::Samples,
        _ if i
            .results
            .iter()
            .any(|v| matches!(m.ty(b.values[v]), Type::CoopMat { .. })) =>
        {
            Ability::CoopMatrices
        }
        _ => return None,
    })
}

/// Takes the memory of a group out of the barriers that only run where there is no group.
///
/// `AllMemoryBarrier` and its like name every kind of memory, whether there is any or not, and targets refuse to order what does not exist.
/// A barrier for this memory alone stays as it is, because nothing of what the program wants would be left.
fn forget_shared_memory(m: &mut Module<Mono>, order: &[FuncId]) {
    // Nobody knows who calls an exported function.
    let mut may_share: Table<FuncId, bool> = m
        .funcs
        .iter()
        .map(|(_, f)| f.inline.is_exported())
        .collect();
    for (_, e) in m.entries.iter().filter(|(_, e)| e.stage.has_groups()) {
        may_share[e.func] = true;
    }
    for &f in order.iter().rev() {
        if !may_share[f] {
            continue;
        }
        let b = &m.funcs[f].body;
        for &id in b.order.as_slice() {
            if b.insts[id].op.names_function() {
                may_share[FuncId(b.insts[id].data)] = true;
            }
        }
    }
    for &f in order.iter().filter(|&&f| !may_share[f]) {
        let b = &mut m.funcs[f].body;
        for k in 0..b.order.len() {
            let i = &mut b.insts[b.order.as_slice()[k]];
            let mut barrier = Barrier::from_bits(i.data);
            if i.op == Op::Barrier && is_partly_shared(barrier) {
                barrier.shared = false;
                i.data = barrier.to_bits();
            }
        }
    }
}
