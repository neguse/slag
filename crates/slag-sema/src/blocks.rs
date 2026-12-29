//! Blocks: `cbuffer` and `tbuffer`, and what GLSL writes as `uniform Name { ... } variable;`.
//!
//! A block is at once the type of what it holds and the variable with it.
//! In GLSL it can also be memory that the shader changes, or what a stage gets or gives.

use crate::check::Fx;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Name, Range, Span, Text, text};
use slag_ir::{ListId, Sym, TermId};
use slag_syntax::{Ast, DeclId, DeclKind, Expr, ExprId, ModKind, Word};

/// What the variable of a block is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BlockKind {
    Constants,
    Texture,
    /// `buffer`
    Storage,
    /// `in`
    Input,
    /// `out`
    Output,
}

impl BlockKind {
    pub(crate) fn of(ast: &Ast, d: DeclId) -> BlockKind {
        let has = |w: Word| ast.has(d, w);
        match ast.decls[d].kind {
            DeclKind::TBuffer => BlockKind::Texture,
            DeclKind::Block if has(Word::Buffer) => BlockKind::Storage,
            DeclKind::Block if has(Word::Uniform) => BlockKind::Constants,
            DeclKind::Block if has(Word::In) => BlockKind::Input,
            DeclKind::Block => BlockKind::Output,
            _ => BlockKind::Constants,
        }
    }
    /// Whether the variable is the content itself, and no buffer with it.
    pub fn is_exchanged(self) -> bool {
        matches!(self, BlockKind::Input | BlockKind::Output)
    }
}

/// The name of the variable of a block and the lengths of the arrays around its type, from the outside in.
fn variable_of(ast: &Ast, d: DeclId) -> Option<(Name, Span, List<Option<ExprId>>)> {
    let mut e = ast.decls[d].init?;
    let mut lengths = List::new();
    loop {
        match ast.exprs[e] {
            Expr::Name(n) => {
                lengths.reverse();
                return Some((n, ast.expr_spans[e], lengths));
            }
            Expr::Index { base, args } => {
                lengths.push(ast.args(args).first().copied());
                e = base;
            }
            _ => return None,
        }
    }
}

/// The name of the variable of a block. Without one, its members are found like declarations beside it.
pub(crate) fn variable_name(ast: &Ast, d: DeclId) -> Option<(Name, Span)> {
    variable_of(ast, d).map(|(n, span, _)| (n, span))
}

impl World {
    pub fn block_kind(&self, s: Sym) -> BlockKind {
        let d = &self.syms[s];
        BlockKind::of(&self.units[d.unit].ast, d.decl)
    }
    /// The type of the variable that a block declares. The block itself is the type of what it holds.
    pub fn block_type(&mut self, s: Sym) -> Res<TermId> {
        let ast = self.ast_of(s);
        let d = self.syms[s].decl;
        let content = self.self_ref(s)?;
        let mut ty = match BlockKind::of(&ast, d) {
            BlockKind::Texture => {
                let buffer = self.library_type("tbuffer", |k| k.texture_buffer);
                self.with_defaults(buffer, content)?
            }
            BlockKind::Constants => {
                let buffer = self.library_type("cbuffer", |k| k.constant_buffer);
                let is_glsl = self.units[self.syms[s].unit].options.glsl;
                let default = match ast.decls[d].kind {
                    DeclKind::Block => Some("std140"),
                    _ if is_glsl => Some("glsl"),
                    _ => None,
                };
                self.block_with_rules(buffer, content, s, default)?
            }
            BlockKind::Storage => {
                let buffer = self.library_type("storage", |k| k.storage_block);
                self.block_with_rules(buffer, content, s, None)?
            }
            BlockKind::Input | BlockKind::Output => content,
        };
        let lengths = variable_of(&ast, d).map_or(List::new(), |(_, _, l)| l);
        for e in lengths.iter().rev() {
            let n = match e {
                None => TermId::UNSIZED,
                Some(e) => Fx::for_decl(self, s)?.length(*e)?,
            };
            ty = self.array(ty, n);
        }
        Ok(ty)
    }
    /// The type of a buffer whose content is laid out as the block says.
    fn block_with_rules(
        &mut self,
        buffer: Sym,
        content: TermId,
        s: Sym,
        default: Option<&str>,
    ) -> Res<TermId> {
        let ast = self.ast_of(s);
        let (d, unit) = (self.syms[s].decl, self.syms[s].unit);
        let named = ast.mods(d).iter().find_map(|m| match m.kind {
            ModKind::Layout => {
                let known = ["std140", "std430", "scalar"].into_iter();
                known.clone().find(|n| *n == self.name(m.name))
            }
            _ => None,
        });
        // Only a GLSL file may say how a `cbuffer` is laid out. Elsewhere the word is one of a language that the file does not use.
        let is_glsl = self.units[unit].options.glsl;
        let may_say = ast.decls[d].kind == DeclKind::Block || is_glsl;
        let rules = match named.or(default).filter(|_| may_say) {
            Some("std140") => self.library_type("rules std140", |k| k.std140_layout),
            Some("std430") => self.library_type("rules std430", |k| k.std430_layout),
            Some("glsl") => self.library_type("rules glsl", |k| k.glsl_layout),
            Some(_) => self.library_type("rules scalar", |k| k.scalar_layout),
            None => return self.with_defaults(buffer, content),
        };
        if buffer.is_none() || rules.is_none() {
            return Ok(TermId::ERROR);
        }
        let rules = self.terms.reference(rules, &[]);
        Ok(self.terms.reference(buffer, &[content, rules]))
    }
    /// Whether a word stands before the block whose content has this type.
    fn block_says(&self, content: TermId, word: Word) -> bool {
        let Some((s, _)) = self.head_read(content) else {
            return false;
        };
        self.kind(s) == Kind::Block && self.ast_of(s).has(self.syms[s].decl, word)
    }
    /// Whether the memory behind a buffer of this type is that of a `buffer` block.
    pub(crate) fn is_storage_block(&self, t: TermId) -> bool {
        self.first_arg(t, &[self.known.storage_block]).is_some()
    }
}

