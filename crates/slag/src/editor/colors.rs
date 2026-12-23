//! What each word of a file is, for editors that color it.

use super::View;
use slag_base::{List, Set};
use slag_ir::{Cap, Scalar};
use slag_sema::notes::Meant;
use slag_sema::{Kind, ParamKind};
use slag_syntax::Kind as Token;

/// The kinds of words that a grammar cannot tell apart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Color {
    Type,
    EnumCase,
    Variable,
    Parameter,
    Function,
    Property,
    Namespace,
    Keyword,
    Macro,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Colored {
    pub start: u32,
    pub end: u32,
    pub color: Color,
}

impl View {
    /// The words whose meaning is known, in the order of the file.
    pub fn colors(&self) -> List<Colored> {
        let mut out: List<Colored> = List::new();
        for (&start, n) in self.names.iter() {
            let color = match n.what {
                Meant::Decl(u, _) => self.color_of(u.sym),
                Meant::Variable(v) if v.pass.is_some() => Some(Color::Parameter),
                Meant::Variable(_) => Some(Color::Variable),
                Meant::Param(i) => {
                    let p = self.world.generics_table[n.cx].params.get(i as usize);
                    match p.map(|p| p.kind) {
                        Some(ParamKind::Value | ParamKind::ValuePack) => Some(Color::Parameter),
                        _ => Some(Color::Type),
                    }
                }
                Meant::Alias(..) => Some(Color::Type),
                Meant::Part { .. } => Some(Color::Property),
                Meant::This(_) => None,
            };
            if let (Some(color), Some((start, end))) = (color, self.word_at(start)) {
                out.push(Colored { start, end, color });
            }
        }
        self.add_words(&mut out);
        out.sort_by_key(|c| c.start);
        out
    }
    fn color_of(&self, s: slag_ir::Sym) -> Option<Color> {
        Some(match self.world.kind(s) {
            Kind::Struct | Kind::Class | Kind::Interface | Kind::Enum => {
                // Every grammar knows `float` and the like.
                let w = &self.world;
                let is_builtin = w.is_library(s) && w.known.scalar.contains(&s);
                return (!is_builtin).then_some(Color::Type);
            }
            Kind::Alias if self.is_vector_name(s) => return None,
            Kind::Alias | Kind::Assoc | Kind::Extension => Color::Type,
            Kind::Case => Color::EnumCase,
            Kind::Func | Kind::Subscript => Color::Function,
            // Where it is called, the name of the type stands there.
            Kind::Ctor => match self.world.is_library(s) {
                true => return None,
                false => Color::Type,
            },
            Kind::Property | Kind::Field | Kind::Bits => Color::Property,
            Kind::Global | Kind::Block => Color::Variable,
            Kind::Namespace | Kind::Module => Color::Namespace,
            _ => return None,
        })
    }
    /// Whether this is a name such as `float4` or `int2x2`.
    fn is_vector_name(&self, s: slag_ir::Sym) -> bool {
        let name = self.world.sym_name(s);
        let stem = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == 'x');
        self.world.is_library(s) && stem != name && Scalar::ALL.iter().any(|t| t.name() == stem)
    }
    /// Adds words that the checker has nothing to say about: attributes, capabilities, accessors and macros.
    fn add_words(&self, out: &mut List<Colored>) {
        let mut known: Set<u32> = out.iter().map(|c| c.start).collect();
        let sources = &self.world.sources;
        let macros = self.loaded.macros.get(&self.file);
        let macros: Set<&str> = macros
            .iter()
            .flat_map(|m| m.iter(sources).map(|d| d.name))
            .collect();
        let text = self.text();
        let mut before = Token::Semi;
        // Whether the tokens are inside of `[...]` in front of a declaration or statement, and in its arguments.
        let (mut in_mark, mut depth) = (false, 0u32);
        let mut in_require = false;
        let mut word_before = "";
        for t in self.tokens.iter().map(|(_, t)| t) {
            let Some(start) = self.offset(t.loc) else {
                continue;
            };
            let end = start + t.len as u32;
            let word = match t.kind {
                Token::Ident => text.get(start as usize..end as usize).unwrap_or_default(),
                _ => "",
            };
            match t.kind {
                Token::LBracket if depth == 0 => {
                    let is_start = matches!(before, Token::Semi | Token::LBrace | Token::RBrace);
                    in_mark = is_start || in_mark && before == Token::RBracket;
                }
                Token::RBracket if depth == 0 => {}
                Token::LParen if in_mark => {
                    in_require |= depth == 0 && word_before == "require";
                    depth += 1;
                }
                Token::RParen if in_mark => {
                    depth = depth.saturating_sub(1);
                    in_require &= depth > 0;
                }
                _ if in_mark && depth == 0 && before == Token::RBracket => in_mark = false,
                _ => {}
            }
            let color = if word.is_empty() {
                None
            } else if macros.contains(word) {
                Some(Color::Macro)
            } else if in_mark && depth == 0 {
                Some(Color::Type)
            } else if in_require || word_before == "case" {
                Cap::find(word).map(|_| Color::EnumCase)
            } else if word == "__init" {
                Some(Color::Function)
            } else if matches!(word, "get" | "set")
                && matches!(before, Token::LBrace | Token::Semi | Token::RBrace)
            {
                Some(Color::Keyword)
            } else {
                None
            };
            if let Some(color) = color.filter(|_| known.insert(start)) {
                out.push(Colored { start, end, color });
            }
            if t.kind != Token::Ident {
                word_before = "";
            } else {
                word_before = word;
            }
            before = t.kind;
        }
    }
}
