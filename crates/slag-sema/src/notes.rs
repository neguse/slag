//! What an editor wants to know about the names in a source.
//!
//! The checker finds out what every name means anyway. As long as [`World::notes`] is there, it also writes that down.
//! Nobody else reads the notes, so they must never change what the checker does.
//! A calculation that starts again writes its notes again, and whoever reads them has to expect the same one twice.

use crate::check::{Entry, Fx};
use crate::convert::Site;
use crate::tree::*;
use crate::world::*;
use slag_base::{List, Loc, Name, Range, Span, bytes_in, text};
use slag_ir::{ListId, Pass, Sym, Term, TermId};
use slag_syntax::{ArgId, Expr, ExprId, NameClass};

/// What the checker has found out about the sources that are being edited. The library is left out.
#[derive(Clone, Default, Debug)]
pub struct Notes {
    pub names: List<Note>,
    pub calls: List<Call>,
    pub choices: List<Choice>,
    /// The names of the variables that take their type from their value.
    pub inferred: List<Loc>,
    /// The names of the variables that are declared with `let`.
    pub lets: List<Loc>,
    /// Where the name starts for which somebody wants to know what else could stand there.
    pub cursor: Loc,
    pub offer: Option<Offer>,
    /// The type that the expression which is being checked is converted to.
    expected: Option<TermId>,
}

impl Notes {
    pub(crate) fn bytes(&self) -> usize {
        let Notes {
            names,
            calls,
            choices,
            inferred,
            lets,
            cursor: _,
            offer,
            expected: _,
        } = self;
        let calls = calls.bytes() + bytes_in(calls.iter().map(|c| &c.given));
        let choices = choices.bytes() + bytes_in(choices.iter().map(|c| &c.given));
        let offer = offer.as_ref().map_or(0, |o| o.items.bytes());
        names.bytes() + calls + choices + inferred.bytes() + lets.bytes() + offer
    }
}

/// What a name means at one place.
#[derive(Clone, Copy, Debug)]
pub struct Note {
    pub at: Span,
    /// The generic parameters that the terms in the note are about.
    pub cx: GenericsId,
    pub what: Meant,
}

#[derive(Clone, Copy, Debug)]
pub enum Meant {
    /// A declaration, and how many others have the same name there.
    Decl(Used, usize),
    Variable(Variable),
    /// A generic parameter, by its position.
    Param(u32),
    /// Another name, declared at this place, for a type that belongs to a local variable.
    Alias(TermId, Span),
    /// Some components of a vector, elements of a matrix or parts of a tuple.
    Part {
        of: TermId,
        ty: TermId,
    },
    /// `this`
    This(TermId),
}

/// A declaration as one place uses it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Used {
    pub sym: Sym,
    /// The arguments for the parameters that the declaration sees. Those of its own can be missing.
    pub args: ListId,
    /// The proof through which a member of an interface was found.
    pub proof: Option<TermId>,
}

impl Used {
    /// A declaration as its own scope sees it.
    pub fn plain(w: &mut World, sym: Sym) -> Res<Used> {
        let g = w.generics(sym)?;
        let args = w.terms.identity(w.generics_table[g].outer);
        Ok(Used {
            sym,
            args,
            proof: None,
        })
    }
    fn of(c: &Cand) -> Used {
        Used {
            sym: c.sym,
            args: c.outer,
            proof: c.proof,
        }
    }
}

/// A variable or parameter of a function.
#[derive(Clone, Copy, Debug)]
pub struct Variable {
    pub name: Name,
    pub ty: TermId,
    /// How it is passed. `None` for a variable.
    pub pass: Option<Pass>,
    /// It cannot be changed.
    pub is_fixed: bool,
    pub value: Option<TermId>,
    /// Its name in its declaration.
    pub at: Span,
}

/// `callee(...)` or `callee<...>`.
#[derive(Clone, Debug)]
pub struct Call {
    pub whole: Span,
    /// The bracket before the arguments.
    pub open: Loc,
    /// The name of what is called.
    pub callee: Span,
    pub cx: GenericsId,
    pub what: Callee,
    /// The arguments between the brackets.
    pub given: List<Span>,
    /// All arguments fit the best candidate, but not without a conversion.
    pub is_converted: bool,
}

