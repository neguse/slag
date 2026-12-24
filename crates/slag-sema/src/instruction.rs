//! `[[vk::spirv_instruction(12, "GLSL.std.450")]]`: a function that is one instruction of SPIR-V.
//!
//! SPIR-V has the instruction itself, and GLSL can declare such a function.
//! Every other target takes the body, if there is one.

use crate::world::*;
use slag_base::{Name, Span};
use slag_ir::{Cap, Lang, Need, Sym};
use slag_syntax::{Ast, Expr, ExprId, ModKind, Modifier, UnaryOp};

/// The instruction that the attribute before a declaration names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Instruction {
    /// `None` for a number that no instruction can have.
    pub number: Option<u32>,
    pub number_at: Span,
    /// The set of extended instructions that the number belongs to.
    pub set: Option<Name>,
    pub set_at: Span,
}

/// Whether an argument is a number as the attribute wants it. The attribute stands before anything has a value, so it takes no names and nothing to compute.
pub(crate) fn is_plain_number(ast: &Ast, e: ExprId) -> bool {
    match ast.exprs[e] {
        Expr::Unary {
            op: UnaryOp::Neg,
            arg,
        } => matches!(ast.exprs[arg], Expr::Int(..)),
        ref e => matches!(e, Expr::Int(..)),
    }
}

/// What a program writes instead of an attribute with which DXC brings SPIR-V into HLSL.
pub(crate) fn instead_of(attribute: &str) -> Option<&'static str> {
    Some(match attribute.strip_prefix("vk::ext_")? {
        "instruction" => {
            "write '[[vk::spirv_instruction(number, \"set\")]]', or a 'spirv_asm' block in the body"
        }
        "capability" | "extension" => {
            "remove it, because an instruction brings its own with it; others stand in a 'spirv_asm' block, as in 'OpCapability Int64;'"
        }
        "literal" => {
            "remove it, because a constant becomes part of the instruction where that needs a number"
        }
        "reference" => "remove it, because an 'inout' parameter hands over the address",
        "builtin_input" | "builtin_output" => {
            "remove it, and write 'builtin(Name : type)' in a 'spirv_asm' block"
        }
        "decorate" | "decorate_id" | "decorate_string" => {
            "remove it, and write 'OpDecorate' in a 'spirv_asm' block"
        }
        "execution_mode" | "execution_mode_id" => {
            "remove it, and write 'OpExecutionMode' in a 'spirv_asm' block"
        }
        _ => return None,
    })
}

impl World {
    /// The attribute before a declaration, if it has one. Of several, the last one counts, as in upstream.
    pub fn instruction_of(&self, s: Sym) -> Option<Instruction> {
        let ast = self.ast_of(s);
        let is_it =
            |m: &&Modifier| m.kind == ModKind::Attribute && m.name == self.attrs.instruction;
        let m = ast.mods(self.syms[s].decl).iter().rev().find(is_it)?;
        let args = ast.args(m.args);
        let &number = args.first()?;
        let span = |at: usize| args.get(at).map_or(m.span, |&e| ast.expr_spans[e]);
        Some(Instruction {
            number: match ast.exprs[number] {
                Expr::Int(n, ..) => u32::try_from(n).ok(),
                _ => None,
            },
            number_at: span(0),
            set: args.get(1).and_then(|&e| match ast.exprs[e] {
                Expr::Str(n) if !self.names.get(n).is_empty() => Some(n),
                _ => None,
            }),
            set_at: span(1),
        })
    }
    /// Whether a target can have a function that is an instruction of SPIR-V.
    ///
    /// The interpreter knows many instructions, but a body says what the author wants there.
    pub(crate) fn takes_instruction(has: &Need, has_body: bool) -> bool {
        let named = has.only_target();
        Self::targets_of_instructions().any(|c| named == Some(c))
            || !has_body && *has == Need::of_lang(Lang::Interp)
    }
    /// The targets whose code can have such a function.
    pub(crate) fn targets_of_instructions() -> impl Iterator<Item = Cap> {
        ["spirv", "glsl"].into_iter().filter_map(Cap::find)
    }
}
