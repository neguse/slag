//! The part of the syntax tree for `spirv_asm { ... }`.
//!
//! What an instruction means is not known here: the grammar of SPIR-V belongs to the stage that checks the block.

use crate::ast::ExprId;
use slag_base::{Name, Range, Span, Table, id};

id!(AsmId, AsmInstId, AsmOperandId);

#[derive(Clone, Default, Debug)]
pub struct AsmTables {
    pub blocks: Table<AsmId, AsmBlock>,
    pub insts: Table<AsmInstId, AsmInst>,
    pub operands: Table<AsmOperandId, AsmOperand>,
}

impl AsmTables {
    pub fn bytes(&self) -> usize {
        let AsmTables {
            blocks,
            insts,
            operands,
        } = self;
        blocks.bytes() + insts.bytes() + operands.bytes()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct AsmBlock {
    pub insts: Range<AsmInstId>,
    /// `[__assumeValidResourceOperands]` stands before the braces.
    pub assume_valid: bool,
}

/// `opcode operands`, or `result : ty = opcode operands` with both or one of the two in front.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct AsmInst {
    pub result: Option<AsmOperand>,
    pub ty: Option<AsmOperand>,
    pub opcode: AsmOperand,
    pub operands: Range<AsmOperandId>,
    /// Something behind the operands could not be read, and that has been reported.
    pub is_broken: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct AsmOperand {
    pub kind: AsmOperandKind,
    /// Of an id only the name, and of a built-in variable only its name.
    pub span: Span,
    /// The token with which it starts.
    pub first: Span,
    /// A `|` joins it to the operand before.
    pub is_joined: bool,
}

/// Which variable of a ray tracing shader an operand takes by its location.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AsmLocation {
    /// `__rayPayloadFromLocation`
    Payload,
    /// `__rayAttributeFromLocation`
    Attribute,
    /// `__rayCallableFromLocation`
    Callable,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum AsmOperandKind {
    /// `result`, the value of the whole block.
    Result,
    /// `%name`, also for a name that is a number.
    Id(Name),
    /// The name of an instruction or of a value from the grammar of SPIR-V.
    Word(Name),
    Int(u64),
    /// The text without quotes and with escapes resolved.
    Str(Name),
    /// `$x`
    Value(ExprId),
    /// `&x`
    Address(ExprId),
    /// `!x`, a constant that is written into the instruction itself.
    Immediate(ExprId),
    /// `$$T`
    Type(ExprId),
    /// `__sampledType(T)`
    SampledType(ExprId),
    /// `__imageType(texture)`
    ImageType(ExprId),
    /// `__sampledImageType(texture)`
    SampledImageType(ExprId),
    /// `__convertTexel(value)`
    ConvertTexel(ExprId),
    /// `__truncate`
    Truncate,
    /// `__entryPoint`
    EntryPoint,
    /// `builtin(name : T)`
    BuiltIn {
        name: Name,
        ty: ExprId,
    },
    /// `glsl450`
    Glsl450,
    /// `debugPrintf`
    DebugPrintf,
    Location(AsmLocation, ExprId),
}
