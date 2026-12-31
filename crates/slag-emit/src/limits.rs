//! What Direct3D 12 does not allow in any shader model.
//!
//! The DXIL emitter asks about its finished code, and refuses what the validator of Direct3D would refuse.
//! HLSL goes to a compiler that finds the same later, and that can also write code for devices that allow more.
//! So [`warn`] only warns there, but with the place in the source, which the other compiler does not know.

use crate::Length;
use crate::dxil::look_ahead;
use crate::sizes::{size_of, stride_of};
use slag_base::{Code, Diag, Diags, List, Loc, Map, Names, Set, Severity, Span, Table, Text, text};
use slag_ir::*;

/// Bytes of one element of a structured buffer.
const ELEMENT: u32 = 2048;
/// Bytes of a constant buffer.
const CONSTANTS: u32 = 1 << 16;
/// Bytes of all `groupshared` variables.
const SHARED: u32 = 1 << 15;
const SHARED_BY_MESH: u32 = 28 << 10;
/// Threads of a group in each direction, and all together.
const THREADS: [u32; 3] = [1024, 1024, 64];
const ALL_THREADS: u32 = 1024;
/// The same for each direction and for all of them in mesh and amplification shaders.
const THREADS_OF_MESH: u32 = 128;
/// Numbers of one vector in HLSL.
const LANES: u32 = 1024;

/// The number of upstream for what goes beyond a shader model.
pub(crate) const BEYOND: u32 = 55204;

pub(crate) fn exceeds(at: Span, what: Text, help: impl Into<Text>) -> Diag {
    Diag::error(BEYOND, at, what).help(help)
}

/// Refuses a program with a node and a cooperative matrix. The first shader model with such matrices has no work graphs any more.
///
/// If the host has chosen a shader model, the one that it lacks is reported before.
pub(crate) fn nodes_beside_matrices(m: &Module<Target>, entries: &[EntryId], diags: &mut Diags) {
    let entries = entries.iter().map(|&e| &m.entries[e]);
    let Some(node) = entries.clone().find(|e| e.stage == Stage::Node) else {
        return;
    };
    let is_exported = |f: &FuncId| m.funcs[*f].inline.is_exported();
    let starts = entries
        .flat_map(|e| [Some(e.func), e.setup.patch])
        .flatten();
    let (funcs, _) = m.reached(starts.chain(m.funcs.ids().filter(is_exported)));
    let is_matrix = |t: TypeId| matches!(m.ty(t), Type::CoopMat { .. });
    let is_filled = |c: ConstId| match *m.consts.get(c) {
        Const::Zero(t) | Const::Undef(t) | Const::Composite(t, _) => is_matrix(t),
        _ => false,
    };
    for &f in funcs.iter() {
        let b = &m.funcs[f].body;
        let user = b.walk().into_iter().find(|&i| {
            let mut given = b.args(i).iter().filter_map(|a| a.as_const());
            b.insts[i].results.iter().any(|v| is_matrix(b.values[v])) || given.any(is_filled)
        });
        if let Some(i) = user {
            let what =
                "cooperative matrices need shader model 6.10, which has no work graphs any more";
            let help =
                "compile the nodes in one program, and what has cooperative matrices in another";
            let at = Span::at(b.insts[i].loc, 1);
            let node = m.funcs[node.func].span;
            diags.push(
                exceeds(at, what.into(), help).note(node, "this node is in the same program"),
            );
            return;
        }
    }
}

/// Checks the size of a group.
pub(crate) fn threads(stage: Option<Stage>, size: [u32; 3], at: Span) -> Option<Diag> {
    let (most, together) = match stage {
        Some(Stage::Mesh | Stage::Amplification) => ([THREADS_OF_MESH; 3], THREADS_OF_MESH),
        _ => (THREADS, ALL_THREADS),
    };
    // Three numbers of 32 bits can have a product of 96 bits.
    let all = size.iter().map(|&n| n as u128).product::<u128>();
    let mut each = size.iter().zip(most);
    if all <= together as u128 && each.all(|(&n, most)| (1..=most).contains(&n)) {
        return None;
    }
    let ([x, y, z], [a, b, c]) = (size, most);
    Some(exceeds(
        at,
        text!("a group has {x} * {y} * {z} threads, and Direct3D allows {together}"),
        text!(
            "choose at most {a}, {b} and {c} for the directions, and at most {together} for their product"
        ),
    ))
}

