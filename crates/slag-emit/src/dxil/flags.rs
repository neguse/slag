//! What a program needs from the hardware. The runtime refuses a program whose needs it cannot meet.

use super::emit::Emitter;
use super::ir::{Binary, Cast, Const, Function, InstId, Op, Ty, TyId, Value};
use super::resource::{Class, Detail, Record, kind};
use super::source::is_note;
use super::table::op;
use slag_ir::Stage;

macro_rules! flags {
    ($($name:ident = $bit:literal $feature:expr,)*) => {
        /// Bits of the flags in the properties of an entry point.
        pub mod flag {
            $(pub const $name: u64 = 1 << $bit;)*
        }
        /// The bits of the flags as the part with the features of the container has them.
        fn features(flags: u64) -> u64 {
            let mut out = 0;
            $(if flags & flag::$name != 0 {
                out |= $feature;
            })*
            out
        }
    };
}

flags! {
    DOUBLE = 2 1,
    EARLY_DEPTH = 3 0,
    RAW_BUFFERS = 4 0,
    LOW_PRECISION = 5 0,
    DOUBLE_EXTENSIONS = 6 0x20,
    VIEWPORT_ARRAY = 9 0x2000,
    INNER_COVERAGE = 10 0x400,
    STENCIL_REF = 11 0x200,
    TILED = 12 0x100,
    WIDE_TYPED_LOADS = 13 0x800,
    MANY_UNORDERED = 15 8,
    UNORDERED_AT_EVERY_STAGE = 16 4,
    ORDERED = 18 0x1000,
    WAVE = 19 0x4000,
    INT64 = 20 0x8000,
    VIEW_ID = 21 0x1_0000,
    BARYCENTRICS = 22 0x2_0000,
    NATIVE_16 = 23 0,
    SHADING_RATE = 24 0x8_0000,
    INLINE_RAYS = 25 0x10_0000,
    TYPED_ATOMICS_64 = 27 0x40_0000,
    SHARED_ATOMICS_64 = 28 0x80_0000,
    COMPARES_IN_MESH = 29 0x100_0000,
    RESOURCE_HEAP = 30 0x200_0000,
    SAMPLER_HEAP = 31 0x400_0000,
    HEAP_ATOMICS_64 = 32 0x1000_0000,
    NOT_ALIASED = 33 0,
    ADVANCED_TEXTURES = 34 0x2000_0000,
    WRITABLE_MULTISAMPLED = 35 0x4000_0000,
    COMPARE_GRADIENT = 37 0x8000_0000,
    COMMAND_INFO = 38 0x1_0000_0000,
    LINEAR_ALGEBRA = 41 0x2_0000_0000,
}

const NATIVE_LOW_PRECISION: u64 = 0x4_0000;

/// The features of the hardware that flags stand for.
pub fn feature_bits(flags: u64) -> u64 {
    let low = flags & flag::LOW_PRECISION != 0;
    features(flags) | if low { NATIVE_LOW_PRECISION } else { 0 }
}

/// Whether an operation compares neighbouring threads.
pub fn compares(op: u16) -> bool {
    matches!(
        op,
        op::SAMPLE
            | op::SAMPLE_BIAS
            | op::SAMPLE_CMP
            | op::SAMPLE_CMP_BIAS
            | op::CALCULATE_LOD
            | op::DERIV_COARSE_X
            | op::DERIV_COARSE_Y
            | op::DERIV_FINE_X
            | op::DERIV_FINE_Y
    )
}

/// The most resources that every hardware lets a shader write to.
const FEW_UNORDERED: u32 = 8;

#[derive(Clone, Copy, Debug)]
pub struct Needs {
    /// The number in the properties of the entry point.
    pub flags: u64,
    /// The number in the part of the container.
    pub features: u64,
}

