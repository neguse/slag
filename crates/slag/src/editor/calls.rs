//! What a call can mean while its arguments are being written, and what the arguments of finished calls are for.

use super::{About, Part, View};
use crate::load::Typed;
use crate::{Missing, Request, Session, path};
use slag_base::{List, Text, text};
use slag_sema::Kind;
use slag_sema::describe::Brackets;
use slag_sema::notes::{Call, Callee, Meant, Used};
use slag_syntax::Kind as Token;

/// The declarations that a call can mean.
#[derive(Clone, Default, Debug)]
pub struct Signatures {
    pub list: List<Signature>,
    /// The one that fits the arguments so far best.
    pub best: usize,
    /// The argument at the cursor.
    pub argument: usize,
}

#[derive(Clone, Default, Debug)]
pub struct Signature {
    pub about: About,
    /// Where the parameters stand in the code, in bytes.
    pub params: List<(u32, u32)>,
}

/// Text that an editor shows between the characters of a source.
#[derive(Clone, PartialEq, Debug)]
pub struct Hint {
    pub at: u32,
    pub text: Text,
    /// It is a type, which could stand there. Otherwise it is the name of a parameter.
    pub is_type: bool,
}

impl Session {
    /// The declarations that the call or the list of generic arguments around a place can mean.
    pub fn signatures(
        &mut self,
        request: &Request,
        at: u32,
    ) -> Result<Option<Signatures>, List<Missing>> {
        let Some(file) = request.modules.first().and_then(|m| m.files.first()) else {
            return Ok(None);
        };
        let content = self.store.content(file).unwrap_or_default();
        let before = content.get(..at as usize).unwrap_or_default();
        if !has_open_bracket(before) {
            return Ok(None);
        }
        // An argument that is not there yet can hide the call from the parser, and it says how many there will be.
        let is_open = before.trim_end().ends_with([',', '(', '<']);
        let words: &[&str] = match is_open {
            true => &["_", "_)", "_);", "_>", "_>(", ""],
            false => &["", ")", ");", ">", ">("],
        };
        for word in words {
            let typed = Typed {
                path: path::normal(file),
                start: at as usize,
                end: at as usize,
                word: Text::from(*word),
            };
            if let Some(mut view) = self.look(request, Part::Touching(at, at), Some(typed))?
                && let Some(found) = view.signatures(at)
            {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }
}

/// Whether a text ends inside of `(...)` or `<...>`. This is only a guess, but a quick one: a comparison looks the same.
fn has_open_bracket(text: &str) -> bool {
    let mut depth = 0;
    for b in text.bytes().rev() {
        match b {
            b')' | b'>' | b']' | b'}' => depth += 1,
            b'(' | b'<' if depth == 0 => return true,
            b'(' | b'<' | b'[' | b'{' => depth -= 1,
            // Neither of them stands in an argument, but in a lambda or in a comment.
            b';' if depth == 0 => return false,
            _ => {}
        }
        if depth < 0 {
            return false;
        }
    }
    false
}

impl View {
    /// The number of the bracket that starts the arguments of a call, and whether it is a `<`.
    fn bracket_of(&self, call: &Call) -> Option<(usize, bool)> {
        let open = self.offset(call.open)?;
        let tokens = self.tokens.as_slice();
        let first = tokens.partition_point(|t| self.offset(t.loc).is_none_or(|o| o < open));
        Some((first, tokens.get(first)?.kind == Token::Less))
    }
    pub(super) fn is_angle(&self, call: &Call) -> bool {
        self.bracket_of(call).is_some_and(|b| b.1)
    }
    /// The number of the argument at a place, if the place is between the brackets of a call.
    pub(super) fn argument_at(&self, call: &Call, at: u32) -> Option<usize> {
        let (first, is_angle) = self.bracket_of(call)?;
        let tokens = self.tokens.as_slice();
        let open = self.offset(tokens[first].loc)?;
        let (mut depth, mut argument) = (0, 0);
        for t in tokens[first + 1..].iter() {
            if self.offset(t.loc).is_none_or(|o| o >= at) {
                break;
            }
            match t.kind {
                Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                Token::RParen | Token::RBracket | Token::RBrace if depth > 0 => depth -= 1,
                Token::RParen | Token::RBracket | Token::RBrace => return None,
                Token::Less if is_angle => depth += 1,
                Token::Greater if is_angle && depth > 0 => depth -= 1,
                Token::Shr if is_angle && depth > 1 => depth -= 2,
                Token::Greater | Token::Shr if is_angle => return None,
                Token::Semi if depth == 0 => return None,
                Token::Comma if depth == 0 => argument += 1,
                _ => {}
            }
        }
        (open < at).then_some(argument)
    }
    fn signatures(&mut self, at: u32) -> Option<Signatures> {
        let calls = self.notes.calls.iter().rev();
        let around = calls.filter_map(|c| Some((c, self.argument_at(c, at)?)));
        // The last one that starts is the innermost.
        let (call, argument) = around.max_by_key(|(c, _)| c.open)?;
        let (call, cx) = (call.clone(), call.cx);
        let brackets = match self.is_angle(&call) {
            true => Brackets::Angle,
            false => Brackets::Round,
        };
        let mut out = Signatures {
            argument,
            ..Signatures::default()
        };
        match &call.what {
            Callee::Any(all, best) => {
                let choice = self.notes.choices.iter();
                let choice = choice.rev().find(|c| c.at == call.whole);
                let best = choice.map_or(all[*best].sym, |c| c.used.sym);
                for u in all {
                    if brackets == Brackets::Angle && !self.takes_arguments(u) {
                        continue;
                    }
                    let found = self.about_decl(cx, u, brackets, About::default());
                    let Some((params, about)) = found else {
                        continue;
                    };
                    if u.sym == best {
                        out.best = out.list.len();
                    }
                    out.list.push(Signature { about, params });
                }
            }
            Callee::Parts(t) => out.list.push(self.parts(cx, *t)?),
            Callee::Value(t) => out.list.push(Signature {
                about: About {
                    code: self.world.show_full(cx, *t),
                    ..About::default()
                },
                params: List::new(),
            }),
        }
        (!out.list.is_empty()).then_some(out)
    }
    /// Whether a declaration has generic parameters of its own.
    fn takes_arguments(&mut self, u: &Used) -> bool {
        self.world.has(u.sym, slag_sema::flag::HAS_GENERICS)
    }
    /// A type whose values are made of their parts: the call takes a value for each field.
    fn parts(&mut self, cx: slag_sema::GenericsId, t: slag_ir::TermId) -> Option<Signature> {
        let mut code = text!("{}(", self.world.show_full(cx, t));
        let mut params = List::new();
        if let slag_ir::Term::Ref { sym, args } = self.world.terms.get(t) {
            let w = &mut self.world;
            let fields = w.run(|w| w.fields_of(sym)).ok()?;
            for (i, &f) in fields.iter().enumerate() {
                let ty = w
                    .run(|w| {
                        let t = w.type_of(f)?;
                        w.fill(t, args)
                    })
                    .ok()?;
                code.push_str(if i > 0 { ", " } else { "" });
                let start = code.len() as u32;
                code.push_str(&w.show_full(cx, ty));
                code.push(' ');
                code.push_str(w.sym_name(f));
                params.push((start, code.len() as u32));
            }
        }
        code.push(')');
        let about = About {
            code,
            ..About::default()
        };
        Some(Signature { about, params })
    }

    /// The types of variables that are declared without one, and the parameters that the arguments of calls are for.
    pub fn hints(&mut self) -> List<Hint> {
        let mut out: List<Hint> = List::new();
        let names: List<_> = self.names.values().copied().collect();
        for n in names {
            let Meant::Variable(v) = n.what else {
                continue;
            };
            // Every use of the variable has the same note.
            if v.at != n.at || !self.notes.inferred.contains(&v.at.start) || v.ty.is_error() {
                continue;
            }
            if let Some((_, at)) = self.offset(v.at.start).and_then(|at| self.word_at(at)) {
                out.push(Hint {
                    at,
                    text: text!(": {}", self.world.show_full(n.cx, v.ty)),
                    is_type: true,
                });
            }
        }
        for i in 0..self.notes.choices.len() {
            let c = self.notes.choices[i].clone();
            let is_call = self.notes.calls.iter().any(|call| call.whole == c.at);
            if !is_call || self.world.kind(c.used.sym) != Kind::Func {
                continue;
            }
            for &(at, param) in c.given.iter() {
                let label = self
                    .world
                    .run(|w| w.param_label(c.used.sym, param as usize));
                let is_plain = self.world.sources.find(at.start) == Some(self.file);
                if let (Ok(Some(text)), Some(at), true) = (label, self.offset(at.start), is_plain) {
                    out.push(Hint {
                        at,
                        text: text!("{text}:"),
                        is_type: false,
                    });
                }
            }
        }
        out.sort_by_key(|h| (h.at, h.is_type));
        // A body that belongs to several cases is checked for each of them.
        out.dedup();
        out
    }
}
