//! What Vulkan asks of the instructions in a `spirv_asm` block, as far as their operands show it.
//!
//! Whoever writes a block knows SPIR-V, but a validator that complains later has no place in the source.

use super::emit::Emitter;
use super::names::{decoration, execution_mode as mode};
use slag_base::*;
use slag_ir::spirv::grammar::kind;
use slag_ir::spirv::{self, Line, Part};
use slag_ir::*;

/// The module says what the block says, but Vulkan does not allow it.
pub const AGAINST_VULKAN: Code = Code::own(601);
/// Something in a block does not fit to its instruction or to the shader around it, which only types and origins show.
pub const MISFIT: Code = Code::own(202);

/// What is wrong with an atomic instruction on a variable that other threads cannot see.
pub const OWN_MEMORY: &str =
    "works on memory that several threads share, and this variable belongs to one thread";
pub const OWN_MEMORY_HELP: &str =
    "use a 'groupshared' variable or an element of a buffer of the kind 'RW'";

/// Capabilities that no device with Vulkan has. The others may be missing on some devices, which only their drivers know.
pub const ELSEWHERE: [&str; 16] = [
    "Kernel",
    "Addresses",
    "Linkage",
    "Vector16",
    "Float16Buffer",
    "Pipes",
    "DeviceEnqueue",
    "SubgroupDispatch",
    "NamedBarrier",
    "AtomicStorage",
    "GenericPointer",
    "LiteralSampler",
    "ImageBasic",
    "ImageMipmap",
    "ImageRect",
    "SampledRect",
];

/// The bits of the orders among the memory semantics, and those of the kinds of memory that Vulkan has.
mod semantics {
    pub const ACQUIRE: u32 = 2;
    pub const RELEASE: u32 = 4;
    pub const BOTH: u32 = 8;
    pub const SEQUENTIAL: u32 = 16;
    pub const ORDERS: u32 = 0x1e;
    pub const MEMORIES: u32 = 0x40 | 0x100 | 0x800 | 0x1000;
    pub const VOLATILE: u32 = 0x8000;
}

/// What is wrong with the scopes and orders of an instruction, and what helps.
pub fn problem(l: &Line, operands: &[(u8, &Part)]) -> Option<(Text, &'static str)> {
    use semantics::*;
    let of = |k: u8| {
        operands
            .iter()
            .filter_map(move |(kind, p)| match (*kind == k, p) {
                (true, Part::Constant(n)) => Some(*n),
                _ => None,
            })
    };
    let name = l.op.name();
    let is_barrier = name == "MemoryBarrier";
    let scopes: List<u32> = of(kind::IdScope).collect();
    if scopes.contains(&0) {
        let what = text!("Vulkan knows no 'CrossDevice', which Op{name} asks for");
        return Some((what, "'Device' is the widest scope that it has"));
    }
    if name == "ControlBarrier" && !matches!(scopes.first(), None | Some(2 | 3)) {
        let what = text!("only the threads of a group or of a wave can wait for each other");
        return Some((what, "write 'Workgroup' or 'Subgroup' as the first scope"));
    }
    if name.starts_with("GroupNonUniform") && !matches!(scopes.first(), None | Some(3)) {
        let what = text!("only the threads of a wave can do Op{name} together");
        return Some((what, "write 'Subgroup' as the scope"));
    }
    for (at, n) in of(kind::IdMemorySemantics).enumerate() {
        let (order, memory) = (n & ORDERS, n & MEMORIES);
        if order == SEQUENTIAL {
            let what = text!("Vulkan knows no 'SequentiallyConsistent', which Op{name} asks for");
            return Some((what, "write 'AcquireRelease'"));
        }
        if order == 0 && (is_barrier || memory != 0) {
            let what = text!("Op{name} does not say how it orders memory");
            let help = "add 'Acquire', 'Release' or 'AcquireRelease' to the kinds of memory";
            return Some((what, help));
        }
        if order != 0 && memory == 0 {
            let what = text!("Op{name} does not say which memory it orders");
            return Some((
                what,
                "add 'UniformMemory' for buffers, 'WorkgroupMemory' for groupshared variables or 'ImageMemory' for textures",
            ));
        }
        if n & VOLATILE != 0 && !name.starts_with("Atomic") {
            let what = text!("Op{name} touches no memory itself that could be 'Volatile'");
            return Some((what, "remove 'Volatile'"));
        }
        if is_barrier && scopes.first() == Some(&4) {
            let what = text!("a thread alone has no order to keep, which Op{name} asks for");
            return Some((what, "write a wider scope, such as 'Workgroup'"));
        }
        let is_wrong = match name {
            "AtomicLoad" => order & (RELEASE | BOTH) != 0,
            "AtomicStore" => order & (ACQUIRE | BOTH) != 0,
            // The second one is for a comparison that fails, which only reads.
            "AtomicCompareExchange" => at == 1 && order & (RELEASE | BOTH) != 0,
            _ => false,
        };
        if is_wrong {
            let what = text!("Op{name} has an order that does not fit to what it does");
            let help = "what only reads takes 'Acquire', and what only writes takes 'Release'";
            return Some((what, help));
        }
    }
    None
}

