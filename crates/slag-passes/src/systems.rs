//! What each target gives and takes as values of the hardware.

use slag_ir::*;

/// Where a value stands in what a shader takes and gives.
///
/// The same stage can have a value in one place and not in the other, so a stage and a direction do not say enough.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Site {
    /// The shader takes it once each time it runs.
    #[default]
    Input,
    /// Each vertex or point that the shader takes has one.
    Corner,
    /// The function takes it that a hull shader runs once for a patch.
    Fold,
    /// The shader gives it, or each vertex that the shader makes has one.
    Output,
    /// A hull shader gives it for a whole patch.
    Patch,
    /// Each primitive of a mesh has one.
    Primitive,
}

impl Site {
    pub fn is_output(self) -> bool {
        matches!(self, Site::Output | Site::Patch | Site::Primitive)
    }
}

/// The type that the target gives a value. `declared` counts where the target leaves the choice to the shader.
pub fn system_type(p: &Platform, s: System, declared: Type) -> Type {
    match s {
        System::Position => Type::Vector(Scalar::F32, 4),
        System::Depth | System::DepthGreaterEqual | System::DepthLessEqual | System::PointSize => {
            Type::Scalar(Scalar::F32)
        }
        System::Barycentrics => Type::Vector(Scalar::F32, 3),
        System::PointCoord | System::SamplePosition => Type::Vector(Scalar::F32, 2),
        System::FragSize => Type::Vector(Scalar::I32, 2),
        System::FragInvocationCount => Type::Scalar(Scalar::I32),
        System::IsFrontFace => Type::Scalar(Scalar::Bool),
        System::InnerCoverage if p.lang.is_khronos() => Type::Scalar(Scalar::Bool),
        System::DispatchThreadId
        | System::GroupId
        | System::GroupThreadId
        | System::GroupCount
        | System::GroupSize => Type::Vector(Scalar::U32, 3),
        System::CullPrimitive => Type::Scalar(Scalar::Bool),
        System::DomainLocation if p.lang.is_khronos() => Type::Vector(Scalar::F32, 3),
        System::Target
        | System::ClipDistance
        | System::CullDistance
        | System::TessFactor
        | System::InsideTessFactor
        | System::PrimitiveIndices
        | System::MeshPayload
        | System::DomainLocation => declared,
        _ => Type::Scalar(Scalar::U32),
    }
}

/// Whether a shader can have a value of the program in this place.
///
/// Where nothing comes before a stage, nobody could give it. Where vertices come, each of them brings its own.
pub fn has_values(stage: Stage, site: Site) -> bool {
    match site {
        Site::Input => matches!(stage, Stage::Vertex | Stage::Domain | Stage::Fragment),
        Site::Fold => false,
        _ => true,
    }
}

/// Whether a shader gives values itself, and not only through the vertices that it makes or through memory.
pub fn gives_values(stage: Stage) -> bool {
    use Stage::{Domain, Fragment, Hull, Vertex};
    matches!(stage, Vertex | Hull | Domain | Fragment)
}

