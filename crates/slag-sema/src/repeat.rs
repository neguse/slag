//! Names that are declared more than once in one scope.
//!
//! Functions may share a name when their parameters differ. A function may also be announced before it is defined. All declarations with the same parameters are one function then, and the first of them stands for it in calls, so that its default arguments are the ones that count.

use crate::world::*;
use slag_base::{Diag, List, Span, Text, text};
use slag_ir::{Pass, Sym};
use slag_syntax::{Ast, DeclId, Expr};

/// What a name that is declared again means for the program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Repeat {
    Error,
    /// Upstream has accepted this for a long time, so it only warns.
    Warning,
}

/// Whether the type of a variable comes from its initial value, in whole or in part.
pub(crate) fn infers_type(ast: &Ast, d: DeclId) -> bool {
    let d = &ast.decls[d];
    match d.ty.map(|e| ast.exprs[e]) {
        None | Some(Expr::InferredType) => true,
        Some(Expr::Index { args, .. }) => args.is_empty() && d.init.is_some(),
        _ => false,
    }
}

/// The message about a name that something else in the scope has already.
pub(crate) fn conflict(name: &str, span: Span, how: Repeat) -> Diag {
    let what = text!("'{name}' is already declared in this scope");
    match how {
        Repeat::Error => Diag::error(30200, span, what),
        Repeat::Warning => Diag::warning(30204, span, what),
    }
}

pub(crate) fn was_declared(name: &str) -> Text {
    text!("'{name}' was declared here")
}

impl World {
    /// The first declaration of a function, which stands for all others with the same parameters.
    pub(crate) fn first_of(&mut self, s: Sym) -> Res<Sym> {
        let d = self.syms[s];
        if d.kind != Kind::Func || d.flags & (flag::LIBRARY | flag::MADE) != 0 {
            return Ok(s);
        }
        let all = self.named_in(d.parent, d.name);
        if all.len() < 2 {
            return Ok(s);
        }
        if let Some(&first) = self.firsts.get(&s) {
            return Ok(first);
        }
        let mut first = s;
        for t in List::from(all).into_iter().take_while(|&t| t != s) {
            if self.is_same_function(t, s)? {
                first = t;
                break;
            }
        }
        self.firsts.insert(s, first);
        Ok(first)
    }
    /// The declaration of a function that has the body.
    pub fn definition_of(&mut self, s: Sym) -> Res<Sym> {
        let d = self.syms[s];
        if d.kind != Kind::Func || self.has_common_body(s) {
            return Ok(s);
        }
        let first = self.first_of(s)?;
        let mut found = s;
        for t in List::from(self.named_in(d.parent, d.name)) {
            if self.kind(t) != Kind::Func
                || self.decl(t).body.is_none()
                || self.first_of(t)? != first
            {
                continue;
            }
            // A body for one target only counts when no other one is there.
            if self.has_common_body(t) {
                return Ok(t);
            }
            if self.decl(found).body.is_none() {
                found = t;
            }
        }
        Ok(found)
    }
    /// The declaration with the body for all targets that nothing else is said about.
    pub fn common_body(&mut self, s: Sym) -> Res<Option<Sym>> {
        let found = self.definition_of(s)?;
        Ok(self.has_common_body(found).then_some(found))
    }
    /// Whether two functions with one name in one scope cannot be told apart by a call.
    fn is_same_function(&mut self, old: Sym, new: Sym) -> Res<bool> {
        // Code outside of a buffer can call its functions, but they are no other declarations of those beside it.
        if self.syms[old].parent != self.syms[new].parent {
            return Ok(false);
        }
        if self.has(old, flag::EXTERN) && self.has(new, flag::EXPORT) {
            return Ok(false);
        }
        self.has_same_parameters(old, new)
    }
    /// The function that a program puts in the place of one that the library marks with `extern`.
    pub fn exported_for(&mut self, s: Sym) -> Res<Sym> {
        if !self.has(s, flag::LIBRARY) || !self.has(s, flag::EXTERN) {
            return Ok(s);
        }
        let name = self.syms[s].name;
        for m in self.modules.ids() {
            let root = self.modules[m].root;
            for t in List::from(self.named_in(root, name)) {
                if self.has(t, flag::EXPORT) && self.has_same_parameters(s, t)? {
                    return Ok(t);
                }
            }
        }
        Ok(s)
    }
    fn has_same_parameters(&mut self, old: Sym, new: Sym) -> Res<bool> {
        if self.kind(old) != Kind::Func || self.kind(new) != Kind::Func {
            return Ok(false);
        }
        let fixity = flag::PREFIX | flag::POSTFIX;
        if self.syms[old].flags & fixity != self.syms[new].flags & fixity {
            return Ok(false);
        }
        let (g, h) = (self.generics(old)?, self.generics(new)?);
        if g != h {
            let (g, h) = (&self.generics_table[g], &self.generics_table[h]);
            // The parameters of both have the same numbers, so their terms can be compared as they are.
            let same = |(p, q): (&GenericParam, &GenericParam)| {
                p.kind == q.kind
                    && self.same_type(p.subject, q.subject)
                    && self.same_type(p.ty, q.ty)
            };
            if g.outer != h.outer
                || g.own != h.own
                || g.params.len() != h.params.len()
                || !g.params.iter().zip(h.params.iter()).all(same)
            {
                return Ok(false);
            }
        }
        let (a, b) = (self.sig(old)?, self.sig(new)?);
        let (a, b) = (&self.sig_table[a].params, &self.sig_table[b].params);
        // No call can choose between `out` and `inout`.
        let pass = |p: Pass| if p == Pass::Out { Pass::InOut } else { p };
        Ok(a.len() == b.len()
            && a.iter()
                .zip(b.iter())
                .all(|(p, q)| pass(p.pass) == pass(q.pass) && self.same_type(p.ty, q.ty)))
    }

