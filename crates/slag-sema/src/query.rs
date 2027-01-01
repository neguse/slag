//! Questions about one declaration: its generic parameters, its type, its signature.

use crate::check::Fx;
use crate::defaults::Says;
use crate::shared::{is_shared, shared_pass};
use crate::tree::Cand;
use crate::world::*;
use slag_base::{Diag, List, Map, Name, Severity, Span, Stop, text};
use slag_ir::{ListId, Pass, Scalar, Sym, Term, TermId, Terms};
use slag_syntax::{
    Ast, BinaryOp, Decl, DeclId, DeclKind, Expr, ExprId, ModKind, Modifier, WhereKind, Word,
};

/// How deep questions may be nested. Every level takes a few kilobytes of the stack, and the stacks of threads on phones are small.
const MAX_DEPTH: u32 = 96;
/// The same where nothing is unfinished around a question.
///
/// Constraints that need each other are read together, and what is known of them while they are being read gets lost when one of them has to wait.
/// So the ones around them wait, as long as there is still room for the whole group.
const MAX_DEPTH_AT_REST: u32 = 48;

/// How a parameter with these modifiers takes its argument.
pub(crate) fn pass_of(mods: &[Modifier]) -> Pass {
    let has = |w: Word| mods.iter().any(|m| m.kind == ModKind::Word(w));
    if let Some(pass) = shared_pass(mods) {
        pass
    } else if has(Word::InOut) || has(Word::In) && has(Word::Out) {
        Pass::InOut
    // Nobody can see whether an `out` parameter is the variable of the caller or is copied to it at the end.
    } else if has(Word::Out) || has(Word::RefWriteOnly) {
        Pass::Out
    } else if has(Word::ConstRef)
        || has(Word::Borrow)
        || has(Word::RefReadOnly)
        || has(Word::Ref) && has(Word::Const)
    {
        Pass::ConstRef
    } else if has(Word::Ref) {
        Pass::Ref
    } else {
        Pass::In
    }
}

/// Says that a pack at this place has more elements than [`Terms::MAX_PACK`].
pub fn too_long(at: Span) -> Diag {
    let most = Terms::MAX_PACK;
    Diag::unsupported(
        at,
        text!("a pack with more than {most} elements"),
        "use an array and a loop",
    )
}

impl World {
    /// Calculates a fact once. A question that leads back to itself gets the answer of `cycle`.
    pub(crate) fn once<V: Copy>(
        &mut self,
        table: fn(&mut World) -> &mut Map<Sym, Fact<V>>,
        ask: Ask,
        cycle: impl FnOnce(&mut World) -> V,
        make: impl FnOnce(&mut World) -> Res<V>,
    ) -> Res<V> {
        let key = ask.about();
        match table(self).get(&key) {
            Some(&Fact::Done(v)) => return Ok(v),
            Some(Fact::Busy) => {
                self.leave_circle(ask)?;
                self.cycle_error(ask);
                return Ok(cycle(self));
            }
            _ => {}
        }
        if self.is_too_deep() {
            return self.wait_for(ask);
        }
        table(self).insert(key, Fact::Busy);
        let r = self.answering(ask, |w| {
            w.fact(|w| {
                let r = make(w);
                // Whoever asked about something of the library has a place that the user can change.
                if !w.has(key, flag::LIBRARY) {
                    w.check_height(w.syms[key].span);
                }
                r
            })
        });
        table(self).insert(key, r.map_or(Fact::Open, Fact::Done));
        self.check(|| 0)?;
        r
    }
    /// Runs the calculation behind a question.
    pub(crate) fn answering<T>(
        &mut self,
        ask: Ask,
        make: impl FnOnce(&mut World) -> Res<T>,
    ) -> Res<T> {
        self.meter.work(4);
        self.depth += 1;
        self.asked.push(ask);
        let r = make(self);
        self.asked.pop();
        self.depth -= 1;
        if matches!(r, Err(Stop::Deep)) {
            self.stopped.push(ask);
        }
        r
    }
    /// Whether one more question could be too much for the stack.
    pub(crate) fn is_too_deep(&self) -> bool {
        self.depth > MAX_DEPTH || self.depth > MAX_DEPTH_AT_REST && self.is_at_rest()
    }
    /// Stops everything that led to a question until that has been answered.
    pub(crate) fn wait_for<T>(&mut self, ask: Ask) -> Res<T> {
        self.waiting = Some((ask, !self.is_at_rest()));
        Err(Stop::Deep)
    }
    /// Answers a question for those that wait for it.
    pub(crate) fn answer_first(&mut self, ask: Ask) -> Res<()> {
        match ask {
            Ask::Type(s) => self.type_of(s).map(|_| ()),
            Ask::Value(s) => self.written_value(s).map(|_| ()),
            Ask::Elements(s) => self.elements_of(s).map(|_| ()),
            Ask::Sig(s) => self.sig(s).map(|_| ()),
            Ask::Meaning(s) => self.meaning(s).map(|_| ()),
            Ask::Claim(s) => self.claim(s).map(|_| ()),
        }
    }
    /// Runs a calculation whose answer the caller stores for a declaration. It has to hold for every program, so nothing in it looks at a single one.
    pub fn fact<T>(&mut self, make: impl FnOnce(&mut World) -> Res<T>) -> Res<T> {
        self.seen_as(false, |w| w.remember(make))
    }
    /// Runs a calculation whose answer the world stores itself.
    pub(crate) fn remember<T>(&mut self, make: impl FnOnce(&mut World) -> Res<T>) -> Res<T> {
        let errors = self.settled.errors();
        let r = self.settle(make);
        self.has_told |= self.settled.errors() > errors;
        r
    }
    /// What is found from now on belongs to a request. The mistakes of the modules are there for all of them.
    pub fn start_requests(&mut self) {
        self.has_told = false;
        self.disputed_in_modules = self.disputed.len();
    }
    /// Forgets what the last request has heard, because nobody has said it to the next one.
    pub fn forget_request(&mut self) {
        let own = self.disputed.iter().take(self.disputed_in_modules);
        self.disputed = own.copied().collect();
    }
    /// Whether an error has been reported for a request that nobody will report again, because an answer that lacks something is stored.
    pub fn has_told(&self) -> bool {
        self.has_told
    }
    /// Runs a calculation whose answer the caller stores, and stores what it reports in the same way.
    ///
    /// A calculation that has to start again forgets its messages, because it will make them again.
    /// Those of the answers that it has stored on its way stay, because nobody will ask for these a second time.
    pub fn settle<T>(&mut self, make: impl FnOnce(&mut World) -> Res<T>) -> Res<T> {
        let outer = core::mem::take(&mut self.diags);
        let r = make(self);
        let mut found = core::mem::replace(&mut self.diags, outer);
        if r.is_ok() {
            self.settled.append(&mut found);
        }
        r
    }
    /// Reports something that the caller remembers as reported, and would not report when a calculation starts again.
    pub fn report_once(&mut self, d: Diag) {
        self.has_told |= d.severity == Severity::Error;
        self.settled.push(d);
    }
    /// Reports that a type or value at this place has become too large. An error has taken its place.
    pub(crate) fn check_height(&mut self, at: Span) {
        if self.terms.take_too_high() {
            let most = Terms::MAX_HEIGHT;
            let d = Diag::error(39997, at, "the type here is nested too deeply")
                .help(text!("types may lie in each other {most} levels deep"));
            self.diags.push(d);
        }
        if self.terms.take_too_long() {
            self.diags.push(too_long(at));
        }
    }
    /// All messages of finished calculations since the last call.
    pub fn take_settled(&mut self) -> slag_base::Diags {
        core::mem::take(&mut self.settled)
    }
    /// Runs a calculation. What is nested too deeply in it is answered first, and then it starts again.
    ///
    /// The questions that wait stay marked as being answered, so that one that leads back to itself is noticed however long the way is.
    pub fn run<T>(&mut self, mut f: impl FnMut(&mut World) -> Res<T>) -> Res<T> {
        let outside = (self.asked.len(), self.is_left_open);
        // Each question here waits for the next one. With it stands how many questions led to it, and whether something around it was unfinished.
        let mut waiting: List<(Ask, usize, bool)> = List::new();
        loop {
            let next = waiting.last().copied();
            let (count, is_left_open) = next.map_or(outside, |(_, count, inside)| (count, inside));
            self.start_again(count);
            self.is_left_open = is_left_open;
            let r = match next {
                Some((ask, ..)) => {
                    let depth = core::mem::replace(&mut self.depth, 0);
                    let r = self.answer_first(ask);
                    self.depth = depth;
                    r.map(|()| None)
                }
                None => self.settle(&mut f).map(Some),
            };
            match (r, self.waiting.take()) {
                (Ok(Some(found)), _) => return Ok(found),
                (Ok(None), _) => _ = waiting.pop(),
                (Err(Stop::Deep), Some((ask, is_inside))) => {
                    for ask in core::mem::take(&mut self.stopped).into_iter().rev() {
                        self.mark(ask, true);
                        self.asked.push(ask);
                    }
                    waiting.push((ask, self.asked.len(), is_inside));
                }
                (Err(stop), _) => {
                    self.start_again(outside.0);
                    self.is_left_open = outside.1;
                    return Err(stop);
                }
            }
        }
    }
    /// Lets the questions behind the first ones, which have stopped, be asked again.
    fn start_again(&mut self, count: usize) {
        while self.asked.len() > count {
            if let Some(ask) = self.asked.pop() {
                self.mark(ask, false);
            }
        }
    }
    /// Says of a question without an answer whether it is being answered.
    fn mark(&mut self, ask: Ask, is_busy: bool) {
        fn set<V>(facts: &mut Map<Sym, Fact<V>>, s: Sym, is_busy: bool) {
            facts.insert(s, if is_busy { Fact::Busy } else { Fact::Open });
        }
        match ask {
            Ask::Type(s) => set(&mut self.types, s, is_busy),
            Ask::Value(s) => set(&mut self.values, s, is_busy),
            Ask::Elements(s) => set(&mut self.elements, s, is_busy),
            Ask::Sig(s) => set(&mut self.sigs, s, is_busy),
            Ask::Meaning(s) => set(&mut self.links.meanings, s, is_busy),
            Ask::Claim(s) => set(&mut self.claims, s, is_busy),
        }
    }
    /// Whether a variable is declared without a type.
    pub(crate) fn takes_type_from_value(&self, s: Sym) -> bool {
        let d = &self.syms[s];
        matches!(d.kind, Kind::Global | Kind::Field) && self.units[d.unit].ast.is_inferred(d.decl)
    }
    pub fn decl(&self, s: Sym) -> Decl {
        let d = &self.syms[s];
        self.units[d.unit].ast.decls[d.decl]
    }