/// Checks the bytes of all `groupshared` variables that a shader uses.
pub(crate) fn shared(stage: Option<Stage>, bytes: u64, at: Span) -> Option<Diag> {
    let most = match stage {
        Some(Stage::Mesh) => SHARED_BY_MESH,
        _ => SHARED,
    };
    (bytes > most as u64).then(|| {
        exceeds(
            at,
            text!("the 'groupshared' variables have {bytes} bytes, and Direct3D allows {most}"),
            "use smaller types or a buffer",
        )
    })
}

/// Checks the bytes from one element of a structured buffer to the next.
pub(crate) fn element(name: &str, stride: u32, at: Span) -> Option<Diag> {
    (stride > ELEMENT).then(|| {
        exceeds(
            at,
            text!("an element of the structured buffer '{name}' has {stride} bytes, and Direct3D allows {ELEMENT}"),
            "split the element into several, or use a ByteAddressBuffer",
        )
    })
}

/// Checks the bytes of a constant buffer.
pub(crate) fn constants(name: &str, size: u32, at: Span) -> Option<Diag> {
    (size > CONSTANTS).then(|| {
        exceeds(
            at,
            text!("the constant buffer '{name}' has {size} bytes, and Direct3D allows {CONSTANTS}"),
            "move the large arrays into a structured buffer",
        )
    })
}

/// What messages call a function that something outside of the program starts.
pub(crate) fn title(stage: Option<Stage>) -> &'static str {
    stage.map_or("an exported function", Stage::title)
}

/// Checks who uses a resource that keeps the order of pixels.
///
/// An exported function has no stage, and the linker accepts such a resource wherever fragment shaders call the function.
pub(crate) fn ordered(name: &str, stage: Option<Stage>, at: Span) -> Option<Diag> {
    let other = stage.filter(|s| *s != Stage::Fragment)?;
    Some(exceeds(
        at,
        text!(
            "'{name}' orders the accesses of pixels, and {} has none",
            other.title()
        ),
        "use the type that starts with 'RW' instead",
    ))
}

pub(crate) fn endless(at: Span, who: &str) -> Diag {
    exceeds(
        at,
        text!("this loop never ends, which {who} does not allow"),
        "give the loop a condition or a 'break'",
    )
}

/// Reports variables of one entry point in WGSL that have the same binding.
///
/// In Vulkan a texture and a sampler can share one, so sources for it do that on purpose, and layout only warns.
/// WebGPU refuses the whole program.
pub(crate) fn check_bindings(
    m: &Module<Target>,
    entries: &[EntryId],
    names: &Names,
    diags: &mut Diags,
) {
    for e in entries.iter().map(|&e| &m.entries[e]) {
        let (_, reached) = m.reached([e.func]);
        let mut taken: Map<(u32, u32), GlobalId> = Map::new();
        // In the order of the source, so that the message is at the same place as the warning of layout.
        for g in m.globals.ids().filter(|g| reached.contains(g)) {
            let mut all = m.globals[g].bindings.iter();
            let Some(b) = all.find(|b| b.class == BindClass::Descriptor) else {
                continue;
            };
            let Some(&other) = taken.get(&(b.set, b.index)) else {
                taken.insert((b.set, b.index), g);
                continue;
            };
            let [new, old] = [g, other].map(|g| &m.globals[g]);
            let [a, o] = [new, old].map(|g| names.get(g.name));
            let what = text!(
                "'{a}' and '{o}' both have the binding {} of group {}, and an entry point in WGSL can use only one of them",
                b.index,
                b.set
            );
            // Both parts come from one declaration, and only the number of the texture stands there.
            let is_behind_texture = |s: &Global| {
                let is_texture = |t: &Global| matches!(m.ty(t.ty), Type::Texture(_));
                let mut beside = m
                    .globals
                    .iter()
                    .map(|(_, t)| t)
                    .filter(|t| t.span == s.span);
                matches!(m.ty(s.ty), Type::Sampler { .. }) && beside.any(is_texture)
            };
            let help = match is_behind_texture(new) || is_behind_texture(old) {
                true => {
                    "leave the number behind the one of a combined texture free, because WGSL has no such textures, and the sampler gets that number"
                }
                false => "give one of them another number, or none so that it gets a free one",
            };
            diags.push(
                Diag::error(39001, new.span, what)
                    .label(old.span, text!("'{o}' is here"))
                    .help(help),
            );
        }
    }
}