impl Emitter<'_> {
    pub fn is_constant(&self, v: Value) -> bool {
        matches!(v, Value::Const(_))
    }
    /// Whether a constant has no value or is zero.
    fn is_absent(&self, v: Value) -> bool {
        matches!(v, Value::Const(c) if matches!(self.out.constant(c), Const::Undef(_) | Const::Null(_)))
    }
    /// The resource behind the first argument of an operation.
    fn target<'s>(&'s self, args: &[Value]) -> Option<&'s Record> {
        let Some(Value::Inst(i)) = args.first() else {
            return None;
        };
        self.bound.records.get(*self.bound.made.get(i)? as usize)
    }
    /// The flags that the code of a finished function and its inputs and outputs ask for.
    pub fn function_needs(&self, f: &Function) -> u64 {
        let mut flags = 0;
        for (_, block) in f.blocks.iter() {
            for &i in block {
                // Notes have numbers of 64 bits, but nothing computes with them.
                if is_note(f, i, &self.out) {
                    continue;
                }
                self.add_types(f, i, &mut flags);
                if let Some((op, args)) = self.operation(f, i) {
                    self.add_operation(f, i, op, args, &mut flags);
                }
            }
        }
        let stage = self.stage();
        let takes_corners = matches!(stage, Some(Stage::Geometry | Stage::Hull | Stage::Domain));
        for e in &self.inputs.elements {
            match e.kind {
                4 | 5 if takes_corners => flags |= flag::VIEWPORT_ARRAY,
                28 => flags |= flag::BARYCENTRICS,
                29 => flags |= flag::SHADING_RATE,
                _ => {}
            }
        }
        for e in &self.outputs.elements {
            match e.kind {
                4 | 5 if stage != Some(Stage::Geometry) => flags |= flag::VIEWPORT_ARRAY,
                20 => flags |= flag::STENCIL_REF,
                29 => flags |= flag::SHADING_RATE,
                _ => {}
            }
        }
        if self.entry.is_some_and(|e| e.early_depth) {
            flags |= flag::EARLY_DEPTH;
        }
        for r in self.bound.records.iter().filter(|r| r.is_used && r.in_heap) {
            if r.class == Class::Unordered && self.is_early() {
                flags |= flag::UNORDERED_AT_EVERY_STAGE;
            }
            flags |= match r.class {
                Class::Sampler => flag::SAMPLER_HEAP,
                _ => flag::RESOURCE_HEAP,
            };
        }
        flags
    }
    /// Adds what the resources in use ask for.
    pub fn needs(&self, mut flags: u64) -> Needs {
        if self.uses_native_16() {
            flags |= flag::NATIVE_16;
        }
        let mut unordered = 0u32;
        for r in self.bound.declared() {
            if matches!(r.detail, Detail::Raw | Detail::Structured { .. }) {
                flags |= flag::RAW_BUFFERS;
            }
            if r.ordered {
                flags |= flag::ORDERED;
            }
            if r.class == Class::Unordered {
                unordered = unordered.saturating_add(r.count);
            }
        }
        if unordered > FEW_UNORDERED {
            flags |= flag::MANY_UNORDERED;
        }
        if unordered > 0 && self.is_early() {
            flags |= flag::UNORDERED_AT_EVERY_STAGE;
        }
        Needs {
            flags,
            features: feature_bits(flags),
        }
    }
    /// Whether the shader runs before the triangles become pixels, where not every hardware can write to resources.
    fn is_early(&self) -> bool {
        let is_early = matches!(
            self.stage(),
            Some(Stage::Vertex | Stage::Hull | Stage::Domain | Stage::Geometry)
        );
        is_early && !self.options.library
    }
    /// Whether numbers of 16 bits have exactly that size, which is the only way in which they are written here.
    pub fn uses_native_16(&self) -> bool {
        self.native_16
    }
    /// Whether the validator cannot tell which resource a handle stands for. It wants exactly the flags that it finds itself.
    ///
    /// In a library it follows a handle only to a variable, and not to an element of one.
    fn is_unseen(&self, r: &Record) -> bool {
        self.options.library && r.count != 1
    }
    fn add_types(&self, f: &Function, i: InstId, flags: &mut u64) {
        let inst = &f.insts[i];
        // DXC does not count these, and the validator wants the same flags.
        if matches!(inst.op, Op::ExtractElement | Op::InsertElement) {
            return;
        }
        // Calls of anything but operations do not exist here.
        let mut wide_int = false;
        let mut double = false;
        let mut see = |t: TyId| match self.out.ty(t) {
            Ty::Double => double = true,
            Ty::Int(64) => wide_int = true,
            Ty::Half | Ty::Int(16) => *flags |= flag::LOW_PRECISION,
            _ => {}
        };
        see(inst.ty);
        for &a in f.args(i) {
            if let Some(t) = self.out.type_in(f, a) {
                see(t);
            }
        }
        if double {
            *flags |= flag::DOUBLE;
            if matches!(
                inst.op,
                Op::Binary(Binary::Div)
                    | Op::Cast(Cast::UiToFp | Cast::SiToFp | Cast::FpToUi | Cast::FpToSi)
            ) || self.operation(f, i).is_some_and(|o| o.0 == op::FMA)
            {
                *flags |= flag::DOUBLE_EXTENSIONS;
            }
        }
        if wide_int {
            *flags |= flag::INT64;
            if matches!(inst.op, Op::Rmw(_) | Op::CmpXchg) {
                *flags |= flag::SHARED_ATOMICS_64;
            }
        }
    }
    fn add_operation(&self, f: &Function, i: InstId, op: u16, args: &[Value], flags: &mut u64) {
        /// Where the offsets of a sample are among its arguments.
        const SAMPLE_OFFSETS: core::ops::Range<usize> = 6..9;
        const LOAD_OFFSETS: core::ops::Range<usize> = 5..8;
        let varies = |r: core::ops::Range<usize>| {
            args.get(r)
                .is_some_and(|o| o.iter().any(|&v| !self.is_constant(v)))
        };
        if compares(op) && matches!(self.stage(), Some(Stage::Mesh | Stage::Amplification)) {
            *flags |= flag::COMPARES_IN_MESH;
        }
        let clamps = || args.last().is_some_and(|&v| !self.is_absent(v));
        match op {
            110..=123 | 135 | 136 | 165..=167 | 222 => *flags |= flag::WAVE,
            op::LIN_ALG_MATRIX_MULTIPLY_ACCUMULATE
                ..=op::LIN_ALG_VECTOR_ACCUMULATE_TO_DESCRIPTOR => {
                *flags |= flag::LINEAR_ALGEBRA;
            }
            op::CHECK_ACCESS_FULLY_MAPPED => *flags |= flag::TILED,
            op::INNER_COVERAGE => *flags |= flag::INNER_COVERAGE,
            op::VIEW_ID => *flags |= flag::VIEW_ID,
            op::ALLOCATE_RAY_QUERY | op::ALLOCATE_RAY_QUERY2 | op::GEOMETRY_INDEX => {
                *flags |= flag::INLINE_RAYS;
            }
            op::ATTRIBUTE_AT_VERTEX => *flags |= flag::BARYCENTRICS,
            op::START_VERTEX_LOCATION | op::START_INSTANCE_LOCATION => *flags |= flag::COMMAND_INFO,
            op::TEXTURE_LOAD | op::BUFFER_LOAD => {
                if op == op::TEXTURE_LOAD && varies(LOAD_OFFSETS) {
                    *flags |= flag::ADVANCED_TEXTURES;
                }
                if let Some(r) = self.target(args)
                    && r.class == Class::Unordered
                    && matches!(r.detail, Detail::Typed { count, .. } if count > 1)
                    && (self.minor >= 6 || !self.is_unseen(r))
                {
                    *flags |= flag::WIDE_TYPED_LOADS;
                }
            }
            op::SAMPLE
            | op::SAMPLE_BIAS
            | op::SAMPLE_LEVEL
            | op::SAMPLE_GRAD
            | op::SAMPLE_CMP
            | op::SAMPLE_CMP_LEVEL_ZERO
            | op::SAMPLE_CMP_GRAD
            | op::SAMPLE_CMP_BIAS => {
                if varies(SAMPLE_OFFSETS) {
                    *flags |= flag::ADVANCED_TEXTURES;
                }
                if !matches!(op, op::SAMPLE_LEVEL | op::SAMPLE_CMP_LEVEL_ZERO) {
                    if clamps() {
                        *flags |= flag::TILED;
                    }
                    // The validator remembers only what the last sample needs.
                    *flags &= !flag::COMPARE_GRADIENT;
                    if matches!(op, op::SAMPLE_CMP_GRAD | op::SAMPLE_CMP_BIAS) {
                        *flags |= flag::COMPARE_GRADIENT;
                    }
                }
            }
            op::SAMPLE_CMP_LEVEL | op::TEXTURE_GATHER_RAW => *flags |= flag::ADVANCED_TEXTURES,
            op::TEXTURE_STORE_SAMPLE => {
                *flags |= flag::ADVANCED_TEXTURES | flag::WRITABLE_MULTISAMPLED;
            }
            op::ATOMIC_BIN_OP | op::ATOMIC_COMPARE_EXCHANGE => {
                if *self.out.ty(f.insts[i].ty) == Ty::Int(64)
                    && let Some(r) = self.target(args)
                {
                    if matches!(r.detail, Detail::Typed { .. }) {
                        *flags |= flag::TYPED_ATOMICS_64;
                    }
                    if r.in_heap || self.is_unseen(r) {
                        *flags |= flag::HEAP_ATOMICS_64;
                    }
                }
            }
            op::CREATE_HANDLE | op::ANNOTATE_HANDLE => {
                let made = self.bound.made.get(&i);
                let Some(r) = made.and_then(|&r| self.bound.records.get(r as usize)) else {
                    return;
                };
                if r.class != Class::Unordered {
                    return;
                }
                if self.minor >= 7 {
                    *flags |= flag::NOT_ALIASED;
                }
                if matches!(r.kind, kind::TEXTURE_2DMS | kind::TEXTURE_2DMS_ARRAY) {
                    *flags |= flag::WRITABLE_MULTISAMPLED;
                }
            }
            _ => {}
        }
    }
}