    /// Whether nothing else in the scope may have the name of a declaration.
    ///
    /// Blocks inside of a function are no scopes here, so what is declared in them is compared where the block is checked.
    fn needs_own_name(&self, s: Sym) -> bool {
        let d = &self.syms[s];
        let is_named = d.kind.is_type()
            || matches!(d.kind, Kind::Func | Kind::Case | Kind::Global | Kind::Field)
            || d.kind == Kind::Block && (!self.is_open_block(s) || self.has_block_name(s));
        is_named && !d.name.is_none() && d.flags & (flag::LIBRARY | flag::MADE | flag::LOCAL) == 0
    }
    /// What it means that a declaration has the name of an earlier one.
    fn repeats_as(&self, s: Sym) -> Repeat {
        let d = &self.syms[s];
        let is_var = matches!(d.kind, Kind::Global | Kind::Field);
        match is_var && infers_type(&self.units[d.unit].ast, d.decl) {
            true => Repeat::Warning,
            false => Repeat::Error,
        }
    }
    /// Whether a declaration has been refused because an earlier one has its name. Functions may share one.
    pub(crate) fn is_refused(&self, new: Sym, old: Sym) -> bool {
        let are_functions = [new, old].iter().all(|&s| self.kind(s) == Kind::Func);
        !are_functions
            && self.syms[new].parent == self.syms[old].parent
            && self.needs_own_name(new)
            && self.repeats_as(new) == Repeat::Error
    }
    /// Whether one scope has two declarations, or what is around them, because a file is included in it more than once.
    fn is_read_again(&self, old: Sym, new: Sym) -> bool {
        let (mut old, mut new) = (old, new);
        while self.place_in_file(old) == self.place_in_file(new) {
            let around = (self.syms[old].parent, self.syms[new].parent);
            if around.0 == around.1 {
                return true;
            }
            if around.0.is_none() || around.1.is_none() {
                break;
            }
            (old, new) = around;
        }
        false
    }
    fn place_in_file(&self, s: Sym) -> Span {
        match self.kind(s) {
            Kind::Block => self.decl(s).name_span,
            _ => self.syms[s].span,
        }
    }
    /// Says what a declaration repeats.
    fn with_first(&self, d: Diag, old: Sym, new: Sym, note: Text) -> Diag {
        if self.is_read_again(old, new) {
            return d.read_again(&self.sources);
        }
        let place = self.place_in_file(old);
        if place != self.place_in_file(new) {
            return d.note(place, note);
        }
        // Both places include the file on purpose, and it is the same line for both.
        let around = self.syms[old].parent;
        let around = match self.kind(around) {
            Kind::Block => text!("{}", self.block_name(around)),
            _ => text!("{}", self.sym_name(around)),
        };
        d.note(place, text!("'{around}' declares it with the same line"))
    }
    /// Reports a buffer whose own name another buffer in the same scope has already. Tells whether there is one.
    fn check_block_name(&mut self, s: Sym) -> bool {
        let (name, decl) = (text!("{}", self.block_name(s)), self.decl(s));
        let mut beside = self.children_of(self.syms[s].parent).iter().copied();
        let before = beside
            .by_ref()
            .take_while(|&t| t != s)
            .filter(|&t| self.kind(t) == Kind::Block && self.block_name(t) == &*name)
            .last();
        if let Some(old) = before {
            let d = conflict(&name, decl.name_span, Repeat::Error);
            let d = self.with_first(d, old, s, was_declared(&name));
            self.diags.push(d);
        }
        before.is_some()
    }
    /// Reports a declaration whose name another one in the same scope has already.
    pub(crate) fn check_name(&mut self, s: Sym) -> Res<()> {
        let d = self.syms[s];
        let is_known = d.kind == Kind::Block && self.check_block_name(s);
        if is_known && self.has_block_name(s) || !self.needs_own_name(s) {
            return Ok(());
        }
        let own = List::from(self.named_in(d.parent, d.name));
        let before = own.iter().position(|&t| t == s).unwrap_or(0);
        // What is only visible here, such as a member of a `cbuffer`, is compared with the nearest declaration instead.
        let direct = |w: &World, t: Sym| w.syms[t].parent == d.parent || w.kind(t) == Kind::Case;
        let mut is_new = true;
        for &t in own[..before].iter().rev() {
            if !direct(self, t) {
                continue;
            }
            is_new = false;
            if self.compare_names(t, s, self.repeats_as(s))? {
                break;
            }
        }
        if is_new && let Some(&t) = own[..before].last() {
            self.compare_names(t, s, Repeat::Warning)?;
        }
        // The cases of some enums and the members of buffers are also visible outside of them.
        let around = self.syms[d.parent].parent;
        let is_case = d.kind == Kind::Case;
        if is_case && self.is_unscoped(d.parent) || self.is_open_block(d.parent) {
            if before > 0 {
                return Ok(());
            }
            let all = List::from(self.named_in(around, d.name));
            let at = all.iter().position(|&t| t == s).unwrap_or(0);
            let beside = |&&t: &&Sym| self.syms[t].parent == around || self.kind(t) == Kind::Case;
            let near = all[..at].iter().rev().find(beside).filter(|_| is_case);
            if let Some(&t) = near.or(all[..at].last()) {
                if is_case && t == d.parent {
                    let name = text!("{}", self.name(d.name));
                    let what = text!("the case '{name}' has the name of its enum");
                    self.diags.push(Diag::warning(30203, d.span, what).help(
                        "the name means the enum or the case, depending on where it stands. Another name is clearer",
                    ));
                } else {
                    self.compare_names(t, s, Repeat::Warning)?;
                }
            }
        }
        Ok(())
    }
    /// Reports parameters and generic parameters of one declaration that share a name.
    pub(crate) fn check_param_names(&mut self, s: Sym) {
        let d = self.syms[s];
        if d.flags & (flag::LIBRARY | flag::MADE) != 0 {
            return;
        }
        let ast = self.ast_of(s);
        let decl = ast.decls[d.decl];
        for list in [decl.generics, decl.params] {
            let all = ast.members(list);
            for (i, &p) in all.iter().enumerate() {
                let p = &ast.decls[p];
                let old = all[..i]
                    .iter()
                    .rev()
                    .find(|&&q| ast.decls[q].name == p.name);
                if let (false, Some(&q)) = (p.name.is_none(), old) {
                    let name = text!("{}", self.name(p.name));
                    let before = ast.decls[q].name_span;
                    let d = conflict(&name, p.name_span, Repeat::Error);
                    self.diags.push(d.note(before, was_declared(&name)));
                }
            }
        }
    }
    /// Reports what is wrong with two declarations of one name. Returns whether earlier ones do not have to be compared any more.
    fn compare_names(&mut self, old: Sym, new: Sym, how: Repeat) -> Res<bool> {
        let name = text!("{}", self.sym_name(new));
        let span = self.syms[new].span;
        if self.kind(old) != Kind::Func || self.kind(new) != Kind::Func {
            let d = self.with_first(conflict(&name, span, how), old, new, was_declared(&name));
            self.diags.push(d);
            return Ok(true);
        }
        if !self.is_same_function(old, new)? {
            return Ok(false);
        }
        let (a, b) = (self.sig(old)?, self.sig(new)?);
        let (a, b) = (self.sig_table[a].result, self.sig_table[b].result);
        if !self.same_type(a, b) {
            let (a, b) = (self.show_for(old, a), self.show_for(new, b));
            let d = Diag::error(
                30202,
                span,
                text!("'{name}' returns '{b}' here, but it was declared with '{a}'"),
            );
            let d = self.with_first(d, old, new, was_declared(&name));
            self.diags.push(d);
            return Ok(true);
        }
        let first = self.first_of(new)?;
        let parent = self.syms[new].parent;
        for t in List::from(self.named_in(parent, self.syms[new].name)) {
            if t == new {
                break;
            }
            if self.kind(t) == Kind::Func
                && self.meet_on_a_target(t, new)
                && self.first_of(t)? == first
            {
                let d = Diag::error(30201, span, text!("'{name}' already has a body"));
                let d = match self.is_read_again(t, new) {
                    true => d.read_again(&self.sources),
                    false => d
                        .note_code(30201, self.syms[t].span, text!("the first body is here"))
                        .help("remove one of them, or give the functions different parameters"),
                };
                self.diags.push(d);
                break;
            }
        }
        Ok(true)
    }
}