/// Warns about what browsers refuse in WGSL, while hosts outside of them take it: loops that nothing leaves, and arrays of textures.
pub(crate) fn warn_for_browsers(
    m: &Module<Target>,
    entries: &[EntryId],
    names: &Names,
    diags: &mut Diags,
) {
    let starts = entries
        .iter()
        .flat_map(|&e| [Some(m.entries[e].func), m.entries[e].setup.patch]);
    let is_exported = |f: &FuncId| m.funcs[*f].inline.is_exported();
    let exported = m.funcs.ids().filter(is_exported);
    let (funcs, globals) = m.reached(starts.flatten().chain(exported));
    let is_array = |g: &&GlobalId| {
        let elem = Length::of(m.ty(m.globals[**g].ty)).map(|(elem, _)| m.ty(elem));
        matches!(elem, Some(Type::Texture(_) | Type::Sampler { .. }))
    };
    // One tells the user enough, because the host has to do the same for all of them.
    if let Some(&g) = globals.iter().find(is_array) {
        let g = &m.globals[g];
        let name = names.get(g.name);
        let what = text!("WGSL has no arrays of textures or samplers, so browsers refuse '{name}'");
        diags.push(Diag::warning(56105, g.span, what).help(
            "declare each of them by itself, or put 'enable wgpu_binding_array;' before the code for wgpu",
        ));
    }
    for &f in funcs.iter() {
        let b = &m.funcs[f].body;
        for i in b.walk() {
            if b.insts[i].op == Op::Loop && is_endless(b, i) {
                let mut d = endless(place(m, f, b.insts[i].loc), "WGSL");
                d.severity = Severity::Warning;
                diags.push(d);
            }
        }
    }
}

/// What to say when an entry point asks for the tests of depth and stencil before the shader, and it matters that they come after it.
const LATE_TESTS: Code = Code::own(603);

/// Warns when a shader in WGSL shows that the tests of depth and stencil come after it, although it asks for them before it.
///
/// WebGPU always runs them after the shader. Nobody can tell when the shader gives nothing but colors, because those of hidden pixels are dropped.
pub(crate) fn warn_about_tests(
    m: &Module<Target>,
    entries: &[EntryId],
    names: &Names,
    diags: &mut Diags,
) {
    for e in entries.iter().map(|&e| &m.entries[e]) {
        let Some((at, why)) = e.early_depth.then(|| shows_late_tests(m, e.func)).flatten() else {
            continue;
        };
        let span = m.funcs[e.func].span;
        let what = text!(
            "'{}' asks for the tests of depth and stencil before it runs, and in WGSL they come after it",
            names.get(e.name)
        );
        let d = Diag::new(Severity::Warning, LATE_TESTS, span, what);
        let d = match at == span {
            true => d.here(why),
            false => d.label(at, why),
        };
        diags.push(d.help(
            "compare the depth in the shader itself, or put '@early_depth_test(force)' before the function for wgpu",
        ));
    }
}
/// Where a fragment shader does something that depends on when the tests run, and what.
fn shows_late_tests(m: &Module<Target>, start: FuncId) -> Option<(Span, &'static str)> {
    let func = &m.funcs[start];
    let fields = match m.ty(func.result) {
        Type::Struct(s) => &m.structs[s].fields[..],
        _ => &[],
    };
    let given = func
        .result_io
        .iter()
        .chain(fields.iter().filter_map(|f| f.io.as_ref()));
    let mut systems = given.filter_map(|io| io.system);
    if systems.any(|s| {
        matches!(
            s,
            System::Depth | System::DepthGreaterEqual | System::DepthLessEqual | System::Coverage
        )
    }) {
        return Some((
            func.span,
            "the tests use the depth or the samples that it gives",
        ));
    }
    let (funcs, _) = m.reached([start]);
    funcs.iter().find_map(|&f| {
        let b = &m.funcs[f].body;
        let is_outside = |id: InstId| {
            let space = match b.args(id)[0].operand::<ConstId>() {
                Operand::Value(v) => match m.ty(b.values[v]) {
                    Type::Ptr { space, .. } => space,
                    _ => return false,
                },
                Operand::Const(c) => match m.consts.get(c) {
                    Const::Global(g) => m.globals[*g].space,
                    _ => return false,
                },
            };
            space.is_device() || space == Space::Storage
        };
        b.walk().iter().find_map(|&id| {
            let i = &b.insts[id];
            let why = match i.op {
                Op::Discard => "a pixel that ends here leaves no depth",
                Op::TexStore | Op::TexAtomic => "hidden pixels do this as well",
                Op::Store | Op::StoreSwizzle | Op::Atomic if is_outside(id) => {
                    "hidden pixels do this as well"
                }
                _ => return None,
            };
            Some((place(m, f, i.loc), why))
        })
    })
}