    // Generic parameters.

    /// The parameters that a declaration sees, its own included.
    pub fn generics(&mut self, s: Sym) -> Res<GenericsId> {
        if let Some(&Some(g)) = self.generics.get(&s) {
            return Ok(g);
        }
        let data = self.syms[s];
        if s.is_none() || matches!(data.kind, Kind::Module | Kind::Namespace) {
            return Ok(self.root_generics(s));
        }
        let outer = self.inner_generics(data.parent)?;
        let ast = self.ast_of(s);
        let decl = ast.decls[data.decl];
        // The conditions after an associated type are those of the interface.
        let plain = matches!(data.kind, Kind::Base | Kind::Constraint | Kind::Assoc)
            || data.flags & flag::MADE != 0
            || decl.generics.is_empty()
                && decl.wheres.is_empty()
                && self.open_arrays(s, &ast)?.is_empty()
                && self.function_params(s, &ast)?.is_empty();
        if plain {
            self.generics.insert(s, Some(outer));
            return Ok(outer);
        }
        let r = self.fact(|w| w.read_generics(s, outer, &ast));
        if r.is_err() {
            self.generics.insert(s, None);
        }
        r
    }
    /// The parameters of a function that are arrays without a length, such as `int a[]`.
    ///
    /// They have to be found before any type can be read, because their lengths are among the parameters that types refer to.
    fn open_arrays(&mut self, s: Sym, ast: &Ast) -> Res<List<DeclId>> {
        let mut out = List::new();
        let data = self.syms[s];
        if !matches!(data.kind, Kind::Func | Kind::Ctor) {
            return Ok(out);
        }
        let decl = ast.decls[data.decl];
        for &p in ast.members(decl.params) {
            let is_open = match ast.decls[p].ty.map(|e| ast.exprs[e]) {
                Some(Expr::Index { args, .. }) => args.is_empty(),
                Some(_) => match self.alias_type(s, ast, ast.decls[p].ty)? {
                    Some(t) => self.is_unsized_array(t),
                    None => false,
                },
                None => false,
            };
            if is_open {
                out.push(p);
            }
        }
        Ok(out)
    }
    /// The type behind another name for a type, as in `Name`, `Name<int>` or `Space.Name`, before it gets its arguments.
    ///
    /// The parameters of the function `s` are still being read, so this can only follow names.
    pub(crate) fn alias_type(
        &mut self,
        s: Sym,
        ast: &Ast,
        ty: Option<ExprId>,
    ) -> Res<Option<TermId>> {
        let data = self.syms[s];
        // The library writes such types themselves.
        if data.flags & flag::LIBRARY != 0 {
            return Ok(None);
        }
        let mut at = ty;
        let mut path: List<Name> = List::new();
        while let Some(e) = at {
            at = match ast.exprs[e] {
                Expr::Generic { base, .. } if path.is_empty() => Some(base),
                Expr::Member { base, name, .. } => {
                    path.push(name);
                    Some(base)
                }
                Expr::Name(n) => {
                    path.push(n);
                    None
                }
                _ => return Ok(None),
            };
        }
        let Some(first) = path.pop() else {
            return Ok(None);
        };
        let own = ast.members(ast.decls[data.decl].generics);
        if own.iter().any(|&g| ast.decls[g].name == first) {
            return Ok(None);
        }
        let mut found: List<Cand> = List::new();
        let mut scope = data.parent;
        while found.is_empty() && !scope.is_none() {
            Fx::for_scope(self, data.unit, scope).named(scope, first, ListId::EMPTY, &mut found)?;
            if self.kind(scope) == Kind::Extension {
                let extended = self.type_of(scope)?;
                if let Some((of, _)) = self.head_read(extended) {
                    Fx::for_scope(self, data.unit, of).named(
                        of,
                        first,
                        ListId::EMPTY,
                        &mut found,
                    )?;
                }
            }
            scope = self.syms[scope].parent;
        }
        while let Some(name) = path.pop() {
            for c in core::mem::take(&mut found) {
                Fx::for_scope(self, data.unit, c.sym).named(
                    c.sym,
                    name,
                    ListId::EMPTY,
                    &mut found,
                )?;
            }
        }
        match found.first() {
            Some(c) if self.kind(c.sym) == Kind::Alias => self.type_of(c.sym).map(Some),
            _ => Ok(None),
        }
    }
    fn read_generics(&mut self, s: Sym, outer: GenericsId, ast: &Ast) -> Res<GenericsId> {
        let decl = ast.decls[self.syms[s].decl];
        let mut g = self.generics_table[outer].clone();
        let start = g.params.len() as u32;
        g.outer = start;
        for &p in ast.members(decl.generics) {
            let d = &ast.decls[p];
            let kind = match d.kind {
                DeclKind::TypeParam => ParamKind::Type,
                DeclKind::ValueParam => ParamKind::Value,
                DeclKind::TypePackParam => ParamKind::TypePack,
                DeclKind::ValuePackParam => ParamKind::ValuePack,
                _ => continue,
            };
            let after_pack = g.params[start as usize..].iter().any(|p| p.kind.is_pack());
            if after_pack && !kind.is_pack() {
                let name = text!("{}", self.name(d.name));
                self.diags.push(
                    slag_base::Diag::error(
                        30522,
                        d.name_span,
                        text!("the generic parameter '{name}' stands behind a pack, which takes all arguments that are left"),
                    )
                    .help("write it before the pack"),
                );
            }
            g.params.push(GenericParam {
                kind,
                name: d.name,
                subject: TermId::ERROR,
                ty: TermId::TYPE,
                default: None,
                span: d.name_span,
                is_unread: false,
            });
        }
        g.own = g.params.len() as u32 - start;
        for p in self.open_arrays(s, ast)? {
            g.params.push(GenericParam {
                kind: ParamKind::Length,
                name: Name::NONE,
                subject: TermId::ERROR,
                ty: TermId::scalar(Scalar::I32),
                // An array of resources may have no end.
                default: Some(TermId::UNSIZED),
                span: ast.decls[p].name_span,
                is_unread: false,
            });
        }
        for p in self.function_params(s, ast)? {
            g.params.push(GenericParam {
                kind: ParamKind::Func,
                name: Name::NONE,
                subject: TermId::ERROR,
                ty: TermId::VOID,
                // The call puts the function in this place when it is known.
                default: Some(TermId::VOID),
                span: ast.decls[p].name_span,
                is_unread: false,
            });
        }
        // The number of proofs has to be known before the first constraint is read, because a constraint may name the declaration itself.
        // A value stands here for the expression that has to be read later.
        let mut todo: List<crate::order::Constraint> = List::new();
        let mut sizes = List::new();
        let proof = |g: &mut Generics, kind, subject, span| {
            g.params.push(GenericParam {
                kind,
                name: Name::NONE,
                subject,
                ty: TermId::ERROR,
                default: None,
                span,
                is_unread: true,
            });
            g.params.len() - 1
        };
        for (i, &p) in ast.members(decl.generics).iter().enumerate() {
            let subject = self.terms.param(start + i as u32);
            for &b in ast.args(ast.decls[p].bases) {
                for b in conjuncts(ast, b) {
                    let kind = ParamKind::Conforms { optional: false };
                    let at = proof(&mut g, kind, subject, ast.expr_spans[b]);
                    todo.push((at, b, None));
                }
            }
        }
        for w in ast.wheres.slice(decl.wheres) {
            let optional = w.optional;
            let kind = match w.kind {
                WhereKind::Conforms => ParamKind::Conforms { optional },
                WhereKind::Equal => ParamKind::Equal { optional },
                WhereKind::Convert => ParamKind::Convert { implicit: false },
                WhereKind::ConvertImplicit => ParamKind::Convert { implicit: true },
                WhereKind::NonEmpty | WhereKind::SameCount => {
                    let kind = match w.kind {
                        WhereKind::NonEmpty => ParamKind::NonEmpty,
                        _ => ParamKind::Count,
                    };
                    let right = ast.args(w.right).first().copied();
                    // Without a number it has been reported.
                    if kind == ParamKind::NonEmpty || right.is_some() {
                        let at = proof(&mut g, kind, TermId::ERROR, w.token);
                        sizes.push((at, *w, right.unwrap_or(w.left)));
                    }
                    continue;
                }
                WhereKind::HasDiffInfo => {
                    let at = proof(&mut g, ParamKind::Derivable, TermId::ERROR, w.span);
                    todo.push((at, w.left, Some(w.left)));
                    continue;
                }
            };
            for &r in ast.args(w.right) {
                for r in conjuncts(ast, r) {
                    let at = proof(&mut g, kind, TermId::ERROR, w.token);
                    todo.push((at, r, Some(w.left)));
                }
            }
        }
        crate::order::put_in_order(ast, &mut todo);
        let id = self.generics_table.push(g);
        self.generics.insert(s, Some(id));
        self.filling.push(s);
        let mut r = self.fill_generics(s, id, start, &todo);
        for (at, w, right) in sizes {
            if r.is_ok() {
                r = self.read_size_constraint(s, id, at, w, right);
                self.generics_table[id].params[at].is_unread = false;
            }
        }
        self.filling.pop();
        self.news += 1;
        self.end_drafts();
        r.map(|()| id)
    }
    fn fill_generics(
        &mut self,
        s: Sym,
        id: GenericsId,
        start: u32,
        proofs: &[crate::order::Constraint],
    ) -> Res<()> {
        let ast = self.ast_of(s);
        let decl = ast.decls[self.syms[s].decl];
        for (i, &p) in ast.members(decl.generics).iter().enumerate() {
            let d = ast.decls[p];
            let at = start as usize + i;
            if let Some(t) = d.ty {
                let mut ty = Fx::for_decl(self, s)?.value_type(t)?;
                let is_value = matches!(d.kind, DeclKind::ValueParam | DeclKind::ValuePackParam);
                if is_value && !ty.is_error() && !self.is_countable(ty) {
                    let shown = self.show_in(ty, Some(&self.generics_table[id]));
                    let what = text!(
                        "a generic value parameter cannot have the type '{shown}', only that of an integer, 'bool' or an enum"
                    );
                    self.error(30624, d.name_span, what);
                    ty = TermId::ERROR;
                }
                self.generics_table[id].params[at].ty = ty;
                self.end_drafts();
            } else if matches!(d.kind, DeclKind::ValueParam | DeclKind::ValuePackParam) {
                self.error(30625, d.name_span, "a generic value parameter needs a type");
                self.generics_table[id].params[at].ty = TermId::ERROR;
                self.end_drafts();
            }
        }
        for &(at, right, left) in proofs {
            let kind = self.generics_table[id].params[at].kind;
            if let Some(left) = left {
                let t = match kind {
                    ParamKind::Equal { .. } => Fx::for_decl(self, s)?.term_expr(left)?,
                    _ => Fx::for_decl(self, s)?.value_type(left)?,
                };
                let t = match kind {
                    ParamKind::Conforms { .. } if self.terms.is_pack_type(t) => {
                        self.terms.pack(&[t])
                    }
                    ParamKind::Conforms { .. } => t,
                    _ => self.each_of(id, t),
                };
                let t = match kind {
                    ParamKind::Conforms { .. } if !self.can_be_promised(t) => {
                        let shown = self.show_in(t, Some(&self.generics_table[id]));
                        let what = text!(
                            "nothing can be asked of '{shown}' here, because it is not a generic parameter or a part of one"
                        );
                        let span = ast.expr_spans[left];
                        let token = self.sources.first_word(span);
                        self.diags
                            .push(slag_base::Diag::error(30402, span, what).token(token));
                        TermId::ERROR
                    }
                    _ => t,
                };
                self.generics_table[id].params[at].subject = t;
            }
            // What stands behind the parameter itself is about nothing else.
            let owner = |w: &World| match w.terms.get(w.generics_table[id].params[at].subject) {
                Term::Param(n) => n.saturating_sub(start) as usize,
                _ => 0,
            };
            let ty = match kind {
                ParamKind::Conforms { .. }
                    if left.is_none()
                        && !self.names_earlier(s, owner(self), Says::Constraint, right)? =>
                {
                    TermId::ERROR
                }
                ParamKind::Conforms { .. } => {
                    let bound = Fx::for_decl(self, s)?.type_expr(right)?;
                    let about = left.is_none().then(|| {
                        let p = &self.generics_table[id].params[owner(self)];
                        (p.name, p.kind == ParamKind::TypePack)
                    });
                    self.as_constraint(s, bound, ast.expr_spans[right], about)
                }
                ParamKind::Equal { .. } => {
                    let t = Fx::for_decl(self, s)?.term_expr(right)?;
                    match self.can_be_equal_to(id, t, ast.expr_spans[right]) {
                        true => self.each_of(id, t),
                        false => TermId::ERROR,
                    }
                }
                _ => {
                    let t = Fx::for_decl(self, s)?.value_type(right)?;
                    self.each_of(id, t)
                }
            };
            let p = &mut self.generics_table[id].params[at];
            (p.ty, p.is_unread) = (ty, false);
            self.learn(id, at);
        }
        for (i, &p) in ast.members(decl.generics).iter().enumerate() {
            let d = ast.decls[p];
            if let Some(e) = d.init
                && self.can_have_default(s, d.name, &ast, e)
            {
                let at = start as usize + i;
                let ty = self.generics_table[id].params[at].ty;
                let default = match d.kind {
                    _ if !self.names_earlier(s, i, Says::Default, e)? => TermId::ERROR,
                    DeclKind::TypeParam => Fx::for_decl(self, s)?.value_type(e)?,
                    _ => Fx::for_decl(self, s)?.constant(e, ty)?,
                };
                self.generics_table[id].params[at].default = Some(default);
            }
        }
        Ok(())
    }
    /// The parameters that the members of a declaration see.
    /// Inside an interface that includes the conforming type and the proof that it conforms.
    pub fn inner_generics(&mut self, s: Sym) -> Res<GenericsId> {
        let g = self.generics(s)?;
        if self.kind(s) != Kind::Interface {
            return Ok(g);
        }
        if let Some(&i) = self.inner.get(&s) {
            return Ok(i);
        }
        let mut inner = self.generics_table[g].clone();
        let n = inner.params.len() as u32;
        inner.outer = n;
        inner.own = 1;
        let this = self.terms.param(n);
        let args = self.terms.identity(n);
        let interface = self.terms.add(Term::Ref { sym: s, args });
        let span = self.syms[s].span;
        inner.params.push(GenericParam {
            kind: ParamKind::This,
            name: self.attrs.this_type,
            subject: this,
            ty: TermId::TYPE,
            default: None,
            span,
            is_unread: false,
        });
        inner.params.push(GenericParam {
            kind: ParamKind::Conforms { optional: false },
            name: Name::NONE,
            subject: this,
            ty: interface,
            default: None,
            span,
            is_unread: false,
        });
        let id = self.generics_table.push(inner);
        // While constraints are being read the list above is still incomplete.
        if !self.filling.contains(&s) {
            self.inner.insert(s, id);
        }
        Ok(id)
    }
    pub fn generics_len(&mut self, s: Sym) -> Res<u32> {
        let g = self.generics(s)?;
        Ok(self.generics_table[g].params.len() as u32)
    }
    /// The declaration with its own parameters as arguments, which is what its name means inside itself.
    pub fn self_ref(&mut self, s: Sym) -> Res<TermId> {
        if let Some(&t) = self.builtin.get(&s) {
            return Ok(t);
        }
        let g = self.generics(s)?;
        let args: List<TermId> = (0..)
            .zip(self.generics_table[g].params.iter())
            .map(|(i, p)| match p.kind.is_plain_proof() {
                // Whoever writes the type with its parameters finds the proof itself, and gets this one.
                true => TermId::REFL,
                false => self.terms.param(i),
            })
            .collect();
        Ok(self.terms.reference(s, &args))
    }

