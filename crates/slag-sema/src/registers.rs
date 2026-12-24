//! Registers of D3D that cannot hold the type of the variable.

use crate::world::*;
use slag_base::{Diag, Span, Text, text};
use slag_ir::{Sym, Term, TermId};
use slag_syntax::{DeclKind, ModKind};

/// The argument of the type of all textures that says who can write to it. For the others it is 0.
const ACCESS: usize = 5;

impl World {
    /// The kinds of registers that can hold a resource, the usual one first. Empty for types that say nothing about it.
    fn registers_of(&mut self, t: TermId) -> &'static [&'static str] {
        match &*self.magic_of(t) {
            "structured ro" | "bytes ro" | "accel" => &["t"],
            "cbuffer" => &["b"],
            word if word.starts_with("sampler") => &["s"],
            word if word.starts_with("structured ") || word.starts_with("bytes ") => &["u"],
            "texture" => {
                let Term::Ref { args, .. } = self.terms.get(t) else {
                    return &[];
                };
                let access = self.terms.list(args).get(ACCESS).copied();
                let access = access.and_then(|a| self.terms.as_int(a));
                match (access, self.is_combined_texture(t)) {
                    (None, _) => &[],
                    (Some(0), false) => &["t"],
                    (Some(0), true) => &["t", "s"],
                    (Some(_), false) => &["u"],
                    (Some(_), true) => &["u", "s"],
                }
            }
            _ => &[],
        }
    }
    /// Checks the register that is written after a variable of the type `t`.
    pub(crate) fn check_register(&mut self, cx: GenericsId, s: Sym, t: TermId) {
        let ast = self.ast_of(s);
        for m in ast.mods(self.syms[s].decl) {
            if m.kind != ModKind::Register {
                continue;
            }
            let elem = self.innermost(t);
            let (all, shown): (&[_], _) = match ast.decls[self.syms[s].decl].kind {
                DeclKind::CBuffer => (&["b"], Text::from("a constant buffer")),
                _ => (
                    self.registers_of(elem),
                    text!("'{}'", self.show_there(cx, elem)),
                ),
            };
            let Some(best) = all.first() else {
                return;
            };
            let letter = text!("{}", self.name(m.name));
            if all.iter().any(|&l| letter.starts_with(l)) {
                continue;
            }
            // The span has `register` and the parenthesis, too.
            let inside = self.sources.text(m.span).find('(');
            let inside = inside.map(|n| Span::at(m.span.start, n + 1));
            let name = inside.and_then(|s| self.sources.token_after(s));
            let name = name.unwrap_or(m.span);
            let what = text!("'{}' is no register for {shown}", self.sources.text(name));
            let written = self.sources.text(name);
            let right = match &*letter == "space" {
                true => text!("{best}0, {written}"),
                false => text!("{best}{}", written.trim_start_matches(char::is_alphabetic)),
            };
            let help =
                text!("write '{right}', because this type needs one of the '{best}' registers");
            self.diags
                .push(Diag::error(31222, name, what).help(help).fix(name, right));
        }
    }
}