/// Whether the target has the value in this place.
pub fn has_system(p: &Platform, s: System, stage: Stage, site: Site) -> bool {
    use Stage::{Amplification, Compute, Domain, Fragment, Geometry, Hull, Mesh, Node, Vertex};
    let (khronos, d3d) = (p.lang.is_khronos(), p.lang.is_d3d());
    let (metal, wgsl) = (p.lang == Lang::Metal, p.lang == Lang::Wgsl);
    let takes = |all: &[Stage]| site == Site::Input && all.contains(&stage);
    let gives = |all: &[Stage]| site == Site::Output && all.contains(&stage);
    // What is the same for a whole patch can also be asked for by the function that runs once for it.
    let is_taken = matches!(site, Site::Input | Site::Fold);
    let of_corner = site == Site::Corner;
    let of_primitive = site == Site::Primitive;
    // Direct3D hands on some values of the hardware like those of the program where the hardware does not read them.
    let of_patch = site == Site::Patch && d3d;
    // The stages whose vertices reach the rasterizer or the next of them.
    const VERTICES: [Stage; 5] = [Vertex, Hull, Domain, Geometry, Mesh];
    const GROUPS: [Stage; 4] = [Compute, Mesh, Amplification, Node];
    match s {
        System::Position => gives(&VERTICES) || of_corner || takes(&[Fragment]) || of_patch,
        // The tiles of Metal can be read while they are drawn to.
        System::Target => gives(&[Fragment]) || takes(&[Fragment]) && metal,
        System::Depth | System::DepthGreaterEqual | System::DepthLessEqual => gives(&[Fragment]),
        System::Coverage => takes(&[Fragment]) || gives(&[Fragment]),
        System::InnerCoverage => takes(&[Fragment]) && !wgsl,
        System::StencilRef => gives(&[Fragment]) && !wgsl,
        System::IsFrontFace => takes(&[Fragment]) || gives(&[Geometry]) && d3d,
        System::SampleIndex => takes(&[Fragment]),
        System::VertexId
        | System::InstanceId
        | System::VulkanVertexId
        | System::VulkanInstanceId => takes(&[Vertex]),
        System::StartVertex | System::StartInstance => {
            takes(&[Vertex]) && (khronos || metal || d3d && p.allows((6, 8)))
        }
        System::DrawIndex => takes(&[Vertex, Mesh, Amplification]) && khronos,
        System::PrimitiveId => {
            let is_input = takes(&[Hull, Domain, Geometry, Fragment]) || site == Site::Fold;
            (is_input || gives(&[Geometry]) || of_primitive) && !wgsl
        }
        System::Barycentrics => takes(&[Fragment]) && !wgsl,
        System::ViewId => is_taken && !wgsl && !matches!(stage, Compute | Node),
        System::ViewportArrayIndex | System::RenderTargetArrayIndex => {
            let is_last = gives(&[Vertex, Domain, Geometry]) || of_primitive;
            let is_handed_on = (gives(&[Hull]) || of_corner) && d3d || of_patch;
            (is_last || takes(&[Fragment]) || is_handed_on) && !wgsl
        }
        System::ClipDistance => {
            gives(&VERTICES) || (of_corner || takes(&[Fragment])) && (khronos || d3d) || of_patch
        }
        System::CullDistance => {
            (gives(&VERTICES) || of_corner || takes(&[Fragment])) && (khronos || d3d) || of_patch
        }
        System::PointSize => gives(&VERTICES) && (khronos || metal) || of_corner && khronos,
        System::PointCoord => takes(&[Fragment]) && (khronos || metal),
        System::ShadingRate => {
            let is_last = gives(&[Vertex, Geometry]) || of_primitive;
            let is_handed_on = (gives(&[Hull, Domain]) || of_corner) && d3d;
            (is_last || takes(&[Fragment])) && (khronos || d3d) || is_handed_on
        }
        System::DispatchThreadId | System::GroupId | System::GroupThreadId | System::GroupIndex => {
            takes(&GROUPS)
        }
        System::GroupCount => takes(&GROUPS) && (khronos || wgsl),
        System::WaveLaneCount | System::WaveLaneIndex => {
            let is_there = match p.lang {
                Lang::Metal => stage != Vertex,
                Lang::Wgsl => matches!(stage, Compute | Fragment),
                _ => true,
            };
            is_taken && is_there
        }
        System::QuadLaneIndex => site == Site::Input && (khronos || metal),
        System::WaveIndex => takes(&GROUPS) && !d3d,
        System::WaveCount => takes(&GROUPS) && (khronos || wgsl),
        System::DeviceIndex => is_taken && khronos,
        System::FragSize | System::FragInvocationCount | System::SamplePosition => {
            takes(&[Fragment]) && khronos
        }
        System::GsInstanceId => takes(&[Geometry]),
        System::OutputControlPointId => takes(&[Hull]),
        System::TessFactor | System::InsideTessFactor => site == Site::Patch || takes(&[Domain]),
        System::DomainLocation => takes(&[Domain]),
        System::CullPrimitive => of_primitive,
        System::PrimitiveIndices => gives(&[Mesh]),
        System::MeshPayload => takes(&[Mesh]),
        // The entry point says it itself.
        System::GroupSize => false,
    }
}

/// Where else among what the shader takes, or among what it gives, the target has the value.
pub fn other_site(p: &Platform, s: System, stage: Stage, site: Site) -> Option<Site> {
    let all: &[Site] = match (site.is_output(), stage) {
        (false, Stage::Hull | Stage::Domain | Stage::Geometry) => &[Site::Input, Site::Corner],
        (false, _) => &[Site::Input],
        (true, Stage::Hull) => &[Site::Output, Site::Patch],
        (true, Stage::Mesh) => &[Site::Output, Site::Primitive],
        (true, _) => &[Site::Output],
    };
    let is_there = |o: &&Site| **o != site && has_system(p, s, stage, **o);
    all.iter().find(is_there).copied()
}

/// Whether the target has the stage at all.
pub fn has_stage(p: &Platform, stage: Stage) -> bool {
    match stage {
        Stage::Vertex | Stage::Fragment | Stage::Compute => true,
        Stage::Hull | Stage::Domain | Stage::Geometry => p.lang.is_khronos() || p.lang.is_d3d(),
        Stage::Mesh | Stage::Amplification => p.lang != Lang::Wgsl,
        Stage::Node => p.lang.is_d3d(),
        _ => p.lang.is_khronos() || p.lang.is_d3d(),
    }
}

/// How a value is made from those that the target has.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Source {
    Direct,
    Same(System),
    Sum(System, System),
    Difference(System, System),
    /// Threads ask for it with an operation.
    Wave(Wave),
    /// The entry point stores it in a global.
    Entry,
    /// The hardware never sets it.
    Never,
}

/// Direct3D counts vertices and instances from zero in each draw call. The others start at the numbers of the call.
pub fn source_of(p: &Platform, s: System) -> Source {
    let (khronos, d3d) = (p.lang.is_khronos(), p.lang.is_d3d());
    let metal = p.lang == Lang::Metal;
    match s {
        System::VertexId if khronos => {
            Source::Difference(System::VulkanVertexId, System::StartVertex)
        }
        System::InstanceId if khronos || metal => {
            Source::Difference(System::VulkanInstanceId, System::StartInstance)
        }
        // These targets cannot ask for the first number, or upstream does not. The numbers differ only if it is not zero.
        System::VertexId if !d3d => Source::Same(System::VulkanVertexId),
        System::InstanceId if !d3d => Source::Same(System::VulkanInstanceId),
        System::VulkanVertexId if d3d => Source::Sum(System::VertexId, System::StartVertex),
        System::VulkanInstanceId if d3d => Source::Sum(System::InstanceId, System::StartInstance),
        System::WaveLaneCount if d3d => Source::Wave(Wave::LaneCount),
        System::WaveLaneIndex if d3d => Source::Wave(Wave::LaneIndex),
        System::GroupSize => Source::Entry,
        System::InnerCoverage if metal => Source::Never,
        _ => Source::Direct,
    }
}