    /// A function as an entry point. Nobody calls it, so its arrays without a length stay without one.
    pub fn entry_ref(&mut self, s: Sym) -> Res<TermId> {
        let g = self.generics(s)?;
        let args: List<TermId> = (0..)
            .zip(self.generics_table[g].params.iter())
            .map(|(i, p)| match p.kind {
                ParamKind::Length => TermId::UNSIZED,
                ParamKind::Func => TermId::VOID,
                _ => self.terms.param(i),
            })
            .collect();
        Ok(self.terms.reference(s, &args))
    }

    // Types.

    /// What `This` means inside a type, interface or extension.
    pub fn this_type(&mut self, s: Sym) -> Res<TermId> {
        match self.kind(s) {
            Kind::Extension => self.type_of(s),
            Kind::Interface => {
                let n = self.generics_len(s)?;
                Ok(self.terms.param(n))
            }
            _ => self.self_ref(s),
        }
    }
    /// The type around a declaration, if there is one.
    pub fn owner(&self, s: Sym) -> Option<Sym> {
        let mut p = self.syms[s].parent;
        if self.kind(s).is_accessor() {
            p = self.syms[p].parent;
        }
        self.kind(p).has_members().then_some(p)
    }
    /// Whether a type or interface inherits from another one.
    pub(crate) fn derives_from(&mut self, s: Sym, base: Sym) -> Res<bool> {
        if !self.kind(s).is_type() {
            return Ok(false);
        }
        let ty = self.this_type(s)?;
        let cx = self.inner_generics(s)?;
        Ok(self.facets(cx, ty)?.iter().any(|f| f.scope == base))
    }
    /// The type of a field, variable or enum case, what an alias or a struct stands for, what an extension extends, or what a base names.
    pub fn type_of(&mut self, s: Sym) -> Res<TermId> {
        if self.is_about_member(s) {
            return Ok(self.claim(s)?.map_or(TermId::ERROR, |c| c.bound));
        }
        self.once(
            |w| &mut w.types,
            Ask::Type(s),
            |_| TermId::ERROR,
            |w| {
                let ty = w.make_type(s)?;
                w.own_with(s, ty)?;
                Ok(ty)
            },
        )
    }
    pub(crate) fn make_type(&mut self, s: Sym) -> Res<TermId> {
        let data = self.syms[s];
        let ast = self.ast_of(s);
        let decl = ast.decls[data.decl];
        match data.kind {
            Kind::Case => self.self_ref(data.parent),
            Kind::Base if data.flags & flag::MADE != 0 => {
                let i = match self.kind(data.parent) {
                    Kind::Class => self.library_type("class", |k| k.class_type),
                    _ => self.library_type("enum", |k| k.enum_type),
                };
                if i.is_none() {
                    return Ok(TermId::ERROR);
                }
                Ok(self.terms.reference(i, &[]))
            }
            Kind::Base => match bases_in(&ast, data.decl).get(data.index as usize) {
                Some(&e) => Fx::for_decl(self, s)?.type_expr(e),
                None => Ok(TermId::ERROR),
            },
            Kind::Alias => match decl.ty {
                Some(e) => Fx::for_decl(self, s)?.type_expr(e),
                None => Ok(TermId::ERROR),
            },
            Kind::Extension => match decl.ty {
                Some(e) => {
                    let t = Fx::for_decl(self, s)?.type_expr(e)?;
                    self.type_to_extend(s, t, ast.expr_tokens[e])
                }
                None => Ok(TermId::ERROR),
            },
            Kind::Struct if let Some(e) = decl.ty => Fx::for_decl(self, s)?.beside().type_expr(e),
            Kind::Field | Kind::Bits | Kind::Global => {
                let ty = match decl.ty {
                    Some(e) if ast.exprs[e] != Expr::InferredType => {
                        Fx::for_decl(self, s)?.beside().value_type(e)?
                    }
                    _ => match decl.init {
                        Some(e) => {
                            let ty = Fx::for_decl(self, s)?.type_of_init(e)?;
                            return self.outside(ty, data.span);
                        }
                        None => {
                            let name = text!("{}", self.name(data.name));
                            self.error(
                                30620,
                                data.span,
                                text!("'{name}' needs a type or an initial value"),
                            );
                            return Ok(TermId::ERROR);
                        }
                    },
                };
                let ty = self.with_modifiers(ty, &ast, data.decl);
                let ty = self.outside(ty, data.span)?;
                let ty = match decl.ty {
                    Some(e) => {
                        let cx = self.generics(s)?;
                        let ty = self.not_void(ty, ast.expr_spans[e]);
                        self.no_pack(cx, ty, ast.expr_spans[e])
                    }
                    None => ty,
                };
                match decl.init {
                    Some(e) if self.is_unsized_array(ty) => {
                        Fx::for_decl(self, s)?.complete_array(ty, e)
                    }
                    _ => Ok(ty),
                }
            }
            _ => self.self_ref(s),
        }
    }
    /// Applies the modifiers of a declaration that belong to its type.
    pub(crate) fn with_modifiers(
        &mut self,
        ty: TermId,
        ast: &slag_syntax::Ast,
        d: slag_syntax::DeclId,
    ) -> TermId {
        let mut ty = ty;
        for m in ast.mods(d) {
            if let ModKind::Word(w) = m.kind {
                ty = self.with_word(ty, w);
            }
        }
        ty
    }
    pub(crate) fn with_word(&mut self, ty: TermId, w: Word) -> TermId {
        match w {
            Word::RowMajor => self.with_layout(ty, 1),
            Word::ColumnMajor => self.with_layout(ty, 2),
            Word::Unorm | Word::Snorm if ty == TermId::VOID => ty,
            Word::Unorm | Word::Snorm => self.terms.add(Term::Norm {
                signed: w == Word::Snorm,
                ty,
            }),
            // These are words of the language, so a type of the program with the name of the number changes nothing.
            Word::Unsigned => TermId::scalar(Scalar::U32),
            Word::Signed => TermId::scalar(Scalar::I32),
            Word::Vertices => self.outlet("outlet vertices", |k| k.vertices, ty),
            Word::Indices => self.outlet("outlet indices", |k| k.indices, ty),
            Word::Primitives => self.outlet("outlet primitives", |k| k.primitives, ty),
            _ => ty,
        }
    }
    /// `out vertices V v[3]` means the same as `OutputVertices<V, 3> v`.
    fn outlet(&mut self, magic: &str, known: fn(&Known) -> Sym, ty: TermId) -> TermId {
        // The checks of entry points say more about an array without a length.
        let sized = |t: &TermId| !self.is_unsized_array(*t);
        let Some((elem, len)) = Some(ty).filter(sized).and_then(|t| self.as_array(t)) else {
            return ty;
        };
        let sym = self.library_type(magic, known);
        let len = match self.terms.as_int(len) {
            // The length of an array is an `int`, and this type counts with `uint`.
            Some(n) => self.terms.value(TermId::scalar(Scalar::U32), n as u64),
            None => len,
        };
        self.terms.reference(sym, &[elem, len])
    }
    /// Whether a type is a place where a mesh shader puts its results.
    fn is_outlet(&mut self, ty: TermId) -> bool {
        let k = self.known;
        self.first_arg(ty, &[k.vertices, k.indices, k.primitives])
            .is_some()
    }
    /// Sets the order in memory of all matrices in an array type.
    fn with_layout(&mut self, ty: TermId, mode: u64) -> TermId {
        let (sym, args) = match self.terms.get(ty) {
            Term::Ref { sym, args } => (sym, args),
            Term::Norm { signed, ty } => {
                let ty = self.with_layout(ty, mode);
                return self.terms.add(Term::Norm { signed, ty });
            }
            _ => return ty,
        };
        let mut a = List::from(self.terms.list(args));
        if sym == self.known.matrix && a.len() == 4 {
            let ty = self.library_type("matrix_layout", |k| k.matrix_layout);
            let ty = self.terms.reference(ty, &[]);
            a[3] = self.terms.value(ty, mode);
        } else if sym == self.known.array && a.len() == 2 {
            a[0] = self.with_layout(a[0], mode);
        } else {
            return ty;
        }
        self.terms.reference(sym, &a)
    }