/// What to say when a depth that promises its side comes with the position at the center of the pixel.
pub(crate) fn sided_depth(at: Span) -> Diag {
    exceeds(
        at,
        text!(
            "a fragment shader that promises on which side of the triangle its depth is needs its position at the centroid in Direct3D"
        ),
        "write 'centroid' before the input with 'SV_Position'",
    )
}

/// Checks the hidden counters of the buffers that the functions of a shader use.
pub(crate) fn counters<'a>(
    m: &Module<Target>,
    bodies: impl Iterator<Item = &'a Body<Target>>,
    names: &Names,
) -> List<Diag> {
    // The first place that counts up and the first that counts down.
    let mut counted: Map<GlobalId, [Option<Loc>; 2]> = Map::new();
    for b in bodies {
        let mut defs = None;
        for id in b.walk() {
            let i = &b.insts[id];
            let is_up = match i.op {
                Op::BufAppend => true,
                Op::BufConsume => false,
                Op::BufCount => i.data as i32 > 0,
                _ => continue,
            };
            let defs = defs.get_or_insert_with(|| b.definitions());
            if let Some(g) = resource(m, b, defs, b.args(id)[0]) {
                let places = counted.get_or_insert_with(g, Default::default);
                places[!is_up as usize].get_or_insert(i.loc);
            }
        }
    }
    let mut found = List::new();
    for (g, places) in counted.iter() {
        let (g, own) = (&m.globals[*g], names.get(m.globals[*g].name));
        if g.coherent {
            found.push(exceeds(
                g.span,
                text!("'{own}' is 'globallycoherent' and has a counter, and Direct3D does not allow both"),
                "leave out 'globallycoherent', or count with 'InterlockedAdd' in another buffer",
            ));
        } else if let [Some(up), Some(down)] = *places {
            let (first, second) = (up.min(down), up.max(down));
            let d = exceeds(
                Span::at(second, 1),
                text!(
                    "the counter of '{own}' goes up and down in one shader, and Direct3D allows only one of them"
                ),
                "use another buffer for the other direction",
            );
            found.push(d.label(Span::at(first, 1), "it goes the other way here"));
        }
    }
    found
}

/// The resource behind a handle, unless the handle comes out of a heap.
fn resource(
    m: &Module<Target>,
    b: &Body<Target>,
    defs: &Table<ValueId, Option<InstId>>,
    mut v: Val,
) -> Option<GlobalId> {
    loop {
        if let Some(c) = v.as_const() {
            return match m.consts.get(c) {
                Const::Global(g) => Some(*g),
                _ => None,
            };
        }
        let id = defs[v.as_value()?]?;
        if !matches!(b.insts[id].op, Op::Load | Op::ElemPtr | Op::FieldPtr) {
            return None;
        }
        v = b.args(id)[0];
    }
}

/// What a function does about something that a shader has to do exactly once.
#[derive(Clone, Default)]
struct Once {
    /// The places in this function that do it, also through a call. More than two are no news.
    places: List<Loc>,
    /// Whether it is done whenever the function returns.
    is_sure: bool,
    /// The first place that needs it, but can come before it.
    early: Option<Loc>,
}

