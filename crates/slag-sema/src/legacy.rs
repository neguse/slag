//! Shader parameters that a shader assigns to, as older compilers of HLSL allow it.
//!
//! The host sets a parameter once for all runs of a shader, so each run changes a copy of its own.

use crate::blocks::BlockKind;
use crate::world::Res;
use crate::world::{Kind, World, flag};
use slag_ir::Sym;
use slag_syntax::{DeclKind, Word};

/// What a program says about the memory of a parameter. A copy would not have it.
const ABOUT_MEMORY: [Word; 6] = [
    Word::GloballyCoherent,
    Word::Coherent,
    Word::Volatile,
    Word::Restrict,
    Word::ReadOnly,
    Word::WriteOnly,
];

impl World {
    /// Whether the host asks for parameters that a shader can assign to, and the declaration is in a source of HLSL.
    fn has_mutable_parameters(&self, s: Sym) -> bool {
        let options = self.units[self.syms[s].unit].options;
        options.dialect.mutable_parameters && options.hlsl
    }
    /// Whether the variable of this block is a copy of what is in the buffer. It is none when a variable cannot hold it, but it has the same type.
    pub(crate) fn is_copied_block(&self, s: Sym) -> bool {
        self.has_mutable_parameters(s) && self.block_kind(s) == BlockKind::Constants
    }
    /// Whether a shader can assign to this parameter, because the host asks for it and a variable can hold a copy.
    pub fn is_mutable_parameter(&mut self, s: Sym) -> Res<bool> {
        let d = self.syms[s];
        if !self.has_mutable_parameters(s) {
            return Ok(false);
        }
        let ast = self.ast_of(s);
        let is_parameter = match d.kind {
            Kind::Global => {
                ast.decls[d.decl].kind != DeclKind::Let
                    && self.owner(s).is_none()
                    && !self.has(s, flag::STATIC | flag::SHARED | flag::CONST)
            }
            Kind::Block => BlockKind::of(&ast, d.decl) == BlockKind::Constants,
            _ => false,
        };
        // The number of threads can depend on a specialization constant, so that has to stay the constant.
        if !is_parameter
            || self.is_specialized(s)
            || ABOUT_MEMORY.iter().any(|&w| ast.has(d.decl, w))
        {
            return Ok(false);
        }
        let content = match d.kind {
            Kind::Block => self.self_ref(s)?,
            _ => self.type_of(s)?,
        };
        let storage = self.storage(content)?;
        let has_place =
            storage.has_block || storage.is_unsized || storage.has_search || storage.has_outlet;
        Ok(!content.is_error()
            && !has_place
            && (!storage.has_resource || self.can_be_chosen(content)))
    }
}
