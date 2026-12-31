//! What looks like Slang in a file of GLSL and means something else.

use crate::check::Fx;
use crate::literal::int_type;
use crate::tree::{NodeId, NodeKind};
use crate::world::*;
use slag_base::{Code, Diag, Severity, Span, text};
use slag_ir::{Scalar, Space, Sym, Term, TermId};
use slag_syntax::{Ast, DeclId, IntSuffix, ModKind, Radix, Word};

const NO_DIAGONAL: Code = Code::own(201);

/// The type and the bits of an integer literal.
///
/// Without a letter behind it, a number of up to 32 bits is an `int` with these bits, also when the highest one is set.
/// Hash functions depend on that, because `0xffffffff >> 1` is -1 then.
pub(crate) fn int(n: u64, suffix: IntSuffix, radix: Radix) -> (TermId, u64) {
    match (suffix, u32::try_from(n)) {
        (IntSuffix::None, Ok(bits)) => (TermId::scalar(Scalar::I32), bits as i32 as i64 as u64),
        _ => (int_type(n, suffix, radix), n),
    }
}

/// The memory of the variables behind `layout(location = 0)` and one of these words, through which the stages of ray tracing give each other values.
pub(crate) fn ray_space(word: &str) -> Option<Space> {
    Some(match word {
        "rayPayloadEXT" | "rayPayloadNV" => Space::RayPayload,
        "rayPayloadInEXT" | "rayPayloadInNV" => Space::RayPayloadIn,
        "callableDataEXT" => Space::CallableData,
        "callableDataInEXT" => Space::CallableDataIn,
        "hitObjectAttributeNV" => Space::HitObjectAttribute,
        _ => return None,
    })
}

/// The same for an attribute of Slang. The number of the variable is its argument, or the next one that is free.
pub(crate) fn ray_attribute(name: &str) -> Option<Space> {
    Some(match name {
        "__vulkanRayPayload" => Space::RayPayload,
        "__vulkanCallablePayload" => Space::CallableData,
        "__vulkanHitObjectAttributes" => Space::HitObjectAttribute,
        "__vulkanHitAttributes" => Space::HitAttribute,
        _ => return None,
    })
}

// Variables outside of functions. In Slang the host provides each of them that is not `static`.
// In GLSL only those are its own that say so, that are push constants, or whose type is that of a resource. What searches for hits belongs to the shader.

/// Whether a variable passes a value from one stage to the next.
fn is_exchanged(ast: &Ast, d: DeclId) -> bool {
    ast.has(d, Word::In) || ast.has(d, Word::Out)
}

impl World {
    /// The memory that a variable is in when the stages of ray tracing exchange it.
    pub fn ray_space(&self, s: Sym) -> Option<Space> {
        // The words make each such variable `static`, because no host provides it.
        if self.kind(s) != Kind::Global || !self.has(s, flag::STATIC) {
            return None;
        }
        let data = &self.syms[s];
        self.ray_space_of(&self.units[data.unit].ast, data.decl)
    }
    pub(crate) fn ray_space_of(&self, ast: &Ast, d: DeclId) -> Option<Space> {
        ast.mods(d).iter().find_map(|m| match m.kind {
            ModKind::Layout if m.args.is_empty() => ray_space(self.name(m.name)),
            ModKind::Attribute => ray_attribute(self.name(m.name)),
            ModKind::Word(Word::HitAttribute) => Some(Space::HitAttribute),
            _ => None,
        })
    }
    /// Makes sure that the flags of a variable are final. In GLSL they follow from its type.
    pub fn own_global(&mut self, s: Sym) -> Res<()> {
        if self.is_undecided(s) {
            self.type_of(s)?;
        }
        Ok(())
    }
    /// Whether the type of a variable decides to whom it belongs.
    fn is_undecided(&self, s: Sym) -> bool {
        const DECIDED: u32 = flag::STATIC | flag::SHARED | flag::UNIFORM;
        let data = &self.syms[s];
        if data.kind != Kind::Global
            || data.flags & DECIDED != 0
            || !self.units[data.unit].options.glsl
            || self.owner(s).is_some()
        {
            return false;
        }
        let ast = &self.units[data.unit].ast;
        !is_exchanged(ast, data.decl)
            && self.specializer(ast, data.decl).is_none()
            && self.pusher(ast, data.decl).is_none()
    }
    /// For a variable that the shader owns only because its file is GLSL: whether the source says where the host would put it.
    pub fn place_without_host(&self, s: Sym) -> Option<bool> {
        let data = &self.syms[s];
        let ast = &self.units[data.unit].ast;
        if data.kind != Kind::Global
            || !self.has(s, flag::STATIC)
            || !self.units[data.unit].options.glsl
            || ast.has(data.decl, Word::Static)
            || is_exchanged(ast, data.decl)
            || self.ray_space_of(ast, data.decl).is_some()
        {
            return None;
        }
        Some(ast.mods(data.decl).iter().any(|m| match m.kind {
            ModKind::Register | ModKind::PackOffset => true,
            ModKind::Attribute => matches!(self.name(m.name), "vk::binding" | "vk::shader_record"),
            ModKind::Layout => matches!(
                self.name(m.name),
                "binding" | "set" | "shaderRecordEXT" | "shaderRecordNV"
            ),
            _ => false,
        }))
    }
    /// Notes that a variable belongs to the program, once its type is known.
    pub(crate) fn own_with(&mut self, s: Sym, ty: TermId) -> Res<()> {
        if self.is_undecided(s) {
            let held = self.storage(ty)?;
            if !held.has_resource && !held.has_block {
                self.syms[s].flags |= flag::STATIC;
            }
        }
        Ok(())
    }
}

impl Fx<'_> {
    /// Warns about `mat4(1.0)`, which is the identity in GLSL.
    ///
    /// Upstream fills all of the matrix, and shaders that come from there rely on what they see.
    pub(crate) fn warn_about_diagonal(&mut self, to: TermId, n: NodeId, span: Span) {
        let is_zero = match self.t.nodes[n].kind {
            NodeKind::Const(v) => matches!(self.w.terms.get(v), Term::Value { bits: 0, .. }),
            _ => false,
        };
        if !self.w.units[self.unit].options.glsl
            || is_zero
            || self.w.as_matrix(to).is_none()
            || self.ty(n).as_scalar().is_none()
        {
            return;
        }
        let t = self.show(to);
        let what = text!("this gives every element of '{t}' the value, not only the diagonal");
        let d = Diag::new(Severity::Warning, NO_DIAGONAL, span, what);
        self.report(
            d.help("GLSL has zeros beside the diagonal, so write all columns if you want that"),
        );
    }
}