/// Follows the code of a shader to see where it does such a thing.
struct Follow<'a> {
    m: &'a Module<Target>,
    does: Op,
    known: Map<FuncId, Once>,
}

impl Follow<'_> {
    fn new(m: &Module<Target>, does: Op) -> Follow<'_> {
        let known = Map::new();
        Follow { m, does, known }
    }
    fn function(&mut self, f: FuncId) -> Once {
        if let Some(once) = self.known.get(&f) {
            return once.clone();
        }
        let mut once = Once {
            is_sure: true,
            ..Once::default()
        };
        let b = &self.m.funcs[f].body;
        self.region(b, b.root, false, &mut Map::new(), &mut once);
        self.known.insert(f, once.clone());
        once
    }
    /// `left` tells for each statement that code has left, or gone on with, whether it was done on all ways there.
    fn region(
        &mut self,
        b: &Body<Target>,
        r: RegionId,
        mut is_done: bool,
        left: &mut Map<(InstId, Op), bool>,
        once: &mut Once,
    ) {
        for &id in b.insts_of(r) {
            let i = &b.insts[id];
            match i.op {
                op if op == self.does => {
                    once.places.push(i.loc);
                    is_done = true;
                }
                Op::OutletSet | Op::OutletPtr if !is_done => {
                    once.early.get_or_insert(i.loc);
                }
                Op::Call => {
                    let called = self.function(FuncId(i.data));
                    if !is_done {
                        once.early = once.early.or(called.early);
                    }
                    match called.places.len() {
                        0 => {}
                        // Two calls of such a function are two places.
                        1 => once.places.push(i.loc),
                        _ => once.places.extend(called.places.iter().copied()),
                    }
                    is_done |= called.is_sure && !called.places.is_empty();
                }
                Op::Return => {
                    once.is_sure &= is_done;
                    return;
                }
                Op::Break | Op::Continue => {
                    let to = (InstId(i.data), i.op);
                    let before = left.get(&to).copied().unwrap_or(true);
                    left.insert(to, before && is_done);
                    return;
                }
                op if op.is_terminator() => return,
                op if op.has_regions() => {
                    for (k, r) in i.regions.iter().enumerate() {
                        // What is done stays done, so a repetition or the case before knows no less.
                        let start = match (op, k) {
                            (Op::Loop, 1) => left.get(&(id, Op::Continue)).copied(),
                            _ => Some(is_done),
                        };
                        if let Some(start) = start {
                            self.region(b, r, start, left, once);
                        }
                    }
                    match left.get(&(id, Op::Break)) {
                        Some(&done) => is_done = done,
                        None => return,
                    }
                }
                _ => {}
            }
        }
    }
}

/// Checks where a mesh shader says how large its mesh is.
pub(crate) fn sizes_of_mesh(m: &Module<Target>, f: FuncId) -> Option<Diag> {
    let once = Follow::new(m, Op::MeshCounts).function(f);
    let (at, what, help) = match (&once.places[..], once.early) {
        ([_, second, ..], _) => (
            *second,
            "a mesh shader calls 'SetMeshOutputCounts' in several places, and Direct3D allows one",
            "compute both numbers first, and call it once with them",
        ),
        ([], Some(at)) => (
            at,
            "a mesh shader gives something without saying how much",
            "call 'SetMeshOutputCounts' before the first vertex or primitive",
        ),
        (_, Some(at)) => (
            at,
            "a mesh shader can come to this output without having said how many there are",
            "call 'SetMeshOutputCounts' before it, where every thread passes",
        ),
        _ => return None,
    };
    Some(exceeds(place(m, f, at), what.into(), help))
}

