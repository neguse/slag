//! The counters of older versions of GLSL, which are numbers in a buffer that nobody declares.
//!
//! The variables with one binding share a buffer.
//! The first of them stands for it, and the value of each is this buffer with the number of an element.

use crate::check::Fx;
use crate::tree::{NodeId, NodeKind, Place};
use crate::world::*;
use slag_base::{Diag, List, Span};
use slag_ir::{ListId, Scalar, Sym, Term, TermId};
use slag_syntax::{Ast, ModKind};

/// The bytes that one counter takes.
const STRIDE: u32 = 4;

/// Where the source puts a counter.
#[derive(Clone, Copy)]
struct Placed {
    set: u32,
    binding: u32,
    offset: Option<u32>,
}

impl World {
    fn is_counter(&mut self, t: TermId) -> bool {
        self.head(t)
            .and_then(|(s, _)| self.magic.get(&s))
            .is_some_and(|&m| self.name(m) == "counter")
    }
    /// The type of the buffer that holds a variable, if that is a counter which the host provides.
    pub fn counter_buffer(&mut self, s: Sym) -> Res<Option<TermId>> {
        if self.kind(s) != Kind::Global || self.has(s, flag::STATIC | flag::SHARED) {
            return Ok(None);
        }
        let ty = self.type_of(s)?;
        if !self.is_counter(ty) {
            return Ok(None);
        }
        let Some((c, _)) = self.head(ty) else {
            return Ok(None);
        };
        let memory = self.fields_of(c)?[0];
        self.type_of(memory).map(Some)
    }
    fn place_of_counter(&mut self, s: Sym, ast: &Ast) -> Res<Option<Placed>> {
        let mut found = Placed {
            set: 0,
            binding: 0,
            offset: None,
        };
        let mut is_bound = false;
        for m in ast.mods(self.syms[s].decl) {
            if m.kind != ModKind::Layout {
                continue;
            }
            let Some(&n) = self.numbers(s, ast, m)?.first() else {
                continue;
            };
            match self.name(m.name) {
                "binding" => {
                    found.binding = n;
                    is_bound = true;
                }
                "set" => found.set = n,
                "offset" => found.offset = Some(n),
                _ => {}
            }
        }
        Ok(is_bound.then_some(found))
    }
    /// The variable that stands for the buffer of a counter, and the element of the counter there.
    fn element_of_counter(&mut self, s: Sym) -> Res<Option<(Sym, u32)>> {
        let Some(wanted) = self.place_of_counter(s, &self.ast_of(s))? else {
            return Ok(None);
        };
        let mut first = None;
        // A counter without an offset follows the one before it.
        let mut next = 0;
        for o in List::from(self.children_of(self.syms[s].parent)) {
            if self.counter_buffer(o)?.is_none() {
                continue;
            }
            let Some(p) = self.place_of_counter(o, &self.ast_of(o))? else {
                continue;
            };
            if (p.set, p.binding) != (wanted.set, wanted.binding) {
                continue;
            }
            let at = p.offset.unwrap_or(next);
            next = at.wrapping_add(STRIDE);
            let first = *first.get_or_insert(o);
            if o == s {
                return Ok(Some((first, at / STRIDE)));
            }
        }
        Ok(None)
    }
    /// Reports a counter that cannot be found in a buffer.
    pub(crate) fn check_counter(&mut self, s: Sym) -> Res<()> {
        if self.kind(s) != Kind::Global || self.has(s, flag::STATIC | flag::SHARED) {
            return Ok(());
        }
        let ty = self.type_of(s)?;
        let mut elem = ty;
        while let Some((e, _)) = self.as_array(elem) {
            elem = e;
        }
        if !self.is_counter(elem) {
            return Ok(());
        }
        let at = self.syms[s].span;
        if elem != ty {
            let what = "an array of 'atomic_uint' has no place in a buffer";
            self.diags.push(Diag::error(128, at, what).help(
                "declare each counter as a variable of its own, or use an array of 'uint' in a 'buffer' block",
            ));
            return Ok(());
        }
        let ast = self.ast_of(s);
        let Some(place) = self.place_of_counter(s, &ast)? else {
            let mods = ast.mods(self.syms[s].decl).iter();
            let mut words = mods.filter(|m| m.kind == ModKind::Layout);
            let offset = words.find(|m| self.name(m.name) == "offset");
            let (code, at) = match offset {
                Some(m) => (20016, self.sources.first_word(m.span)),
                None => (127, at),
            };
            let what = "a variable of the type 'atomic_uint' needs a binding";
            self.diags.push(Diag::error(code, at, what).help(
                "write 'layout(binding = 0) uniform atomic_uint' in a file of GLSL, with the binding of its buffer",
            ));
            return Ok(());
        };
        if place.offset.is_some_and(|n| n % STRIDE != 0) {
            let what = "the offset of a counter must be a multiple of 4";
            self.diags
                .push(Diag::error(39999, at, what).help("counters take 4 bytes each"));
        }
        Ok(())
    }
}

impl Fx<'_> {
    /// The value of a variable that is a counter.
    pub(crate) fn counter(&mut self, s: Sym, ty: TermId, span: Span) -> Res<Option<NodeId>> {
        let Some(buffer) = self.w.counter_buffer(s)? else {
            return Ok(None);
        };
        // What is wrong with the declaration is reported there.
        let Some((first, index)) = self.w.element_of_counter(s)? else {
            return Ok(Some(self.error_node(span)));
        };
        let memory = self.w.terms.add(Term::Ref {
            sym: first,
            args: ListId::EMPTY,
        });
        let memory = self.placed(NodeKind::Global(memory), buffer, span, Place::Fixed);
        let uint = TermId::scalar(Scalar::U32);
        let index = self.w.terms.value(uint, index.into());
        let index = self.constant_node(index, uint, span);
        let parts = self.refs(&[memory, index]);
        Ok(Some(self.node(NodeKind::Make(parts), ty, span)))
    }
}