    // Common types as terms.

    pub fn vector(&mut self, elem: TermId, n: TermId) -> TermId {
        let v = self.library_type("vector", |k| k.vector);
        self.terms.reference(v, &[elem, n])
    }
    pub fn vector_of(&mut self, s: Scalar, n: u32) -> TermId {
        let n = self.terms.int(n as i64);
        self.vector(TermId::scalar(s), n)
    }
    pub fn array(&mut self, elem: TermId, n: TermId) -> TermId {
        let a = self.library_type("array", |k| k.array);
        self.terms.reference(a, &[elem, n])
    }
    /// The element type and the length.
    pub fn as_vector(&self, t: TermId) -> Option<(TermId, TermId)> {
        match self.terms.get(t) {
            Term::Ref { sym, args } if sym == self.known.vector && !sym.is_none() => {
                let a = self.terms.list(args);
                Some((*a.first()?, *a.get(1)?))
            }
            _ => None,
        }
    }
    /// The element type, the number of rows and columns, and the order in memory.
    pub fn as_matrix(&self, t: TermId) -> Option<[TermId; 4]> {
        match self.terms.get(t) {
            Term::Ref { sym, args } if sym == self.known.matrix && !sym.is_none() => {
                self.terms.list(args).try_into().ok()
            }
            _ => None,
        }
    }
    pub fn as_array(&self, t: TermId) -> Option<(TermId, TermId)> {
        match self.terms.get(t) {
            Term::Ref { sym, args } if sym == self.known.array && !sym.is_none() => {
                let a = self.terms.list(args);
                Some((*a.first()?, *a.get(1)?))
            }
            _ => None,
        }
    }
    /// The element type and the length of a cooperative vector.
    pub fn as_coop_vec(&self, t: TermId) -> Option<(TermId, TermId)> {
        match self.terms.get(t) {
            Term::Ref { sym, args } if sym == self.known.coop_vec && !sym.is_none() => {
                let a = self.terms.list(args);
                Some((*a.first()?, *a.get(1)?))
            }
            _ => None,
        }
    }
    /// What an array of arrays holds in the end. The type itself when it is no array.
    pub fn innermost(&self, mut t: TermId) -> TermId {
        while let Some((elem, _)) = self.as_array(t) {
            t = elem;
        }
        t
    }
    pub(crate) fn is_unsized_array(&self, t: TermId) -> bool {
        matches!(self.as_array(t), Some((_, TermId::UNSIZED)))
    }
    /// The scalar in a number, vector or matrix, as a type that may still be a parameter.
    pub fn element(&self, t: TermId) -> TermId {
        self.as_vector(t)
            .map(|(e, _)| e)
            .or_else(|| self.as_matrix(t).map(|m| m[0]))
            .unwrap_or(t)
    }
    /// The same shape with other scalars.
    pub fn with_element(&mut self, t: TermId, elem: TermId) -> TermId {
        if let Some((_, n)) = self.as_vector(t) {
            self.vector(elem, n)
        } else if let Some([_, r, c, l]) = self.as_matrix(t) {
            let m = self.known.matrix;
            self.terms.reference(m, &[elem, r, c, l])
        } else {
            elem
        }
    }
    /// A type without `unorm` or `snorm`, which only tell how a texture stores the numbers.
    pub(crate) fn plain_type(&self, t: TermId) -> TermId {
        match self.terms.get(t) {
            Term::Norm { ty, .. } => ty,
            _ => t,
        }
    }
    /// An interface as the type of a value stands for a value of any type that conforms.
    pub fn as_value_type(&mut self, t: TermId) -> TermId {
        match self.terms.get(t) {
            Term::Ref { sym, .. } if self.kind(sym) == Kind::Interface => {
                self.terms.add(Term::Dyn(t))
            }
            _ => t,
        }
    }
    pub(crate) fn first_arg(&self, t: TermId, of: &[Sym]) -> Option<TermId> {
        match self.terms.get(t) {
            Term::Ref { sym, args } if !sym.is_none() && of.contains(&sym) => {
                self.terms.list(args).first().copied()
            }
            _ => None,
        }
    }
    /// What a `ConstantBuffer`, `TextureBuffer`, `ParameterBlock` or a `buffer` block of GLSL holds.
    pub fn buffer_content(&self, t: TermId) -> Option<TermId> {
        let k = &self.known;
        let all = [
            k.constant_buffer,
            k.texture_buffer,
            k.parameter_block,
            k.storage_block,
        ];
        self.first_arg(t, &all)
    }
    pub fn pointee(&self, t: TermId) -> Option<TermId> {
        self.first_arg(t, &[self.known.ptr])
    }
    /// The resource that a `DescriptorHandle` names.
    pub fn named_resource(&self, t: TermId) -> Option<TermId> {
        self.first_arg(t, &[self.known.descriptor_handle])
    }
    /// What may be done with the place that a call of this function gives.
    pub(crate) fn place_given(&mut self, s: Sym) -> Res<crate::tree::Place> {
        use crate::tree::Place;
        let is_fixed = self.kind(s) == Kind::Func && {
            let sig = self.sig(s)?;
            self.sig_table[sig].place_is_fixed
        };
        Ok(if is_fixed { Place::Fixed } else { Place::Var })
    }
    /// Whether a `Ref<T, Access.Read>` stands here.
    fn is_read_only(&self, reference: TermId) -> bool {
        let Term::Ref { args, .. } = self.terms.get(reference) else {
            return false;
        };
        // The number is that of `Access.ReadWrite`. A function for every kind of access has to leave the question open.
        let access = self.terms.list(args).get(1);
        access.is_some_and(|&a| self.terms.as_int(a).is_some_and(|n| n != 0))
    }
    /// Whether a call of this function is a place, like a variable.
    pub fn gives_place(&mut self, s: Sym) -> Res<bool> {
        Ok(match self.kind(s) {
            Kind::RefGet => true,
            Kind::Func => {
                let sig = self.sig(s)?;
                self.sig_table[sig].gives_place
            }
            _ => false,
        })
    }
    pub fn optional_content(&self, t: TermId) -> Option<TermId> {
        self.first_arg(t, &[self.known.optional])
    }
    /// A library type of which only the first argument is written.
    pub(crate) fn with_defaults(&mut self, sym: Sym, first: TermId) -> Res<TermId> {
        if sym.is_none() {
            return Ok(TermId::ERROR);
        }
        let g = self.generics(sym)?;
        let mut infer = crate::infer::Infer::new(self, g);
        infer.give(0, first);
        Ok(match infer.solve(self, GenericsId(0))? {
            Ok(s) => self.terms.add(Term::Ref { sym, args: s.args }),
            Err(_) => TermId::ERROR,
        })
    }
    pub fn constant_buffer(&mut self, content: TermId) -> Res<TermId> {
        let buffer = self.library_type("cbuffer", |k| k.constant_buffer);
        self.with_defaults(buffer, content)
    }
    /// The name of a block, which its variable does not have.
    pub fn block_name(&self, s: Sym) -> &str {
        let d = &self.syms[s];
        self.name(self.units[d.unit].ast.decls[d.decl].name)
    }
    /// The buffer around a variable outside of functions that the host passes as push constants, when its type is that of the content.
    pub fn pushed_buffer(&mut self, s: Sym) -> Res<Option<TermId>> {
        let is_pushed = self.pusher(&self.ast_of(s), self.syms[s].decl).is_some();
        if !is_pushed || self.has(s, flag::STATIC | flag::SHARED) || self.owner(s).is_some() {
            return Ok(None);
        }
        let content = self.type_of(s)?;
        if content.is_error() || self.holds_resources(content)? {
            return Ok(None);
        }
        self.constant_buffer(content).map(Some)
    }
    pub fn pointer(&mut self, to: TermId) -> Res<TermId> {
        let ptr = self.library_type("ptr", |k| k.ptr);
        self.with_defaults(ptr, to)
    }
    /// The declaration behind a type, with its arguments.
    pub fn head(&mut self, t: TermId) -> Option<(Sym, ListId)> {
        match self.terms.get(t) {
            Term::Scalar(s) => _ = self.scalar_type(s),
            Term::AddressNumber { is_signed: true } => {
                _ = self.library_type("intptr_t", |k| k.int_ptr);
            }
            Term::AddressNumber { is_signed: false } => {
                _ = self.library_type("uintptr_t", |k| k.uint_ptr);
            }
            Term::String => _ = self.library_type("string", |k| k.string),
            _ => {}
        }
        self.head_read(t)
    }
    /// The same, or `None` if the declaration has not been read.
    pub(crate) fn head_read(&self, t: TermId) -> Option<(Sym, ListId)> {
        let sym = match self.terms.get(t) {
            Term::Ref { sym, args } => return Some((sym, args)),
            Term::Scalar(s) => self.known.scalar[s as usize],
            Term::AddressNumber { is_signed: true } => self.known.int_ptr,
            Term::AddressNumber { is_signed: false } => self.known.uint_ptr,
            Term::String => self.known.string,
            _ => Sym::NONE,
        };
        (!sym.is_none()).then_some((sym, ListId::EMPTY))
    }
    pub fn is_enum(&self, t: TermId) -> Option<Sym> {
        match self.terms.get(t) {
            Term::Ref { sym, .. } if self.kind(sym) == Kind::Enum => Some(sym),
            _ => None,
        }
    }
    /// The integer type behind an enum. An error if it names another type, so that nothing is said about values of that one.
    pub fn tag_type(&mut self, e: Sym) -> Res<TermId> {
        let first = self
            .children_of(e)
            .iter()
            .copied()
            // Bases are declared before members, of which there can be many.
            .take_while(|&b| self.kind(b) != Kind::Case)
            .find(|&b| self.kind(b) == Kind::Base && self.syms[b].index == 0);
        if let Some(b) = first {
            let t = self.type_of(b)?;
            if t.as_scalar().is_some_and(|s| !s.is_float()) {
                return Ok(t);
            }
            if self.interface_of(t).is_none() {
                return Ok(TermId::ERROR);
            }
        }
        Ok(TermId::scalar(Scalar::I32))
    }