/// Checks where an amplification shader starts its meshes.
pub(crate) fn dispatches(m: &Module<Target>, f: FuncId) -> Option<Diag> {
    let once = Follow::new(m, Op::DispatchMesh).function(f);
    let (at, what, help) = match once.places[..] {
        [] => (
            Loc::NONE,
            "an amplification shader never calls 'DispatchMesh'",
            "call it once at the end",
        ),
        [at] if !once.is_sure => (
            at,
            "an amplification shader calls 'DispatchMesh' only sometimes, and Direct3D wants it always",
            "call it once at the end, with zeros where nothing should be drawn",
        ),
        [_] => return None,
        [_, second, ..] => (
            second,
            "an amplification shader calls 'DispatchMesh' in several places, and Direct3D allows one",
            "compute the numbers first, and call it once with them",
        ),
    };
    Some(exceeds(place(m, f, at), what.into(), help))
}

/// A place in a shader. Code without a place of its own is reported at the function.
fn place(m: &Module<Target>, f: FuncId, at: Loc) -> Span {
    match at.is_unknown() {
        true => m.funcs[f].span,
        false => Span::at(at, 1),
    }
}

/// Warns about the entry points and the exported functions of a file in HLSL that a compiler refuses for Direct3D.
pub(crate) fn warn(m: &Module<Target>, entries: &[EntryId], names: &Names, diags: &mut Diags) {
    let mut found: List<Diag> = List::new();
    for &e in entries {
        let start = &m.entries[e];
        look_at(m, start.func, Some(start), names, &mut found);
        found.append(&mut look_ahead(m, e, names));
    }
    for (f, func) in m.funcs.iter() {
        if let Inline::Exported(_) = func.inline {
            look_at(m, f, None, names, &mut found);
        }
    }
    let longest = m.types.iter().filter_map(|(_, t)| match t {
        Type::CoopVec { len, .. } => Some(len),
        _ => None,
    });
    if let (Some(n), Some(&e)) = (longest.max().filter(|&n| n > LANES), entries.first()) {
        found.push(exceeds(
            m.funcs[m.entries[e].func].span,
            text!("this shader has a vector with {n} numbers, and HLSL allows {LANES}"),
            "divide it into several vectors",
        ));
    }
    for mut d in found {
        d.severity = Severity::Warning;
        diags.push(d);
    }
}

/// Looks at a function that something outside of the file starts. An exported function is no entry point.
fn look_at(
    m: &Module<Target>,
    func: FuncId,
    entry: Option<&EntryPoint>,
    names: &Names,
    found: &mut List<Diag>,
) {
    let (stage, at) = (entry.map(|e| e.stage), m.funcs[func].span);
    let starts = [Some(func), entry.and_then(|e| e.setup.patch)];
    let (funcs, globals) = m.reached(starts.into_iter().flatten());
    let has_group = stage.is_some_and(Stage::has_groups);
    let size = match entry.map(|e| e.threads.map(|n| n.known())) {
        Some([Some(x), Some(y), Some(z)]) if has_group => Some([x, y, z]),
        _ => None,
    };
    found.extend(size.and_then(|size| threads(stage, size, at)));
    let mut together = 0u64;
    for &g in globals.iter() {
        let g = &m.globals[g];
        if g.space == Space::Shared {
            together = together.saturating_add(bytes_of(m, g.ty));
        }
        look_at_resource(m, stage, g, names, found);
    }
    found.extend(shared(stage, together, at));
    let bodies = funcs.iter().map(|&f| &m.funcs[f].body);
    found.append(&mut counters(m, bodies, names));
    let gives = |f: &FuncId| {
        m.funcs[*f]
            .body
            .walk()
            .iter()
            .any(|&i| m.funcs[*f].body.insts[i].op == Op::EmitVertex)
    };
    if stage == Some(Stage::Geometry) && !funcs.iter().any(gives) {
        found.push(exceeds(
            at,
            "a geometry shader never gives a vertex, which the compilers of HLSL do not allow"
                .into(),
            "call 'Append' for each vertex, or leave the geometry shader out",
        ));
    }
    let mut slope: Option<Loc> = None;
    // What a subpass gives is told where it is declared.
    let mut only_other = List::from([Op::SubpassLoad]);
    for &f in funcs.iter() {
        let b = &m.funcs[f].body;
        for i in b.walk() {
            let loc = b.insts[i].loc;
            if b.insts[i].has_slopes() {
                slope.get_or_insert(loc);
            }
            match b.insts[i].op {
                Op::Loop if is_endless(b, i) => found.push(endless(Span::at(loc, 1), "Direct3D")),
                op if !only_other.contains(&op) => {
                    if let Some((what, help)) = refusal(op) {
                        only_other.push(op);
                        found.push(exceeds(Span::at(loc, 1), what.into(), help));
                    }
                }
                _ => {}
            }
        }
    }
    if let (Some(slope), Some(size)) = (slope, size) {
        let fours = Fours::natural(size.map(Count::Known), Lang::Dxil);
        found.extend(fours.misfit(size.map(Some), Span::at(slope, 1)));
    }
}

