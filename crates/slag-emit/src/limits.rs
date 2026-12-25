//! What Direct3D 12 does not allow in any shader model.
//!
//! The DXIL emitter asks about its finished code, and refuses what the validator of Direct3D would refuse.
//! HLSL goes to a compiler that finds the same later, and that can also write code for devices that allow more.
//! So [`warn`] only warns there, but with the place in the source, which the other compiler does not know.

use crate::sizes::{size_of, stride_of};
use crate::{Length, reached};
use slag_base::{Diag, Diags, List, Loc, Names, Set, Severity, Span, Text, text};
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

pub(crate) fn exceeds(at: Span, what: Text, help: impl Into<Text>) -> Diag {
    Diag::error(55204, at, what).help(help)
}

/// Checks the size of a group.
pub(crate) fn threads(stage: Option<Stage>, size: [u32; 3], at: Span) -> Option<Diag> {
    let (most, together) = match stage {
        Some(Stage::Mesh | Stage::Amplification) => ([THREADS_OF_MESH; 3], THREADS_OF_MESH),
        _ => (THREADS, ALL_THREADS),
    };
    let all = size.iter().map(|&n| n as u64).product::<u64>();
    let mut each = size.iter().zip(most);
    if all <= together as u64 && each.all(|(&n, most)| (1..=most).contains(&n)) {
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
            text!("the `groupshared` variables have {bytes} bytes, and Direct3D allows {most}"),
            "use smaller types or a buffer",
        )
    })
}

/// Checks the bytes from one element of a structured buffer to the next.
pub(crate) fn element(name: &str, stride: u32, at: Span) -> Option<Diag> {
    (stride > ELEMENT).then(|| {
        exceeds(
            at,
            text!("an element of the structured buffer `{name}` has {stride} bytes, and Direct3D allows {ELEMENT}"),
            "split the element into several, or use a ByteAddressBuffer",
        )
    })
}

/// Checks the bytes of a constant buffer.
pub(crate) fn constants(name: &str, size: u32, at: Span) -> Option<Diag> {
    (size > CONSTANTS).then(|| {
        exceeds(
            at,
            text!("the constant buffer `{name}` has {size} bytes, and Direct3D allows {CONSTANTS}"),
            "move the large arrays into a structured buffer",
        )
    })
}

/// What to say when anything but a fragment shader uses a resource that keeps the order of pixels.
pub(crate) fn ordered(name: &str, title: &str, at: Span) -> Diag {
    exceeds(
        at,
        text!("`{name}` orders the accesses of pixels, and {title} has none"),
        "use the type that starts with `RW` instead",
    )
}

pub(crate) fn endless(at: Span) -> Diag {
    exceeds(
        at,
        text!("this loop never ends, which Direct3D does not allow"),
        "give the loop a condition or a `break`",
    )
}

/// What to say when a depth that promises its side comes with the position at the center of the pixel.
pub(crate) fn sided_depth(at: Span) -> Diag {
    exceeds(
        at,
        text!(
            "a fragment shader that promises on which side of the triangle its depth is needs its position at the centroid in Direct3D"
        ),
        "write `centroid` before the input with `SV_Position`",
    )
}

/// Checks in how many places an amplification shader starts its meshes.
pub(crate) fn dispatches(places: &[Loc], at: Span) -> Option<Diag> {
    match *places {
        [] => Some(exceeds(
            at,
            text!("an amplification shader never calls `DispatchMesh`"),
            "call it once at the end",
        )),
        [_] => None,
        [.., last] => Some(exceeds(
            Span::at(last, 1),
            text!(
                "an amplification shader calls `DispatchMesh` in several places, and Direct3D allows one"
            ),
            "compute the numbers first, and call it once with them",
        )),
    }
}

