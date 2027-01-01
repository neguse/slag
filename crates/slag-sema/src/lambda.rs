//! Lambdas: `(int x) => x * scale`.
//!
//! A lambda is a value of a struct of its own. The struct has a field for each variable that the body takes from the code around it, and an `operator()` with the body.
//! Only the body says what the fields and the result are. So it is checked where the lambda stands, and everything that is known about the struct is written down then.

use crate::check::{Entry, Fx, Jump};
use crate::fold::Answers;
use crate::query::pass_of;
use crate::shared::is_shared;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Name, Range, Span, Text, text};
use slag_ir::{Pass, Sym, Term, TermId};
use slag_syntax::{DeclId, ExprId, MemberId, StmtId, Word};

/// What belongs to the code around a lambda while the body of the lambda is checked.
pub(crate) struct Around {
    tree: Tree,
    answers: Answers,
    jumps: List<Jump>,
    throws: TermId,
    uncovered: List<(NodeId, TermId)>,
    own_result: Option<LocalId>,
    expansions: List<List<TermId>>,
    cx: GenericsId,
    block_start: usize,
    in_defer: bool,
    starts_loop: bool,
    wants_commas: bool,
    /// Where the names of the lambda begin. It has to take the variables before them with it.
    names: usize,
    /// The `=>` of the lambda.
    arrow: Span,
    /// The struct of the lambda.
    owner: Sym,
    taken: List<Taken>,
    /// The type of the first `return`, which all others need too.
    result: Option<TermId>,
}

