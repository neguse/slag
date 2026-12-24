//! What each target gives and takes as values of the hardware.

use slag_ir::*;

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

/// Whether the target has the value in this place.
pub fn has_system(p: &Platform, s: System, stage: Stage, output: bool) -> bool {
    use Stage::{Amplification, Compute, Domain, Fragment, Geometry, Hull, Mesh, Node, Vertex};
    let (khronos, d3d) = (p.lang.is_khronos(), p.lang.is_d3d());
    let (metal, wgsl) = (p.lang == Lang::Metal, p.lang == Lang::Wgsl);
    let takes = |all: &[Stage]| !output && all.contains(&stage);
    let gives = |all: &[Stage]| output && all.contains(&stage);
    // The stages whose vertices reach the rasterizer or the next of them.
    const VERTICES: [Stage; 5] = [Vertex, Hull, Domain, Geometry, Mesh];
    const PATCHES: [Stage; 3] = [Hull, Domain, Geometry];
    const GROUPS: [Stage; 4] = [Compute, Mesh, Amplification, Node];
    match s {
        System::Position => gives(&VERTICES) || takes(&PATCHES) || takes(&[Fragment]),
        // The tiles of Metal can be read while they are drawn to.
        System::Target => gives(&[Fragment]) || takes(&[Fragment]) && metal,
        System::Depth | System::DepthGreaterEqual | System::DepthLessEqual => gives(&[Fragment]),
        System::Coverage => stage == Fragment,
        System::InnerCoverage => takes(&[Fragment]) && !wgsl,
        System::StencilRef => gives(&[Fragment]) && !wgsl,
        System::IsFrontFace | System::SampleIndex => takes(&[Fragment]),
        System::VertexId
        | System::InstanceId
        | System::VulkanVertexId
        | System::VulkanInstanceId => takes(&[Vertex]),
        System::StartVertex | System::StartInstance => {
            takes(&[Vertex]) && (khronos || metal || d3d && p.allows((6, 8)))
        }
        System::DrawIndex => takes(&[Vertex, Mesh, Amplification]) && khronos,
        System::PrimitiveId => {
            (takes(&PATCHES) || takes(&[Fragment]) || gives(&[Geometry, Mesh])) && !wgsl
        }
        System::Barycentrics => takes(&[Fragment]) && !wgsl,
        System::ViewId => !output && !wgsl && !matches!(stage, Compute | Node),
        System::ViewportArrayIndex | System::RenderTargetArrayIndex => {
            !wgsl && (gives(&[Vertex, Domain, Geometry, Mesh]) || takes(&[Fragment]))
        }
        System::ClipDistance => {
            gives(&VERTICES) || (takes(&PATCHES) || takes(&[Fragment])) && (khronos || d3d)
        }
        System::CullDistance => {
            (gives(&VERTICES) || takes(&PATCHES) || takes(&[Fragment])) && (khronos || d3d)
        }
        System::PointSize => gives(&VERTICES) && (khronos || metal) || takes(&PATCHES) && khronos,
        System::PointCoord => takes(&[Fragment]) && (khronos || metal),
        System::ShadingRate => {
            (gives(&[Vertex, Geometry, Mesh]) || takes(&[Fragment])) && (khronos || d3d)
        }
        System::DispatchThreadId | System::GroupId | System::GroupThreadId | System::GroupIndex => {
            takes(&GROUPS)
        }
        System::GroupCount => takes(&GROUPS) && (khronos || wgsl),
        System::WaveLaneCount | System::WaveLaneIndex => !output,
        System::QuadLaneIndex => !output && (khronos || metal),
        System::WaveIndex => takes(&GROUPS) && !d3d,
        System::WaveCount => takes(&GROUPS) && (khronos || wgsl),
        System::DeviceIndex => !output && khronos,
        System::FragSize | System::FragInvocationCount | System::SamplePosition => {
            takes(&[Fragment]) && khronos
        }
        System::GsInstanceId => takes(&[Geometry]),
        System::OutputControlPointId => takes(&[Hull]),
        System::TessFactor | System::InsideTessFactor => gives(&[Hull]) || takes(&[Domain]),
        System::DomainLocation => takes(&[Domain]),
        System::CullPrimitive => gives(&[Mesh]),
        System::PrimitiveIndices => gives(&[Mesh]),
        System::MeshPayload => takes(&[Mesh]),
        // The entry point says it itself.
        System::GroupSize => false,
    }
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