/// Warns about the entry points of a file in HLSL that a compiler refuses for Direct3D.
pub(crate) fn warn(m: &Module<Target>, entries: &[EntryId], names: &Names, diags: &mut Diags) {
    let mut found: List<Diag> = List::new();
    for &e in entries {
        look_at(m, &m.entries[e], names, &mut found);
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

fn look_at(m: &Module<Target>, e: &EntryPoint, names: &Names, found: &mut List<Diag>) {
    let (stage, at) = (Some(e.stage), m.funcs[e.func].span);
    let starts = [Some(e.func), e.setup.patch].into_iter().flatten();
    let (funcs, globals) = reached(m, starts);
    let has_group = matches!(
        e.stage,
        Stage::Compute | Stage::Mesh | Stage::Amplification | Stage::Node
    );
    let size = match e.threads.map(|n| n.known()) {
        [Some(x), Some(y), Some(z)] if has_group => Some([x, y, z]),
        _ => None,
    };
    found.extend(size.and_then(|size| threads(stage, size, at)));
    let mut together = 0u64;
    for &g in globals.iter() {
        let g = &m.globals[g];
        if g.space == Space::Shared {
            together = together.saturating_add(bytes_of(m, g.ty));
        }
        look_at_resource(m, e, g, names, found);
    }
    found.extend(shared(stage, together, at));
    let mut dispatched = List::new();
    let mut slope: Option<Loc> = None;
    for &f in funcs.iter() {
        let b = &m.funcs[f].body;
        for i in b.walk() {
            let loc = b.insts[i].loc;
            if b.insts[i].has_slopes() {
                slope.get_or_insert(loc);
            }
            match b.insts[i].op {
                Op::Loop if is_endless(b, i) => found.push(endless(Span::at(loc, 1))),
                Op::DispatchMesh => dispatched.push(loc),
                _ => {}
            }
        }
    }
    if let (Some(slope), Some(size), Stage::Compute) = (slope, size, e.stage) {
        let fours = match size {
            [_, 1, 1] => Fours::Rows,
            _ => Fours::Quads,
        };
        found.extend(fours.misfit(size.map(Some), Span::at(slope, 1)));
    }
    if e.stage == Stage::Amplification {
        found.extend(dispatches(&dispatched, at));
    }
    if e.stage == Stage::Fragment && has_sided_depth(m, &m.funcs[e.func]) {
        found.push(sided_depth(at));
    }
}

fn look_at_resource(
    m: &Module<Target>,
    e: &EntryPoint,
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
    if access == Access::Ordered && e.stage != Stage::Fragment {
        found.push(ordered(name, e.stage.title(), g.span));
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

/// Whether a shader promises the side of its depth, but gets its position for the center of the pixel.
fn has_sided_depth(m: &Module<Target>, f: &Func<Target>) -> bool {
    let values = |t: TypeId, io: Option<Io>| -> List<Io> {
        match (io, m.ty(t)) {
            (Some(io), _) => [io].into_iter().collect(),
            (None, Type::Struct(s)) => m.structs[s].fields.iter().filter_map(|f| f.io).collect(),
            _ => List::new(),
        }
    };
    let is_sided = |io: &Io| {
        matches!(
            io.system,
            Some(System::DepthGreaterEqual | System::DepthLessEqual)
        )
    };
    let mut given = values(f.result, f.result_io);
    let mut taken = List::new();
    for (p, v) in f.params.iter().zip(f.body.params().iter()) {
        let (t, is_input) = match m.ty(f.body.values[v]) {
            Type::Ptr { to, .. } => (to, p.mode != Mode::Out),
            _ => (f.body.values[v], true),
        };
        match is_input {
            true => taken.append(&mut values(t, p.io)),
            false => given.append(&mut values(t, p.io)),
        }
    }
    let by_sample = |io: &Io| io.interp.sample || io.system == Some(System::SampleIndex);
    let is_central = |io: &Io| io.system == Some(System::Position) && !io.interp.centroid;
    given.iter().any(is_sided) && taken.iter().any(is_central) && !taken.iter().any(by_sample)
}
