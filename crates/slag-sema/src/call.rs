//! Calls: which function is meant, and how its arguments are passed.
//!
//! The order in which candidates win follows upstream, including the sum of all conversion costs as the first measure.

use crate::check::Fx;
use crate::convert::{EXPLICIT, Site};
use crate::infer::{Infer, Unsolved};
use crate::init::{CONSTANT, Given, Parts};
use crate::meaning::Wanted;
use crate::modifiers::written_number;
use crate::tree::*;
use crate::world::*;
use core::cmp::{Ordering, Reverse};
use slag_base::{Diag, List, Range, Span, Text, text};
use slag_ir::{ListId, Pass, Scalar, Sym, Term, TermId};
use slag_syntax::{ArgId, Expr, ExprId, ModKind, Stmt};

/// How many candidates a message lists.
pub(crate) const LISTED: usize = 10;

/// How far a candidate came. Later is better.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Stage {
    Arity,
    Generics,
    Types,
    Places,
    /// It could be called if the program wrote some conversions.
    Asked,
    Fits,
}

/// Why a candidate does not fit.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Problem {
    None,
    Count {
        least: usize,
        most: usize,
    },
    /// More generic arguments are written than the declaration has parameters.
    GenericCount {
        given: usize,
        most: usize,
    },
    /// The generic arguments are wrong by themselves.
    Given,
    Unsolved(crate::infer::Unsolved),
    Argument {
        index: usize,
        wanted: TermId,
    },
    /// The argument has to be something that can be written to.
    NotAPlace(usize),
    /// The function changes `this`, which cannot be changed here.
    FixedThis,
    /// The function needs a value to belong to.
    NoThis,
}

/// What keeps a function from being called, for those who say it in their own words.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Misfit {
    /// It has more or fewer parameters.
    Count,
    /// The argument with this index does not fit the type.
    Argument(usize, TermId),
    /// Its generic parameters cannot be found.
    Generics,
    /// None of several functions fits, or more than one.
    Many,
}

/// A candidate with everything that was found out about it.
#[derive(Clone, Debug)]
struct Attempt {
    cand: Cand,
    args: ListId,
    /// The parameters after the generic arguments are filled in. A pack becomes several entries.
    params: List<Param>,
    /// Which declared parameter each of them comes from.
    declared: List<usize>,
    stage: Stage,
    problem: Problem,
    cost: u32,
}

impl World {
    /// An operator of the library stands for one function per type, so naming the one that is written there would mislead.
    pub(crate) fn is_operator(&self, s: Sym) -> bool {
        let name = self.name(self.syms[s].name);
        self.kind(s) == Kind::Func && !name.starts_with(|c: char| c.is_alphabetic() || c == '_')
    }
    /// How many generic parameters of its own have no default.
    pub(crate) fn required_params(&mut self, s: Sym) -> Res<usize> {
        let g = self.generics(s)?;
        let g = &self.generics_table[g];
        let own = g.params.iter().skip(g.outer as usize).take(g.own as usize);
        Ok(own.filter(|p| p.default.is_none()).count())
    }
    /// A number with which the library orders functions that fit equally well.
    fn overload_rank(&self, s: Sym) -> i64 {
        let d = &self.syms[s];
        let ast = &self.units[d.unit].ast;
        let find = ast
            .mods(d.decl)
            .iter()
            .find(|m| m.kind == ModKind::Attribute && m.name == self.attrs.rank);
        let Some(m) = find else { return 0 };
        let rank = ast.args(m.args).first();
        rank.and_then(|&e| written_number(ast, e)).unwrap_or(0)
    }
}

