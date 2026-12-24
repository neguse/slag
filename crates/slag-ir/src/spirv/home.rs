//! Where an instruction stands in a module.

use super::{Line, Opcode, Part};

/// The class of a variable that belongs to one call.
const FUNCTION: u32 = 7;

/// Where an instruction belongs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Home {
    Code,
    Capability,
    Extension,
    Import,
    Name,
    Annotation,
    Text,
    /// The same words mean the same thing, and may stand in the module only once.
    Declaration,
    /// Decorations can make two of them different, so every place in the source has its own.
    Own,
    Mode,
}

impl Line {
    pub fn home(&self) -> Home {
        let name = self.op.name();
        match name {
            "Capability" => Home::Capability,
            "Extension" => Home::Extension,
            "ExtInstImport" => Home::Import,
            "Name" | "MemberName" => Home::Name,
            "String" => Home::Text,
            "ExecutionMode" | "ExecutionModeId" => Home::Mode,
            "Undef" => Home::Declaration,
            "DecorationGroup" => Home::Annotation,
            "TypeStruct" | "TypeArray" | "TypeRuntimeArray" | "TypeForwardPointer" => Home::Own,
            // The first operand is the type.
            "Variable" if self.parts.get(1) != Some(&Part::Number(FUNCTION)) => Home::Own,
            _ if name.contains("Decorate") => Home::Annotation,
            _ if name.starts_with("Type") || name.starts_with("Constant") => Home::Declaration,
            _ if name.starts_with("SpecConstant") => Home::Own,
            _ => Home::Code,
        }
    }
}

impl Opcode {
    /// Whether nothing of a block can run after it.
    pub fn is_end(self) -> bool {
        matches!(
            self.name(),
            "Kill"
                | "Unreachable"
                | "TerminateInvocation"
                | "TerminateRayKHR"
                | "IgnoreIntersectionKHR"
                | "EmitMeshTasksEXT"
                | "AbortKHR"
        )
    }
}
