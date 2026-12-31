//! Copies of shader parameters that a shader assigns to, one for each of its runs.

use crate::func::{Copying, Replace};
use crate::{Expansion, Start};
use slag_base::{List, Map};
use slag_ir::*;

/// The copy of each parameter that has one.
#[derive(Default)]
pub(crate) struct Copies {
    of: Map<GlobalId, GlobalId>,
}

impl Copies {
    pub fn bytes(&self) -> usize {
        let Copies { of } = self;
        of.bytes()
    }
}

impl Expansion {
    /// The variable that a shader changes in place of a parameter. It starts with the value that the host has set.
    ///
    /// `content` is what the buffer has in it if the parameter is one.
    pub(crate) fn copy_of(
        &mut self,
        g: GlobalId,
        content: Option<TypeId>,
        sym: Sym,
        args: ListId,
    ) -> GlobalId {
        if let Some(&copy) = self.copies.of.get(&g) {
            return copy;
        }
        let Global { name, ty, span, .. } = self.module.globals[g];
        let mut b = Builder::new(&[]);
        let mut at = self.module.global_addr(g);
        if let Some(content) = content {
            let buffer = b.val(Op::Load, 0, &[at], ty);
            let address = self.module.types.ptr(content, Space::Uniform);
            at = b.val(Op::ConstPtr, 0, &[buffer], address);
        }
        let ty = content.unwrap_or(ty);
        let v = b.val(Op::Load, 0, &[at], ty);
        b.emit(Op::Return, 0, &[v], &[]);
        let func = self.module.funcs.push(Func {
            name,
            params: List::new(),
            result: ty,
            result_io: None,
            body: b.finish(),
            inline: Inline::Free,
            library: false,
            span,
        });
        let copy = self.module.globals.push(Global {
            format: Format::UNKNOWN,
            coherent: false,
            memory_words: MemoryWords::default(),
            exchange: None,
            is_kept: false,
            called: None,
            semantic: None,
            name,
            ty,
            kind: GlobalKind::Static,
            space: Space::Private,
            init: None,
            bindings: List::new(),
            io: None,
            entry: None,
            made: false,
            note: None,
            span,
        });
        self.copies.of.insert(g, copy);
        self.starts.push(Start {
            global: copy,
            sym,
            args,
            func: Some(func),
        });
        copy
    }
}

impl Replace<'_> {
    /// The address of the copy for the content of a buffer that the shader assigns to.
    pub(crate) fn content_copy(&mut self, c: &Copying<'_>, id: InstId) -> Option<Val> {
        let src = c.src;
        let buffer = src.args(id)[0].as_value()?;
        let made = src
            .insts
            .iter()
            .find(|(_, i)| i.results.first() == Some(buffer));
        let (load, _) = made.filter(|(_, i)| i.op == Op::Load)?;
        let t = src.args(load)[0].as_const()?;
        let Term::Ref { sym, args } = self.w.terms.get(t) else {
            return None;
        };
        if !self.x.is_assigned(sym) {
            return None;
        }
        let content = self.pointee(src.values[src.insts[id].results.at(0)]);
        let g = self.x.global(self.w, t);
        let g = self.caught(g)?;
        let copy = self.x.copy_of(g, Some(content), sym, args);
        Some(self.x.module.global_addr(copy))
    }
}
