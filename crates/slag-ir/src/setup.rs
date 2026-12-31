//! What the stages around tessellation, geometry and meshes say about themselves beyond a function.

use crate::module::{Count, FuncId};
use crate::nodes::Node;
use crate::op::names;
use crate::target::{Lang, Platform};
use slag_base::{Diag, Span, text};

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
    /// How a target that looks at the shape of a group divides one of this size when the source does not say it.
    pub fn natural(threads: [Count; 3], lang: Lang) -> Fours {
        // What only the host knows counts as more than one, because a constant for one thread would be of no use.
        // Direct3D wants quads as soon as the threads have a second direction, whichever it is.
        match threads {
            [_, Count::Known(1), Count::Known(1)] => Fours::Rows,
            [_, Count::Known(1), _] if !lang.is_d3d() => Fours::Rows,
            _ => Fours::Quads,
        }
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

/// What is known about the [`Fours`] of a group.
///
/// Before the passes it is what the source says. After them it is what the target does with the code.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Divided {
    /// Nothing says it. If threads are compared all the same, a quad has four in a row.
    /// Code for Direct3D compares none then.
    #[default]
    Unsaid,
    /// These, whatever version the code is for.
    Into(Fours),
    /// The code reads across quads, and its shader model decides which threads form one.
    ///
    /// Only the passes for Direct3D write this.
    /// They do not know the shader model, because without a choice of the host it is the oldest one that is enough for all that comes into one code.
    ByModel,
}

impl Divided {
    pub fn name(self) -> Option<&'static str> {
        match self {
            Divided::Unsaid => None,
            Divided::Into(fours) => Some(fours.name()),
            Divided::ByModel => Some("by_model"),
        }
    }
    pub fn from_name(s: &str) -> Option<Divided> {
        [Fours::Rows, Fours::Quads]
            .map(Divided::Into)
            .into_iter()
            .chain([Divided::ByModel])
            .find(|d| d.name() == Some(s))
    }
    /// The fours that hold for every version.
    pub fn named(self) -> Option<Fours> {
        match self {
            Divided::Into(fours) => Some(fours),
            Divided::Unsaid | Divided::ByModel => None,
        }
    }
    /// The fours of a group of this size in finished code, which has the version of `platform`.
    ///
    /// Before shader model 6.6 any threads can form a quad, so four in a row are right.
    /// A version of zero counts as one from before it. HLSL has it when the host has not said which shader model the text is for.
    pub fn in_code(self, threads: [Count; 3], platform: &Platform) -> Fours {
        match self {
            Divided::Into(fours) => fours,
            Divided::ByModel if platform.version >= (6, 6) => {
                let natural = Fours::natural(threads, platform.lang);
                // Nothing in the code needs four whole threads, so the target also takes a group that it cannot divide.
                // Naming its shape here would end a run at a derivative that the code no longer has.
                let misfit = natural.misfit(threads.map(Count::known), Span::NONE);
                misfit.map_or(natural, |_| Fours::Rows)
            }
            Divided::Unsaid | Divided::ByModel => Fours::Rows,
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
    /// Which threads of the group form quads.
    pub fours: Divided,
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