    /// The base of a struct that is a struct itself, which is stored in front of its fields.
    pub fn struct_base(&mut self, s: Sym) -> Res<Option<Sym>> {
        for b in List::from(self.children_of(s)) {
            if self.kind(b) == Kind::Base && self.kind(s) != Kind::Enum {
                let t = self.type_of(b)?;
                if let Some((h, _)) = self.head(t)
                    && matches!(self.kind(h), Kind::Struct | Kind::Class)
                {
                    return Ok(Some(b));
                }
            }
        }
        Ok(None)
    }
    /// The position of a field in memory and in lists of all fields. The struct that is inherited from has position 0.
    pub fn field_position(&mut self, field: Sym) -> Res<u32> {
        let d = self.syms[field];
        let fields = self.fields_of(d.parent)?;
        let at = fields.iter().position(|&f| f == field).unwrap_or(0) as u32;
        Ok(at + self.struct_base(d.parent)?.is_some() as u32)
    }

    // Modules and namespaces.

    /// The modules whose declarations a module can use because of its `import` declarations.
    pub fn imported(&self, m: ModuleId) -> List<ModuleId> {
        let mut out: List<ModuleId> = self.modules[m].imports.clone();
        let mut i = 0;
        while i < out.len() {
            for &e in self.modules[out[i]].exports.iter() {
                if e != m && !out.contains(&e) {
                    out.push(e);
                }
            }
            i += 1;
        }
        out
    }
    /// The modules of the core library that lie around a module.
    pub fn libraries(&self, m: ModuleId) -> List<ModuleId> {
        self.modules
            .iter()
            .filter(|(id, x)| {
                let is_everywhere = x.image.is_none_or(|(_, n)| n == crate::library::EVERYWHERE);
                x.library && is_everywhere && *id != m
            })
            .map(|(id, _)| id)
            .collect()
    }
    /// The namespaces that `using` opens in a scope.
    pub fn opened_by(&mut self, s: Sym) -> Res<List<Sym>> {
        if let Some(Some(l)) = self.opened.get(&s) {
            return Ok(l.clone());
        }
        let Some(usings) = self.usings.get(&s).cloned() else {
            return Ok(List::new());
        };
        // A name in one `using` may come from the one before it.
        self.opened.insert(s, Some(List::new()));
        let r = self.fact(|w| w.open(s, &usings));
        if let Err(stop) = r {
            self.opened.insert(s, None);
            return Err(stop);
        }
        Ok(self.opened.get(&s).cloned().flatten().unwrap_or_default())
    }
    /// The same with the namespaces that those open in turn. What a module opens is for itself alone.
    pub fn opened_through(&mut self, s: Sym) -> Res<List<Sym>> {
        let mut out = self.opened_by(s)?;
        let mut at = 0;
        while let Some(&ns) = out.get(at) {
            at += 1;
            if self.kind(ns) != Kind::Namespace {
                continue;
            }
            for inner in self.opened_by(ns)? {
                if inner != s && !out.contains(&inner) {
                    out.push(inner);
                }
            }
        }
        Ok(out)
    }
    fn open(&mut self, s: Sym, usings: &[(UnitId, slag_syntax::DeclId)]) -> Res<()> {
        for &(unit, d) in usings {
            let mut fx = Fx::for_scope(self, unit, s);
            fx.quiet = false;
            let Some(e) = fx.ast.decls[d].ty else {
                continue;
            };
            let n = fx.expr(e)?;
            match fx.t.nodes[n].kind {
                crate::tree::NodeKind::Scope(ns) => {
                    if let Some(Some(l)) = self.opened.get_mut(&s) {
                        l.push(ns);
                    }
                }
                // Several modules have a part of the namespace.
                crate::tree::NodeKind::Overload(set)
                    if fx
                        .t
                        .cands
                        .slice(fx.t.sets[set])
                        .iter()
                        .all(|c| matches!(fx.w.kind(c.sym), Kind::Namespace | Kind::Module)) =>
                {
                    let parts = fx.t.cands.slice(fx.t.sets[set]).iter().map(|c| c.sym);
                    let parts: List<Sym> = parts.collect();
                    if let Some(Some(l)) = self.opened.get_mut(&s) {
                        l.extend(parts);
                    }
                }
                crate::tree::NodeKind::Error => {}
                _ => {
                    let what = fx.describe(n);
                    let what = text!("'using' needs a namespace, but this is {what}");
                    let d = slag_base::Diag::error(30061, fx.span(n), what);
                    self.diags.push(d.help(
                        "only the names in a namespace need it, so remove it for anything else",
                    ));
                }
            }
        }
        Ok(())
    }