#[derive(Clone, Debug)]
pub enum Callee {
    /// Functions, or in `<...>` other declarations with generic parameters, and the position of the one that fits best so far.
    Any(List<Used>, usize),
    /// A type without constructors, whose values are made of their parts.
    Parts(TermId),
    /// A value of a function type.
    Value(TermId),
}

/// The function that a call has got, or the one that comes closest.
#[derive(Clone, Debug)]
pub struct Choice {
    /// The whole call.
    pub at: Span,
    pub used: Used,
    /// The arguments, each with the position of the parameter that takes it.
    pub given: List<(Span, u32)>,
}

/// Everything that could stand at the cursor.
#[derive(Clone, Debug)]
pub struct Offer {
    pub cx: GenericsId,
    /// The names belong to what stands before the dot. Otherwise words of the language can stand there too.
    pub is_member: bool,
    /// The type that the value is converted to.
    pub wanted: Option<TermId>,
    pub items: List<Item>,
}

#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub name: Name,
    pub what: Offered,
}

#[derive(Clone, Copy, Debug)]
pub enum Offered {
    Decl(Used),
    Variable(Variable),
    Param(u32),
    /// A component or element of this type.
    Part(TermId),
    /// Another name for a type.
    Alias(TermId),
    /// A declaration of the library that nobody has read yet.
    Unread(ModuleId, NameClass),
    /// `This`, which every type with an interface has.
    This,
}