/// What no shader of Direct3D 12 can do, and what to do without it.
pub(crate) fn refusal(op: Op) -> Option<(&'static str, &'static str)> {
    let write = "leave it out for Direct3D, and write what you want to know to a buffer";
    Some(match op {
        Op::Printf => ("Direct3D 12 has no 'printf'", write),
        Op::Abort => ("Direct3D 12 has no 'abort'", write),
        Op::SubpassLoad => (
            "Direct3D 12 has no attachments of a subpass",
            "read the image as a 'Texture2D', with 'Load' at the position of the pixel",
        ),
        Op::Clock => (
            "Direct3D 12 has no clock that a shader can read",
            "measure the time outside of the shader, with a query for timestamps",
        ),
        _ => return None,
    })
}

fn look_at_resource(
    m: &Module<Target>,
    stage: Option<Stage>,
    g: &Global,
    names: &Names,
    found: &mut List<Diag>,
) {
    let mut t = m.ty(g.ty);
    while let Some((elem, _)) = Length::of(t) {
        t = m.ty(elem);
    }
    let name = names.get(g.name);
    let access = match t {
        Type::Texture(t) => t.access,
        Type::StructuredBuffer { access, .. } | Type::ByteBuffer { access } => access,
        _ => Access::Read,
    };
    if access == Access::Ordered
        && let Some(d) = ordered(name, stage, g.span)
    {
        found.push(d);
        return;
    }
    if matches!(t, Type::Texture(t) if t.shape == TexShape::Subpass) {
        let missing = refusal(Op::SubpassLoad);
        found.extend(missing.map(|(what, help)| exceeds(g.span, what.into(), help)));
        return;
    }
    found.extend(match t {
        Type::StructuredBuffer { elem, rules, .. } => {
            element(name, stride_of(m, elem, rules).0, g.span)
        }
        Type::ConstantBuffer { elem, .. } => constants(name, size_of(m, elem), g.span),
        _ => None,
    });
}

/// Bytes of a variable that the threads share. The room between members does not count, so this is never too much.
fn bytes_of(m: &Module<Target>, t: TypeId) -> u64 {
    match m.ty(t) {
        Type::Array { elem, len, .. } => bytes_of(m, elem).saturating_mul(len as u64),
        Type::Struct(s) => {
            let fields = m.structs[s].fields.iter();
            fields.fold(0, |n, f| n.saturating_add(bytes_of(m, f.ty)))
        }
        t => {
            // A `bool` has the room of a whole number.
            let bytes = t.scalar().map_or(0, |s| match s {
                Scalar::Bool => 4,
                s => s.bits() / 8,
            });
            let numbers = match t {
                Type::Matrix { rows, cols, .. } => rows as u32 * cols as u32,
                t => t.width().unwrap_or(0),
            };
            bytes as u64 * numbers as u64
        }
    }
}

/// Whether a loop repeats although nothing in it leads out.
fn is_endless(b: &Body<Target>, id: InstId) -> bool {
    let mut repeats = false;
    let mut inside: Set<InstId> = Set::new();
    let mut todo: List<RegionId> = b.insts[id].regions.iter().collect();
    while let Some(r) = todo.pop() {
        for &i in b.insts_of(r) {
            let inst = &b.insts[i];
            inside.insert(i);
            todo.extend(inst.regions.iter());
            let to = InstId(inst.data);
            match inst.op {
                Op::Return | Op::Unreachable => return false,
                Op::Continue if to == id => repeats = true,
                Op::Break | Op::Continue if !inside.contains(&to) => return false,
                _ => {}
            }
        }
    }
    repeats
}
