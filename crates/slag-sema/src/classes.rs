//! Classes. A value of a class is a reference to an object, and only `new` makes an object.
//!
//! A reference always leads to an object.
//! What may be absent is an `Optional`, so every way to get an empty value of a class is an error.

use crate::check::Fx;
use crate::init::Given;
use crate::init::Rest;
use crate::meaning::Wanted;
use crate::tree::*;
use crate::words::is_about_this;
use crate::world::*;
use slag_base::{Diag, List, Range, Span, Text, text};
use slag_ir::{Pass, Sym, Term, TermId};
use slag_syntax::{ArgId, DeclKind, ExprId, ModKind, Modifier, Word};

impl World {
    /// Whether values of a type are references to objects.
    pub fn is_class(&self, t: TermId) -> bool {
        matches!(self.terms.get(t), Term::Ref { sym, .. } if self.kind(sym) == Kind::Class)
    }
    /// The class whose objects something belongs to, also when an extension adds it.
    fn class_around(&mut self, s: Sym) -> Res<bool> {
        let Some(owner) = self.owner(s) else {
            return Ok(false);
        };
        Ok(match self.kind(owner) {
            Kind::Class => true,
            Kind::Extension => {
                let t = self.type_of(owner)?;
                self.is_class(t)
            }
            _ => false,
        })
    }
    /// Whether a value of a type refers to an object, also when the reference may be absent.
    pub fn holds_reference(&mut self, t: TermId) -> Res<bool> {
        if !self.has_classes {
            return Ok(false);
        }
        let found = self.search_type(t, |w, t| Ok(w.is_class(t).then_some(())))?;
        Ok(found.is_some())
    }
    /// Reports a variable with a static life whose references nothing sets before they are used.
    pub(crate) fn check_reference(&mut self, s: Sym, ty: TermId) -> Res<()> {
        let is_static = self.has(s, flag::STATIC | flag::SHARED);
        if !is_static || self.has(s, flag::LIBRARY) || !self.holds_reference(ty)? {
            return Ok(());
        }
        let at = self.syms[s].span;
        let (name, t) = (text!("{}", self.sym_name(s)), self.show(ty));
        let mut fx = Fx::for_decl(self, s)?;
        let starts_empty = fx.w.optional_content(ty).is_some() || fx.has_empty_ctor(ty)?;
        let is_certain = fx.needs_reference(ty)?;
        if self.decl(s).init.is_none() && !starts_empty {
            let d = match is_certain {
                false => Diag::error(
                    30044,
                    at,
                    text!("'{name}' has the type '{t}', whose optional references have no value before something is written to them"),
                )
                .help("write an initial value, such as '{ none, none }'"),
                true => Diag::error(
                    30045,
                    at,
                    text!("'{name}' has the type '{t}', which refers to an object, and nothing says to which"),
                )
                .help("write an initial value with 'new', or use 'Optional' if there may be no object"),
            };
            self.diags.push(d);
        }
        if self.has(s, flag::STATIC) && self.has(s, flag::CONST) {
            let d = Diag::error(
                31233,
                at,
                text!(
                    "the constant '{name}' cannot have the type '{t}', because an object only exists while the program runs"
                ),
            );
            self.diags.push(d.help("remove 'const'"));
        }
        Ok(())
    }
    /// Reports the fields of a type without constructors that would be left without an object.
    pub(crate) fn check_reference_fields(&mut self, s: Sym) -> Res<()> {
        if !self.has_classes || self.has(s, flag::LIBRARY) {
            return Ok(());
        }
        let members = List::from(self.children_of(s));
        if members.iter().any(|&m| self.kind(m) == Kind::Ctor) {
            return Ok(());
        }
        let (is_class, access) = (self.kind(s) == Kind::Class, self.access_of(s));
        for f in members {
            if self.kind(f) != Kind::Field || self.decl(f).init.is_some() {
                continue;
            }
            // The constructor that every struct has takes a value for each field that its users see.
            if !is_class && self.access_of(f) >= access {
                continue;
            }
            let ty = self.type_of(f)?;
            if self.optional_content(ty).is_some() || !self.holds_reference(ty)? {
                continue;
            }
            let (name, owner) = (text!("{}", self.sym_name(f)), text!("{}", self.sym_name(s)));
            let d = Diag::error(
                41039,
                self.syms[f].span,
                text!(
                    "the field '{name}' refers to an object, but '{owner}' has no constructor that gives it one"
                ),
            );
            self.diags
                .push(d.help("write an initial value, or a constructor that sets the field"));
        }
        Ok(())
    }
    /// How a function of a class receives its object. The reference never changes, and the object always can.
    pub(crate) fn object_pass(&self, this: Option<Pass>, ty: TermId) -> Option<Pass> {
        match self.is_class(ty) {
            true => this.map(|_| Pass::In),
            false => this.map(|pass| self.borrow(pass, ty)),
        }
    }
    /// How a function receives a value of a type that may have no copies: by its address, because `inout` would copy it back and forth.
    pub(crate) fn borrow(&self, pass: Pass, ty: TermId) -> Pass {
        let head = self.head_read(ty).map(|(s, _)| s);
        match pass {
            pass if !head.is_some_and(|s| self.has_attr(s, self.attrs.unique)) => pass,
            Pass::In => Pass::ConstRef,
            Pass::Out | Pass::InOut => Pass::Ref,
            pass => pass,
        }
    }
    /// Reports a word about `this` where a function has none, and in classes, which give every function the reference to the object.
    pub(crate) fn check_receiver(&mut self, s: Sym) -> Res<()> {
        let d = self.syms[s];
        // At anything else, the table of attributes reports them.
        if !matches!(d.kind, Kind::Func | Kind::Ctor) && !d.kind.is_accessor() {
            return Ok(());
        }
        let names = &self.attrs;
        let passes = [
            names.mutating,
            names.nonmutating,
            names.constref,
            names.by_ref,
        ];
        let ast = self.ast_of(s);
        let mut found: List<Modifier> = ast.mods(d.decl).iter().copied().collect();
        let is_const = |m: &Modifier| is_about_this(&ast, d.decl, m);
        // `const` stands last, after the parameters.
        found.retain(|m| m.kind == ModKind::Attribute && passes.contains(&m.name) || is_const(m));
        let Some(&m) = found.first() else {
            return Ok(());
        };
        let has_this = self.this_pass(s).is_some();
        let constant = found.last().copied().filter(is_const);
        if let Some(m) = constant
            && has_this
            && !self.units[d.unit].options.hlsl
            && !self.class_around(s)?
        {
            let what = "only HLSL has 'const' after the parameters";
            let help =
                "remove it, because a method changes 'this' only with '[mutating]' before it";
            self.diags
                .push(Diag::error(30443, m.span, what).help(help).fix(m.span, ""));
            return Ok(());
        }
        let shown = |w: &World, m: &Modifier| match m.kind {
            ModKind::Attribute => text!("'[{}]'", w.name(m.name)),
            _ => text!("'{}'", w.name(m.name)),
        };
        let name = shown(self, &m);
        for more in &found[1..] {
            let other = shown(self, more);
            let what = match other == name {
                true => text!("{name} is written twice"),
                false => text!("{name} and {other} say two different things about 'this'"),
            };
            let d = Diag::error(31202, more.span, what).label(m.span, "this is the other one");
            self.diags.push(d.help("remove one of them"));
        }
        if !has_this {
            let why = match d.kind {
                Kind::Ctor => "a constructor makes the value, so nobody passes one to it",
                _ if self.owner(s).is_some() => "the function is 'static'",
                _ => "the function does not belong to a type",
            };
            let what = text!("{name} says how 'this' is passed, but there is no 'this' here");
            let d = Diag::error(30428, m.span, what);
            self.diags.push(d.help(text!("remove it, because {why}")));
        } else if self.class_around(s)? {
            self.diags.push(
                Diag::error(
                    30429,
                    m.span,
                    text!("{name} has no meaning in a class, whose functions get a reference to the object"),
                )
                .help("remove it, because every function of a class can change the object"),
            );
        }
        Ok(())
    }
    /// Reports a struct that stands for a class. Its values would be made like those of a struct, so none of them would refer to an object.
    pub(crate) fn check_stand_in(&mut self, s: Sym, e: ExprId, t: TermId) {
        if self.is_class(t) {
            self.refuse_stand_in(self.ast_of(s).expr_spans[e], t);
        }
    }
    pub(crate) fn refuse_stand_in(&mut self, at: Span, class: TermId) {
        let name = self.show(class);
        let help = text!("use '{name}' itself, or give it another name with 'typealias'");
        self.diags.push(Diag::unsupported(
            at,
            "a struct that stands for a class",
            help,
        ));
    }
    /// Reports a base that is no interface. Even another class cannot be one.
    pub(crate) fn check_class_base(&mut self, base: Sym, at: u32, t: TermId) -> bool {
        let span = self.syms[base].span;
        let name = self.show(t);
        if !self.is_class(t) {
            let d = Diag::error(
                30814,
                span,
                text!("a class can only conform to interfaces, but '{name}' is none"),
            );
            self.diags
                .push(d.help(text!("make a field of type '{name}' instead")));
            return false;
        }
        if at > 0 {
            self.diags.push(Diag::error(
                30822,
                span,
                "only the first base of a class can be a class",
            ));
        }
        self.refuse_class(span, t);
        false
    }
    pub(crate) fn refuse_class(&mut self, span: Span, t: TermId) {
        let name = self.show(t);
        let d = Diag::error(
            30832,
            span,
            text!("nothing can inherit from the class '{name}'"),
        );
        self.diags
            .push(d.help(text!("make a field of type '{name}' instead")));
    }
    /// The declaration of `__deinit`, or `None` when it stands where it has no meaning.
    pub(crate) fn may_end_objects(
        &mut self,
        unit: UnitId,
        d: slag_syntax::DeclId,
        parent: Sym,
    ) -> bool {
        let ast = self.units[unit].ast.clone();
        let decl = &ast.decls[d];
        debug_assert_eq!(decl.kind, DeclKind::Deinit);
        let at = decl.name_span;
        if self.kind(parent) != Kind::Class {
            let d = Diag::error(30445, at, "'__deinit' is only for classes");
            self.diags
                .push(d.help("declare it in the body of the class whose objects it is about"));
            return false;
        }
        let first = self.named_in(parent, decl.name).first().copied();
        if let Some(first) = first {
            let first = self.syms[first].span;
            self.diags.push(
                Diag::error(30446, at, "a class has only one '__deinit'")
                    .note_code(30446, first, "the first one is declared here")
                    .help("put everything into one"),
            );
            return false;
        }
        for m in ast.mods(d) {
            let d = match m.kind {
                ModKind::Word(Word::Static) => Diag::error(
                    30447,
                    m.span,
                    "'__deinit' runs on an object, so it cannot be 'static'",
                )
                .help("remove 'static'"),
                ModKind::Word(Word::Public | Word::Private | Word::Internal) => Diag::error(
                    30448,
                    m.span,
                    "no code can name '__deinit', so there is nobody to hide it from",
                )
                .help("remove the word"),
                _ => continue,
            };
            self.diags.push(d);
        }
        true
    }
    /// Whether something happens when an object of a class goes away.
    pub fn ends_with_code(&self, class: Sym) -> bool {
        let ast = self.ast_of(class);
        let members = ast.members(ast.decls[self.syms[class].decl].members);
        members
            .iter()
            .any(|&d| ast.decls[d].kind == DeclKind::Deinit)
    }
}