impl Fx<'_> {
    /// Whether what is being checked belongs into the notes. What is only tried does not.
    #[inline]
    pub(crate) fn notes(&self) -> bool {
        cfg!(feature = "editor")
            && self.w.notes.is_some()
            && !self.quiet
            && !self.w.units[self.unit].options.library
    }
    fn write(&mut self, at: Span, what: Meant) {
        let cx = self.cx;
        if let Some(notes) = self.w.notes.as_mut() {
            notes.names.push(Note { at, cx, what });
        }
    }
    /// The name in an expression, which can be the member at its end.
    fn name_in(&self, whole: Span) -> Span {
        self.w.sources.word_at(self.start_in(whole))
    }

    /// The name when it is the last word of an expression. The token of a type such as `a::B` is its first one, because messages stand there.
    fn name_at_end(&self, whole: Span, name: &str) -> Option<Span> {
        let before = self.w.sources.text(whole).strip_suffix(name)?;
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let start = Loc(whole.start.0 + before.len() as u32);
        let is_name = !name.is_empty() && !before.ends_with(is_word);
        is_name.then(|| Span::at(start, name.len()))
    }

    pub(crate) fn note_decl(&mut self, cands: &[Cand], span: Span) -> Res<()> {
        let cands = self.distinct(cands)?;
        if let Some(c) = cands.first() {
            let name = self.w.sym_name(c.sym);
            let at = self
                .name_at_end(span, name)
                .unwrap_or_else(|| self.name_in(span));
            self.write(at, Meant::Decl(Used::of(c), cands.len() - 1));
        }
        Ok(())
    }
    /// The candidates without what an interface asks for when the type has it. For whoever reads the program, both are the same function.
    fn distinct(&mut self, cands: &[Cand]) -> Res<List<Cand>> {
        let mut own: List<usize> = List::new();
        if cands.iter().any(|c| c.proof.is_some()) {
            for c in cands.iter().filter(|c| c.proof.is_none()) {
                own.push(self.count_of_params(c.sym)?);
            }
        }
        let mut out = List::new();
        // `init(This value)` and `init(int value)` of `int` look the same to whoever calls them.
        let mut seen: List<List<TermId>> = List::new();
        for c in cands {
            if !own.is_empty() && c.proof.is_some() && own.contains(&self.count_of_params(c.sym)?) {
                continue;
            }
            if self.w.kind(c.sym) == Kind::Ctor && !self.has_own_params(c.sym)? {
                let sig = self.w.sig(c.sym)?;
                let mut types = List::new();
                for p in self.w.sig_table[sig].params.clone().iter() {
                    types.push(self.w.fill(p.ty, c.outer)?);
                }
                if seen.contains(&types) {
                    continue;
                }
                seen.push(types);
            }
            out.push(*c);
        }
        Ok(out)
    }
    fn count_of_params(&mut self, s: Sym) -> Res<usize> {
        if !matches!(self.w.kind(s), Kind::Func | Kind::Ctor | Kind::Subscript) {
            return Ok(usize::MAX);
        }
        let sig = self.w.sig(s)?;
        Ok(self.w.sig_table[sig].params.len())
    }
    /// Notes what expressions mean that nobody needs, because something else beside them is wrong.
    pub(crate) fn note_values(&mut self, all: &[ExprId]) -> Res<()> {
        all.iter().try_for_each(|&e| self.value(e).map(|_| ()))
    }
    /// Notes the struct that an attribute makes a value of.
    pub(crate) fn note_struct(&mut self, s: Sym, at: Span) -> Res<()> {
        let u = Used::plain(self.w, s)?;
        self.write(at, Meant::Decl(u, 0));
        Ok(())
    }
    fn variable_at(&self, at: usize) -> Option<Variable> {
        self.local_at(at).map(Variable::of)
    }
    pub(crate) fn note_variable(&mut self, at: usize, span: Span) {
        match self.names[at].1 {
            Entry::Local(_) => {
                if let Some(v) = self.variable_at(at) {
                    self.write(span, Meant::Variable(v));
                }
            }
            Entry::Type(t, declared) => self.write(span, Meant::Alias(t, declared)),
            Entry::Sym(_) | Entry::Twice(_) => {}
        }
    }
    pub(crate) fn note_declared(&mut self, l: LocalId) {
        let v = Variable::of(&self.t.locals[l]);
        if !v.name.is_none() && !v.at.is_unknown() {
            self.write(v.at, Meant::Variable(v));
        }
    }
    /// Notes how a variable was declared, which its uses show too.
    pub(crate) fn note_form(&mut self, at: Span, is_let: bool, is_inferred: bool) {
        if let Some(notes) = self.w.notes.as_mut() {
            if is_let {
                notes.lets.push(at.start);
            }
            if is_inferred {
                notes.inferred.push(at.start);
            }
        }
    }
    /// Notes a name that stands for a generic parameter.
    pub(crate) fn note_param(&mut self, n: NodeId, span: Span) {
        let (NodeKind::Type(t) | NodeKind::Const(t)) = self.t.nodes[n].kind else {
            return;
        };
        if let Term::Param(i) = self.w.terms.get(t) {
            self.write(span, Meant::Param(i));
        }
    }
    /// Notes `This`, which means the type around it.
    pub(crate) fn note_type(&mut self, t: TermId, span: Span) {
        let what = match self.w.terms.get(t) {
            Term::Param(i) => Meant::Param(i),
            Term::Ref { sym, args } => Meant::Decl(
                Used {
                    sym,
                    args,
                    proof: None,
                },
                0,
            ),
            _ => return,
        };
        self.write(span, what);
    }
    pub(crate) fn note_part(&mut self, base: NodeId, n: NodeId, span: Span) {
        if self.is_error(n) {
            return;
        }
        let (of, ty) = (self.ty(base), self.ty(n));
        let at = self.name_in(span);
        self.write(at, Meant::Part { of, ty });
    }
    pub(crate) fn note_this(&mut self, n: NodeId, span: Span) {
        let ty = self.ty(n);
        self.write(span, Meant::This(ty));
    }
    /// Notes which function takes the arguments, or comes closest to it. `declared` has the parameter for each of them.
    pub(crate) fn note_choice(
        &mut self,
        c: &Cand,
        args: ListId,
        declared: &[usize],
        given: &[NodeId],
        at: Span,
    ) {
        let given = given.iter().zip(declared);
        let given = given.map(|(&n, &p)| (self.span(n), p as u32)).collect();
        let used = Used {
            args,
            ..Used::of(c)
        };
        if let Some(notes) = self.w.notes.as_mut() {
            notes.choices.push(Choice { at, used, given });
        }
    }

    // Calls.

    fn callee_name(&self, mut e: ExprId) -> Span {
        while let Expr::Generic { base, .. } | Expr::Paren(base) = self.ast.exprs[e] {
            e = base;
        }
        self.w.sources.word_at(self.ast.expr_tokens[e].start)
    }
    fn write_call(
        &mut self,
        name: ExprId,
        open: Loc,
        whole: Span,
        what: Callee,
        given: List<Span>,
        is_converted: bool,
    ) {
        let (callee, cx) = (self.callee_name(name), self.cx);
        if let Some(notes) = self.w.notes.as_mut() {
            notes.calls.push(Call {
                whole,
                open,
                callee,
                cx,
                what,
                given,
                is_converted,
            });
        }
    }
    /// Notes what a call can mean. The arguments may be wrong or incomplete, because an editor asks while they are being written.
    pub(crate) fn note_call(
        &mut self,
        func: ExprId,
        f: NodeId,
        given: &[NodeId],
        whole: Span,
    ) -> Res<()> {
        let node = self.t.nodes[f];
        let ctor = self.w.attrs.ctor;
        let mut is_converted = false;
        let what = match node.kind {
            NodeKind::Error => return Ok(()),
            NodeKind::Type(t) if t.is_error() => return Ok(()),
            NodeKind::Type(t) => {
                let t = self.w.as_value_type(t);
                let any = self.is_abstract(t);
                let mut cands = self.members(t, None, ctor)?;
                cands.retain(|c| any || c.proof.is_none());
                match cands.is_empty() {
                    true => Callee::Parts(t),
                    false => self.ranked(&cands, given, &mut is_converted)?,
                }
            }
            NodeKind::Overload(set) => {
                let cands = List::from(self.t.cands(set));
                match self.w.kind(cands[0].sym).is_type() {
                    true => {
                        let t = self.w.self_ref(cands[0].sym)?;
                        let ctors = List::from(self.w.named_in(cands[0].sym, ctor));
                        let ctors = ctors.iter().map(|&sym| Used {
                            sym,
                            args: cands[0].outer,
                            proof: None,
                        });
                        match ctors.len() {
                            0 => Callee::Parts(t),
                            _ => Callee::Any(ctors.collect(), 0),
                        }
                    }
                    false => self.ranked(&cands, given, &mut is_converted)?,
                }
            }
            NodeKind::Scope(_) => return Ok(()),
            _ if self.w.is_function(node.ty) => Callee::Value(node.ty),
            _ => {
                let base = self.auto_deref(f)?;
                let base = self.open(base);
                let ty = self.ty(base);
                let cands = self.members(ty, Some(base), self.w.attrs.call)?;
                if cands.is_empty() {
                    return Ok(());
                }
                self.ranked(&cands, given, &mut is_converted)?
            }
        };
        let given = given.iter().map(|&n| self.span(n)).collect();
        let open = self.start_in(whole);
        self.write_call(func, open, whole, what, given, is_converted);
        Ok(())
    }
    /// The candidates, and which of them the arguments so far fit best.
    fn ranked(&mut self, cands: &[Cand], given: &[NodeId], is_converted: &mut bool) -> Res<Callee> {
        let cands = self.distinct(cands)?;
        let mut best = (0, (usize::MAX, 0, 0, 0));
        for (i, c) in cands.iter().enumerate() {
            let sig = self.w.sig(c.sym)?;
            let params = self.w.sig_table[sig].params.clone();
            let own = self.has_own_params(c.sym)?;
            let is_open = params.iter().any(|p| self.w.terms.is_pack_type(p.ty));
            let most = if is_open { usize::MAX } else { params.len() };
            let (mut fitting, mut cost) = (0, 0u32);
            for (&n, p) in given.iter().zip(params.iter()) {
                if self.is_error(n) || own {
                    continue;
                }
                let ty = self.w.fill(p.ty, c.outer)?;
                if let Some(c) = self.cost_of(n, ty, Site::Argument)? {
                    fitting += 1;
                    cost = cost.saturating_add(c);
                }
            }
            let excess = given.len().saturating_sub(most);
            // An argument that is not written yet can be followed by others.
            let left = match given.iter().any(|&n| self.is_error(n)) {
                true => 0,
                false => params.len().saturating_sub(given.len()),
            };
            // Fewer is better in all of these.
            let rank = (excess, given.len() - fitting, left, cost);
            if rank < best.1 {
                best = (i, rank);
            }
        }
        let (index, (excess, unfit, _, cost)) = best;
        *is_converted = excess == 0 && unfit == 0 && cost > 0;
        let cands = cands.iter().map(Used::of).collect();
        Ok(Callee::Any(cands, index))
    }
    /// Notes what the arguments in `<...>` can be for.
    pub(crate) fn note_generic(
        &mut self,
        base: ExprId,
        b: NodeId,
        args: Range<ArgId>,
        whole: Span,
    ) -> Res<()> {
        let NodeKind::Overload(set) = self.t.nodes[b].kind else {
            return Ok(());
        };
        let cands = List::from(self.t.cands(set));
        let cands = self.distinct(&cands)?;
        let cands = cands.iter().map(Used::of).collect();
        let given = self.ast.args(args).iter();
        let given = given.map(|&a| self.ast.expr_spans[a]).collect();
        // Messages point to the name, so nothing says where the bracket behind it is.
        let open = self.ast.expr_spans[base].end;
        self.write_call(base, open, whole, Callee::Any(cands, 0), given, false);
        Ok(())
    }

    // What could stand at the cursor.

    fn is_cursor(&self, at: Loc) -> bool {
        let notes = self.w.notes.as_ref();
        notes.is_some_and(|n| !n.cursor.is_unknown() && n.cursor == at)
    }
    fn write_offer(&mut self, is_member: bool, items: List<Item>) {
        let cx = self.cx;
        if let Some(notes) = self.w.notes.as_mut() {
            notes.offer = Some(Offer {
                cx,
                is_member,
                wanted: notes.expected,
                items,
            });
        }
    }
    /// Notes everything that has a name at the cursor, if this is the name there.
    pub(crate) fn offer_names(&mut self, span: Span) -> Res<()> {
        if !self.is_cursor(span.start) {
            return Ok(());
        }
        let items = self.visible_names()?;
        self.write_offer(false, items);
        Ok(())
    }
    /// Remembers what the next expression is converted to. Gives what was known before, for afterwards.
    #[inline]
    pub(crate) fn expect(&mut self, ty: Option<TermId>) -> Option<TermId> {
        if !cfg!(feature = "editor") {
            return None;
        }
        let notes = self.w.notes.as_mut()?;
        core::mem::replace(&mut notes.expected, ty)
    }
    /// Everything that has a name here, from the inside outwards. The outer ones include what the inner ones hide.
    fn visible_names(&mut self) -> Res<List<Item>> {
        let mut out = List::new();
        for at in (0..self.names.len()).rev() {
            let name = self.names[at].0;
            let what = match self.names[at].1 {
                Entry::Local(_) => self.variable_at(at).map(Offered::Variable),
                Entry::Sym(sym) => Some(self.offered(sym)?),
                Entry::Type(t, _) => Some(Offered::Alias(t)),
                Entry::Twice(_) => None,
            };
            out.extend(what.map(|what| Item { name, what }));
        }
        let mut s = self.scope;
        while !s.is_none() {
            if self.w.has(s, flag::HAS_GENERICS) && self.w.kind(s) != Kind::Base {
                let g = self.w.generics(s)?;
                let g = &self.w.generics_table[g];
                let own = (g.outer..).zip(g.params.iter().skip(g.outer as usize));
                let own = own.take(g.own as usize);
                out.extend(own.map(|(i, p)| Item {
                    name: p.name,
                    what: Offered::Param(i),
                }));
            }
            if self.w.kind(s).has_members() && s != self.scope {
                let ty = self.w.this_type(s)?;
                self.add_members(ty, self.this.is_some(), &mut out)?;
            } else {
                self.add_declared(s, &mut out)?;
            }
            s = self.w.syms[s].parent;
        }
        for m in self.w.libraries(self.w.units[self.unit].module) {
            self.w.add_unread(m, &mut out)?;
        }
        Ok(out)
    }
    fn offered(&mut self, sym: Sym) -> Res<Offered> {
        Used::plain(self.w, sym).map(Offered::Decl)
    }
    fn add_declared(&mut self, s: Sym, out: &mut List<Item>) -> Res<()> {
        let mut scopes = List::from([s]);
        scopes.extend(self.w.opened_through(s)?);
        scopes.extend(self.w.continued(s));
        for s in scopes {
            let module = self.w.module_of(s);
            if self.w.kind(s) == Kind::Module && self.w.modules[module].image.is_some() {
                self.w.add_unread(module, out)?;
                continue;
            }
            for sym in List::from(self.w.children_of(s)) {
                if self.w.is_offered(sym) && self.w.is_visible(sym, self.scope, self.unit)? {
                    let (name, what) = (self.w.syms[sym].name, self.offered(sym)?);
                    out.push(Item { name, what });
                }
                // The members of a buffer without a variable are visible around it.
                if self.w.is_open_block(sym) {
                    let ty = self.w.self_ref(sym)?;
                    self.add_members(ty, true, out)?;
                }
            }
        }
        Ok(())
    }
    /// Adds what a type has. Without a value before the dot, its fields mean nothing.
    fn add_members(&mut self, ty: TermId, has_value: bool, out: &mut List<Item>) -> Res<()> {
        let facets = self.w.facets(self.cx, ty)?;
        for f in facets.iter() {
            for sym in List::from(self.w.children_of(f.scope)) {
                let needs_value =
                    matches!(self.w.kind(sym), Kind::Field | Kind::Bits | Kind::Property)
                        && !self.w.has(sym, flag::STATIC);
                if !self.w.is_offered(sym)
                    || needs_value && !has_value
                    || !self.w.is_visible(sym, self.scope, self.unit)?
                {
                    continue;
                }
                out.push(Item {
                    name: self.w.syms[sym].name,
                    what: Offered::Decl(Used {
                        sym,
                        args: f.args,
                        proof: f.proof,
                    }),
                });
            }
        }
        if facets
            .iter()
            .any(|f| self.w.kind(f.scope) == Kind::Interface)
        {
            out.push(Item {
                name: self.w.attrs.this_type,
                what: Offered::This,
            });
        }
        Ok(())
    }
    /// Notes what can stand after the dot, if the name there is the one at the cursor.
    pub(crate) fn offer_members(&mut self, base: NodeId, span: Span) -> Res<()> {
        if !self.is_cursor(self.start_in(span)) {
            return Ok(());
        }
        let mut out = List::new();
        if let Some(scopes) = self.scopes_of(base) {
            for s in scopes {
                self.add_declared(s, &mut out)?;
            }
        } else if matches!(
            self.t.nodes[base].kind,
            NodeKind::Type(_) | NodeKind::Overload(_)
        ) {
            let ty = self.aside(|fx| fx.as_type(base))?;
            if !ty.is_error() {
                self.add_members(ty, false, &mut out)?;
            }
        } else if !self.is_error(base) {
            let base = self.auto_deref(base)?;
            let base = self.open(base);
            let ty = match self.w.terms.get(self.ty(base)) {
                Term::Norm { ty, .. } => ty,
                _ => self.ty(base),
            };
            self.add_parts(ty, &mut out);
            self.add_members(ty, true, &mut out)?;
        }
        self.write_offer(true, out);
        Ok(())
    }
    /// The components of a vector, the elements of a matrix and the parts of a tuple.
    fn add_parts(&mut self, ty: TermId, out: &mut List<Item>) {
        let mut add = |w: &mut World, name: &str, ty: TermId| {
            let name = w.names.add(name);
            let what = Offered::Part(ty);
            out.push(Item { name, what });
        };
        if let Some(pack) = self.w.tuple_pack(ty) {
            for (i, t) in self.w.terms.entries(pack).into_iter().enumerate() {
                if self.w.terms.is_pack_type(t) {
                    break;
                }
                add(self.w, &text!("_{i}"), t);
            }
        } else if let Some([elem, rows, cols, _]) = self.w.as_matrix(ty) {
            let count = |t: TermId| self.w.terms.as_int(t).unwrap_or(1);
            let (rows, cols) = (count(rows), count(cols));
            for r in 0..rows {
                for c in 0..cols {
                    add(self.w, &text!("_m{r}{c}"), elem);
                    add(self.w, &text!("_{}{}", r + 1, c + 1), elem);
                }
            }
        } else if let Some((elem, n)) = self.w.as_vector(ty) {
            let n = self.w.terms.as_int(n).unwrap_or(1).clamp(0, 4) as usize;
            for set in ["xyzw", "rgba"] {
                for i in 0..n {
                    add(self.w, &set[i..i + 1], elem);
                }
            }
        } else if ty.as_scalar().is_some() {
            add(self.w, "x", ty);
        }
    }
}

