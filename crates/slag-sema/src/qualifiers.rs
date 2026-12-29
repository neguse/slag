//! Words before a declaration that describe memory which threads share, such as `globallycoherent`.

use crate::check::Fx;
use crate::tree::{NodeId, NodeKind};
use crate::words::is_for_variables;
use crate::world::*;
use slag_base::{Diag, List, Set, Text, text};
use slag_ir::{Sym, Term, TermId};
use slag_syntax::{Ast, DeclId, DeclKind, ModKind, Modifier, Word};

/// The word of a modifier that says something about memory.
pub(crate) fn word_of(m: &Modifier) -> Option<Word> {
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
        let kind = ast.decls[d].kind;
        let is_variable = matches!(kind, DeclKind::Var | DeclKind::Let);
        // GLSL has them at the members of blocks and at parameters, too.
        if self.units[unit].options.glsl && !(is_local && is_variable) {
            return;
        }
        if is_local && is_variable {
            self.refuse_place_of_local(ast, d);
        }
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
            // The word is about the variables after the type.
            if !is_variable && kind != DeclKind::Param && is_for_variables(ast, d, m) {
                continue;
            }
            let follows = match kind {
                DeclKind::Param => "this is only passed to the function",
                _ => "this is no memory that threads share",
            };
            self.refuse_memory_word(m, what, help, follows);
        }
    }
    fn refuse_memory_word(&mut self, m: &Modifier, what: Text, help: &str, follows: &str) {
        let mut d = Diag::error(31201, m.span, what).help(help);
        if let Some(next) = self.sources.token_after(m.span) {
            d = d.label(next, follows);
        }
        self.diags.push(d.fix(m.span, ""));
    }
    /// The same for a member of a type or of a block, which can only be coherent.
    pub(crate) fn check_memory_of_field(&mut self, s: Sym) {
        let unit = self.syms[s].unit;
        // In GLSL they belong to the members of a block, but not to those of a struct in it.
        let is_glsl = self.units[unit].options.glsl;
        if is_glsl && self.kind(self.syms[self.syms[s].parent].parent) != Kind::Block {
            return;
        }
        let ast = self.ast_of(s);
        for m in ast.mods(self.syms[s].decl) {
            if let Some(w) = word_of(m).filter(|&w| is_glsl || !is_coherent(w)) {
                let what = text!("'{}' is not allowed at a member", w.text());
                let help = "write it at a resource outside of the type";
                self.refuse_memory_word(m, what, help, "this is a part of a type");
            }
        }
    }
    fn is_image(&self, ty: TermId) -> bool {
        self.head_read(ty)
            .and_then(|(s, _)| self.magic.get(&s))
            .is_some_and(|&m| self.name(m) == "texture")
    }
    /// Reports parameters whose words are only for images.
    pub(crate) fn check_memory_of_params(&mut self, s: Sym, sig: SigId) {
        let is_glsl = self.units[self.syms[s].unit].options.glsl;
        let ast = self.ast_of(s);
        for k in 0..self.sig_table[sig].params.len() {
            let p = &self.sig_table[sig].params[k];
            let (Some(d), ty, at) = (p.decl, p.ty, p.span) else {
                continue;
            };
            let is_image = self.is_image(ty);
            for m in ast.mods(d) {
                // Outside of GLSL the others are wrong at every parameter, which is reported already.
                let word =
                    word_of(m).filter(|&w| is_glsl || !is_coherent(w) && w != Word::Volatile);
                if let (Some(w), false) = (word, is_image) {
                    let what = text!(
                        "'{}' is allowed only at parameters that are images",
                        w.text()
                    );
                    self.diags.push(
                        Diag::error(31206, m.span, what)
                            .label(at, "this parameter is no image")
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
            Kind::Module | Kind::Namespace => {}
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
}

impl Fx<'_> {
    /// Reports what the declaration of an image says about its memory when the function does not say it, too.
    pub(crate) fn check_memory_of_argument(&mut self, f: Sym, p: &Param, n: NodeId) -> Res<()> {
        let is_glsl = self.w.units[self.unit].options.glsl;
        let Some(wanted) = p.decl.filter(|_| is_glsl && self.w.is_image(p.ty)) else {
            return Ok(());
        };
        let given = match self.t.nodes[n].kind {
            NodeKind::Global(t) => match self.w.terms.get(t) {
                Term::Ref { sym, .. } => {
                    let data = &self.w.syms[sym];
                    Some((self.w.ast_of(sym), data.decl, data.span))
                }
                _ => None,
            },
            NodeKind::Local(l) if self.t.locals[l].pass.is_some() => {
                let own = self.w.sig(self.scope)?;
                let at = self.t.locals[l].span;
                let mut params = self.w.sig_table[own].params.iter();
                let p = params.find(|p| p.span == at);
                p.and_then(|p| Some((self.w.ast_of(self.scope), p.decl?, p.span)))
            }
            _ => None,
        };
        let Some((ast, d, declared)) = given else {
            return Ok(());
        };
        let theirs = self.w.ast_of(f);
        // The functions of the library only say whether they read and write.
        // They work with images that threads share in any way, although upstream reports those as well.
        let of_library = self.w.has(f, flag::LIBRARY);
        for m in ast.mods(d) {
            let Some(w) = word_of(m).filter(|&w| match w {
                Word::ReadOnly | Word::WriteOnly => true,
                Word::Restrict => false,
                _ => !of_library,
            }) else {
                continue;
            };
            let same = |o: Word| o == w || is_coherent(o) && is_coherent(w);
            if theirs.mods(wanted).iter().filter_map(word_of).any(same) {
                continue;
            }
            let word = w.text();
            if of_library {
                let does = match w {
                    Word::ReadOnly => "write to",
                    _ => "read",
                };
                let what = text!(
                    "this image is '{word}', so '{}' cannot {does} it",
                    self.w.sym_name(f)
                );
                let d =
                    Diag::error(30048, self.span(n), what).note(declared, "it is declared here");
                self.report(d.help(text!("remove '{word}'")));
                continue;
            }
            let name = text!("{}", self.w.name(p.name));
            let what = text!("this image is '{word}', but the parameter '{name}' is not");
            let d = Diag::error(30048, self.span(n), what)
                .note(p.span, "the parameter is declared here")
                .help(text!("write '{word}' before the type of the parameter"));
            self.report(d);
        }
        Ok(())
    }
}