impl Fx<'_> {
    /// The length of an array, from what is between its brackets.
    pub(crate) fn length(&mut self, e: ExprId) -> Res<TermId> {
        let n = self.for_type(|f| f.value(e))?;
        self.array_length(n)
    }
    /// What `a.length()` stands for when only the host knows the length of the array.
    ///
    /// Upstream gives a constant here that no array is as long as, so a loop over the elements would not end.
    pub(crate) fn open_length(&mut self, called: Cand, span: Span) -> Res<Option<NodeId>> {
        let Some(array) = called.this else {
            return Ok(None);
        };
        if self.w.name(self.w.syms[called.sym].name) != "length"
            || !self.w.has(called.sym, flag::LIBRARY)
            || !matches!(self.w.as_array(self.ty(array)), Some((_, TermId::UNSIZED)))
        {
            return Ok(None);
        }
        let block = match self.t.nodes[array].kind {
            NodeKind::Field { base, .. } => match self.t.nodes[base].kind {
                NodeKind::Deref(b) if self.w.is_storage_block(self.ty(b)) => Some(b),
                _ => None,
            },
            _ => None,
        };
        let Some(block) = block else {
            let what = "the length of an array that has none and is not the last member of a 'buffer' block";
            self.report(Diag::unsupported(
                self.span(array),
                what,
                "let the host set the number of elements in a variable of its own",
            ));
            return Ok(Some(self.error_node(span)));
        };
        let length = Cand {
            sym: self.w.library_type("open_length", |k| k.open_length),
            outer: ListId::EMPTY,
            proof: None,
            this: None,
            given: Range::EMPTY,
            free: false,
            distance: 0,
        };
        self.resolve(List::from([length]), &[block], span, span)
            .map(Some)
    }
    /// The member or block with this word that a place is a part of.
    fn says(&self, n: NodeId, word: Word) -> Option<Sym> {
        let mut at = n;
        let says = |s: Sym| self.w.ast_of(s).has(self.w.syms[s].decl, word);
        loop {
            at = match self.t.nodes[at].kind {
                NodeKind::Field { field, .. } if says(field) => return Some(field),
                NodeKind::Deref(base) => {
                    let content = self.w.head_read(self.ty(at)).map(|(s, _)| s);
                    if let Some(s) = content.filter(|&s| self.w.kind(s) == Kind::Block && says(s)) {
                        return Some(s);
                    }
                    base
                }
                NodeKind::Field { base, .. }
                | NodeKind::Index { base, .. }
                | NodeKind::Swizzle { base, .. }
                | NodeKind::Retype(base)
                | NodeKind::Super(base) => base,
                // Of a parameter outside of a function, the declaration speaks for the parameter itself.
                NodeKind::Global(t) => {
                    let slag_ir::Term::Ref { sym, .. } = self.w.terms.get(t) else {
                        return None;
                    };
                    return (self.w.kind(sym) == Kind::Global && says(sym)).then_some(sym);
                }
                _ => return None,
            };
        }
    }
    /// Reports a value from memory that a shader only writes.
    pub(crate) fn check_readable(&mut self, n: NodeId) {
        if let Some(s) = self.says(n, Word::WriteOnly) {
            let (name, at) = (text!("{}", self.w.sym_name(s)), self.w.syms[s].span);
            let what = text!("'{name}' is 'writeonly', so it cannot be read");
            let d = Diag::error(30119, self.span(n), what).note(at, "it is declared here");
            self.report(d.help("remove 'writeonly'"));
        }
    }
    /// What a place is a part of that the program only reads, with its declaration.
    pub(crate) fn read_only_part(&self, n: NodeId) -> Option<(Text, Span)> {
        let s = self.says(n, Word::ReadOnly)?;
        Some((text!("{}", self.w.sym_name(s)), self.w.syms[s].span))
    }
    /// The variable of a block.
    pub(crate) fn block(&mut self, s: Sym, span: Span) -> Res<NodeId> {
        let ty = self.w.block_type(s)?;
        let content = self.w.self_ref(s)?;
        let place = match self.w.block_kind(s) {
            BlockKind::Output => Place::Var,
            _ => Place::Fixed,
        };
        Ok(self.placed(NodeKind::Global(content), ty, span, place))
    }
    /// What is in a buffer. `None` for everything else.
    pub(crate) fn opened(&mut self, n: NodeId, span: Span) -> Option<NodeId> {
        let ty = self.ty(n);
        let inner = self.w.buffer_content(ty)?;
        let place = match self.w.is_storage_block(ty) && !self.w.block_says(inner, Word::ReadOnly) {
            true => Place::Var,
            false => Place::Fixed,
        };
        Some(self.placed(NodeKind::Deref(n), inner, span, place))
    }
}