    // Signatures.

    pub fn sig(&mut self, s: Sym) -> Res<SigId> {
        self.once(
            |w| &mut w.sigs,
            Ask::Sig(s),
            |w| w.sig_table.push(Sig::unknown()),
            |w| {
                let sig = w.make_sig(s)?;
                Ok(w.sig_table.push(sig))
            },
        )
    }
    /// How a function that belongs to a value receives this value.
    pub(crate) fn this_pass(&self, s: Sym) -> Option<Pass> {
        let d = &self.syms[s];
        let member = if d.kind.is_accessor() {
            &self.syms[d.parent]
        } else {
            d
        };
        self.owner(s)?;
        if member.flags & flag::STATIC != 0 || d.kind == Kind::Ctor {
            return None;
        }
        let flags = d.flags | member.flags;
        Some(if d.kind == Kind::RefGet {
            Pass::Ref
        } else if d.flags & flag::NONMUTATING != 0 {
            Pass::In
        } else if flags & flag::BY_REF != 0 {
            Pass::Ref
        } else if flags & flag::MUTATING != 0 || d.kind == Kind::Set {
            Pass::InOut
        } else if flags & flag::CONST_REF != 0 {
            Pass::ConstRef
        } else {
            Pass::In
        })
    }
    /// Whether an accessor says that it changes the value that it belongs to.
    ///
    /// A `ref` gets the address of this value in any case, because what it gives can be a part of it.
    pub fn changes_this(&self, s: Sym) -> bool {
        let d = &self.syms[s];
        if d.kind != Kind::RefGet {
            return self.this_pass(s).is_some_and(Pass::writes);
        }
        let flags = d.flags | self.syms[d.parent].flags;
        d.flags & flag::NONMUTATING == 0 && flags & flag::MUTATING != 0
    }
    fn make_sig(&mut self, s: Sym) -> Res<Sig> {
        match self.made.get(&s) {
            Some(&Made::Derived(how, f)) => {
                let cx = self.generics(f)?;
                return self.derived_sig(how, f, cx, None);
            }
            Some(&Made::Given(how, by)) => {
                let cx = self.generics(by)?;
                let target = self.extension_of(by)?;
                if let Term::Ref { sym, args } = self.terms.get(target) {
                    return self.derived_sig(how, sym, cx, Some(args));
                }
            }
            Some(&Made::Through(req)) => {
                let sig = self.sig(req)?;
                return Ok(self.sig_table[sig].clone());
            }
            _ => {}
        }
        let data = self.syms[s];
        if data.kind.is_accessor() {
            // An accessor has the parameters of the property or subscript around it.
            let outer = self.sig(data.parent)?;
            let mut sig = self.sig_table[outer].clone();
            sig.this = self.object_pass(self.this_pass(s), sig.this_type);
            sig.no_diff_this = self
                .ast_of(s)
                .attr(data.decl, self.attrs.no_diff_this)
                .is_some();
            if data.kind == Kind::Set {
                let decl = self.decl(s);
                let ast = self.ast_of(s);
                let name = match ast.members(decl.params) {
                    [p, ..] => ast.decls[*p].name,
                    [] => self.attrs.new_value,
                };
                sig.params.push(Param {
                    name,
                    ty: sig.result,
                    pass: Pass::In,
                    is_shared: false,
                    is_constant: false,
                    has_default: false,
                    no_diff: sig.no_diff_result
                        || ast
                            .members(decl.params)
                            .first()
                            .is_some_and(|&p| ast.has(p, Word::NoDiff)),
                    span: data.span,
                    decl: None,
                });
                sig.result = TermId::VOID;
                sig.no_diff_result = false;
            }
            return Ok(sig);
        }
        let ast = self.ast_of(s);
        let decl = ast.decls[data.decl];
        let mut sig = Sig::unknown();
        sig.variadic = decl.variadic;
        // `f(void)` has no parameters.
        let params = match ast.members(decl.params) {
            [p] if self.is_no_param(&ast, *p) => &[],
            all => all,
        };
        for &p in params {
            let d = &ast.decls[p];
            let mut pass = pass_of(ast.mods(p));
            let ty = match d.ty {
                Some(e) => {
                    let t = Fx::for_decl(self, s)?.value_type(e)?;
                    let t = self.not_void(t, ast.expr_spans[e]);
                    let t = self.with_modifiers(t, &ast, p);
                    let t = self.name_length(s, t, d.name_span)?;
                    let t = self.outside(t, d.name_span)?;
                    self.spread(s, t)?
                }
                None => TermId::ERROR,
            };
            if self.terms.is_pack_type(ty) {
                self.check_pack_pass(pass, ast.mods(p), d.name_span);
                pass = Pass::In;
            }
            // The place is there from the start. Only what is put there comes out.
            let pass = match pass {
                Pass::Out | Pass::In if self.is_outlet(ty) => Pass::InOut,
                // GLSL copies no such object, so a function works on that of its caller.
                Pass::In if self.units[data.unit].options.glsl && self.is_search(ty) => Pass::Ref,
                pass => self.borrow(pass, ty),
            };
            sig.params.push(Param {
                name: d.name,
                ty,
                pass,
                is_shared: is_shared(ast.mods(p)),
                is_constant: ast.has(p, Word::ConstExpr),
                has_default: d.init.is_some(),
                no_diff: ast.has(p, Word::NoDiff) || crate::diff::is_no_diff(&ast, d.ty),
                span: d.name_span,
                decl: Some(p),
            });
        }
        if let Some(owner) = self.owner(s) {
            sig.this_type = self.this_type(owner)?;
        }
        sig.this = self.object_pass(self.this_pass(s), sig.this_type);
        if let Some((pass, ty)) = self.this_of_extension(s)? {
            sig.this = Some(pass);
            sig.this_type = ty;
        }
        sig.no_diff_this = ast.attr(data.decl, self.attrs.no_diff_this).is_some();
        sig.no_diff_result =
            ast.has(data.decl, Word::NoDiff) || crate::diff::is_no_diff(&ast, decl.ty);
        sig.result = match decl.ty {
            _ if data.kind == Kind::Ctor => sig.this_type,
            Some(e) => {
                let t = Fx::for_decl(self, s)?.value_type(e)?;
                let t = match data.kind {
                    Kind::Property | Kind::Subscript => self.not_void(t, ast.expr_spans[e]),
                    _ => t,
                };
                let t = self.with_modifiers(t, &ast, data.decl);
                let t = self.outside(t, data.span)?;
                self.spread(s, t)?
            }
            None => TermId::VOID,
        };
        if data.kind == Kind::Func
            && let Some(t) = self.first_arg(sig.result, &[self.known.reference])
        {
            sig.place_is_fixed = self.is_read_only(sig.result);
            (sig.result, sig.gives_place) = (t, true);
        }
        if let Some(e) = decl.throws {
            sig.throws = Fx::for_decl(self, s)?.value_type(e)?;
        }
        Ok(sig)
    }

