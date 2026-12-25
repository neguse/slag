//! Names that mean several things.
//!
//! Two namespaces that `using` opens can both have an `a`, and one of them can be a type and the other one a variable.
//! The place where the name stands leaves out what does not fit there.
//! If more than one meaning is left, taking one of them would make the result depend on the order of the declarations, so that is an error.

use crate::call::LISTED;
use crate::check::Fx;
use crate::convert::Site;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Name, Span, Text, text};
use slag_ir::{ListId, Sym, TermId};
use slag_syntax::ExprId;

/// What fits the place where a name is used.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Wanted {
    Type,
    Value,
    /// A value that can be converted to this type.
    Like(TermId),
    /// Something that takes arguments in parentheses.
    Called,
    /// Something that takes arguments in `<...>`.
    Generic,
    /// The place does not say anything about the name.
    Any,
}

/// How a declaration can be used.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Use {
    Type,
    Value,
    Function,
    Scope,
}

impl Use {
    pub(crate) fn of(kind: Kind) -> Use {
        match kind {
            k if k.is_type() => Use::Type,
            k if k.is_overloadable() => Use::Function,
            Kind::Module | Kind::Namespace => Use::Scope,
            _ => Use::Value,
        }
    }
}

impl Fx<'_> {
    fn use_of(&self, c: &Cand) -> Use {
        Use::of(self.w.kind(c.sym))
    }
    /// Whether these declarations can stand behind one name together.
    ///
    /// The arguments of a call choose among functions, and the parts of a namespace are used like one.
    fn is_one_meaning(&self, cands: &[Cand]) -> bool {
        let all = |u: Use| cands.iter().all(|c| self.use_of(c) == u);
        cands.len() < 2 || all(Use::Function) || all(Use::Scope)
    }
    /// Whether scopes further out cannot add anything to what a name means.
    pub(crate) fn is_settled(&self, found: &[Cand]) -> bool {
        let kind = |c: &Cand| self.w.kind(c.sym);
        match found {
            [one] => kind(one) != Kind::Func,
            // A constructor or subscript is only looked for in its own type.
            all => all
                .iter()
                .any(|c| kind(c) != Kind::Func && kind(c).is_overloadable()),
        }
    }
    /// Leaves out what something nearer of the same sort hides. Functions do not hide each other.
    pub(crate) fn keep_nearest(&self, found: &mut List<Cand>) {
        let mut least = [u32::MAX; 4];
        for c in found.iter() {
            let near = &mut least[self.use_of(c) as usize];
            *near = c.distance.min(*near);
        }
        found.retain(|c| {
            let u = self.use_of(c);
            u == Use::Function || c.distance == least[u as usize]
        });
    }
    /// Whether an interface asks for a member of its own, although others with the same name have been found.
    pub(crate) fn is_unrelated(&mut self, found: &[Cand], interface: Sym) -> Res<bool> {
        for c in found {
            let other = self.w.syms[c.sym].parent;
            // One type satisfies both when each of them asks for a type.
            if self.w.kind(c.sym).is_type()
                || self.w.kind(other) != Kind::Interface
                || self.w.derives_from(other, interface)?
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// A name with several meanings, or `None` if it has only one.
    pub(crate) fn unclear(&mut self, cands: &mut List<Cand>, span: Span) -> Option<NodeId> {
        if self.is_one_meaning(cands) {
            return None;
        }
        // What `extern` announces is the same thing as its definition.
        let is_announced =
            |c: &Cand| self.w.has(c.sym, flag::EXTERN) && self.use_of(c) != Use::Function;
        if !cands.iter().all(is_announced) {
            *cands = cands.iter().copied().filter(|c| !is_announced(c)).collect();
        }
        if self.is_one_meaning(cands) {
            return None;
        }
        // Whoever declared the name twice knows it already.
        let is_refused = |(i, new): (usize, &Cand)| {
            let mut before = cands[..i].iter();
            before.any(|old| self.w.is_refused(new.sym, old.sym))
        };
        if cands.iter().enumerate().any(is_refused) {
            return Some(self.error_node(span));
        }
        let range = self.t.cands.extend(cands.iter().copied());
        let set = self.t.sets.push(range);
        Some(self.node(NodeKind::Unclear(set), TermId::OVERLOAD, span))
    }
    /// `A::b` where `A` means several things. Often only one of them has a `b`, and then it is clear which one is meant.
    pub(crate) fn member_of_several(
        &mut self,
        base: NodeId,
        set: SetId,
        name: Name,
        span: Span,
    ) -> Res<NodeId> {
        let mut found = List::new();
        for c in List::from(self.t.cands(set)) {
            match self.use_of(&c) {
                Use::Scope => self.named(c.sym, name, ListId::EMPTY, &mut found)?,
                Use::Type if !self.has_own_params(c.sym)? => {
                    let ty = self.type_ref(c, c.outer)?;
                    found.extend(self.members(ty, None, name)?);
                }
                _ => {}
            }
        }
        if found.is_empty() {
            return self.narrow(base, Wanted::Any);
        }
        let needs_value = |c: &Cand| matches!(self.w.kind(c.sym), Kind::Field | Kind::Bits);
        if !found.iter().all(needs_value) {
            found = found.into_iter().filter(|c| !needs_value(c)).collect();
        }
        self.entity(found, span)
    }
    /// An argument in `<...>`, where only the parameter says whether a type or a value is wanted.
    ///
    /// A name that can be neither, because it has several of both sorts, is reported before a parameter is looked at.
    pub(crate) fn type_or_value(&mut self, e: ExprId) -> Res<NodeId> {
        let n = self.undecided(e)?;
        let NodeKind::Unclear(set) = self.t.nodes[n].kind else {
            return Ok(n);
        };
        let is_one = |u: Use| {
            let all = self.t.cands(set).iter();
            all.filter(|c| self.use_of(c) == u).count() == 1
        };
        match is_one(Use::Type) || is_one(Use::Value) {
            true => Ok(n),
            false => self.narrow(n, Wanted::Any),
        }
    }
    /// The meaning of a name that fits the place where it stands. A name that still has several is reported.
    pub(crate) fn narrow(&mut self, n: NodeId, wanted: Wanted) -> Res<NodeId> {
        let NodeKind::Unclear(set) = self.t.nodes[n].kind else {
            return Ok(n);
        };
        let span = self.span(n);
        let all = List::from(self.t.cands(set));
        let mut left = List::new();
        for &c in &all {
            if wanted == Wanted::Any || wanted == Wanted::Generic && self.has_own_params(c.sym)? {
                left.push(c);
            }
        }
        // The first sort of which there is something.
        let uses: &[Use] = match wanted {
            Wanted::Type => &[Use::Type],
            Wanted::Value | Wanted::Like(_) => &[Use::Value, Use::Function],
            Wanted::Called => &[Use::Function, Use::Type, Use::Value],
            Wanted::Generic | Wanted::Any => &[],
        };
        for &u in uses {
            if left.is_empty() {
                left = all
                    .iter()
                    .copied()
                    .filter(|c| self.use_of(c) == u)
                    .collect();
            }
        }
        if let (Wanted::Like(ty), false) = (wanted, self.is_one_meaning(&left)) {
            self.keep_convertible(&mut left, ty, span)?;
        }
        if left.is_empty() {
            // The usual message for something that does not fit here says what is missing.
            left.push(all[0]);
        }
        // Without arguments, a function further in hides a variable.
        let is_value = matches!(wanted, Wanted::Value | Wanted::Like(_));
        let is_hidden = is_value
            && all
                .iter()
                .any(|a| left.iter().any(|c| a.distance < c.distance));
        if is_hidden || !self.is_one_meaning(&left) {
            let meant = if is_hidden { all } else { left };
            self.report_unclear(&meant, span)?;
            return Ok(self.error_node(span));
        }
        self.entity(left, span)
    }
    /// Reports several functions with one name at a place without arguments, which cannot choose among them.
    pub(crate) fn settled(&mut self, n: NodeId) -> Res<NodeId> {
        let NodeKind::Overload(set) = self.t.nodes[n].kind else {
            return Ok(n);
        };
        let all = List::from(self.t.cands(set));
        if all.len() < 2 || self.use_of(&all[0]) != Use::Function {
            return Ok(n);
        }
        let span = self.span(n);
        self.report_unclear(&all, span)?;
        Ok(self.error_node(span))
    }
    /// Leaves out the variables that cannot be converted to a type, unless that is all of them.
    fn keep_convertible(&mut self, cands: &mut List<Cand>, ty: TermId, span: Span) -> Res<()> {
        let unused = self.t.unused.len();
        let mut fitting = List::new();
        for &c in cands.iter() {
            let n = self.aside(|fx| fx.entity(List::from([c]), span))?;
            if self.cost_of(n, ty, Site::Implicit)?.is_some() {
                fitting.push(c);
            }
        }
        self.t.unused.truncate(unused);
        if !fitting.is_empty() {
            *cands = fitting;
        }
        Ok(())
    }

    fn report_unclear(&mut self, cands: &[Cand], span: Span) -> Res<()> {
        let name = text!("{}", self.w.sym_name(cands[0].sym));
        let mut d = self.unclear_name(&name, cands.len(), span);
        let (mut paths, mut is_every, mut is_call) = (List::<Text>::new(), true, true);
        for c in cands.iter().take(LISTED) {
            let path = self.w.path_of(c.sym);
            let around = self.w.syms[c.sym].parent;
            let of = match self.w.is_open_block(around) {
                true => text!(" of '{}'", self.w.block_name(around)),
                false => Text::new(),
            };
            let what = match self.use_of(c) {
                Use::Function => self.w.signature(c.sym, c.outer)?,
                _ => text!("the {} '{path}'{of}", self.sort_of(c.sym)),
            };
            is_call &= self.use_of(c) == Use::Function;
            let at = self.w.syms[c.sym].span;
            d = d.note_code(40011, at, text!("candidate: {what}"));
            let is_inside = matches!(self.w.kind(around), Kind::Namespace | Kind::Enum)
                && !self.w.syms[around].name.is_none();
            // Two modules can have an enum with the same name, and then its name does not say which one is meant.
            is_every &= is_inside && !paths.contains(&path);
            if is_inside {
                paths.push(path);
            }
        }
        if (1..paths.len()).any(|i| paths[..i].contains(&paths[i])) {
            paths.clear();
        }
        let mut listed = Text::new();
        for (i, path) in paths.iter().enumerate() {
            listed.push_str(if i > 0 { " or '" } else { "'" });
            listed.push_str(path);
            listed.push('\'');
        }
        self.report(d.help(match (is_every, paths.is_empty()) {
            _ if is_call => {
                text!("only arguments choose one of the functions, as in '{name}(...)'")
            }
            (true, _) => text!("write {listed} to say which one is meant"),
            (_, false) => {
                text!("write {listed} if that one is meant, or give them different names")
            }
            (_, true) => Text::from("give them different names"),
        }));
        Ok(())
    }
    /// Reports the use of a variable that one block declares twice.
    pub(crate) fn report_twice(&mut self, name: Name, places: [Span; 2], span: Span) {
        let name = text!("{}", self.w.name(name));
        let mut d = self.unclear_name(&name, places.len(), span);
        for at in places {
            d = d.note_code(40011, at, text!("candidate: the variable '{name}'"));
        }
        self.report(d.help("give them different names"));
    }
    fn unclear_name(&self, name: &str, count: usize, span: Span) -> Diag {
        let at = self.token_of(span);
        let what = text!("'{name}' can mean {count} different things here");
        Diag::error(39999, at, what).token(at)
    }
    fn sort_of(&self, s: Sym) -> &'static str {
        match self.w.kind(s) {
            Kind::Struct => "struct",
            Kind::Class => "class",
            Kind::Interface => "interface",
            Kind::Enum => "enum",
            Kind::Alias | Kind::Assoc => "type",
            Kind::Case => "case",
            Kind::Field | Kind::Bits => "member",
            Kind::Property => "property",
            Kind::Module => "module",
            Kind::Namespace => "namespace",
            _ if self.w.is_constant(s) => "constant",
            _ => "variable",
        }
    }
}