/// Modes of which an entry point has only one. The same mode with other numbers excludes itself.
const EXCLUSIVE: [&[u32]; 11] = [
    &[mode::LocalSize, mode::LocalSizeId],
    &[mode::OriginUpperLeft, mode::OriginLowerLeft],
    &[mode::DepthGreater, mode::DepthLess, mode::DepthUnchanged],
    &[
        mode::SpacingEqual,
        mode::SpacingFractionalEven,
        mode::SpacingFractionalOdd,
    ],
    &[mode::VertexOrderCw, mode::VertexOrderCcw],
    &[
        mode::InputPoints,
        mode::InputLines,
        mode::InputLinesAdjacency,
        mode::Triangles,
        mode::InputTrianglesAdjacency,
        mode::Quads,
        mode::Isolines,
    ],
    &[
        mode::OutputPoints,
        mode::OutputLineStrip,
        mode::OutputTriangleStrip,
        mode::OutputLinesEXT,
        mode::OutputTrianglesEXT,
    ],
    &[
        mode::DerivativeGroupQuadsKHR,
        mode::DerivativeGroupLinearKHR,
    ],
    &[
        mode::PixelInterlockOrderedEXT,
        mode::PixelInterlockUnorderedEXT,
        mode::SampleInterlockOrderedEXT,
        mode::SampleInterlockUnorderedEXT,
        mode::ShadingRateInterlockOrderedEXT,
        mode::ShadingRateInterlockUnorderedEXT,
    ],
    &[mode::OutputVertices],
    &[mode::Invocations],
];

/// Whether a stage takes a mode. Most of the others are for all stages.
fn is_for(m: u32, stage: Stage) -> bool {
    use Stage::*;
    let has_threads = matches!(stage, Compute | Mesh | Amplification);
    match m {
        mode::LocalSize | mode::LocalSizeId => has_threads,
        mode::DerivativeGroupQuadsKHR | mode::DerivativeGroupLinearKHR => has_threads,
        mode::PixelCenterInteger
        | mode::OriginUpperLeft
        | mode::OriginLowerLeft
        | mode::EarlyFragmentTests
        | mode::DepthReplacing
        | mode::DepthGreater
        | mode::DepthLess
        | mode::DepthUnchanged
        | mode::PostDepthCoverage
        | mode::StencilRefReplacingEXT
        | mode::RequireFullQuadsKHR
        | mode::QuadDerivativesKHR
        | mode::PixelInterlockOrderedEXT
        | mode::PixelInterlockUnorderedEXT
        | mode::SampleInterlockOrderedEXT
        | mode::SampleInterlockUnorderedEXT
        | mode::ShadingRateInterlockOrderedEXT
        | mode::ShadingRateInterlockUnorderedEXT => stage == Fragment,
        mode::Invocations
        | mode::InputPoints
        | mode::InputLines
        | mode::InputLinesAdjacency
        | mode::InputTrianglesAdjacency
        | mode::OutputLineStrip
        | mode::OutputTriangleStrip => stage == Geometry,
        mode::SpacingEqual
        | mode::SpacingFractionalEven
        | mode::SpacingFractionalOdd
        | mode::VertexOrderCw
        | mode::VertexOrderCcw
        | mode::PointMode
        | mode::Quads
        | mode::Isolines => matches!(stage, Hull | Domain),
        mode::Triangles => matches!(stage, Hull | Domain | Geometry),
        mode::OutputVertices => matches!(stage, Hull | Geometry | Mesh),
        mode::OutputPoints => matches!(stage, Geometry | Mesh),
        mode::OutputLinesEXT | mode::OutputTrianglesEXT | mode::OutputPrimitivesEXT => {
            stage == Mesh
        }
        _ => true,
    }
}