impl Fx<'_> {
    pub(crate) fn call(&mut self, func: ExprId, args: Range<ArgId>, span: Span) -> Res<NodeId> {
        if self.is_apply(func) {
            return Ok(self.unsupported(
                self.ast.expr_spans[func],
                "a call of '__apply(...)'",
                "call the function itself",
            ));
        }
        if args.is_empty()
            && let Some(t) = self.type_of_lambda(func)?
        {
            return Ok(self.node(NodeKind::Type(t), TermId::TYPE, span));
        }
        let is_operator = self.names_operator(func);
        let f = match is_operator {
            true => None,
            false => Some(self.expr_as(func, Wanted::Called)?),
        };
        let mut given = List::new();
        let outer = self.expect(None);
        for a in List::from(self.ast.args(args)) {
            given.push(self.passed(a)?);
        }
        self.expect(outer);
        if is_operator && let Some(n) = self.operate_by_name(func, &given, span)? {
            return Ok(n);
        }
        let f = match f {
            Some(f) => f,
            None => self.expr_as(func, Wanted::Called)?,
        };
        if self.notes() {
            self.note_call(func, f, &given, span)?;
        }
        if self.is_error(f) || given.iter().any(|&n| self.is_error(n)) {
            self.say_what_is_taken(f, &given)?;
            return Ok(self.error_node(span));
        }
        let (given, before) = self.spread_values(&given);
        let mut n = self.call_with(f, &given, span)?;
        for b in before.into_iter().rev() {
            let node = self.t.nodes[n];
            n = self.placed(NodeKind::Comma(b, n), node.ty, span, node.place);
        }
        Ok(n)
    }
    /// The type that `(() => Type)()` stands for, which `slangc` takes for one.
    ///
    /// Only a name is looked at, because everything else would be checked again with the lambda, and each level of lambdas would double that.
    fn type_of_lambda(&mut self, mut func: ExprId) -> Res<Option<TermId>> {
        while let Expr::Paren(inner) = self.ast.exprs[func] {
            func = inner;
        }
        let Expr::Lambda { body, .. } = self.ast.exprs[func] else {
            return Ok(None);
        };
        let Stmt::Return(Some(e)) = self.ast.stmts[body] else {
            return Ok(None);
        };
        if !matches!(self.ast.exprs[e], Expr::Name(_)) {
            return Ok(None);
        }
        let n = self.aside(|fx| fx.expr_as(e, Wanted::Value))?;
        Ok(match self.t.nodes[n].kind {
            NodeKind::Type(t) => Some(t),
            _ => None,
        })
    }
    /// Adds to the messages about arguments that nothing declares what the function takes in their places.
    fn say_what_is_taken(&mut self, f: NodeId, given: &[NodeId]) -> Res<()> {
        let NodeKind::Overload(set) = self.t.nodes[f].kind else {
            return Ok(());
        };
        let cands = List::from(self.t.cands(set));
        let is_asked = given.iter().any(|&n| self.undeclared_name(n).is_some());
        if self.quiet || !is_asked || self.w.kind(cands[0].sym).is_type() {
            return Ok(());
        }
        let quiet = core::mem::replace(&mut self.quiet, true);
        let tried = self.attempt_all(&cands, given);
        self.quiet = quiet;
        let mut tried = tried?;
        tried.retain(|a| a.stage > Stage::Types);
        // The other arguments may say which function is meant. If not, all have to take the same.
        if let Some(i) = self.best(&tried)?
            && tried[i].stage == Stage::Fits
        {
            tried = List::from([tried[i].clone()]);
        }
        for (i, &n) in given.iter().enumerate() {
            let types = tried.iter().filter_map(|a| a.params.get(i));
            self.say_how_to_declare(n, types.map(|p| p.ty));
        }
        Ok(())
    }
    fn call_with(&mut self, f: NodeId, given: &[NodeId], span: Span) -> Res<NodeId> {
        let node = self.t.nodes[f];
        match node.kind {
            NodeKind::Type(t) => self.construct(t, given, span),
            NodeKind::Overload(set) => {
                let cands = List::from(self.t.cands(set));
                if self.w.kind(cands[0].sym).is_type() {
                    return self.construct_generic(cands[0], given, span, node.span);
                }
                if given.is_empty()
                    && let Some(n) = self.open_length(cands[0], span)?
                {
                    return Ok(n);
                }
                self.resolve(cands, given, span, node.span)
            }
            NodeKind::Scope(_) => {
                let what = self.describe(f);
                self.error(33070, node.span, text!("{what} cannot be called"));
                Ok(self.error_node(span))
            }
            _ if self.w.is_function(node.ty) => self.invoke(f, given, span),
            _ => {
                let base = self.auto_deref(f)?;
                let base = self.open(base);
                let ty = self.ty(base);
                let cands = self.members(ty, Some(base), self.w.attrs.call)?;
                if cands.is_empty() {
                    let t = self.show(ty);
                    let d = Diag::error(
                        30016,
                        node.span,
                        text!("a value of type '{t}' cannot be called"),
                    );
                    self.report(d.token(self.token_of(span)));
                    return Ok(self.error_node(span));
                }
                self.resolve(cands, given, span, node.span)
            }
        }
    }

    // Making values of a type.

    /// `Type(args)`
    pub(crate) fn construct(&mut self, t: TermId, args: &[NodeId], span: Span) -> Res<NodeId> {
        if t.is_error() {
            return Ok(self.error_node(span));
        }
        let t = self.w.as_value_type(t);
        if t == TermId::VOID && args.is_empty() {
            let d = Diag::error(30439, span, "'void' has no values, so nothing makes one");
            self.report(d.help("leave it out, as in 'return;'"));
            return Ok(self.error_node(span));
        }
        if let Some(n) = self.construct_object(t, args, span)? {
            return Ok(n);
        }
        if let Some((_, TermId::UNSIZED)) = self.w.as_array(t)
            && let Some(&first) = args.first()
            && self.w.as_array(self.ty(first)).is_none()
        {
            // `float[](1.0, 2.0)` is as long as the list.
            let items = self.refs(args);
            let t = self.with_length_of(t, items)?;
            let list = self.node(NodeKind::List(items), TermId::INIT_LIST, span);
            return self.convert(list, t, Site::Explicit);
        }
        if let Some(n) = self.construct_first(t, args, span)? {
            return Ok(n);
        }
        if let &[n] = args {
            if let Some(made) = self.construct_from_list(t, n, span)? {
                return Ok(made);
            }
            return self.cast_by_call(t, n, span);
        }
        if self.is_hidden(t) {
            // Its interfaces say how to make one. Without arguments it is zero when they do not.
            let cands = self.members(t, None, self.w.attrs.ctor)?;
            let is_asked = !cands.is_empty();
            if is_asked && (!args.is_empty() || self.any_without_args(&cands)?) {
                return self.resolve(cands, args, span, span);
            }
        }
        if let Some(n) = self.construct_from_fields(t, args, span)? {
            return Ok(n);
        }
        let cands = self.members(t, None, self.w.attrs.ctor)?;
        let own = cands.iter().any(|c| c.proof.is_none());
        if own {
            let cands: List<Cand> = cands.into_iter().filter(|c| c.proof.is_none()).collect();
            if args.is_empty() && !self.any_without_args(&cands)? {
                return self.report_empty(t, span);
            }
            return self.choose(Some(t), cands, args, span, span);
        }
        // A type that only the caller knows has the constructors that its interfaces ask for.
        if args.is_empty() && !cands.is_empty() && self.is_abstract(t) {
            return match self.any_without_args(&cands)? {
                true => self.resolve(cands, args, span, span),
                false => self.report_empty(t, span),
            };
        }
        let items = self.refs(args);
        let list = self.node(NodeKind::List(items), TermId::INIT_LIST, span);
        self.convert(list, t, Site::Explicit)
    }
    /// `Type({ ... })` and `(Type){ ... }`, where the list is the only argument of a constructor.
    ///
    /// `None` when there is no such constructor. The list then stands for the whole value, which upstream refuses.
    pub(crate) fn construct_from_list(
        &mut self,
        t: TermId,
        n: NodeId,
        span: Span,
    ) -> Res<Option<NodeId>> {
        let is_number = self.w.shape(t).is_some() || self.w.is_enum(t).is_some();
        if !matches!(self.t.nodes[n].kind, NodeKind::List(_)) || is_number {
            return Ok(None);
        }
        // The list has the parts of the value inside, unlike one that an optional variable starts with.
        if let Some(inner) = self.w.optional_content(t) {
            let value = self.convert(n, inner, Site::Implicit)?;
            return self.convert(value, t, Site::Explicit).map(Some);
        }
        if let Some((_, len)) = self.w.as_array(t)
            && len != TermId::UNSIZED
        {
            let items = self.refs(&[n]);
            let list = self.node(NodeKind::List(items), TermId::INIT_LIST, span);
            return match self.fits(list, t)? {
                true => self.convert(list, t, Site::Explicit).map(Some),
                false => Ok(None),
            };
        }
        if self.has_own_ctor(t)? {
            return self.try_construct(t, &[n], span);
        }
        match self.given(t)? {
            Some(given) if self.takes(&given, &[n])? => {
                self.set_fields(t, &given, &[n], span).map(Some)
            }
            _ => Ok(None),
        }
    }
    pub(crate) fn any_without_args(&mut self, cands: &[Cand]) -> Res<bool> {
        'cands: for c in cands {
            let sig = self.w.sig(c.sym)?;
            for p in self.w.sig_table[sig].params.clone() {
                if p.has_default {
                    continue;
                }
                // A pack takes no argument when it is empty.
                let is_pack = self.w.terms.is_pack_type(p.ty);
                let ty = self.w.fill(p.ty, c.outer)?;
                if !is_pack || self.w.elements(ty).is_some_and(|items| !items.is_empty()) {
                    continue 'cands;
                }
            }
            return Ok(true);
        }
        Ok(false)
    }
    /// Says that `Type()` has no meaning for a type.
    pub(crate) fn report_empty(&mut self, t: TermId, span: Span) -> Res<NodeId> {
        let name = self.show(t);
        let mut d = Diag::error(
            39999,
            span,
            text!("'{name}' has no constructor without arguments"),
        );
        let is_number = self
            .w
            .shape(t)
            .is_some_and(|(_, e)| self.is_abstract(e) || e.as_scalar().is_some());
        if is_number && !self.is_abstract(t) {
            d = d.help(text!("'{name}(0)' is zero in all components"));
            if t.as_scalar().is_some() {
                d = Diag::error(39999, span, text!("'{name}()' has no value"))
                    .help(text!("write '{name}(0)' for zero"));
            }
        }
        self.report(d);
        Ok(self.error_node(span))
    }
    /// The message for a vector that is made of too many or too few components, if that is what is wrong.
    fn wrong_components(&mut self, t: TermId, args: &[NodeId], span: Span) -> Res<Option<Diag>> {
        let Some((crate::convert::Shape::Vector(n), elem)) = self.w.shape(t) else {
            return Ok(None);
        };
        let Some(needs) = self.w.terms.as_int(n) else {
            return Ok(None);
        };
        let mut has = 0;
        for &a in args {
            let (count, from) = match self.w.shape(self.ty(a)) {
                Some((crate::convert::Shape::Scalar, e)) => (Some(1), e),
                Some((crate::convert::Shape::Vector(n), e)) => (self.w.terms.as_int(n), e),
                _ => return Ok(None),
            };
            let Some(count) = count else { return Ok(None) };
            if self.conversion_cost(from, elem, false)?.is_none() {
                return Ok(None);
            }
            has += count;
        }
        if has == needs {
            return Ok(None);
        }
        let name = self.show(t);
        let what = text!("'{name}' takes {needs} components, but the arguments have {has}");
        Ok(Some(Diag::error(39999, span, what)))
    }
    /// `Type(args)` without a message when it does not work.
    pub(crate) fn try_construct(
        &mut self,
        t: TermId,
        args: &[NodeId],
        span: Span,
    ) -> Res<Option<NodeId>> {
        let Some((tried, i)) = self.fitting_ctor(t, args)? else {
            return Ok(None);
        };
        self.check_count(&tried, i, span)?;
        self.check_use(tried[i].cand.sym, span);
        self.finish(&tried[i].clone(), args, span).map(Some)
    }
    /// `Type()` with this constructor, whoever may see it.
    pub(crate) fn construct_with(&mut self, c: Cand, span: Span) -> Res<Option<NodeId>> {
        let tried = self.attempt_all(&[c], &[])?;
        match tried.first() {
            Some(t) if t.stage == Stage::Fits => {
                let t = t.clone();
                self.check_use(c.sym, span);
                self.finish(&t, &[], span).map(Some)
            }
            _ => Ok(None),
        }
    }
    /// The constructors that can take the arguments, and how well each of them fits.
    pub(crate) fn costs_of_ctors(&mut self, t: TermId, args: &[NodeId]) -> Res<List<(Cand, u32)>> {
        let quiet = core::mem::replace(&mut self.quiet, true);
        let tried = self.try_ctors(t, args);
        self.quiet = quiet;
        let fitting = tried?.into_iter().filter(|a| a.stage == Stage::Fits);
        Ok(fitting.map(|a| (a.cand, a.cost)).collect())
    }
    /// Whether one constructor fits better than all others.
    pub(crate) fn has_fitting_ctor(&mut self, t: TermId, args: &[NodeId]) -> Res<bool> {
        let quiet = core::mem::replace(&mut self.quiet, true);
        let found = self.fitting_ctor(t, args);
        self.quiet = quiet;
        Ok(found?.is_some())
    }
    fn fitting_ctor(&mut self, t: TermId, args: &[NodeId]) -> Res<Option<(List<Attempt>, usize)>> {
        let tried = self.try_ctors(t, args)?;
        let best = self.best(&tried)?;
        let fits = best.filter(|&i| tried[i].stage == Stage::Fits);
        Ok(fits.map(|i| (tried, i)))
    }
    /// What comes of calling each constructor that can be seen here.
    fn try_ctors(&mut self, t: TermId, args: &[NodeId]) -> Res<List<Attempt>> {
        // Only `new` makes an object, so nothing that is made without it can call a constructor of a class.
        if self.w.is_class(t) {
            return Ok(List::new());
        }
        let any = self.is_abstract(t) || self.is_hidden(t);
        let cands: List<Cand> = self
            .members(t, None, self.w.attrs.ctor)?
            .into_iter()
            .filter(|c| any || c.proof.is_none())
            .collect();
        let mut usable = List::new();
        for c in cands {
            if self.w.is_visible(c.sym, self.scope, self.unit)? {
                usable.push(c);
            }
        }
        self.attempt_all(&usable, args)
    }
    /// `Generic(args)`, where the arguments decide the generic arguments.
    pub(crate) fn construct_generic(
        &mut self,
        c: Cand,
        args: &[NodeId],
        span: Span,
        name: Span,
    ) -> Res<NodeId> {
        // With defaults for everything the type is complete without the arguments.
        let g = self.w.generics(c.sym)?;
        let g = &self.w.generics_table[g];
        let complete = g.params[g.outer as usize..]
            .iter()
            .take(g.own as usize)
            .all(|p| p.default.is_some());
        if complete {
            let t = self.apply_type(c, None, name)?;
            return self.construct(t, args, span);
        }
        // Constructors see the parameters of the type, so finding their arguments finds those of the type.
        let outer = self.w.terms.list(c.outer).len() as u32;
        let ctors = List::from(self.w.named_in(c.sym, self.w.attrs.ctor));
        let g = self.w.generics(c.sym)?;
        for s in &ctors {
            let sig = self.w.sig(*s)?;
            let params = self.w.sig_table[sig].params.clone();
            if params.len() != args.len() || self.has_own_params(*s)? {
                continue;
            }
            let mut infer = Infer::new(self.w, g);
            for i in 0..outer {
                infer.give(i as usize, self.w.terms.list(c.outer)[i as usize]);
            }
            for (p, &a) in params.iter().zip(args) {
                infer.unify(self.w, self.cx, p.ty, self.ty(a))?;
            }
            if let Ok(s) = infer.solve(self.w, self.cx)? {
                let t = self.type_ref(c, s.args)?;
                return self.construct(t, args, span);
            }
        }
        if ctors.is_empty() {
            let mut infer = Infer::new(self.w, g);
            for i in 0..outer {
                infer.give(i as usize, self.w.terms.list(c.outer)[i as usize]);
            }
            let mut fields: List<Sym> = self.w.fields_of(c.sym)?;
            fields.retain(|&f| !self.w.is_shared_by_bits(f));
            for (&f, &a) in fields.iter().zip(args) {
                let p = self.w.type_of(f)?;
                infer.unify(self.w, self.cx, p, self.ty(a))?;
            }
            if let Ok(s) = infer.solve(self.w, self.cx)? {
                let t = self.type_ref(c, s.args)?;
                return self.construct(t, args, span);
            }
        }
        // Says which arguments are missing.
        self.apply_type(c, None, name)?;
        Ok(self.error_node(span))
    }
    // Choosing among candidates.

    /// Calls the best candidate, or says why none can be called.
    pub(crate) fn resolve(
        &mut self,
        cands: List<Cand>,
        args: &[NodeId],
        span: Span,
        name: Span,
    ) -> Res<NodeId> {
        self.choose(None, cands, args, span, name)
    }
    /// The same. `made` is the type if the candidates are its constructors.
    pub(crate) fn choose(
        &mut self,
        made: Option<TermId>,
        cands: List<Cand>,
        args: &[NodeId],
        span: Span,
        name: Span,
    ) -> Res<NodeId> {
        let is_derived = cands.first().is_some_and(|c| self.w.is_made(c.sym));
        // A subscript and a call operator have no name at the place of the call.
        let has_no_name = cands.first().is_some_and(|c| {
            self.w.kind(c.sym) == Kind::Subscript || self.w.syms[c.sym].name == self.w.attrs.call
        });
        let place = if is_derived || has_no_name {
            span
        } else {
            name
        };
        let mut cands = self.visible(cands, place)?;
        if cands.is_empty() {
            return Ok(self.error_node(span));
        }
        if cands.len() > 1 {
            // What announces a function again is not another function.
            let all = core::mem::take(&mut cands);
            for c in all {
                if self.w.first_of(c.sym)? == c.sym {
                    cands.push(c);
                }
            }
        }
        // A generic function gets the type of what is inside, not the interface.
        let args: List<NodeId> = args.iter().map(|&n| self.open(n)).collect();
        let args = &args[..];
        let tried = self.attempt_all(&cands, args)?;
        let best = self.best(&tried)?;
        if let Some(a) = best.map(|i| &tried[i])
            && self.notes()
        {
            self.note_choice(&a.cand, a.args, &a.declared, args, span);
        }
        match best {
            Some(i) if tried[i].stage == Stage::Fits => {
                let a = tried[i].clone();
                if is_derived && !self.check_derived(a.cand.sym, name)? {
                    return Ok(self.error_node(span));
                }
                self.warn_about_given(a.cand)?;
                self.check_count(&tried, i, span)?;
                let is_named = !matches!(self.w.kind(a.cand.sym), Kind::Ctor | Kind::Subscript);
                self.check_use(a.cand.sym, if is_named { name } else { span });
                self.finish(&a, args, span)
            }
            // Nobody would read what is wrong.
            _ if self.quiet => Ok(self.error_node(span)),
            Some(i)
                if match tried[i].stage {
                    Stage::Asked => true,
                    // The types say which one was meant, and only the values are wrong.
                    Stage::Places => {
                        let s = tried[i].cand.sym;
                        !(self.is_infix(s) && self.w.has(s, flag::LIBRARY))
                    }
                    stage => {
                        let s = tried[i].cand.sym;
                        // The library has a generic function for each operator, too.
                        let has_others = match stage {
                            Stage::Generics => self.is_infix(s),
                            _ => self.is_for_numbers(s),
                        };
                        !has_others && tried.iter().filter(|a| a.stage == stage).count() == 1
                    }
                } =>
            {
                let a = tried[i].clone();
                self.report_one(&a, args, span, name)?;
                Ok(self.error_node(span))
            }
            best => {
                let wrong = match made {
                    Some(t) => self.wrong_components(t, args, span)?,
                    None => None,
                };
                let most = tried.iter().map(|a| a.stage).max();
                let mut first = tried.iter().filter(|a| Some(a.stage) == most);
                let only = first
                    .next()
                    .filter(|a| a.stage > Stage::Arity && !self.w.is_operator(a.cand.sym));
                let only = only.filter(|_| first.next().is_none()).cloned();
                if let Some(d) = wrong {
                    self.report(d);
                } else if best.is_none() && tried.iter().any(|a| a.stage == Stage::Fits) {
                    self.report_ambiguous(&tried, args, span, name)?;
                } else if let Some(a) = only {
                    self.report_one(&a, args, span, name)?;
                } else {
                    self.report_none(&tried, args, span, name)?;
                }
                Ok(self.error_node(span))
            }
        }
    }
    /// Says what is suspicious about the generic arguments that the program wrote for a function.
    ///
    /// Each candidate has looked at them without a word, because they are meant for only one.
    pub(crate) fn warn_about_given(&mut self, c: Cand) -> Res<()> {
        let g = self.w.generics(c.sym)?;
        let table = &self.w.generics_table[g];
        let own = &table.params[table.outer as usize..];
        let has_values = own
            .iter()
            .any(|p| matches!(p.kind, ParamKind::Value | ParamKind::ValuePack));
        if has_values && !c.given.is_empty() {
            let given = List::from(self.t.args(c.given));
            let mut infer = Infer::new(self.w, g);
            for (i, &t) in List::from(self.w.terms.list(c.outer)).iter().enumerate() {
                infer.give(i, t);
            }
            self.give_args(&mut infer, g, &given)?;
        }
        Ok(())
    }
    /// The function that takes these arguments, or what keeps the only candidate from it. Nothing is reported.
    pub(crate) fn find_callee(
        &mut self,
        cands: &[Cand],
        args: &[NodeId],
        span: Span,
    ) -> Res<Result<TermId, Misfit>> {
        let quiet = core::mem::replace(&mut self.quiet, true);
        let r = self.choose_quietly(cands, args, span);
        self.quiet = quiet;
        r
    }
    fn choose_quietly(
        &mut self,
        cands: &[Cand],
        args: &[NodeId],
        span: Span,
    ) -> Res<Result<TermId, Misfit>> {
        let tried = self.attempt_all(cands, args)?;
        if let Some(i) = self.best(&tried)?
            && tried[i].stage == Stage::Fits
        {
            let n = self.finish(&tried[i].clone(), args, span)?;
            return Ok(Ok(match self.t.nodes[n].kind {
                NodeKind::Call { func, .. } | NodeKind::Access { member: func, .. } => func,
                _ => TermId::ERROR,
            }));
        }
        let [only] = &tried[..] else {
            return Ok(Err(Misfit::Many));
        };
        Ok(Err(match only.problem {
            Problem::Argument { index, wanted } => Misfit::Argument(index, wanted),
            Problem::NotAPlace(index) => Misfit::Argument(index, only.params[index].ty),
            Problem::Unsolved(_) => Misfit::Generics,
            _ => Misfit::Count,
        }))
    }
    fn attempt_all(&mut self, cands: &[Cand], args: &[NodeId]) -> Res<List<Attempt>> {
        let mut out = List::new();
        for &c in cands {
            out.push(self.attempt(c, args)?);
        }
        Ok(out)
    }
    /// Whether a generic parameter of a function is the type that conforms to the interface around it.
    fn is_this(&mut self, s: Sym, param: u32) -> Res<bool> {
        let g = self.w.generics(s)?;
        let param = self.w.generics_table[g].params.get(param as usize);
        Ok(param.is_some_and(|p| p.name == self.w.attrs.this_type))
    }
    /// Finds out whether one candidate can take the arguments, and at what cost.
    fn attempt(&mut self, cand: Cand, args: &[NodeId]) -> Res<Attempt> {
        self.w.meter.work(4);
        let sig = self.w.sig(cand.sym)?;
        let (params, this, variadic) = {
            let s = &self.w.sig_table[sig];
            (s.params.clone(), s.this, s.variadic)
        };
        let g = self.w.generics(cand.sym)?;
        let mut a = Attempt {
            cand,
            args: cand.outer,
            params: List::new(),
            declared: List::new(),
            stage: Stage::Arity,
            problem: Problem::None,
            cost: 0,
        };
        let packs = params
            .iter()
            .filter(|p| self.w.terms.is_pack_type(p.ty))
            .count();
        let least = params
            .iter()
            .filter(|p| !p.has_default && !self.w.terms.is_pack_type(p.ty))
            .count();
        let most = if packs > 0 || variadic {
            usize::MAX
        } else {
            params.len()
        };
        if args.len() < least || args.len() > most {
            a.problem = Problem::Count { least, most };
            return Ok(a);
        }

        a.stage = Stage::Generics;
        let total = self.w.generics_table[g].params.len();
        if total > self.w.terms.list(cand.outer).len() {
            let infer = match self.hear(cand, &params, args)? {
                Ok(infer) => infer,
                Err(problem) => {
                    a.problem = problem;
                    a.stage = Stage::Arity;
                    return Ok(a);
                }
            };
            match infer.solve(self.w, self.cx)? {
                Ok(s) => {
                    a.args = s.args;
                    a.cost = s.cost;
                }
                Err(e) => {
                    // The value would also say which type conforms to the interface.
                    let of_interface = self.w.kind(self.w.syms[cand.sym].parent) == Kind::Interface;
                    a.problem = match of_interface && this.is_some() && cand.this.is_none() {
                        true => Problem::NoThis,
                        false => Problem::Unsolved(e),
                    };
                    return Ok(a);
                }
            }
        } else if !cand.given.is_empty() {
            a.problem = Problem::GenericCount {
                given: cand.given.len(),
                most: 0,
            };
            a.stage = Stage::Arity;
            return Ok(a);
        }

        a.stage = Stage::Types;
        for (i, p) in params.iter().enumerate() {
            let ty = self.w.fill(p.ty, a.args)?;
            if self.w.terms.is_pack_type(ty) {
                for ty in self.w.terms.entries(ty) {
                    a.params.push(Param { ty, ..*p });
                }
                a.cost += 500;
            } else {
                a.params.push(Param { ty, ..*p });
            }
            a.declared.resize(a.params.len(), i);
        }
        // Only now it is known how many arguments the packs take.
        let least = a.params.iter().filter(|p| !p.has_default).count();
        let most = if variadic { most } else { a.params.len() };
        if args.len() < least || args.len() > most {
            a.problem = Problem::Count { least, most };
            a.stage = Stage::Arity;
            return Ok(a);
        }
        let (mut place_problem, mut asked) = (None, None);
        for (i, &n) in args.iter().enumerate() {
            let Some(p) = a.params.get(i).copied() else {
                break;
            };
            let Some(cost) = self.cost_of(n, p.ty, Site::Argument)? else {
                let problem = Problem::Argument {
                    index: i,
                    wanted: p.ty,
                };
                if self.could_be_made_from(p.ty, n)? {
                    a.cost = a.cost.saturating_add(EXPLICIT);
                    asked.get_or_insert(problem);
                    continue;
                }
                a.problem = problem;
                return Ok(a);
            };
            a.cost = a.cost.saturating_add(cost);
            if p.pass.writes() {
                let from = self.w.plain_type(self.t.nodes[self.boxed(n, p.ty)].ty);
                // The part that a struct inherits costs no more than for a parameter that is only read.
                if !self.w.equal(self.cx, from, self.w.plain_type(p.ty))?
                    && self.steps_to_part(n, p.ty)? == 0
                {
                    a.cost += 800;
                }
                if !self.is_error(n) && !self.is_place_for(n, p.ty)? {
                    place_problem.get_or_insert(Problem::NotAPlace(i));
                }
            }
        }

        a.stage = Stage::Places;
        match (this, cand.this) {
            (Some(_), None) => {
                a.problem = Problem::NoThis;
                return Ok(a);
            }
            (Some(p), Some(n)) if p.writes() && self.t.nodes[n].place != Place::Var => {
                a.problem = Problem::FixedThis;
                return Ok(a);
            }
            _ => {}
        }
        if let Some(p) = place_problem {
            a.problem = p;
            return Ok(a);
        }
        a.stage = Stage::Fits;
        if let Some(p) = asked {
            a.problem = p;
            a.stage = Stage::Asked;
        }
        Ok(a)
    }
    /// What a call says about the generic arguments of a function, before constraints and defaults count.
    fn hear(
        &mut self,
        cand: Cand,
        params: &[Param],
        args: &[NodeId],
    ) -> Res<Result<Infer, Problem>> {
        let g = self.w.generics(cand.sym)?;
        let mut infer = Infer::new(self.w, g);
        infer.in_call = true;
        for (i, &t) in List::from(self.w.terms.list(cand.outer)).iter().enumerate() {
            infer.give(i, t);
        }
        let given = List::from(self.t.args(cand.given));
        let table = &self.w.generics_table[g];
        let start = table.outer as usize;
        let own = &table.params[start..start + table.own as usize];
        if given.len() > own.len() && !own.iter().any(|p| p.kind.is_pack()) {
            return Ok(Err(Problem::GenericCount {
                given: given.len(),
                most: own.len(),
            }));
        }
        let quiet = core::mem::replace(&mut self.quiet, true);
        let ok = given.is_empty() || self.give_args(&mut infer, g, &given)?;
        self.quiet = quiet;
        if !ok {
            return Ok(Err(Problem::Given));
        }
        self.unify_args(&mut infer, params, args)?;
        Ok(Ok(infer))
    }
    /// The arguments of a function that a derivative names, where the parameters of the derivative in the same places stand for what nothing says.
    ///
    /// `[BackwardDerivativeOf(f)]` does not say which `N` of `float f<let N : int = 4>(float x)` it means.
    /// With the default the derivative would belong to `f<4>` alone, and `f<7>` would silently have the one that the compiler makes.
    pub(crate) fn args_by_place(&mut self, f: Cand, args: &[NodeId]) -> Res<Option<ListId>> {
        let sig = self.w.sig(f.sym)?;
        let params = self.w.sig_table[sig].params.clone();
        let Ok(mut infer) = self.hear(f, &params, args)? else {
            return Ok(None);
        };
        let g = self.w.generics(f.sym)?;
        let (of, by) = (&self.w.generics_table[g], &self.w.generics_table[self.cx]);
        let own = of.outer as usize..(of.outer + of.own) as usize;
        let theirs: List<_> = (by.outer..by.outer + by.own).collect();
        for (i, j) in own.clone().zip(theirs) {
            infer.stand_in(self.w, self.cx, i, j)?;
        }
        // Who uses the function has shown what it asks for, also where the derivative asks for less.
        for i in own.end..self.w.generics_table[g].params.len() {
            let proved = infer.prove(self.w, self.cx, i, true)?;
            if proved.is_err_and(|e| !matches!(e, Unsolved::Missing { .. })) {
                infer.give(i, TermId::ERROR);
            }
        }
        Ok(infer.solve(self.w, self.cx)?.ok().map(|s| s.args))
    }
    /// Whether a function can write a value of this type to an argument.
    fn is_place_for(&mut self, n: NodeId, ty: TermId) -> Res<bool> {
        let node = self.t.nodes[self.boxed(n, ty)];
        if node.place != Place::Var {
            return Ok(false);
        }
        // A constraint can say that two names mean the same type.
        let (from, to) = (self.w.canon(self.cx, node.ty)?, self.w.canon(self.cx, ty)?);
        if self.can_write_as(self.w.plain_type(from), self.w.plain_type(to)) {
            return Ok(true);
        }
        Ok(self.steps_to_part(n, ty)? > 0)
    }
    /// How many times one goes up from the struct of an argument to the one that a parameter takes. It is 0 for all other types.
    fn steps_to_part(&mut self, n: NodeId, ty: TermId) -> Res<u32> {
        let (from, to) = (
            self.w.canon(self.cx, self.ty(n))?,
            self.w.canon(self.cx, ty)?,
        );
        Ok(self.base_steps(from, to)?.unwrap_or(0))
    }
    /// Whether a place of one type can stand for a place of another one while a function writes to it.
    fn can_write_as(&self, from: TermId, to: TermId) -> bool {
        if from == to || self.w.same_type(from, to) {
            return true;
        }
        if self.w.is_unsized_array(to) {
            return true;
        }
        let (Some((s, a)), Some((t, b))) = (self.w.shape(from), self.w.shape(to)) else {
            return false;
        };
        // Integers of one size only differ in how their bits are read.
        s == t
            && match (a.as_scalar(), b.as_scalar()) {
                (Some(x), Some(y)) => x.is_int() && y.is_int() && x.bits() == y.bits(),
                _ => a == b,
            }
    }
    fn unify_args(&mut self, infer: &mut Infer, params: &[Param], args: &[NodeId]) -> Res<()> {
        // The packs share what the other parameters leave, in equal parts.
        let is_pack = |w: &World, p: &Param| w.terms.is_pack_type(p.ty);
        let packs = params.iter().filter(|p| is_pack(self.w, p)).count();
        let left = args.len().saturating_sub(params.len() - packs);
        let share = left.checked_div(packs).unwrap_or(0);
        let mut rest = args;
        for p in params {
            if is_pack(self.w, p) {
                let (own, after) = rest.split_at(share.min(rest.len()));
                rest = after;
                let mut types: List<TermId> = List::new();
                for &n in own {
                    types.push(self.arg_type(n)?);
                }
                let t = self.w.terms.pack_type(&types);
                infer.unify(self.w, self.cx, p.ty, t)?;
                continue;
            }
            let Some((&n, after)) = rest.split_first() else {
                continue;
            };
            rest = after;
            let t = self.arg_type(n)?;
            if let Some(i) = infer.length_of(self.w, p.ty) {
                // The length counts even when the elements have to be converted.
                let n = match (self.w.as_array(t), self.t.nodes[n].kind) {
                    (Some((_, n)), _) => Some(n),
                    (None, NodeKind::List(items)) => {
                        let elem = self.w.as_array(p.ty).map_or(TermId::ERROR, |(e, _)| e);
                        match infer.preview(self.w, elem)? {
                            Some(elem) => Some(self.count_elements(elem, items)?),
                            None => None,
                        }
                    }
                    _ => None,
                };
                if let Some(n) = n {
                    infer.give(i, n);
                }
            }
            if matches!(
                t,
                TermId::INIT_LIST | TermId::NONE | TermId::NULL | TermId::OVERLOAD
            ) {
                continue;
            }
            infer.writes = p.pass.writes();
            infer.unify(self.w, self.cx, p.ty, t)?;
            infer.writes = false;
        }
        Ok(())
    }
    fn arg_type(&mut self, n: NodeId) -> Res<TermId> {
        if let Some((_, ty)) = self.function_value(n)? {
            return Ok(ty);
        }
        Ok(self.w.plain_type(self.ty(n)))
    }
    /// The index of the best candidate. `None` when several are equally good.
    fn best(&mut self, tried: &[Attempt]) -> Res<Option<usize>> {
        let fit = |a: &Attempt| (Reverse(a.stage), a.cost * (a.stage >= Stage::Asked) as u32);
        let least = tried.iter().map(fit).min();
        let mut order: List<usize> = (0..tried.len())
            .filter(|&i| Some(fit(&tried[i])) == least)
            .collect();
        let Some(&first) = order.first() else {
            return Ok(None);
        };
        if order.len() == 1 || tried[first].stage < Stage::Asked {
            return Ok(Some(first));
        }
        // Upstream sees the last member of a type first, and a generic one makes it matter who comes first.
        order.sort_by_key(|&i| Reverse(tried[i].cand.sym));
        let mut kept: List<usize> = List::new();
        for i in order {
            let mut is_worse = false;
            let mut better = List::new();
            for &k in &kept {
                match self.compare_fit(&tried[i], &tried[k])? {
                    Ordering::Less => {}
                    o => {
                        is_worse |= o == Ordering::Greater;
                        better.push(k);
                    }
                }
            }
            if !is_worse {
                better.push(i);
            }
            kept = better;
        }
        // Without another difference the declaration that asks for fewer generic arguments wins.
        let mut counts = List::new();
        for &i in &kept {
            counts.push((self.w.required_params(tried[i].cand.sym)?, i));
        }
        counts.sort();
        Ok(match counts[..] {
            [(a, _), (b, _), ..] if a == b => None,
            _ => counts.first().map(|&(_, i)| i),
        })
    }
    /// `Less` when `a` is better. The number of generic parameters says nothing about how well something fits.
    fn compare_fit(&mut self, a: &Attempt, b: &Attempt) -> Res<Ordering> {
        if a.stage != b.stage {
            return Ok(b.stage.cmp(&a.stage));
        }
        if a.stage < Stage::Asked {
            return Ok(Ordering::Equal);
        }
        if a.cost != b.cost {
            return Ok(a.cost.cmp(&b.cost));
        }
        let (ga, gb) = (
            self.has_own_params(a.cand.sym)?,
            self.has_own_params(b.cand.sym)?,
        );
        let o = self.compare_place(a, b)?;
        if o != Ordering::Equal {
            return Ok(o);
        }
        let implicit = |s: &Self, c: &Cand| s.w.implicit_cost(c.sym).is_some();
        let (x, y) = (implicit(self, &a.cand), implicit(self, &b.cand));
        if x != y {
            return Ok(y.cmp(&x));
        }
        if ga != gb {
            return Ok(ga.cmp(&gb));
        }
        let (x, y) = (self.distance_to(a.cand.sym), self.distance_to(b.cand.sym));
        if x != y {
            return Ok(x.cmp(&y));
        }
        Ok(self
            .w
            .overload_rank(b.cand.sym)
            .cmp(&self.w.overload_rank(a.cand.sym)))
    }
    /// Warns when nothing but the number of generic parameters has decided between functions.
    fn check_count(&mut self, tried: &[Attempt], best: usize, span: Span) -> Res<()> {
        if self.quiet || tried.len() < 2 || self.w.units[self.unit].options.library {
            return Ok(());
        }
        let chosen = &tried[best];
        for (i, a) in tried.iter().enumerate() {
            // Nobody can change it when both belong to the library.
            let is_users = [chosen, a]
                .iter()
                .any(|a| !self.w.comes_with_compiler(a.cand.sym));
            if i != best && is_users && self.compare_fit(chosen, a)? == Ordering::Equal {
                return self.warn_about_count(span, chosen.cand, a.cand);
            }
        }
        Ok(())
    }
    /// The next version of the language takes such a call for one that fits several functions.
    pub(crate) fn warn_about_count(&mut self, span: Span, chosen: Cand, other: Cand) -> Res<()> {
        let mut d = Diag::warning(
            40021,
            span,
            "two declarations fit here, and only their number of generic parameters decides",
        );
        for (c, what) in [
            (chosen, "this one is used"),
            (other, "this one fits as well"),
        ] {
            let sig = self.w.signature(c.sym, c.outer)?;
            d = d.note(self.w.syms[c.sym].span, text!("{what}: {sig}"));
        }
        let how = match self.w.implicit_cost(chosen.sym) {
            Some(_) => "give the one that is meant a lower cost, as in '__implicit_conversion(50)'",
            None => "write '[OverloadRank(1)]' in front of the one that is meant",
        };
        self.report(d.help(text!("{how}; language version 202c does not decide this")));
        Ok(())
    }
    /// The steps from the code out to a scope that also holds the declaration, and from there to the declaration.
    /// What other modules declare is further away than everything in this one.
    fn distance_to(&self, s: Sym) -> usize {
        let around = |s: Sym| {
            let next = |&s: &Sym| Some(self.w.syms[s].parent).filter(|p| !p.is_none());
            core::iter::successors(Some(s), next)
        };
        let ways = around(s).enumerate().find_map(|(down, at)| {
            let up = around(self.scope).position(|scope| scope == at)?;
            Some(up + down)
        });
        ways.unwrap_or(usize::MAX)
    }
    /// Compares where two candidates are declared.
    fn compare_place(&mut self, one: &Attempt, other: &Attempt) -> Res<Ordering> {
        let (a, b) = (&one.cand, &other.cand);
        let parent = |s: &Self, c: &Cand| s.w.syms[c.sym].parent;
        let (pa, pb) = (parent(self, a), parent(self, b));
        let wanted = |s: &Self, p: Sym| s.w.kind(p) == Kind::Interface;
        let (ra, rb) = (wanted(self, pa), wanted(self, pb));
        if ra != rb && !a.free && !b.free {
            return Ok(ra.cmp(&rb));
        }
        // `extern` announces a definition elsewhere. A function with other parameters is not that definition.
        let (ea, eb) = (
            self.w.has(a.sym, flag::EXTERN),
            self.w.has(b.sym, flag::EXTERN),
        );
        let mut pairs = one.params.iter().zip(&other.params);
        if ea != eb
            && one.params.len() == other.params.len()
            && pairs.all(|(x, y)| x.pass == y.pass && self.w.same_type(x.ty, y.ty))
        {
            return Ok(ea.cmp(&eb));
        }
        if a.free != b.free {
            return Ok(a.free.cmp(&b.free));
        }
        let ext = |s: &Self, p: Sym| s.w.kind(p) == Kind::Extension;
        let (xa, xb) = (ext(self, pa), ext(self, pb));
        if xa != xb {
            return Ok(xa.cmp(&xb));
        }
        if xa {
            let (x, y) = (
                self.w.has(pa, flag::HAS_GENERICS),
                self.w.has(pb, flag::HAS_GENERICS),
            );
            if x != y {
                return Ok(x.cmp(&y));
            }
        }
        if pa == pb {
            let is_type = !matches!(self.w.kind(pa), Kind::Module | Kind::Namespace);
            if is_type && (self.has_own_params(a.sym)? || self.has_own_params(b.sym)?) {
                // Upstream takes a generic member for one of another type, which the member that it sees first hides, and the other way around.
                // Not even a rank changes that, so another order here would silently call another function.
                return Ok(b.sym.cmp(&a.sym));
            }
            return Ok(Ordering::Equal);
        }
        // The member of a derived type or interface hides that of its base.
        for (p, q, better) in [(pa, pb, Ordering::Less), (pb, pa, Ordering::Greater)] {
            if self.w.derives_from(p, q)? {
                return Ok(better);
            }
        }
        // A subscript that can do more wins.
        if self.w.kind(a.sym) == Kind::Subscript {
            let n = |s: &Self, c: &Cand| s.w.accessors(c.sym).len();
            return Ok(n(self, b).cmp(&n(self, a)));
        }
        Ok(Ordering::Equal)
    }

    /// Converts the arguments and builds the call.
    fn finish(&mut self, a: &Attempt, args: &[NodeId], span: Span) -> Res<NodeId> {
        let c = a.cand;
        let g = self.w.generics(c.sym)?;
        let sig = self.w.sig(c.sym)?;
        let (this, result, throws, declared) = {
            let s = &self.w.sig_table[sig];
            (s.this, s.result, s.throws, s.params.clone())
        };
        let mut func = self.member_ref(c, a.args)?;
        let result = self.w.fill(result, a.args)?;
        // The functions among the arguments, by the generic parameters that stand for them.
        let mut functions: List<(u32, TermId)> = List::new();
        let mut defaults: List<NodeId> = List::new();
        if self.is_bad_shape(result, span) {
            return Ok(self.error_node(span));
        }
        let mut all = List::new();
        if this.is_some()
            && let Some(n) = c.this
        {
            if matches!(this, Some(Pass::Out | Pass::InOut)) {
                self.check_shared_write(n, Some((c.sym, None)));
                if c.proof.is_none() {
                    self.check_lost_change(c.sym, n, span);
                }
            }
            all.push(n);
        }
        let mut given = args.iter().copied();
        let mut wanted = a.params.iter().zip(&a.declared).peekable();
        for (i, p) in declared.iter().enumerate() {
            let is_pack = self.w.terms.is_pack_type(p.ty);
            let mut entries = List::new();
            while let Some((p, _)) = wanted.next_if(|(_, d)| **d == i) {
                entries.push(match given.next() {
                    Some(n) => {
                        self.check_memory_of_argument(c.sym, p, n)?;
                        let value = if p.pass.writes() {
                            let n = self.boxed(n, p.ty);
                            if p.pass != Pass::Ref {
                                self.check_shared_write(n, Some((c.sym, p.decl)));
                            }
                            let up = self.steps_to_part(n, p.ty)?;
                            let n = self.upcast(n, up)?;
                            self.place_as(n, p.ty)
                        } else {
                            self.convert(n, p.ty, Site::Argument)?
                        };
                        let is_fine = self.check_shared_argument(p, n, value)
                            && self.check_location(c.sym, p, n);
                        match is_fine {
                            true => value,
                            false => self.error_node(span),
                        }
                    }
                    None => {
                        let index = i as u32;
                        let n = self.node(NodeKind::DefaultArg { func, index }, p.ty, span);
                        defaults.push(n);
                        n
                    }
                });
            }
            let is_function = |n: &&NodeId| self.w.is_function(self.ty(**n));
            if is_pack && let Some(&n) = entries.iter().find(is_function) {
                let what = "a function as an element of a pack";
                return Ok(self.unsupported(
                    self.span(n),
                    what,
                    "call the functions one by one, or pass structs with a method",
                ));
            }
            if is_pack && !entries.iter().any(|&n| self.is_error(n)) {
                let ty = self.w.fill(p.ty, a.args)?;
                all.push(self.make_pack(&entries, ty, span));
            } else {
                if let (Some(k), &[n]) = (self.w.function_of_param(g, p), &entries[..]) {
                    let f = match self.t.nodes[n].kind {
                        NodeKind::DefaultArg { .. } => {
                            let f = self.w.default_callee(c.sym, p)?;
                            self.w.fill(f, a.args)?
                        }
                        _ => self.given_function(n),
                    };
                    functions.push((k, f));
                } else if let Some(&n) = entries.iter().find(|&&n| self.w.is_function(self.ty(n))) {
                    let what = "a function as the value of a generic type";
                    return Ok(self.unsupported(
                        self.span(n),
                        what,
                        "pass a struct with a method, and ask for an interface that has the method",
                    ));
                }
                all.extend(entries);
            }
        }
        if !self.w.is_operator(c.sym) {
            self.check_aliases(c.sym, &a.params, args);
        }
        if !functions.is_empty() {
            let mut args = List::from(self.w.terms.list(a.args));
            for (k, f) in functions {
                args[k as usize] = f;
            }
            let args = self.w.terms.add_list(&args);
            func = self.member_ref(c, args)?;
            // The default of one parameter may call the function that another one takes.
            for n in defaults {
                if let NodeKind::DefaultArg { func: f, .. } = &mut self.t.nodes[n].kind {
                    *f = func;
                }
            }
        }
        // What `...` takes.
        all.extend(given);
        if all.iter().any(|&n| self.is_error(n)) {
            return Ok(self.error_node(span));
        }
        if self
            .w
            .magic
            .get(&c.sym)
            .is_some_and(|&m| self.w.name(m) == "static_assert")
        {
            // The finished program answers the others.
            if let Some(t) = self.fold(all[0])? {
                all[0] = self.constant_node(t, TermId::BOOL, self.span(all[0]));
            }
        }
        let args = self.refs(&all);
        if self.w.kind(c.sym) == Kind::Subscript {
            let place = self.place_of_access(c.sym, all.first().copied());
            return Ok(self.placed(NodeKind::Access { member: func, args }, result, span, place));
        }
        // Some library functions name a place, such as the bytes at an offset of a raw buffer.
        let place = match self.w.ops.get(&c.sym).copied() {
            _ if self.w.gives_place(c.sym)? => self.w.place_given(c.sym)?,
            Some((op, _)) if op.gives_address() => Place::Var,
            _ => Place::Value,
        };
        let call = self.placed(NodeKind::Call { func, args }, result, span, place);
        let whole = match c.this {
            // Which function this is depends on the value, even though the function does not get it.
            Some(n) if this.is_none() && matches!(self.t.nodes[n].kind, NodeKind::Open(_)) => {
                self.placed(NodeKind::Comma(n, call), result, span, place)
            }
            _ => call,
        };
        if throws != TermId::VOID {
            let throws = self.w.fill(throws, a.args)?;
            self.uncovered.push((whole, throws));
        }
        Ok(whole)
    }
    /// A place that a function writes to under the type of its parameter.
    pub(crate) fn place_as(&mut self, n: NodeId, ty: TermId) -> NodeId {
        let node = self.t.nodes[n];
        if node.ty == ty {
            return n;
        }
        self.placed(NodeKind::Retype(n), ty, node.span, node.place)
    }

    // Messages.

    /// Says that a struct without constructors does not take this number of arguments.
    pub(crate) fn report_field_count(
        &mut self,
        t: TermId,
        given: &Given,
        got: usize,
        span: Span,
    ) -> Res<()> {
        let (name, fields) = (self.show(t), &given.types);
        let mut sig = text!("{name}(");
        for (i, &f) in fields.iter().enumerate() {
            if i > 0 {
                sig.push_str(", ");
            }
            sig.push_str(&self.show(f));
        }
        sig.push(')');
        let mut d = Diag::error(
            39999,
            span,
            count_text("arguments", got, given.least, fields.len()),
        );
        if let Some((s, _)) = self.w.head(t) {
            let at = self.w.syms[s].span;
            let each = if fields.is_empty() {
                ""
            } else {
                ", one for each field"
            };
            d = d.note_code(40011, at, text!("candidate: {sig}{each}"));
        }
        let access = self.access_to(t);
        if got > fields.len()
            && let Some(f) = self.hidden_field(t, access, true)?
        {
            d = self.name_hidden(t, f, d);
        }
        if got > fields.len()
            && let Parts::Fields(_, all) = self.parts(t)?
            && let Some(&(f, _)) = all.iter().find(|f| self.w.has(f.0, CONSTANT))
        {
            let what = text!(
                "'{}' never changes, so a list or a call cannot set it",
                self.w.sym_name(f)
            );
            d = d.note(self.w.syms[f].span, what);
        }
        let d = self.hint_at_bits(d, t)?;
        self.report(d);
        Ok(())
    }
    fn arg_types(&self, args: &[NodeId]) -> Text {
        let mut t = Text::from("(");
        for (i, &n) in args.iter().enumerate() {
            if i > 0 {
                t.push_str(", ");
            }
            let ty = match self.ty(n) {
                TermId::INIT_LIST => Text::from("{...}"),
                ty => self.show(ty),
            };
            t.push_str(&ty);
        }
        t.push(')');
        t
    }
    /// Reports why the only candidate, or the only one that came far, cannot be called.
    fn report_one(&mut self, a: &Attempt, args: &[NodeId], span: Span, name: Span) -> Res<()> {
        let s = a.cand.sym;
        let sig = self.w.signature(s, a.cand.outer)?;
        let at = self.w.syms[s].span;
        let who = self.w.called(s);
        let d = match a.problem {
            Problem::Argument { .. } => {
                // The conversion itself says best what is wrong, including the parts of a list.
                for (&n, p) in args.iter().zip(&a.params) {
                    self.convert(n, p.ty, Site::Argument)?;
                }
                return Ok(());
            }
            Problem::Count { least, most } => {
                // The generic arguments come from the others, so with too many of those there is no function yet.
                let is_open = self.w.has(s, flag::HAS_GENERICS) && a.cand.given.is_empty();
                let number = match args.len() > most && is_open {
                    true => 30438,
                    false => 39999,
                };
                let what = count_text("arguments", args.len(), least, most);
                Diag::error(number, name, what)
            }
            Problem::Unsolved(e) if let Some((number, why)) = self.w.size_message(e) => {
                let g = self.w.generics(s)?;
                let g = &self.w.generics_table[g];
                let own = &g.params[g.outer as usize..(g.outer + g.own) as usize];
                let singles = own.iter().filter(|p| !p.kind.is_pack()).count();
                // A pack that the program writes is wrong where it is written, and one that comes from the arguments is wrong where they are.
                let (number, at) = match (a.cand.given.len() > singles, e) {
                    (true, _) => (number, name),
                    (false, Unsolved::Empty | Unsolved::MaybeEmpty) => (30440, span),
                    (false, _) => (number, span),
                };
                let token = match at == name {
                    true => self.w.sources.first_word(name),
                    false => self.token_of(at),
                };
                let d = Diag::error(number, at, why).token(token);
                match number {
                    30440 => {
                        let asked = g.params.iter().find(|p| p.kind == ParamKind::NonEmpty);
                        let asked = asked.map_or(name, |p| p.span);
                        d.note(self.w.sources.first_word(asked), "the constraint is here")
                    }
                    _ => d,
                }
            }
            Problem::Unsolved(Unsolved::Conflict(i, x, y))
                if let (Some(x), Some(y)) = (self.w.elements(x), self.w.elements(y))
                    && x.len() != y.len() =>
            {
                let (x, y) = (x.len(), y.len());
                let g = self.w.generics(s)?;
                let pack = self.w.generics_table[g].params[i as usize].name;
                let pack = text!("{}", self.w.name(pack));
                Diag::error(
                    30438,
                    name,
                    text!("{who} cannot be called with {}", self.arg_types(args)),
                )
                .here(text!(
                    "the arguments give the pack '{pack}' once {x} and once {y} elements"
                ))
            }
            Problem::GenericCount { most: 0, .. } => {
                Diag::error(39999, name, text!("{who} is not generic"))
                    .help("remove the arguments in '<...>'")
            }
            Problem::GenericCount { given, most } => {
                let what = count_text("generic arguments", given, 0, most);
                Diag::error(39999, name, what)
            }
            Problem::Given => {
                let g = self.w.generics(s)?;
                let given = List::from(self.t.args(a.cand.given));
                self.give_args(&mut Infer::new(self.w, g), g, &given)?;
                return Ok(());
            }
            Problem::Unsolved(Unsolved::Proof(t, i)) if self.is_box_of(t, i)? => {
                self.not_static(s, t, span);
                return Ok(());
            }
            Problem::Unsolved(Unsolved::Proof(t, i)) => {
                let why = self.explain_proof(t, i);
                Diag::error(38029, name, why)
            }
            Problem::Unsolved(Unsolved::Missing { param, .. }) if self.is_this(s, param)? => {
                let owner = text!("{}", self.w.sym_name(self.w.syms[s].parent));
                let what = text!(
                    "{who} belongs to the types that conform to '{owner}', but no type is given here"
                );
                let help = text!("write the name of such a type in the place of the interface");
                Diag::error(39999, name, what).help(help)
            }
            Problem::Unsolved(e) => {
                let g = self.w.generics(s)?;
                let why = self.explain(g, e);
                // When the program writes all arguments, these are wrong. Otherwise the call does not lead to any that fit.
                let own = self.w.generics_table[g].own as usize;
                let is_written = own > 0 && a.cand.given.len() == own;
                let asked = e.constraint(&self.w.generics_table[g]);
                let number = match e {
                    Unsolved::Missing { asked: false, .. } => 30439,
                    Unsolved::Conflict(..) => 30442,
                    _ => match asked {
                        Some((_, number)) if is_written => number,
                        Some(_) => 30440,
                        None => 39999,
                    },
                };
                let d = Diag::error(
                    number,
                    name,
                    text!("{who} cannot be called with {}", self.arg_types(args)),
                )
                .here(why);
                match (number, asked.map(|(p, _)| p.span)) {
                    (38029 | 38042 | 38043, _) => d.token(self.w.sources.first_word(name)),
                    (30440, Some(at)) => d.note(at, "the constraint is here"),
                    _ => d,
                }
            }
            Problem::NotAPlace(_) => {
                for (&n, p) in args.iter().zip(&a.params) {
                    if !p.pass.writes() || self.is_place_for(n, p.ty)? {
                        continue;
                    }
                    let (ty, here) = (self.ty(n), self.span(n));
                    let (from, to) = (self.show(ty), self.show(p.ty));
                    let is_boxed = matches!(self.w.terms.get(p.ty), Term::Dyn(_))
                        && !self.w.terms.has_opened(ty);
                    let is_var = self.t.nodes[n].place == Place::Var;
                    let place = self.token_of(here);
                    let mut d = if is_boxed {
                        Diag::error(
                            30077,
                            span,
                            text!("{who} writes a value of the interface '{to}', but this variable can only have values of type '{from}'"),
                        )
                        .label(here, "this variable")
                        .help(text!("give {who} a type parameter with the constraint '{to}', or make the variable one of type '{to}'"))
                        .token(self.token_of(span))
                    } else {
                        let what = if is_var {
                            text!(
                                "{who} writes a value of type '{to}', but this variable has the type '{from}'"
                            )
                        } else {
                            text!("{who} writes to this argument, so it has to be a variable")
                        };
                        let d = Diag::error(30047, place, what);
                        match is_var {
                            true => d,
                            false => self.explain_fixed(d, n),
                        }
                    };
                    if !is_boxed && from != to && self.steps_to_part(n, p.ty)? == 0 {
                        d = self.note_cast(d, place, ty, p.ty, p.pass);
                    }
                    self.report(d.note_code(40011, at, text!("candidate: {sig}")));
                }
                return Ok(());
            }
            Problem::FixedThis => self.fixed_value(&who, a.cand.this, span)?,
            Problem::NoThis => Diag::error(
                30100,
                name,
                text!("{who} belongs to a value, but there is no value here"),
            ),
            Problem::None => return Ok(()),
        };
        let d = match a.problem {
            Problem::NoThis => d.token(self.token_of(name)),
            Problem::GenericCount { .. } => d.token(self.token_of(name)),
            _ if d.token.is_some() => d,
            // The arguments that the program wrote are looked at before the call.
            Problem::Unsolved(Unsolved::Proof(..)) if !a.cand.given.is_empty() => {
                d.token(self.w.sources.first_word(name))
            }
            _ => d.token(self.token_of(span)),
        };
        self.report(d.note_code(40011, at, text!("candidate: {sig}")));
        Ok(())
    }
    /// `!`, `&&` and `||` take whatever converts to a `bool`, so reports the operands that do not. Gives whether there was one.
    fn report_no_truth(&mut self, op: Sym, tried: &[Attempt], args: &[NodeId]) -> Res<bool> {
        let is_own = |a: &Attempt| !self.w.has(a.cand.sym, flag::LIBRARY);
        // With an operator of the program, or with numbers, there would be several ways to read it.
        if !matches!(self.w.sym_name(op), "!" | "&&" | "||")
            || tried.iter().any(is_own)
            || args.iter().any(|&n| self.w.shape(self.ty(n)).is_some())
        {
            return Ok(false);
        }
        let mut any = false;
        for &n in args {
            if !self.fits(n, TermId::BOOL)? {
                self.refuse(n, TermId::BOOL)?;
                any = true;
            }
        }
        Ok(any)
    }
    fn report_none(
        &mut self,
        tried: &[Attempt],
        args: &[NodeId],
        span: Span,
        name: Span,
    ) -> Res<()> {
        let first = tried.first().map(|a| a.cand.sym);
        let what = match first.map(|s| (self.w.kind(s), s)) {
            Some((Kind::Ctor, _)) => Text::from("constructor"),
            Some((Kind::Subscript, _)) => Text::from("subscript"),
            Some((_, s)) => text!("'{}'", self.w.sym_name(s)),
            None => Text::new(),
        };
        let types = self.arg_types(args);
        let is_fixed = |a: &Attempt| matches!(a.problem, Problem::GenericCount { most: 0, .. });
        let operator = first.filter(|&s| self.is_infix(s));
        if let Some(s) = operator {
            let name = text!("{}", self.w.sym_name(s));
            if self.report_no_truth(s, tried, args)? || self.report_list(&name, args)? {
                return Ok(());
            }
        }
        let mut d = if let Some(s) = operator {
            let (name, is_behind) = (
                text!("{}", self.w.sym_name(s)),
                self.w.has(s, flag::POSTFIX),
            );
            self.no_operator(&name, is_behind, args, span)?
        } else if tried.iter().all(is_fixed) {
            Diag::error(39999, name, text!("no {what} is generic"))
                .token(self.token_of(name))
                .help("remove the arguments in '<...>'")
        } else {
            let message = text!("no {what} takes arguments of type {types}");
            Diag::error(39999, name, message).token(self.token_of(span))
        };
        // Those that came furthest are most likely what was meant. Another number of arguments is only worth a word when all have one.
        let most = tried.iter().map(|a| a.stage).max().unwrap_or(Stage::Arity);
        // A member of the type says all that the requirement which it fulfils would say.
        let has_own = tried.iter().any(|a| a.cand.proof.is_none());
        let mut order: List<usize> = (0..tried.len())
            .filter(|&i| !has_own || tried[i].cand.proof.is_none())
            .filter(|&i| most == Stage::Arity || tried[i].stage > Stage::Arity)
            .collect();
        if operator.is_some() {
            // The library has functions for all numbers, and another type has nothing to do with this one.
            for i in core::mem::take(&mut order) {
                let c = tried[i].cand;
                if !self.w.has(c.sym, flag::LIBRARY) && self.is_about(c, args)? {
                    order.push(i);
                }
            }
        }
        order.sort_by(|&x, &y| tried[y].stage.cmp(&tried[x].stage).then(x.cmp(&y)));
        for &i in order.iter().take(LISTED) {
            let a = &tried[i];
            let at = self.w.syms[a.cand.sym].span;
            // What keeps the call from a candidate has a number of its own, when it is the type of an argument or a constraint.
            let (mut reason, mut constraint) = (None, None);
            let sig = self.w.signature(a.cand.sym, a.cand.outer)?;
            let is_var = |i: usize| self.t.nodes[args[i]].place == Place::Var;
            let problem = match a.problem {
                // A conversion would make it fit, but what the function writes would be lost in it.
                Problem::NotAPlace(index) if is_var(index) => Problem::Argument {
                    index,
                    wanted: a.params[index].ty,
                },
                other => other,
            };
            let why = match problem {
                Problem::Argument { index, wanted } => {
                    let (is, wanted) = (self.show(self.ty(args[index])), self.show(wanted));
                    let what = text!("argument {} is '{is}' instead of '{wanted}'", index + 1);
                    reason = Some((40018, at, what));
                    Text::new()
                }
                Problem::Unsolved(Unsolved::Proof(t, i)) => {
                    reason = Some((40022, self.token_of(span), self.explain_proof(t, i)));
                    Text::new()
                }
                Problem::Unsolved(e) => {
                    let g = self.w.generics(a.cand.sym)?;
                    let what = self.explain(g, e);
                    match e.constraint(&self.w.generics_table[g]) {
                        Some((p, _)) => {
                            reason = Some((40023, self.token_of(span), what));
                            constraint = Some(p.span);
                            Text::new()
                        }
                        None => text!(": {what}"),
                    }
                }
                Problem::Count { .. } => Text::from(": the number of arguments differs"),
                Problem::GenericCount { most: 0, .. } => Text::from(": it is not generic"),
                Problem::GenericCount { .. } => {
                    Text::from(": the number of generic arguments differs")
                }
                Problem::Given => Text::from(": the arguments in '<...>' do not fit"),
                Problem::NotAPlace(index) => {
                    text!(
                        ": it writes to argument {}, which is no variable",
                        index + 1
                    )
                }
                Problem::FixedThis => Text::from(": it changes 'this', which is fixed here"),
                Problem::NoThis => Text::from(": it belongs to a value, and there is none here"),
                Problem::None => Text::new(),
            };
            d = d.note_code(40011, at, text!("candidate: {sig}{why}"));
            if let Some((code, at, what)) = reason {
                d = d.note_code(code, at, what);
            }
            if let Some(at) = constraint {
                d = d.note(at, "the constraint is here");
            }
        }
        if order.len() > LISTED {
            let left = order.len() - LISTED;
            d = d.note_code(
                40015,
                self.token_of(span),
                text!("{left} more candidates are not shown"),
            );
        }
        self.report(d);
        Ok(())
    }
    /// Says that an argument has to be converted, so that nothing could be written through the result.
    pub(crate) fn note_cast(
        &self,
        d: Diag,
        at: Span,
        from: TermId,
        to: TermId,
        pass: Pass,
    ) -> Diag {
        let is_int = |t: TermId| {
            let s = self.w.element(t).as_scalar();
            matches!(s, Some(Scalar::I32 | Scalar::U32))
        };
        // Upstream writes through casts between these, but not here.
        let has_same_shape = self.w.shape(from).map(|s| s.0) == self.w.shape(to).map(|s| s.0);
        let number = match pass {
            Pass::Ref => 30062,
            _ if has_same_shape && is_int(from) && is_int(to) => 30064,
            _ => 30063,
        };
        let (from, to) = (self.show(from), self.show(to));
        d.note_code(number, at, text!("the argument would be converted from '{from}' to '{to}' first, and nothing could be written back through that"))
    }
    fn explain_proof(&self, t: TermId, interface: TermId) -> Text {
        let (t, i) = (self.show(t), self.show(interface));
        text!("'{t}' does not conform to '{i}', which the generic parameter asks for")
    }
    fn report_ambiguous(
        &mut self,
        tried: &[Attempt],
        args: &[NodeId],
        span: Span,
        name: Span,
    ) -> Res<()> {
        let least = tried
            .iter()
            .filter(|a| a.stage == Stage::Fits)
            .map(|a| a.cost)
            .min()
            .unwrap_or(0);
        let types = self.arg_types(args);
        let is_ctor = |a: &Attempt| self.w.syms[a.cand.sym].name == self.w.attrs.ctor;
        // A constructor with one argument is a conversion of it.
        let (code, token) = match args {
            &[n] if tried.iter().all(is_ctor) => (30080, self.span(n)),
            _ => (39999, self.token_of(span)),
        };
        // Upstream gives the candidates of a call the number of the message. A list has no name in front of it.
        let candidate = if code == 39999 && name != span {
            39999
        } else {
            40011
        };
        let mut d = Diag::error(
            code,
            name,
            text!("more than one function fits arguments of type {types} equally well"),
        )
        .token(token);
        for a in tried
            .iter()
            .filter(|a| a.stage == Stage::Fits && a.cost == least)
            .take(LISTED)
        {
            let sig = self.w.signature(a.cand.sym, a.cand.outer)?;
            let at = self.w.syms[a.cand.sym].span;
            d = d.note_code(candidate, at, text!("candidate: {sig}"));
        }
        d = d.help("convert the arguments to the types of the function that is meant");
        self.report(d);
        Ok(())
    }
    /// Whether the conversion of an argument is possible without being written.
    pub(crate) fn fits(&mut self, n: NodeId, ty: TermId) -> Res<bool> {
        Ok(self
            .cost_of(n, ty, Site::Argument)?
            .is_some_and(|c| c < EXPLICIT))
    }
    /// Whether a type is a whole number of any size.
    pub(crate) fn is_int(&self, t: TermId) -> bool {
        t.as_scalar().is_some_and(Scalar::is_int)
    }
}

fn count_text(what: &str, got: usize, least: usize, most: usize) -> Text {
    let (given, few) = (if got == 1 { "is" } else { "are" }, got < least);
    let bound = match (least == most, few) {
        (true, _) => "",
        (_, true) => "at least ",
        (_, false) => "at most ",
    };
    let wanted = if few { least } else { most };
    let needed = if wanted == 1 { "is" } else { "are" };
    text!(
        "too {} {what}: {got} {given} given, and {bound}{wanted} {needed} needed",
        if few { "few" } else { "many" }
    )
}
