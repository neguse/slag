//! What the stages around tessellation, geometry and meshes say about themselves beyond a function.

use crate::module::{Count, EntryId, EntryPoint, Expanded, FuncId, Module};
use crate::nodes::Node;
use crate::op::names;
use crate::target::Lang;
use slag_base::{Diag, Span, Table, text};

names! {
    /// What some vertices make together.
    Primitive {
        Point "point",
        Line "line",
        /// A line with the vertices before and after it.
        LineAdj "lineadj",
        Triangle "triangle",
        /// A triangle with the outer vertices of its three neighbours.
        TriangleAdj "triangleadj",
        /// Tessellation makes triangles that are seen from the front in one of two directions.
        TriangleCw "triangle_cw",
        TriangleCcw "triangle_ccw",
    }
}

names! {
    /// What tessellation divides.
    Domain {
        Triangle "tri",
        Quad "quad",
        Isoline "isoline",
    }
}

names! {
    /// How tessellation rounds the number of parts.
    Partitioning {
        Integer "integer",
        Pow2 "pow2",
        FractionalEven "fractional_even",
        FractionalOdd "fractional_odd",
    }
}

names! {
    /// What a stage gives piece by piece while it runs.
    Outlet {
        /// Vertices one after the other, which make points, or strips of lines or triangles.
        Points "points",
        Lines "lines",
        Triangles "triangles",
        /// The vertices, the numbers of vertices and the primitives of a mesh, in any order.
        Vertices "vertices",
        Indices "indices",
        Primitives "primitives",
    }
}

impl Primitive {
    pub fn vertices(self) -> u32 {
        match self {
            Primitive::Point => 1,
            Primitive::Line => 2,
            Primitive::LineAdj => 4,
            Primitive::Triangle | Primitive::TriangleCw | Primitive::TriangleCcw => 3,
            Primitive::TriangleAdj => 6,
        }
    }
}

impl Outlet {
    /// Whether the vertices come one after the other. Otherwise the shader chooses their order by numbers.
    pub fn is_stream(self) -> bool {
        matches!(self, Outlet::Points | Outlet::Lines | Outlet::Triangles)
    }
}

/// How the threads of a group form fours, whose values derivatives and the operations over a quad compare.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Fours {
    /// Four threads whose indices in the group follow each other.
    Rows,
    /// Two threads beside each other and the two below them.
    Quads,
}

impl Fours {
    pub fn name(self) -> &'static str {
        match self {
            Fours::Rows => "rows",
            Fours::Quads => "quads",
        }
    }
    pub fn from_name(s: &str) -> Option<Fours> {
        [Fours::Rows, Fours::Quads]
            .into_iter()
            .find(|f| f.name() == s)
    }
    /// How a target divides a group of this size for derivatives when the source does not say it.
    pub fn natural(threads: [Count; 3], lang: Lang) -> Fours {
        // What only the host knows counts as more than one, because a constant for one thread would be of no use.
        // Direct3D wants quads as soon as the threads have a second direction, whichever it is.
        match threads {
            [_, Count::Known(1), Count::Known(1)] => Fours::Rows,
            [_, Count::Known(1), _] if !lang.is_d3d() => Fours::Rows,
            _ => Fours::Quads,
        }
    }
    /// How a group of this size is divided where a program for `lang` runs. `said` is [`Setup::fours`] of the program that runs.
    ///
    /// The lanes of the four follow each other in their wave on every target, so this also decides which thread has which lane.
    /// Nothing may ask here whether threads are compared: a pass has seen that in the code, and `said` tells it.
    pub fn at_run(said: Option<Fours>, threads: [Count; 3], lang: Lang) -> Fours {
        match lang {
            // Without an execution mode, a quad of Vulkan is four lanes in a row, and drivers number the lanes like the threads.
            Lang::Spirv | Lang::Glsl => said.unwrap_or(Fours::Rows),
            // These have no word for it, so the driver never learns what the source says.
            // Shader models before 6.6 leave it open for a program that only reads from a quad.
            Lang::Hlsl | Lang::Dxil => Fours::natural(threads, lang),
            // Metal does it like this on every device, and WGSL leaves it open.
            Lang::Metal | Lang::Wgsl => Fours::Rows,
            // There is no code that could tell whether anybody compares threads, and only quads make sense of a derivative downwards.
            Lang::Interp => said.unwrap_or(Fours::natural(threads, lang)),
        }
    }
    /// The same for each entry point of a program.
    pub fn of_module<P: Expanded>(m: &Module<P>, lang: Lang) -> Table<EntryId, Fours> {
        let of = |(_, e): (_, &EntryPoint)| Fours::at_run(e.setup.fours, e.threads, lang);
        m.entries.iter().map(of).collect()
    }
    /// Says at `place` that Direct3D divides a group in this way, although the source names the other one.
    pub fn imposed(self, place: Span) -> Diag {
        let (order, name) = match self {
            Fours::Rows => ("rows of four threads", "DerivativeGroupLinear"),
            Fours::Quads => ("quads of 2 by 2 threads", "DerivativeGroupQuad"),
        };
        let what = text!("Direct3D divides a group of this shape into {order}");
        let help = text!("write '[{name}]', or another size of the group");
        Diag::error(55204, place, what).help(help)
    }
    /// Says at `place` that a group of this size cannot be divided. A size of `None` is one that only the host knows.
    pub fn misfit(self, threads: [Option<u32>; 3], place: Span) -> Option<Diag> {
        let is_odd = |n: Option<u32>| n.is_some_and(|n| n % 2 != 0);
        let count = threads
            .into_iter()
            .try_fold(1u32, |all, n| n.map(|n| all.wrapping_mul(n)));
        let [x, y, _] = threads;
        match self {
            Fours::Quads if is_odd(x) || is_odd(y) => Some(
                Diag::error(
                    31210,
                    place,
                    "a group of these threads cannot be divided into quads, which derivatives need",
                )
                .help("make the first two numbers of 'numthreads' multiples of 2"),
            ),
            Fours::Rows if count.is_some_and(|n| n % 4 != 0) => Some(
                Diag::error(
                    31211,
                    place,
                    "a group of these threads cannot be divided into fours, which derivatives need",
                )
                .help("make the number of threads in a group a multiple of 4"),
            ),
            _ => None,
        }
    }
}

