//! Registers of D3D: how they are written, where, and which types they can hold.

use crate::world::*;
use slag_base::{Code, Diag, List, Severity, Span, Text, text};
use slag_ir::{Sym, Term, TermId};
use slag_syntax::{Ast, DeclId, DeclKind, Expr, ModKind, Modifier};

/// The name that programs use for the only warning that `[allow]` turns off.
pub(crate) const OVERLAP: &str = "overlapping-bindings";

/// Whether a text names the warning about two parameters at the same place, for which there are two names in two spellings.
pub fn names_overlap(name: &str) -> bool {
    let letters = || {
        name.chars()
            .filter(|&c| c != '-')
            .map(|c| c.to_ascii_lowercase())
    };
    ["overlappingbindings", "parameterbindingsoverlap"]
        .iter()
        .any(|n| n.chars().eq(letters()))
}

/// The argument of the type of all textures that says who can write to it. For the others it is 0.
const ACCESS: usize = 5;

impl World {
    /// The kinds of registers that can hold a resource, the usual one first. Empty for types that say nothing about it.
    pub(crate) fn registers_of(&mut self, t: TermId) -> &'static [&'static str] {
        match &*self.magic_of(t) {
            "accel" => &["t"],
            word if word.starts_with("structured ro") || word.starts_with("bytes ro") => &["t"],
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
            // The span has `register` and the parenthesis, too.
            let inside = self.sources.text(m.span).find('(');
            let inside = inside.map(|n| Span::at(m.span.start, n + 1));
            let name = inside.and_then(|s| self.sources.token_after(s));
            let name = name.unwrap_or(m.span);
            let letter = text!("{}", self.name(m.name));
            let Some(best) = all
                .first()
                .filter(|_| !all.iter().any(|&l| letter.starts_with(l)))
            else {
                // Nothing reads the registers of fields.
                if self.kind(s) != Kind::Field {
                    self.check_register_words(&ast, m, name);
                }
                continue;
            };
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
    /// Checks how `t3` and `space1` are written. `name` is the place of the first one.
    ///
    /// This is wrong for every target, so it does not wait for the layout of one.
    fn check_register_words(&mut self, ast: &Ast, m: &Modifier, name: Span) {
        let written = Text::from(self.sources.text(name));
        let letters = written.trim_end_matches(|c: char| c.is_ascii_digit());
        let is_space = letters == "space";
        if !matches!(letters, "b" | "t" | "s" | "u" | "space") {
            let what = text!("'{letters}' is not a class of registers");
            let help = "use b for constant buffers, t for textures and other inputs, u for writable resources, or s for samplers";
            self.diags.push(Diag::error(39007, name, what).help(help));
        } else if letters.len() == written.len() {
            let what = text!("'{letters}' needs a number after it");
            let help = text!("write for example '{letters}0'");
            self.diags.push(Diag::error(39008, name, what).help(help));
        } else if m.data == Modifier::NO_NUMBER {
            self.too_large_register(name);
        }
        let spaces = ast.args(m.args).iter().filter_map(|&e| match ast.exprs[e] {
            Expr::Name(_) => Some(ast.expr_spans[e]),
            _ => None,
        });
        for at in spaces.collect::<List<_>>() {
            let written = Text::from(self.sources.text(at));
            let letters = written.trim_end_matches(|c: char| c.is_ascii_digit());
            let digits = &written[letters.len()..];
            let d = if is_space {
                let what = text!("'{written}' cannot follow a register space");
                Diag::error(39014, at, what).help("remove it")
            } else if letters != "space" {
                let what = text!("expected 'space', found '{written}'");
                Diag::error(39009, at, what)
                    .help("write the register space as 'space' and its number, such as 'space1'")
            } else if digits.is_empty() {
                let what = "'space' needs a number after it";
                Diag::error(39010, at, what).help("write for example 'space0'")
            } else if digits.parse::<u32>().is_err() {
                self.too_large_register(at);
                continue;
            } else {
                continue;
            };
            self.diags.push(d);
        }
    }
    fn too_large_register(&mut self, at: Span) {
        let what = "the number of the register is above 4294967295";
        let d = Diag::new(Severity::Error, Code::UNSUPPORTED, at, what);
        self.diags.push(d.help("use a smaller number"));
    }
    /// Reports a register or a semantic at a variable of a function, which nothing outside of the function can see.
    pub(crate) fn refuse_place_of_local(&mut self, ast: &Ast, d: DeclId) {
        for m in ast.mods(d) {
            let help = match m.kind {
                ModKind::Register | ModKind::PackOffset => {
                    "remove it, because only what the host sets has such a place"
                }
                ModKind::Semantic => {
                    "remove it, because only parameters, results and fields have a semantic"
                }
                _ => continue,
            };
            let at = self.sources.first_word(m.span);
            let word = self.sources.text(at);
            let what = text!("'{word}' is not allowed at a variable of a function");
            self.diags.push(Diag::error(31201, at, what).help(help));
        }
    }
}