    /// Whether a parameter is only the word `void`, which says that there are none.
    fn is_no_param(&self, ast: &Ast, p: DeclId) -> bool {
        let d = &ast.decls[p];
        let is_word = |e| matches!(ast.exprs[e], Expr::Name(n) if self.names.get(n) == "void");
        d.name.is_none() && d.init.is_none() && ast.mods(p).is_empty() && d.ty.is_some_and(is_word)
    }
    /// The type of a parameter that is an array without a length, with the generic parameter that stands for the length.
    fn name_length(&mut self, s: Sym, ty: TermId, at: Span) -> Res<TermId> {
        let Some((elem, TermId::UNSIZED)) = self.as_array(ty) else {
            return Ok(ty);
        };
        let g = self.generics(s)?;
        let found = self.generics_table[g]
            .params
            .iter()
            .position(|p| p.kind == ParamKind::Length && p.span == at);
        Ok(match found {
            Some(i) => {
                let n = self.terms.param(i as u32);
                self.array(elem, n)
            }
            None => ty,
        })
    }
    /// A parameter whose type is a pack takes one argument for each type in it, as if `expand each` stood there.
    pub(crate) fn spread(&mut self, s: Sym, ty: TermId) -> Res<TermId> {
        let Term::Param(i) = self.terms.get(ty) else {
            return Ok(ty);
        };
        let g = self.generics(s)?;
        if !self.generics_table[g].params[i as usize].kind.is_pack() {
            return Ok(ty);
        }
        Ok(self.terms.entries(ty)[0])
    }