impl Fx<'_> {
    /// `new Type(args)`
    pub(crate) fn new_object(&mut self, ty: ExprId, args: Range<ArgId>, span: Span) -> Res<NodeId> {
        self.makes_object = false;
        let f = self.expr_as(ty, Wanted::Type)?;
        let mut given = List::new();
        for a in List::from(self.ast.args(args)) {
            given.push(self.passed(a)?);
        }
        if self.is_error(f) || given.iter().any(|&n| self.is_error(n)) {
            return Ok(self.error_node(span));
        }
        let at = self.span(f);
        let made = match self.t.nodes[f].kind {
            NodeKind::Type(t) => {
                self.makes_object = true;
                self.construct(t, &given, span)
            }
            NodeKind::Overload(set) if self.w.kind(self.t.cands(set)[0].sym).is_type() => {
                let c = self.t.cands(set)[0];
                self.makes_object = true;
                self.construct_generic(c, &given, span, at)
            }
            _ => {
                let what = self.describe(f);
                self.error(30060, at, text!("'new' needs a class, but this is {what}"));
                Ok(self.error_node(span))
            }
        };
        self.makes_object = false;
        made
    }
    /// The value of `Type(args)` or `new Type(args)` if one of them has to do with classes.
    pub(crate) fn construct_object(
        &mut self,
        t: TermId,
        args: &[NodeId],
        span: Span,
    ) -> Res<Option<NodeId>> {
        let is_new = core::mem::take(&mut self.makes_object);
        match (is_new, self.w.is_class(t)) {
            (false, false) => return Ok(None),
            (true, false) => {
                let name = self.show(t);
                let d = Diag::error(
                    30065,
                    span,
                    text!("'{name}' is no class, so 'new' cannot make one"),
                );
                self.report(d.help(text!("write '{name}(...)' without 'new'")));
                return Ok(Some(self.error_node(span)));
            }
            (false, true) => {
                if let &[n] = args
                    && self.w.same_type(self.ty(n), t)
                {
                    return Ok(Some(n));
                }
                return self.needs_new(t, span).map(Some);
            }
            (true, true) => {}
        }
        let own = |c: &Cand| c.proof.is_none();
        let cands = self.members(t, None, self.w.attrs.ctor)?;
        let cands: List<Cand> = cands.into_iter().filter(own).collect();
        if !cands.is_empty() {
            if args.is_empty() && !self.any_without_args(&cands)? {
                return self.report_no_empty(t, &cands, span).map(Some);
            }
            return self.choose(Some(t), cands, args, span, span).map(Some);
        }
        if !args.is_empty() {
            self.report_field_count(t, &Given::default(), args.len(), span)?;
            return Ok(Some(self.error_node(span)));
        }
        let mut out = List::new();
        for (f, ty) in self.fields_of_object(t)? {
            let is_open = self.w.decl(f).init.is_none()
                && self.w.optional_content(ty).is_none()
                && self.w.holds_reference(ty)?;
            // The declaration of the class has been reported.
            out.push(match is_open {
                true => self.error_node(span),
                false => self.field_default(t, f, ty, &mut Rest::default(), span)?,
            });
        }
        if out.iter().any(|&n| self.is_error(n)) {
            return Ok(Some(self.error_node(span)));
        }
        let parts = self.refs(&out);
        Ok(Some(self.node(NodeKind::Make(parts), t, span)))
    }
    fn report_no_empty(&mut self, t: TermId, cands: &[Cand], span: Span) -> Res<NodeId> {
        if let &[c] = cands {
            let g = self.w.generics(c.sym)?;
            let g = &self.w.generics_table[g];
            if let Some(p) = g.params.get(g.outer as usize) {
                let name = text!("{}", self.w.name(p.name));
                let at = self.w.syms[c.sym].span;
                let d = Diag::error(30439, span, text!("nothing says what '{name}' is"));
                let what = text!(
                    "the only constructor of '{}' is declared here",
                    self.show(t)
                );
                self.report(d.note(at, what));
                return Ok(self.error_node(span));
            }
        }
        self.report_empty(t, span)
    }
    pub(crate) fn needs_new(&mut self, t: TermId, span: Span) -> Res<NodeId> {
        let name = self.show(t);
        let d = Diag::error(
            30066,
            span,
            text!("only 'new' can make an object of the class '{name}'"),
        );
        self.report(d.help(text!("write 'new {name}(...)'")));
        Ok(self.error_node(span))
    }
    /// The place of a constructor that nobody wrote. Upstream gives it the name of a class, but only the start of the name of a struct.
    pub(crate) fn hidden_constructor(&self, s: Sym) -> Span {
        let name = self.w.syms[s].span;
        match self.w.kind(s) {
            Kind::Class => name,
            _ => Span::at(name.start, 0),
        }
    }
    fn fields_of_object(&mut self, t: TermId) -> Res<List<(Sym, TermId)>> {
        let mut out = List::new();
        if let Some((sym, args)) = self.w.head(t) {
            for f in self.w.fields_of(sym)? {
                let t = self.w.type_of(f)?;
                out.push((f, self.w.fill(t, args)?));
            }
        }
        Ok(out)
    }
    /// Whether a value of a type that nothing is written for would have to refer to an object.
    pub(crate) fn needs_reference(&mut self, ty: TermId) -> Res<bool> {
        self.is_left_open(ty, |w, t| w.is_class(t))
    }
    /// Reports a field that a list or a call leaves out, although it holds a reference. Its struct cannot be made without it.
    pub(crate) fn missing_field(&mut self, owner: TermId, field: Sym, span: Span) -> Res<NodeId> {
        let (t, name) = (self.show(owner), text!("{}", self.w.sym_name(field)));
        let given = self.given(owner)?.unwrap_or_default();
        let types: List<Text> = given.types.iter().map(|&t| self.show(t)).collect();
        let at = self
            .w
            .head(owner)
            .map_or(span, |(s, _)| self.hidden_constructor(s));
        let d = Diag::error(
            39999,
            span,
            text!(
                "too few values for '{t}': the field '{name}' refers to an object and cannot be empty"
            ),
        );
        let types = Text::joined(&types, ", ");
        let sig = text!("candidate: {t}({types}), one for each field");
        let d = d.note_code(40011, at, sig);
        let is_list = self.w.sources.text(span).starts_with('{');
        let d = d.token(match is_list {
            true => Span::at(span.start, 0),
            false => self.token_of(span),
        });
        self.report(d.help(text!(
            "write a value for '{name}', or declare it as 'Optional' if there may be none"
        )));
        Ok(self.error_node(span))
    }
    /// Reports a part of a value that would have to be an object, although nothing makes one.
    pub(crate) fn no_reference(&mut self, ty: TermId, span: Span) -> Res<NodeId> {
        let t = self.show(ty);
        let d = Diag::error(
            41047,
            span,
            text!(
                "a part of the type '{t}' gets no value here, but a reference to an object cannot be empty"
            ),
        );
        self.report(d.help(text!(
            "write the value, or use 'Optional<{t}>' if there may be none"
        )));
        Ok(self.error_node(span))
    }
    /// The note for a reference that the code can use, but not change.
    pub(crate) fn fixed_reference(&mut self, d: Diag, n: NodeId, name: &str) -> Diag {
        let at = self.span(n);
        d.note_code(
            30046,
            at,
            text!("'{name}' always refers to the same object; only the fields of the object can be changed"),
        )
    }
}