impl Around {
    /// Whether the variable with this place among the names belongs to the code around.
    pub(crate) fn starts_after(&self, at: usize) -> bool {
        self.names > at
    }
    pub(crate) fn tree(&self) -> &Tree {
        &self.tree
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Source {
    /// The variable with this place among the names.
    Variable(usize),
    This,
}

/// Something from the code around that a lambda has in a field.
#[derive(Clone, Copy)]
struct Taken {
    source: Source,
    field: Sym,
}

impl World {
    /// Whether a function is what the struct of a lambda does when it is called.
    pub fn is_lambda(&self, f: Sym) -> bool {
        self.lambda_bodies.contains_key(&f)
    }
}

impl Fx<'_> {
    pub(crate) fn lambda(&mut self, decl: DeclId, body: StmtId, span: Span) -> Res<NodeId> {
        let n = self.value_of_lambda(decl, body, span)?;
        // A body does this at its end, and outside of bodies nobody else knows what a lambda declares.
        if self.body.is_none() && self.lambdas.is_empty() {
            self.check_declared()?;
        }
        Ok(n)
    }
    fn value_of_lambda(&mut self, decl: DeclId, body: StmtId, span: Span) -> Res<NodeId> {
        let owner = self.lambda_struct(decl)?;
        self.declared.insert(owner);
        let call = self.w.children_of(owner)[0];
        let g = self.w.generics(call)?;
        self.lambdas.push(Around {
            tree: core::mem::take(&mut self.t),
            answers: core::mem::take(&mut self.answers),
            jumps: core::mem::take(&mut self.jumps),
            // Nothing can say that a lambda throws.
            throws: core::mem::replace(&mut self.throws, TermId::VOID),
            uncovered: core::mem::take(&mut self.uncovered),
            own_result: self.own_result.take(),
            expansions: core::mem::take(&mut self.expansions),
            cx: core::mem::replace(&mut self.cx, g),
            block_start: core::mem::replace(&mut self.block_start, self.names.len()),
            in_defer: core::mem::take(&mut self.in_defer),
            starts_loop: core::mem::take(&mut self.starts_loop),
            wants_commas: core::mem::take(&mut self.wants_commas),
            names: self.names.len(),
            arrow: self.token_of(span),
            owner,
            taken: List::new(),
            result: None,
        });
        let params = self.ast.decls[self.w.syms[call].decl].params;
        // The types of the parameters belong to the code around, so a name of the struct there does not take `this` with it.
        let this = self.this.take();
        let params = self.lambda_params(call, params)?;
        self.this = this;
        let root = self.stmt(body)?;
        self.report_uncovered();
        let around = self
            .lambdas
            .pop()
            .expect("only this function takes it away");
        self.names.truncate(around.names);
        let tree = core::mem::replace(&mut self.t, around.tree);
        self.answers = around.answers;
        self.jumps = around.jumps;
        self.throws = around.throws;
        self.uncovered = around.uncovered;
        self.own_result = around.own_result;
        self.expansions = around.expansions;
        self.cx = around.cx;
        self.block_start = around.block_start;
        self.in_defer = around.in_defer;
        self.starts_loop = around.starts_loop;
        self.wants_commas = around.wants_commas;

        let ty = self.w.self_ref(owner)?;
        let result = self.lambda_result(around.result.unwrap_or(TermId::VOID), span)?;
        let locals = Range::new(0, params.len() as u32);
        let is_known = |t| !self.w.terms.has_error(t);
        let is_known = is_known(result) && params.iter().all(|p| is_known(p.ty));
        if is_known {
            self.conform_to_func(owner, &params, result);
        }
        let sig = self.w.sig_table.push(Sig {
            params,
            result,
            throws: TermId::VOID,
            this: Some(Pass::In),
            this_type: ty,
            variadic: false,
            gives_place: false,
            place_is_fixed: false,
            no_diff_result: false,
            no_diff_this: false,
        });
        // Without it the types would be looked up again, at a place where the names of the function are not known.
        self.w.sigs.insert(call, Fact::Done(sig));
        // What nobody knows about a lambda with a mistake would only lead to more messages.
        if !is_known {
            return Ok(self.error_node(span));
        }
        let checked = Checked {
            tree,
            params: locals,
            root: Some(root),
            ..Checked::default()
        };
        self.w.lambda_bodies.insert(call, checked);

        // A lambda around this one takes the same variables, to have them here.
        let at = self.lambdas.last().map_or(around.arrow, |a| a.arrow);
        let mut fields = List::new();
        for t in around.taken {
            fields.push(match t.source {
                Source::Variable(i) => self.variable(i, at)?,
                Source::This => self.this_node(at)?,
            });
        }
        let fields = self.refs(&fields);
        Ok(self.node(NodeKind::Make(fields), ty, span))
    }
    /// The struct for a lambda. A body that is checked again has to find the same one.
    fn lambda_struct(&mut self, d: DeclId) -> Res<Sym> {
        let before = self.lambda_counts.iter().map(|(_, n)| n).sum();
        // The same lambda is another one in each copy of a loop that runs while the program is compiled.
        let count = self.lambda_counts.get_or_insert_with(d, || 0);
        let copy = *count;
        *count += 1;
        let unit = self.unit_inside();
        let key = (self.scope, unit, d, copy);
        if let Some(&s) = self.w.lambdas.get(&key) {
            return Ok(s);
        }
        let ast = self.ast.clone();
        let s = self
            .w
            .declare(unit, &ast, d, self.scope)
            .expect("the parser has made a struct");
        // Outside of bodies the questions come in any order, so a number would change with what else has been asked.
        let name = match self.body {
            Some(_) => self.name_in_body(before),
            None => Text::from("_slang_Lambda_"),
        };
        self.w.syms[s].name = self.w.names.add(&name);
        self.w.syms[s].flags |= flag::LOCAL;
        self.w.lambdas.insert(key, s);
        Ok(s)
    }
    /// The name of a lambda in this body, which comes after so many others.
    fn name_in_body(&self, before: u32) -> Text {
        // Upstream counts the members of the function before it, and the parameters are among them.
        let params = match self.w.kind(self.scope) {
            Kind::Func | Kind::Ctor => self.w.decl(self.scope).params.len(),
            _ => 0,
        };
        let number = params + before as usize;
        match self.w.sym_name(self.scope) {
            "" => text!("_slang_Lambda_{number}"),
            f => text!("_slang_Lambda_{f}_{number}"),
        }
    }
    /// Declares the parameters. Their types can be those that the code around has declared.
    fn lambda_params(&mut self, call: Sym, members: Range<MemberId>) -> Res<List<Param>> {
        let ast = self.ast.clone();
        let g = self.cx;
        let mut out: List<Param> = List::new();
        for &d in ast.members(members) {
            let decl = &ast.decls[d];
            let mut pass = pass_of(ast.mods(d));
            let ty = match decl.ty {
                Some(e) => {
                    let t = self.value_type(e)?;
                    let t = self.w.not_void(t, ast.expr_spans[e]);
                    let t = self.w.with_modifiers(t, &ast, d);
                    let t = self.w.outside(t, decl.name_span)?;
                    self.w.spread(call, t)?
                }
                None => TermId::ERROR,
            };
            if self.w.terms.is_pack_type(ty) {
                self.w.check_pack_pass(pass, ast.mods(d), decl.name_span);
                pass = Pass::In;
            }
            let p = Param {
                name: decl.name,
                ty,
                pass,
                has_default: decl.init.is_some(),
                no_diff: ast.has(d, Word::NoDiff) || crate::diff::is_no_diff(&ast, decl.ty),
                is_shared: is_shared(ast.mods(d)),
                is_constant: false,
                span: decl.name_span,
                decl: Some(d),
            };
            self.declare_param(g, &p, &ast);
            out.push(p);
        }
        Ok(out)
    }
    /// The result type, if a struct outside of this code can have it.
    fn lambda_result(&mut self, ty: TermId, span: Span) -> Res<TermId> {
        let Some(interface) = self.w.opened_in(ty)? else {
            return Ok(ty);
        };
        let i = self.show(interface);
        let token = self.token_of(span);
        self.report(
            Diag::error(
                30628,
                span,
                text!("the result of this lambda depends on which type a value of '{i}' has inside, which nobody who calls it knows"),
            )
            .token(token)
            .help(text!("convert it to an interface first, as in 'return (IFoo)value;'")),
        );
        Ok(TermId::ERROR)
    }
    /// Says that the struct fulfils `IFunc`.
    fn conform_to_func(&mut self, owner: Sym, params: &[Param], result: TermId) {
        let interface = self.w.library_type("func", |k| k.func);
        // The interface takes everything by value.
        if interface.is_none() || params.iter().any(|p| p.pass != Pass::In) {
            return;
        }
        let types: List<TermId> = params.iter().map(|p| p.ty).collect();
        let types = self.w.terms.pack(&types);
        let base = self.w.terms.reference(interface, &[result, types]);
        let old = self.w.children_of(owner).iter().copied();
        let old = old.into_iter().find(|&c| self.w.kind(c) == Kind::Base);
        let s = old.unwrap_or_else(|| {
            let data = self.w.syms[owner];
            self.w.add_sym(SymData {
                kind: Kind::Base,
                name: Name::NONE,
                parent: owner,
                index: 0,
                ..data
            })
        });
        self.w.types.insert(s, Fact::Done(base));
    }

    /// `return` in a lambda. The first one says what the type of the result is.
    pub(crate) fn return_from_lambda(&mut self, e: Option<ExprId>, span: Span) -> Res<StepId> {
        let value = match e {
            Some(e) => Some(self.value(e)?),
            None => None,
        };
        let ty = match value {
            Some(n) => self.natural_type(n)?,
            None => TermId::VOID,
        };
        let around = self.lambdas.last_mut().expect("only lambdas come here");
        let result = *around.result.get_or_insert(ty);
        if !self.w.terms.has_error(ty)
            && !self.w.terms.has_error(result)
            && !self.w.equal(self.cx, ty, result)?
        {
            let (t, r) = (self.show(ty), self.show(result));
            let mut d = Diag::error(
                30111,
                self.w.sources.first_word(span),
                text!("this gives a '{t}', but an earlier 'return' of the lambda gives a '{r}'"),
            );
            if result != TermId::VOID && ty != TermId::VOID {
                d = d.help(text!("write '{r}(...)' if that is what you want"));
            }
            self.report(d);
            return Ok(self.step(Step::Return(None)));
        }
        let Some(n) = value else {
            return Ok(self.step(Step::Return(None)));
        };
        if ty == TermId::VOID {
            // Such as `() => f()` for a function without a result.
            let s = self.step(Step::Expr(n));
            let r = self.step(Step::Return(None));
            return Ok(self.sequence(&[s, r]));
        }
        let n = self.convert(n, result, crate::convert::Site::Implicit)?;
        Ok(self.step(Step::Return(Some(n))))
    }

    // Variables of the code around.

    /// The variable with this place among the names.
    pub(crate) fn variable(&mut self, at: usize, span: Span) -> Res<NodeId> {
        let Entry::Local(l) = self.names[at].1 else {
            return Ok(self.error_node(span));
        };
        if self.lambdas.last().is_none_or(|a| !a.starts_after(at)) {
            return Ok(self.local_node(l, span));
        }
        // The first lambda whose names begin later stands directly in the code that has declared it.
        let around = self.lambdas.iter().find(|a| a.starts_after(at));
        let v = around.map_or(&self.t, |a| &a.tree).locals[l];
        if let Some(f) = v.value
            && f != TermId::VOID
            && self.w.is_function(v.ty)
        {
            return Ok(self.node(NodeKind::Func(f), v.ty, span));
        }
        let field = self.take(Source::Variable(at), v.name, v.ty, span)?;
        Ok(match v.value {
            // It has the field all the same, because it is no function without variables for upstream.
            Some(value) if !self.w.is_function(v.ty) => self.constant_node(value, v.ty, span),
            _ => field,
        })
    }
    /// `this` of the code around.
    pub(crate) fn take_this(&mut self, ty: TermId, span: Span) -> Res<NodeId> {
        let name = self.w.names.add("$this");
        self.take(Source::This, name, ty, span)
    }
    fn take(&mut self, source: Source, name: Name, ty: TermId, span: Span) -> Res<NodeId> {
        let around = self.lambdas.last().expect("only lambdas come here");
        let owner = around.owner;
        let known = around.taken.iter().find(|t| t.source == source);
        let field = match known.map(|t| t.field) {
            Some(f) => f,
            None => {
                let index = around.taken.len();
                let ty = self.taken_type(name, ty, span)?;
                let old = self.w.written_fields(owner).get(index).copied();
                let field = old.unwrap_or_else(|| {
                    let data = self.w.syms[owner];
                    self.w.add_sym(SymData {
                        kind: Kind::Field,
                        name,
                        parent: owner,
                        index: index as u32,
                        ..data
                    })
                });
                self.w.types.insert(field, Fact::Done(ty));
                if let Some(around) = self.lambdas.last_mut() {
                    around.taken.push(Taken { source, field });
                }
                field
            }
        };
        let ty = self.w.type_of(field)?;
        if ty.is_error() {
            return Ok(self.error_node(span));
        }
        let this = self.w.self_ref(owner)?;
        let this = self.placed(NodeKind::This, this, span, Place::Fixed);
        Ok(self.placed(
            NodeKind::Field { base: this, field },
            ty,
            span,
            Place::Fixed,
        ))
    }
    /// The type of a variable, if a field can have it.
    fn taken_type(&mut self, name: Name, ty: TermId, span: Span) -> Res<TermId> {
        if let Some(interface) = self.w.opened_in(ty)? {
            let (v, i) = (text!("{}", self.w.name(name)), self.show(interface));
            self.report(
                Diag::error(
                    30627,
                    span,
                    text!("a lambda cannot take '{v}' with it, because its type depends on which type a value of '{i}' has inside"),
                )
                .token(span)
                .help("take the value of the interface with it instead, or what you need from this one"),
            );
            return Ok(TermId::ERROR);
        }
        if self.w.is_unique(ty)? {
            let t = self.show(ty);
            self.report(
                Diag::error(
                    30112,
                    span,
                    text!(
                        "a lambda takes a copy with it, and a value of type '{t}' cannot be copied"
                    ),
                )
                .help("give it to the lambda as a parameter"),
            );
        }
        Ok(ty)
    }
    /// Whether `each` stands in a lambda that is part of what `expand` repeats.
    pub(crate) fn is_in_expanded_lambda(&self) -> bool {
        self.expansions.is_empty() && self.lambdas.iter().any(|a| !a.expansions.is_empty())
    }
}

impl World {
    /// The interface of a value whose hidden type is part of a type.
    fn opened_in(&mut self, ty: TermId) -> Res<Option<TermId>> {
        let mut found = None;
        self.replace_opened(ty, &mut |_, _, interface, _| {
            found.get_or_insert(interface);
            TermId::ERROR
        })?;
        Ok(found)
    }

