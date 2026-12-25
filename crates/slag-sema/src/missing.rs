//! What a request names, but a module does not have.

use crate::near::distance;
use crate::world::*;
use slag_base::{Diag, List, Span, Text, text};
use slag_ir::Sym;

/// How many declarations with the same name are listed.
const MOST_NOTES: usize = 4;

impl World {
    /// Says that a module has no function with the name of an entry point.
    pub(crate) fn no_entry(&self, m: ModuleId, code: &str) -> Diag {
        let d = Diag::error(
            38000,
            self.start_of(m),
            text!("there is no function '{code}' to start"),
        )
        .here("the module begins here");
        match self.function_like(m, code) {
            Some(name) => d.help(text!("did you mean '{name}'?")),
            None => d.help("the name of an entry point is that of a function in the module"),
        }
    }
    /// Says that `[patchconstantfunc("...")]` does not name one function.
    pub(crate) fn no_patch_function(&self, m: ModuleId, name: &str, at: Span) -> Diag {
        let all = self.children_of(self.modules[m].root).iter().copied();
        let with_name: List<Sym> = all.filter(|&s| self.sym_name(s) == name).collect();
        let is_function = |s: &&Sym| self.kind(**s) == Kind::Func;
        let functions = with_name.iter().filter(is_function).count();
        let what = match (functions, with_name.len()) {
            (0, 0) => text!("there is no function '{name}'"),
            (0, _) => text!("'{name}' is not a function"),
            (1, _) => text!("'{name}' cannot compute the factors of tessellation"),
            _ => text!("there are {functions} functions '{name}'"),
        };
        let mut d = Diag::error(31006, at, what);
        for &s in with_name.iter().take(MOST_NOTES) {
            d = d.note(self.syms[s].span, "it is declared here");
        }
        let near = self.function_like(m, name);
        match near.filter(|_| with_name.is_empty()) {
            Some(near) => d
                .help(text!("did you mean '{near}'?"))
                .fix(at, text!("\"{near}\"")),
            None if functions > 1 => d.help(
                "give the function that computes the factors of tessellation a name of its own",
            ),
            None => d.help("name the function that computes the factors of tessellation"),
        }
    }
    /// The first word of a module, which stands for the module in a message.
    fn start_of(&self, m: ModuleId) -> Span {
        let mut units = self.units.iter().filter(|(_, u)| u.module == m);
        let first = units.next().and_then(|(_, u)| u.tokens.iter().next());
        first.map_or(Span::NONE, |(_, t)| t.span())
    }
    fn function_like(&self, m: ModuleId, code: &str) -> Option<Text> {
        let limit = if code.len() < 5 { 1 } else { 2 };
        let all = self.children_of(self.modules[m].root).iter();
        let functions = all.filter(|&&s| self.kind(s) == Kind::Func);
        let near = functions.filter_map(|&s| {
            let name = self.sym_name(s);
            Some((distance(name, code, limit)?, name))
        });
        near.min_by_key(|n| n.0).map(|n| Text::from(n.1))
    }
}