/// Whose points an array of a tessellation shader holds. Targets that hand over a patch do not treat it as other arrays.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Patch {
    /// `InputPatch<T, N>`, the points that the hull shader has received.
    Received,
    /// `OutputPatch<T, N>`, the points that the hull shader has made.
    Made,
}

impl Patch {
    pub fn name(self) -> &'static str {
        match self {
            Patch::Received => "received",
            Patch::Made => "made",
        }
    }
    pub fn from_name(s: &str) -> Option<Patch> {
        [Patch::Received, Patch::Made]
            .into_iter()
            .find(|p| p.name() == s)
    }
}

/// How many lanes each wave of a shader has.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lanes {
    /// The device chooses.
    #[default]
    Any,
    Exactly(u32),
    /// The device chooses from the first to the second number. The third is the best one for the shader, if it knows that.
    Within(u32, u32, Option<u32>),
}

impl Lanes {
    /// The fewest and the most lanes that a wave can have.
    pub fn ends(self) -> Option<(u32, u32)> {
        match self {
            Lanes::Any => None,
            Lanes::Exactly(n) => Some((n, n)),
            Lanes::Within(fewest, most, _) => Some((fewest, most)),
        }
    }
    /// The number to take where the choice is free.
    pub fn choice(self) -> Option<u32> {
        match self {
            Lanes::Any => None,
            Lanes::Exactly(n) | Lanes::Within(_, _, Some(n)) | Lanes::Within(n, _, None) => Some(n),
        }
    }
}

/// What an entry point says about itself in attributes. Zero and `None` stand for what is missing.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Setup {
    /// What a geometry shader receives.
    pub takes: Option<Primitive>,
    /// What the vertices make that the stage gives.
    pub gives: Option<Primitive>,
    /// The vertices that the stage gives at most. A hull shader gives exactly so many control points.
    pub vertices: u32,
    /// The primitives that a mesh has at most.
    pub primitives: u32,
    /// How often a geometry shader runs for each primitive.
    pub instances: u32,
    pub domain: Option<Domain>,
    pub partitioning: Option<Partitioning>,
    /// No edge is divided into more parts.
    pub max_factor: Option<f32>,
    /// The function of a hull shader that runs once for a patch.
    pub patch: Option<FuncId>,
    pub lanes: Lanes,
    /// `None` when the threads of a group do not compare values, or when the target decides. [`Fours::at_run`] knows what the group does then.
    pub fours: Option<Fours>,
    /// The samples that a fragment shader sees as covered are those that passed the early tests.
    pub post_depth: bool,
    /// A quad always has four threads, also where the primitive covers less.
    pub full_quads: bool,
    /// Derivatives are defined where any thread of the quad arrives.
    pub quad_slopes: bool,
    /// Threads that part meet again as soon as the source says so.
    pub reconverges: bool,
    /// Set for a node of a work graph, and only for that.
    pub node: Option<Node>,
}