    // Structs that become functions.

    /// The type of the `operator()` of a struct, if it has exactly one that takes no generic arguments.
    pub(crate) fn type_of_call(&mut self, t: TermId) -> Res<Option<TermId>> {
        let Some((s, args)) = self.head(t) else {
            return Ok(None);
        };
        if self.kind(s) != Kind::Struct {
            return Ok(None);
        }
        let name = self.attrs.call;
        let calls = self.children_of(s).iter().copied();
        let calls: List<Sym> = calls
            .filter(|&c| self.kind(c) == Kind::Func && self.syms[c].name == name)
            .collect();
        let &[call] = &calls[..] else {
            return Ok(None);
        };
        // It cannot be known what the caller would have to add.
        if self.generics_len(call)? != self.generics_len(s)? {
            return Ok(None);
        }
        let sig = self.sig(call)?;
        let sig = self.fill_sig(sig, args)?;
        if sig.throws != TermId::VOID || sig.params.iter().any(|p| p.pass != Pass::In) {
            return Ok(None);
        }
        let params: List<TermId> = sig.params.iter().map(|p| p.ty).collect();
        let params = self.terms.add_list(&params);
        Ok(Some(self.terms.add(Term::Func {
            params,
            result: sig.result,
            throws: TermId::VOID,
        })))
    }
    /// A function that makes a value of a struct without fields and calls it.
    pub(crate) fn caller(&mut self, cx: GenericsId, t: TermId, to: TermId) -> Res<TermId> {
        let n = self.generics_table[cx].params.len() as u32;
        let args = self.terms.identity(n);
        if let Some(&sym) = self.callers.get(&(cx, t, to)) {
            return Ok(self.terms.add(Term::Ref { sym, args }));
        }
        let (Some((s, _)), Term::Func { params, result, .. }) = (self.head(t), self.terms.get(to))
        else {
            return Ok(TermId::ERROR);
        };
        let data = self.syms[s];
        let sym = self.syms.push(SymData {
            kind: Kind::Func,
            parent: s,
            flags: data.flags & flag::LIBRARY | flag::MADE | flag::STATIC,
            ..data
        });
        self.made.insert(sym, Made::Call(t));
        self.generics.insert(sym, Some(cx));
        let params = List::from(self.terms.list(params));
        let params = params.into_iter().map(|ty| Param {
            name: Name::NONE,
            ty,
            pass: Pass::In,
            has_default: false,
            no_diff: false,
            is_shared: false,
            is_constant: false,
            span: data.span,
            decl: None,
        });
        let sig = self.sig_table.push(Sig {
            params: params.collect(),
            result,
            throws: TermId::VOID,
            this: None,
            this_type: TermId::ERROR,
            variadic: false,
            gives_place: false,
            place_is_fixed: false,
            no_diff_result: false,
            no_diff_this: false,
        });
        self.sigs.insert(sym, Fact::Done(sig));
        self.callers.insert((cx, t, to), sym);
        Ok(self.terms.add(Term::Ref { sym, args }))
    }
}

impl Fx<'_> {
    /// A value of a struct without fields as a function. Such a value always does the same.
    pub(crate) fn call_as_function(&mut self, n: NodeId, to: TermId) -> Res<Option<(NodeId, u32)>> {
        let from = self.ty(n);
        let (Term::Func { params, result, .. }, Some(has)) =
            (self.w.terms.get(to), self.w.type_of_call(from)?)
        else {
            return Ok(None);
        };
        let Term::Func {
            params: own,
            result: gives,
            ..
        } = self.w.terms.get(has)
        else {
            return Ok(None);
        };
        let (wanted, own) = (
            List::from(self.w.terms.list(params)),
            List::from(self.w.terms.list(own)),
        );
        if wanted.len() != own.len() {
            return Ok(None);
        }
        for (&a, &b) in wanted.iter().zip(&own) {
            if !self.w.equal(self.cx, a, b)? {
                return Ok(None);
            }
        }
        if let Some((s, _)) = self.w.head(from)
            && (!self.w.written_fields(s).is_empty() || self.w.struct_base(s)?.is_some())
        {
            return Ok(None);
        }
        if !self.w.equal(self.cx, gives, result)?
            && self.conversion_cost(gives, result, false)?.is_none()
        {
            return Ok(None);
        }
        let func = self.w.caller(self.cx, from, to)?;
        let span = self.span(n);
        Ok(Some((self.node(NodeKind::Func(func), to, span), 1)))
    }
    /// The body of a function from [`World::caller`].
    pub(crate) fn call_struct(&mut self, t: TermId, args: &[NodeId], span: Span) -> Res<NodeId> {
        let this = self.construct(t, &[], span)?;
        let cands = self.members(t, Some(this), self.w.attrs.call)?;
        self.resolve(cands, args, span, span)
    }
    /// The type of a lambda in a message, because nobody has written the name of its struct.
    pub(crate) fn lambda_type(&self, t: TermId) -> Option<Text> {
        let (s, _) = self.w.head_read(t)?;
        let call = self.w.children_of(s).first()?;
        if !self.w.lambda_bodies.contains_key(call) {
            return None;
        }
        let Some(&Fact::Done(sig)) = self.w.sigs.get(call) else {
            return None;
        };
        let sig = &self.w.sig_table[sig];
        let mut out = Text::from("lambda (");
        for (i, p) in sig.params.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(p.pass.text());
            out.push_str(&self.show(p.ty));
        }
        out.push_str(&text!(") -> {}", self.show(sig.result)));
        Some(out)
    }
    /// The first thing that a lambda takes with it. `None` when it takes nothing, or when the type is that of something else.
    pub(crate) fn taken_by(&self, t: TermId) -> Option<Text> {
        self.lambda_type(t)?;
        let (s, _) = self.w.head_read(t)?;
        let first = *self.w.written_fields(s).first()?;
        Some(match self.w.sym_name(first) {
            "$this" => Text::from("this"),
            name => Text::from(name),
        })
    }
}
