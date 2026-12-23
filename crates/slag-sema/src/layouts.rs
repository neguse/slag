//! The words in `layout(...)`, which GLSL has where Slang has attributes.

use crate::threads::ThreadCount;
use crate::world::*;
use slag_base::{Diag, Span, text};
use slag_ir::{Format, Sym, Term, TermId};
use slag_syntax::{Ast, DeclId, DeclKind, ExprId, ModKind, Modifier, Word};

/// Words that take a number.
const WITH_NUMBER: [&str; 13] = [
    "binding",
    "set",
    "offset",
    "input_attachment_index",
    "location",
    "index",
    "constant_id",
    "local_size_x",
    "local_size_y",
    "local_size_z",
    "local_size_x_id",
    "local_size_y_id",
    "local_size_z_id",
];
/// Words that stand alone.
const ALONE: [&str; 9] = [
    "derivative_group_quadsNV",
    "derivative_group_linearNV",
    "early_fragment_tests",
    "push_constant",
    "shaderRecordNV",
    "shaderRecordEXT",
    "std140",
    "std430",
    "scalar",
];

/// The direction of a word such as `local_size_x`, and whether it takes the number of a specialization constant.
fn direction(word: &str) -> Option<(usize, bool)> {
    let word = word.strip_prefix("local_size_")?;
    let (axis, is_constant) = match word.strip_suffix("_id") {
        Some(axis) => (axis, true),
        None => (word, false),
    };
    Some((
        ["x", "y", "z"].iter().position(|a| *a == axis)?,
        is_constant,
    ))
}

impl World {
    /// Reports a word of `layout(...)` that nobody would take notice of.
    pub(crate) fn check_layout(&mut self, ast: &Ast, d: DeclId, m: &Modifier) {
        let word = self.names.get(m.name);
        let at = Span::at(m.span.start, word.len());
        let is_number = WITH_NUMBER.contains(&word);
        // A location can belong to one of these, which stand behind the parentheses.
        let is_payload = word.contains("Payload") || word.contains("Data") || word.contains("hit");
        let found = if m.args.is_empty() {
            if ALONE.contains(&word) || is_payload || Format::from_name(word).is_some() {
                return;
            }
            match is_number {
                true => Diag::error(31217, at, text!("'{word}' needs a number")).help(text!(
                    "write 'layout({word} = 0)' with the number that you want"
                )),
                false => unknown(31217, at, word),
            }
        } else if !is_number {
            unknown(31216, at, word)
        } else if word == "offset" && ast.decls[d].kind == DeclKind::Var && self.is_member(ast, d) {
            let what = "'offset' of 'layout(...)' is not allowed at a member";
            Diag::error(31201, at, what).help("write '[[vk::offset(16)]]' before the member")
        } else {
            return;
        };
        self.diags.push(found);
    }
    fn is_member(&self, ast: &Ast, d: DeclId) -> bool {
        let parent = ast.decls[d].parent.map(|p| ast.decls[p].kind);
        matches!(parent, Some(DeclKind::Block | DeclKind::Struct))
    }
    /// Finds a word in the declarations `layout(...) in;` beside a function, which say something about every entry point there.
    pub fn stage_word(&self, s: Sym, word: &str) -> bool {
        self.stage_words(s, |_, m| self.name(m.name) == word)
            .is_some()
    }
    /// The first of these words for which `take` holds, with the symbol of its declaration.
    ///
    /// They are about what comes in. Upstream takes no notice of the same words before `out;`.
    fn stage_words(
        &self,
        s: Sym,
        take: impl Fn(&Ast, &Modifier) -> bool,
    ) -> Option<(Sym, Modifier)> {
        for &o in self.children_of(self.syms[s].parent) {
            if self.kind(o) != Kind::Other {
                continue;
            }
            let ast = &self.units[self.syms[o].unit].ast;
            let d = self.syms[o].decl;
            if ast.decls[d].kind != DeclKind::Modifiers || !ast.has(d, Word::In) {
                continue;
            }
            let mut words = ast.mods(d).iter().filter(|m| m.kind == ModKind::Layout);
            if let Some(m) = words.find(|m| take(ast, m)) {
                return Some((o, *m));
            }
        }
        None
    }
    /// The number of threads in one direction that `layout(local_size_x = 8) in;` gives to the entry points beside it, with its place.
    pub fn local_size(&mut self, s: Sym, axis: usize) -> Res<Option<(ThreadCount, ExprId, Sym)>> {
        // As in upstream, a later number wins, but a 1 changes nothing.
        let mut found = None;
        let mut seen = slag_base::Set::new();
        while let Some((o, m)) = self.stage_words(s, |ast, m| {
            direction(self.name(m.name)).is_some_and(|(a, _)| a == axis)
                && !m.args.is_empty()
                && !seen.contains(&ast.args(m.args)[0])
        }) {
            let e = self.ast_of(o).args(m.args)[0];
            seen.insert(e);
            let (_, is_constant) = direction(self.name(m.name)).expect("the search asks for it");
            let mut n = self.thread_count(o, e)?;
            if let (ThreadCount::Value(v), true) = (n, is_constant)
                && let Some(id) = self.terms.as_int(v)
            {
                n = match self.constant_with(s, id as u32)? {
                    Some(t) => ThreadCount::Constant(t),
                    None => ThreadCount::Number(id as u32),
                };
            }
            let is_one = matches!(n, ThreadCount::Value(v) if self.terms.as_int(v) == Some(1));
            if found.is_none() || !is_one {
                found = Some((n, e, o));
            }
        }
        Ok(found)
    }
    /// The specialization constant with this number beside a function.
    fn constant_with(&mut self, s: Sym, number: u32) -> Res<Option<TermId>> {
        let all = slag_base::List::from(self.children_of(self.syms[s].parent));
        for g in all {
            if self.is_specialized(g) && self.constant_number(g)? == Some(number) {
                let t = Term::Ref {
                    sym: g,
                    args: slag_ir::ListId::EMPTY,
                };
                return Ok(Some(self.terms.add(t)));
            }
        }
        Ok(None)
    }
}

fn unknown(code: u32, at: Span, word: &str) -> Diag {
    let d = Diag::error(code, at, text!("'layout(...)' knows no '{word}'"));
    match word {
        "row_major" => d.help("write 'column_major' before the type of the matrix, because Slang counts the rows of a matrix where GLSL counts its columns"),
        "column_major" => d.help("write 'row_major' before the type of the matrix, because Slang counts the rows of a matrix where GLSL counts its columns"),
        _ => d.help("remove it, or use the attribute that Slang has for it"),
    }
}
