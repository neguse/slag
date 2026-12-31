//! Modifiers with which a declaration speaks about single targets, such as `__target_intrinsic(hlsl, "max($0, 1)")`.

use super::Parser;
use crate::ast::*;
use crate::token::Kind;
use slag_base::Diag;

impl Parser<'_, '_> {
    /// Reads the arguments of the modifier `word`, whose name has just been read. Gives `false` when it is another one.
    ///
    /// The arguments become names and texts, in the order in which they stand.
    pub(super) fn target_arguments(&mut self, word: &str) -> bool {
        match word {
            // Without arguments they concern every target.
            "__target_intrinsic" | "__specialized_for_target" if self.kind != Kind::LParen => {}
            "__target_intrinsic" => self.in_parentheses(|p| {
                p.name_argument("the name of a target");
                if p.eat(Kind::Comma) {
                    p.target_text();
                }
            }),
            "__specialized_for_target" => {
                self.in_parentheses(|p| p.name_argument("the name of a target"));
            }
            "__glsl_extension" | "__wgsl_extension" => {
                self.in_parentheses(|p| p.name_argument("the name of an extension"));
            }
            "__glsl_version" => self.in_parentheses(|p| {
                if p.kind == Kind::Int {
                    p.word_argument();
                } else {
                    p.unexpected(20001, "a version such as '450'");
                }
            }),
            "__spirv_version" => self.in_parentheses(Self::version_argument),
            _ => return false,
        }
        true
    }

    fn in_parentheses(&mut self, inner: impl FnOnce(&mut Self)) {
        let open = self.place.at;
        if self.kind != Kind::LParen {
            self.unexpected(20001, "'('");
            return;
        }
        self.advance();
        inner(self);
        if self.stopped.is_none() {
            self.close(open);
        }
    }

    fn name_argument(&mut self, what: &str) {
        let name = self.plain_name(what);
        self.args.push(name);
    }

    /// The token at the cursor as a text, because its digits matter in a version such as `1.10`.
    fn word_argument(&mut self) {
        let (at, text) = (self.place.at, self.name());
        self.advance();
        let e = self.add_from(at, Expr::Str(text));
        self.args.push(e);
    }

    /// What the target has instead of the function: `integral(T), "text"`, `"text"` or a name.
    fn target_text(&mut self) {
        if self.next_kind(1) == Kind::LParen {
            self.name_argument("a condition such as 'integral(T)'");
            self.advance();
            self.name_argument("the name of a type");
            if !self.expect(Kind::RParen) || !self.expect(Kind::Comma) {
                return;
            }
        }
        if self.kind != Kind::Str {
            self.name_argument("a text or a name");
            return;
        }
        let at = self.place.at;
        let text = self.strings(" ");
        let text = self.add_from(at, text);
        self.args.push(text);
    }

    fn version_argument(&mut self) {
        let is_known = match self.kind {
            Kind::Float => is_version(self.cx.names.get(self.name())),
            Kind::Str => is_version(self.cx.names.get(self.name()).trim_matches('"')),
            _ => false,
        };
        if !is_known {
            self.complain(|p| {
                Diag::error(20012, p.span(), "this is no version of SPIR-V")
                    .help("write it as '1.4', or as \"1.4\" in quotes")
            });
        }
        if self.kind == Kind::Str {
            let at = self.place.at;
            let text = self.string();
            let text = self.add_from(at, text);
            self.args.push(text);
        } else if !matches!(self.kind, Kind::RParen | Kind::End) {
            self.word_argument();
        }
    }
}

/// Whether a text has the form `1.4` or `1.4.2`.
fn is_version(text: &str) -> bool {
    let parts = text.split('.');
    let is_number = |p: &str| !p.is_empty() && p.len() < 4 && p.bytes().all(|b| b.is_ascii_digit());
    matches!(parts.clone().count(), 2..=3) && parts.clone().all(is_number)
}