impl Variable {
    fn of(l: &Local) -> Variable {
        Variable {
            name: l.name,
            ty: l.ty,
            pass: l.pass,
            is_fixed: l.place == Place::Fixed,
            value: l.value,
            at: l.span,
        }
    }
}

impl World {
    /// Whether an editor offers a declaration by its name.
    fn is_offered(&self, s: Sym) -> bool {
        let kind = self.kind(s);
        let has_no_name = matches!(
            kind,
            Kind::Base
                | Kind::Constraint
                | Kind::Other
                | Kind::Ctor
                | Kind::Subscript
                | Kind::Extension
        );
        !has_no_name
            && !kind.is_accessor()
            && !self.is_made(s)
            && !self.is_open_block(s)
            && is_word(self.sym_name(s))
    }
    /// Adds the names of a module of the library, of which most have not been read.
    fn add_unread(&mut self, m: ModuleId, out: &mut List<Item>) -> Res<()> {
        let root = self.modules[m].root;
        for name in self.names_in(root) {
            if is_word(self.name(name))
                && let Some(class) = self.class_in_image(root, name)
            {
                let what = Offered::Unread(m, class);
                out.push(Item { name, what });
            }
        }
        // The image has no entry for a property, because it is read together with the module.
        for sym in List::from(self.children_of(root)) {
            if self.kind(sym) == Kind::Property && self.is_offered(sym) {
                let name = self.syms[sym].name;
                let what = Offered::Decl(Used::plain(self, sym)?);
                out.push(Item { name, what });
            }
        }
        Ok(())
    }
    /// The functions that the interfaces of a type ask for.
    pub fn requirements(&mut self, cx: GenericsId, ty: TermId) -> Res<List<Used>> {
        let mut out = List::new();
        for f in self.facets(cx, ty)?.iter() {
            if self.kind(f.scope) != Kind::Interface || self.is_library(f.scope) {
                continue;
            }
            for sym in List::from(self.children_of(f.scope)) {
                if self.kind(sym) == Kind::Func && !self.is_made(sym) {
                    out.push(Used {
                        sym,
                        args: f.args,
                        proof: f.proof,
                    });
                }
            }
        }
        Ok(out)
    }
    /// Everything that has a name at the end of a declaration, for a place that no expression belongs to.
    pub fn names_inside(&mut self, s: Sym) -> Res<Offer> {
        let unit = self.syms[s].unit;
        let mut fx = match self.kind(s) {
            Kind::Module | Kind::Namespace => Fx::for_scope(self, unit, s),
            _ => Fx::for_decl(self, s)?,
        };
        let items = fx.visible_names()?;
        Ok(Offer {
            cx: fx.cx,
            is_member: false,
            wanted: None,
            items,
        })
    }
}

/// Whether a program can write the name. Those of operators and of what the compiler makes are no words.
fn is_word(name: &str) -> bool {
    let mut letters = name.chars();
    letters
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_')
        && letters.all(|c| c.is_alphanumeric() || c == '_')
}