/// A mode that a block gives to its entry point.
#[derive(Clone)]
pub struct Mode {
    pub op: u16,
    /// The function and the mode with its operands. The place of the function is filled later.
    pub words: List<u32>,
    pub loc: Loc,
}

impl Emitter<'_> {
    /// Says that Vulkan does not allow what a block does. The code is there all the same, because the drivers may be less strict.
    pub fn check_rules(&mut self, l: &Line, operands: &[(u8, &Part)]) {
        if let Some((what, help)) = problem(l, operands) {
            let d = Diag::new(Severity::Warning, AGAINST_VULKAN, self.block_span(), what);
            self.warn(d.help(help));
        }
        let is_block = |(k, p): &(u8, &Part)| match **p {
            Part::Number(n) => *k == kind::Decoration && n == decoration::BufferBlock,
            _ => false,
        };
        if operands.iter().any(is_block) {
            self.old_block.get_or_insert(self.loc);
        }
    }
    /// Reports the decoration that ends with version 1.3. All code has to be written before, because it decides about the version.
    pub fn check_old_block(&mut self) {
        if let Some(loc) = self.old_block.filter(|_| self.w.version() > (1, 3)) {
            self.loc = loc;
            let what = "SPIR-V has no BufferBlock since version 1.4";
            let help = "write 'Block', and the class 'StorageBuffer' for the variable";
            let d = Diag::new(Severity::Error, MISFIT, self.block_span(), what);
            self.report(d.help(help));
        }
    }
    pub fn check_capability(&mut self, c: u32) {
        let name = spirv::enum_row(kind::Capability, c).map_or("", |r| r.name);
        if ELSEWHERE.contains(&name) {
            let what = text!("no device with Vulkan has the capability '{name}'");
            let d = Diag::new(Severity::Warning, AGAINST_VULKAN, self.block_span(), what);
            self.warn(d.help("remove it, and what needs it"));
        }
    }
    /// The start of the block that is being written, or the name of the function that is one instruction.
    pub fn block_span(&self) -> Span {
        Span::at(self.loc, 1)
    }
    /// Writes the modes that the blocks of an entry point ask for, behind those that the shader itself has.
    pub fn block_modes(&mut self, stage: Stage, func: u32, reached: &[FuncId]) {
        for f in reached {
            for Mode { op, mut words, loc } in self.funcs[*f].modes.clone() {
                self.loc = loc;
                words[0] = func;
                let m = words[1];
                let name = spirv::enum_row(kind::ExecutionMode, m).map_or("", |r| r.name);
                let help = "the attributes of an entry point say the same in Slang, and only one of both can count";
                if !is_for(m, stage) {
                    let stage = stage.name();
                    let what =
                        text!("the execution mode '{name}' does not belong to a {stage} shader");
                    let d = Diag::new(Severity::Error, MISFIT, self.block_span(), what);
                    self.report(
                        d.help("remove it, or ask for the mode only where that stage runs"),
                    );
                    continue;
                }
                match self.w.other_mode(func, |old| excludes(old, &words[1..])) {
                    Some(old) => {
                        let old = spirv::enum_row(kind::ExecutionMode, old).map_or("", |r| r.name);
                        let what = text!(
                            "the execution mode '{name}' contradicts '{old}', which the entry point has already"
                        );
                        let d = Diag::new(Severity::Error, MISFIT, self.block_span(), what);
                        self.report(d.help(help));
                    }
                    None => {
                        self.w.has_twins = true;
                        self.w.put(|s| &mut s.modes, op, &words);
                    }
                }
            }
        }
    }
}

/// Whether two modes of one entry point, each with its operands, cannot stand together.
fn excludes(old: &[u32], new: &[u32]) -> bool {
    old != new
        && EXCLUSIVE
            .iter()
            .any(|all| all.contains(&old[0]) && all.contains(&new[0]))
}
