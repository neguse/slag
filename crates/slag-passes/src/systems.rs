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
        System::PointCoord => Type::Vector(Scalar::F32, 2),
        System::IsFrontFace => Type::Scalar(Scalar::Bool),
        System::InnerCoverage if p.lang.is_khronos() => Type::Scalar(Scalar::Bool),
        System::DispatchThreadId
        | System::GroupId
        | System::GroupThreadId
        | System::GroupCount
        | System::GroupSize => Type::Vector(Scalar::U32, 3),
        System::Target
        | System::ClipDistance
        | System::CullDistance
        | System::TessFactor
        | System::InsideTessFactor
        | System::DomainLocation
        | System::CullPrimitive => declared,
        _ => Type::Scalar(Scalar::U32),
    }
}

/// Whether the target has the value in this place.
pub fn has_system(p: &Platform, s: System, stage: Stage, output: bool) -> bool {
    let fragment = stage == Stage::Fragment;
    let vertex = stage == Stage::Vertex;
    let compute = stage == Stage::Compute;
    let (khronos, d3d) = (p.lang.is_khronos(), p.lang.is_d3d());
    let (metal, wgsl) = (p.lang == Lang::Metal, p.lang == Lang::Wgsl);
    let input = !output;
    match s {
        System::Position => output && vertex || input && fragment,
        System::Target => output && fragment,
        System::Depth | System::DepthGreaterEqual | System::DepthLessEqual => output && fragment,
        System::Coverage => fragment,
        System::InnerCoverage => input && fragment && !wgsl,
        System::StencilRef => output && fragment && !wgsl,
        System::IsFrontFace | System::SampleIndex => input && fragment,
        System::VertexId
        | System::InstanceId
        | System::VulkanVertexId
        | System::VulkanInstanceId => input && vertex,
        System::StartVertex | System::StartInstance => {
            input && vertex && (khronos || metal || d3d && p.version >= (6, 8))
        }
        System::DrawIndex => input && vertex && khronos,
        System::PrimitiveId => input && fragment && !wgsl,
        System::Barycentrics => input && fragment && !wgsl,
        System::ViewId => input && !wgsl && !compute,
        System::ViewportArrayIndex | System::RenderTargetArrayIndex => {
            !wgsl && (output && vertex || input && fragment)
        }
        System::ClipDistance => output && vertex || input && fragment && (khronos || d3d),
        System::CullDistance => (output && vertex || input && fragment) && (khronos || d3d),
        System::PointSize => output && vertex && (khronos || metal),
        System::PointCoord => input && fragment && (khronos || metal),
        System::ShadingRate => (output && vertex || input && fragment) && (khronos || d3d),
        System::DispatchThreadId | System::GroupId | System::GroupThreadId | System::GroupIndex => {
            input && compute
        }
        System::GroupCount => input && compute && (khronos || wgsl),
        System::WaveLaneCount | System::WaveLaneIndex => input,
        System::QuadLaneIndex => input && (khronos || metal),
        // The entry point says it itself.
        System::GroupSize => false,
        System::GsInstanceId
        | System::OutputControlPointId
        | System::TessFactor
        | System::InsideTessFactor
        | System::DomainLocation
        | System::CullPrimitive => false,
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
