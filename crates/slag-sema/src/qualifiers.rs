//! Words before a declaration that describe memory which threads share, such as `globallycoherent`.

use crate::world::*;
use slag_base::{Diag, List, Set, text};
use slag_ir::{Sym, Term, TermId};
use slag_syntax::{Ast, DeclId, DeclKind, ModKind, Modifier, Word};

/// The word of a modifier that says something about memory.
fn word_of(m: &Modifier) -> Option<Word> {
    use Word::*;
    match m.kind {
        ModKind::Word(
            w @ (Coherent | GloballyCoherent | Volatile | Restrict | ReadOnly | WriteOnly),
        ) => Some(w),
        _ => None,
    }
}

fn is_coherent(w: Word) -> bool {
    matches!(w, Word::Coherent | Word::GloballyCoherent)
}

impl World {
    /// Reports that a pointer is declared as coherent, which only loads and stores can be.
    pub(crate) fn check_coherent(&mut self, s: Sym, ty: TermId) {
        if self.pointee(ty).is_none() {
            return;
        }
        let (ast, d) = (self.ast_of(s), self.syms[s].decl);
        if ast.mods(d).iter().filter_map(word_of).any(is_coherent) {
            let at = self.syms[s].span;
            let d = Diag::error(30078, at, "a pointer cannot be coherent");
            self.diags.push(d.help(
                "remove the modifier, and use 'loadCoherent' and 'storeCoherent' where it matters",
            ));
        }
    }
    /// Reports the words at a declaration that is no memory which others can see.
    pub(crate) fn check_memory_words(
        &mut self,
        unit: UnitId,
        ast: &Ast,
        d: DeclId,
        is_local: bool,
    ) {
        // GLSL has them at the members of blocks and at parameters, too.
        if self.units[unit].options.glsl {
            return;
        }
        let kind = ast.decls[d].kind;
        let is_variable = matches!(kind, DeclKind::Var | DeclKind::Let);
        let is_block = matches!(
            kind,
            DeclKind::CBuffer | DeclKind::TBuffer | DeclKind::Block
        );
        for m in ast.mods(d) {
            let Some(w) = word_of(m) else {
                continue;
            };
            let (word, what) = (w.text(), "memory that other threads see at the same time");
            let (what, help) = if is_local && is_variable {
                let what = text!("'{word}' is about {what}, which a variable of a function is not");
                (what, "remove the modifier")
            } else if kind == DeclKind::Param {
                // The others are allowed for images, whose types are not known yet.
                if !is_coherent(w) && w != Word::Volatile {
                    continue;
                }
                let what = text!("'{word}' is not allowed at a parameter of a function");
                (
                    what,
                    "write it at the declaration of the resource that is passed",
                )
            } else if !is_variable && !is_block {
                let what = text!("'{word}' is about {what}, which this declaration has none of");
                (what, "remove the modifier")
            } else {
                continue;
            };
            let d = Diag::error(31201, m.span, what);
            self.diags.push(d.help(help).fix(m.span, ""));
        }
    }
    /// The same for a member of a type or of a block, which can only be coherent.
    pub(crate) fn check_memory_of_field(&mut self, s: Sym) {
        let unit = self.syms[s].unit;
        if self.units[unit].options.glsl {
            return;
        }
        let ast = self.ast_of(s);
        for m in ast.mods(self.syms[s].decl) {
            if let Some(w) = word_of(m).filter(|&w| !is_coherent(w)) {
                let what = text!("'{}' is not allowed at a member", w.text());
                self.diags.push(
                    Diag::error(31201, m.span, what)
                        .help("write it at a resource outside of the type")
                        .fix(m.span, ""),
                );
            }
        }
    }
    /// Reports parameters whose words are only for images.
    pub(crate) fn check_memory_of_params(&mut self, s: Sym, sig: SigId) {
        let unit = self.syms[s].unit;
        if self.units[unit].options.glsl {
            return;
        }
        let ast = self.ast_of(s);
        for k in 0..self.sig_table[sig].params.len() {
            let p = &self.sig_table[sig].params[k];
            let (Some(d), ty) = (p.decl, p.ty) else {
                continue;
            };
            let is_image = self
                .head_read(ty)
                .and_then(|(s, _)| self.magic.get(&s))
                .is_some_and(|&m| self.name(m) == "texture");
            for m in ast.mods(d) {
                let word = word_of(m).filter(|&w| !is_coherent(w) && w != Word::Volatile);
                if let (Some(w), false) = (word, is_image) {
                    let what = text!(
                        "'{}' is allowed only at parameters that are images",
                        w.text()
                    );
                    self.diags.push(
                        Diag::error(31206, m.span, what)
                            .help("remove the modifier")
                            .fix(m.span, ""),
                    );
                }
            }
        }
    }
    /// Whether a number that names a resource is somewhere in a type, or in the block that the type is.
    pub fn holds_handle(&mut self, t: TermId) -> Res<bool> {
        let mut blocks = List::from([t]);
        let mut seen = Set::new();
        while let Some(t) = blocks.pop() {
            if !seen.insert(t) {
                continue;
            }
            let found = self.search_type(t, |w, t| {
                let Term::Ref { sym, args } = w.terms.get(t) else {
                    return Ok(None);
                };
                let Some(&magic) = w.magic.get(&sym) else {
                    return Ok(None);
                };
                let word = w.name(magic).split(' ').next().unwrap_or("");
                if matches!(word, "cbuffer" | "tbuffer" | "block" | "storage") {
                    blocks.extend(w.terms.list(args).first().copied());
                }
                Ok((word == "descriptor").then_some(()))
            })?;
            if found.is_some() {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Reports what a variable outside of functions, or one that is `static`, cannot be.
    pub(crate) fn check_memory_of_global(&mut self, s: Sym) {
        let around = self.kind(self.syms[s].parent);
        match around {
            Kind::Module | Kind::Namespace => self.check_volatile(s),
            Kind::Struct | Kind::Class | Kind::Enum | Kind::Extension | Kind::Interface => {
                self.check_memory_of_field(s);
            }
            _ => {
                let (unit, d) = (self.syms[s].unit, self.syms[s].decl);
                let ast = self.ast_of(s);
                self.check_memory_words(unit, &ast, d, true);
            }
        }
    }
    /// Reports a resource that others may change at any time, which no target can be told yet.
    fn check_volatile(&mut self, s: Sym) {
        let ast = self.ast_of(s);
        let mods = ast.mods(self.syms[s].decl);
        let has = |w: Word| mods.iter().any(|m| m.kind == ModKind::Word(w));
        if has(Word::Static) || has(Word::GroupShared) {
            return;
        }
        for m in mods {
            if m.kind == ModKind::Word(Word::Volatile) {
                self.diags.push(
                    Diag::unsupported(m.span, "'volatile' at what the host provides")
                        .help("write 'globallycoherent', or use atomic instructions"),
                );
            }
        }
    }
}