    // Values.

    /// The value of a constant or enum case, when it is known while compiling.
    ///
    /// Another module can give an `extern` constant another value than the one that stands at its declaration.
    pub fn value_of(&mut self, s: Sym) -> Res<Option<TermId>> {
        let v = self.late_value(s)?;
        Ok(v.filter(|&t| !self.terms.is_specialized(t)))
    }
    /// The same, and values that depend on specialization constants.
    pub(crate) fn late_value(&mut self, s: Sym) -> Res<Option<TermId>> {
        match self.kind(s) == Kind::Global && self.terms.is_decided_later(s) {
            true => Ok(None),
            false => self.written_value(s),
        }
    }
    /// The value that a declaration gives. It can depend on specialization constants.
    pub(crate) fn written_value(&mut self, s: Sym) -> Res<Option<TermId>> {
        self.once(
            |w| &mut w.values,
            Ask::Value(s),
            |_| None,
            |w| w.make_value(s),
        )
    }
    /// The elements of a constant array, as one term, when they are known while compiling.
    pub(crate) fn elements_of(&mut self, s: Sym) -> Res<Option<TermId>> {
        self.once(
            |w| &mut w.elements,
            Ask::Elements(s),
            |_| None,
            |w| {
                w.own_global(s)?;
                match (w.is_constant(s), w.decl(s).init) {
                    (true, Some(e)) if !w.terms.is_decided_later(s) => {
                        let ty = w.type_of(s)?;
                        Fx::for_decl(w, s)?.try_late_constant(e, ty)
                    }
                    _ => Ok(None),
                }
            },
        )
    }
    fn make_value(&mut self, s: Sym) -> Res<Option<TermId>> {
        self.own_global(s)?;
        let data = self.syms[s];
        let decl = self.decl(s);
        match data.kind {
            Kind::Case => {
                let ty = self.self_ref(data.parent)?;
                let tag = self.tag_type(data.parent)?;
                let bits = if let Some(e) = decl.init {
                    let v = Fx::for_decl(self, s)?.constant(e, tag)?;
                    if v.is_error() {
                        return Ok(None);
                    }
                    let Some(n) = self.terms.as_int(v) else {
                        let code = if self.terms.is_late(v) { 39999 } else { 32003 };
                        let what = "the value of an enum's case";
                        Fx::for_decl(self, s)?.not_known_here(code, e, v, what);
                        return Ok(None);
                    };
                    n as u64
                } else {
                    match self.implicit_case(s, tag)? {
                        Some(n) => n,
                        None => return Ok(None),
                    }
                };
                let bits = tag.as_scalar().map_or(bits, |t| t.wrap(bits));
                Ok(Some(self.terms.value(ty, bits)))
            }
            Kind::Global if self.is_constant(s) => {
                let ty = self.type_of(s)?;
                match decl.init {
                    Some(e) if self.as_array(ty).is_none() => {
                        Fx::for_decl(self, s)?.try_late_constant(e, ty)
                    }
                    _ => Ok(None),
                }
            }
            _ => Ok(None),
        }
    }
    /// Whether each case of an enum is a bit of its own unless it says otherwise.
    pub(crate) fn is_flags(&self, s: Sym) -> bool {
        self.ast_of(s)
            .attr(self.syms[s].decl, self.attrs.flags)
            .is_some()
    }
    /// Whether a variable outside of functions always has its initial value.
    pub fn is_constant(&self, s: Sym) -> bool {
        self.has(s, flag::STATIC) && self.has(s, flag::CONST | flag::LET)
    }
    /// Whether a variable outside of functions belongs to the shader, which can change it.
    pub fn is_variable(&self, s: Sym) -> bool {
        self.has(s, flag::STATIC) && !self.is_constant(s)
    }

    /// Reports a use of a declaration that generic arguments cannot be given to.
    pub(crate) fn wrong_arg_count(&mut self, s: Sym, span: Span, got: usize) -> Res<()> {
        let g = self.generics(s)?;
        let g = &self.generics_table[g];
        let own = &g.params[g.outer as usize..][..g.own as usize];
        let least = own.iter().filter(|p| p.default.is_none()).count();
        let takes = match own.len() {
            1 if least == 1 => text!("1 generic argument"),
            most if most == least => text!("{most} generic arguments"),
            most => text!("{least} to {most} generic arguments"),
        };
        let are = if got == 1 { "is" } else { "are" };
        let (name, at) = (text!("{}", self.sym_name(s)), self.syms[s].span);
        self.diags.push(
            slag_base::Diag::error(
                30441,
                span,
                text!("'{name}' takes {takes}, but {got} {are} given"),
            )
            .token(self.sources.first_word(span))
            .note(at, text!("'{name}' is declared here")),
        );
        Ok(())
    }
}

impl Sig {
    fn unknown() -> Sig {
        Sig {
            params: List::new(),
            result: TermId::ERROR,
            throws: TermId::VOID,
            this: None,
            this_type: TermId::ERROR,
            variadic: false,
            gives_place: false,
            place_is_fixed: false,
            no_diff_result: false,
            no_diff_this: false,
        }
    }
}

/// What a declaration conforms to or inherits from. The order gives them their numbers.
///
/// Of `A & B`, only `A` has the place where it was written. As upstream has it, a type claims the other sides after everything else.
pub(crate) fn bases_in(ast: &slag_syntax::Ast, d: slag_syntax::DeclId) -> List<ExprId> {
    let written = ast.args(ast.decls[d].bases);
    if ast.decls[d].kind == DeclKind::AssocType {
        // These are no claims but constraints, and they stay in their places.
        return written.iter().flat_map(|&b| conjuncts(ast, b)).collect();
    }
    let (mut bases, mut further) = (List::new(), List::new());
    for &b in written {
        let mut sides = conjuncts(ast, b).into_iter();
        bases.extend(sides.next());
        further.extend(sides);
    }
    bases.extend(further);
    bases
}

/// The parts of `A & B & C`.
pub(crate) fn conjuncts(ast: &slag_syntax::Ast, e: ExprId) -> List<ExprId> {
    let (mut parts, mut open) = (List::new(), List::from([e]));
    while let Some(e) = open.pop() {
        match ast.exprs[e] {
            Expr::Binary {
                op: BinaryOp::BitAnd,
                left,
                right,
            } => open.extend([right, left]),
            Expr::Paren(e) => open.push(e),
            _ => parts.push(e),
        }
    }
    parts
}
