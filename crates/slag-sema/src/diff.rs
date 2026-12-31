//! What automatic differentiation adds to the declarations of a program.
//!
//! `fwd_diff(f)` names a declaration of its own, which this file makes when somebody asks for it.
//! It has the generic parameters of `f` and a signature that follows from that of `f`, so overload resolution, inference and proofs treat it like any other function.
//! Its body is made when the program is expanded, because only then all types are known.

use crate::access::Access;
use crate::check::Fx;
use crate::custom::{Custom, Head};
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Name, Range, Span, list, text};
use slag_ir::{ListId, Pass, Sym, Term, TermId};
use slag_syntax::{Ast, Expr, ExprId, ModKind, Modifier, Word};

/// What is made from a function.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Derived {
    /// `fwd_diff(f)`: computes the result together with its derivative.
    Forward,
    /// `bwd_diff(f)`: computes the derivatives of the inputs from that of the result.
    Backward,
    /// The first half of `bwd_diff(f)`: computes the result and keeps what the second half needs.
    Apply,
    /// The second half of `bwd_diff(f)`.
    Propagate,
}

impl Derived {
    /// What the name of such a derivative starts with in the code of a target.
    pub(crate) fn prefix(self) -> &'static str {
        match self {
            Derived::Forward => "s_fwd_",
            Derived::Backward => "s_bwd_",
            Derived::Apply => "s_apply_",
            Derived::Propagate => "s_bwdProp_",
        }
    }
    /// With what a program gives such a derivative itself.
    pub fn given_by(self) -> Custom {
        match self {
            Derived::Forward => Custom::Forward,
            _ => Custom::Backward,
        }
    }
}

/// How a parameter or result takes part in a derivative.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role {
    /// It has no derivative.
    Plain,
    /// It is a value with a derivative.
    Value { proof: TermId, differential: TermId },
    /// It refers to memory, and its derivative to other memory.
    Pointer { proof: TermId, differential: TermId },
}

impl Role {
    pub fn differential(self) -> Option<TermId> {
        match self {
            Role::Plain => None,
            Role::Value { differential, .. } | Role::Pointer { differential, .. } => {
                Some(differential)
            }
        }
    }
}

/// Whether the type of a declaration is written with `no_diff`.
pub(crate) fn is_no_diff(ast: &Ast, ty: Option<ExprId>) -> bool {
    let Some(Expr::ModType { mods, .. }) = ty.map(|e| ast.exprs[e]) else {
        return false;
    };
    let mods = ast.mods.slice(mods);
    mods.iter().any(|m| m.kind == ModKind::Word(Word::NoDiff))
}

/// Which derivatives there are of a function.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    None,
    Forward,
    /// Forward and reverse.
    Both,
}

/// A function as its derivatives see it: `this` is an ordinary parameter, in front of the others.
#[derive(Clone, Debug)]
pub struct View {
    /// The context whose constraints say which of the types are differentiable.
    pub cx: GenericsId,
    /// What to fill in for the parameters of that context afterwards.
    pub args: ListId,
    pub params: List<Param>,
    pub result: TermId,
    pub no_diff_result: bool,
    pub has_this: bool,
    throws: TermId,
    variadic: bool,
    span: Span,
}

impl View {
    pub(crate) fn fill(&mut self, w: &mut World, args: ListId) -> Res<()> {
        for p in self.params.iter_mut() {
            p.ty = w.fill(p.ty, args)?;
        }
        self.result = w.fill(self.result, args)?;
        self.throws = w.fill(self.throws, args)?;
        Ok(())
    }
    /// The parameter of a reverse derivative for the derivative of the result.
    fn gradient(&self, w: &World, ty: TermId) -> Param {
        Param {
            name: w.attrs.result_gradient,
            ty,
            pass: Pass::In,
            is_shared: false,
            is_constant: false,
            has_default: false,
            no_diff: false,
            span: self.span,
            decl: None,
        }
    }
}

impl World {
    /// What a derived declaration was made from.
    pub fn origin(&self, s: Sym) -> Option<(Derived, Sym)> {
        match self.made.get(&s) {
            Some(&Made::Derived(how, f)) => Some((how, f)),
            _ => None,
        }
    }
    /// The derivative and the function with its arguments for which a derived declaration stands.
    pub fn original(&mut self, s: Sym, args: ListId) -> Res<Option<(Derived, TermId)>> {
        Ok(match self.made.get(&s) {
            Some(&Made::Derived(how, sym)) => Some((how, self.terms.add(Term::Ref { sym, args }))),
            Some(&Made::Given(how, by)) => {
                let target = self.extension_of(by)?;
                Some((how, self.fill(target, args)?))
            }
            _ => None,
        })
    }
    /// The declaration that stands for a derivative of `f`.
    pub fn derived(&mut self, how: Derived, f: Sym) -> Res<Sym> {
        if let Some(&s) = self.derived.get(&(how, f)) {
            return Ok(s);
        }
        let s = self.made_derivative(f, Made::Derived(how, f))?;
        self.derived.insert((how, f), s);
        Ok(s)
    }
    /// The declaration that stands for a derivative of the function that a `__func_extension` belongs to.
    ///
    /// It has the parameters of the extension, which can know more about a type than the function does.
    pub(crate) fn given(&mut self, how: Derived, by: Sym) -> Res<Sym> {
        if let Some(&s) = self.given.get(&(how, by)) {
            return Ok(s);
        }
        let s = self.made_derivative(by, Made::Given(how, by))?;
        let name = match self.extension_of(by)?.head(self) {
            Some(f) => self.syms[f].name,
            None => self.syms[by].name,
        };
        self.syms[s].name = name;
        self.given.insert((how, by), s);
        Ok(s)
    }
    /// The declaration that stands for a requirement as those see it who call it through the interface.
    ///
    /// A type can promise more for its function than the interface does, and callers cannot know that.
    /// `func` is the call of a requirement of a type that is not known. Any other function is given back.
    pub fn through(&mut self, func: TermId) -> Res<TermId> {
        let Term::Proj { witness, req, args } = self.terms.get(func) else {
            return Ok(func);
        };
        let sym = match self.through.get(&req) {
            Some(&s) => s,
            None => {
                let s = self.made_derivative(req, Made::Through(req))?;
                self.through.insert(req, s);
                s
            }
        };
        let args = self.requirement_args(GenericsId(0), witness, args)?;
        Ok(self.terms.add(Term::Ref { sym, args }))
    }
    /// The requirement for which [`World::through`] has made a declaration, with the parameters of the declaration as arguments.
    pub fn requirement_of(&mut self, s: Sym) -> Res<Option<TermId>> {
        let Some(&Made::Through(req)) = self.made.get(&s) else {
            return Ok(None);
        };
        let g = self.generics(req)?;
        let params = &self.generics_table[g].params;
        let all = params.len() as u32;
        // The proof that the type conforms follows the type, and then come those of the requirement itself.
        let Some(this) = params.iter().position(|p| p.kind == ParamKind::This) else {
            return Ok(None);
        };
        let proof = this as u32 + 1;
        let own: List<TermId> = (proof + 1..all).map(|i| self.terms.param(i)).collect();
        let args = self.terms.add_list(&own);
        let witness = self.terms.param(proof);
        Ok(Some(self.terms.add(Term::Proj { witness, req, args })))
    }
    /// A declaration with the generic parameters of `f`.
    fn made_derivative(&mut self, f: Sym, made: Made) -> Res<Sym> {
        let g = self.generics(f)?;
        let d = self.syms[f];
        // It is no child of its parent, so that no name can mean it.
        let s = self.syms.push(SymData {
            kind: Kind::Func,
            flags: d.flags & !(flag::MUTATING | flag::CONST_REF | flag::BY_REF)
                | flag::MADE
                | flag::STATIC,
            ..d
        });
        self.made.insert(s, made);
        self.generics.insert(s, Some(g));
        Ok(s)
    }
    /// The term for the derivative of the function that a term means.
    pub fn derive(&mut self, how: Derived, t: TermId) -> Res<TermId> {
        Ok(match self.terms.get(t) {
            Term::Ref { sym, args } => {
                let sym = self.derived(how, sym)?;
                self.terms.add(Term::Ref { sym, args })
            }
            Term::Proj { witness, req, args } => {
                let req = self.derived(how, req)?;
                self.terms.add(Term::Proj { witness, req, args })
            }
            _ => TermId::ERROR,
        })
    }

    /// Whether a function says that it has a derivative.
    pub(crate) fn is_marked(&self, f: Sym) -> bool {
        let names = &self.attrs;
        let marks = [
            names.differentiable,
            names.forward_differentiable,
            names.backward_differentiable,
            names.maybe_differentiable,
        ];
        let ast = self.ast_of(f);
        let says = |s: Sym| {
            let d = self.syms[s].decl;
            marks.iter().any(|&m| ast.attr(d, m).is_some())
        };
        says(f) || self.kind(f).is_accessor() && says(self.syms[f].parent)
    }
    /// Whether a function asks to be computed again instead of keeping its result, without saying that its effects do no harm.
    pub fn is_repeated(&self, f: Sym) -> bool {
        if self.is_made(f) {
            return false;
        }
        let ast = self.ast_of(f);
        let Some(m) = ast.attr(self.syms[f].decl, self.attrs.prefer_recompute) else {
            return false;
        };
        let allows = |&e: &ExprId| match ast.exprs[e] {
            Expr::Member { name, .. } => self.name(name) == "Allow",
            _ => false,
        };
        !ast.args(m.args).first().is_some_and(allows)
    }
    /// Which derivatives the marks of a function promise.
    pub fn marked_level(&self, f: Sym) -> Level {
        if self.is_made(f) || !self.is_marked(f) {
            return Level::None;
        }
        let names = &self.attrs;
        let ast = self.ast_of(f);
        let says = |s: Sym, name| ast.attr(self.syms[s].decl, name).is_some();
        let both = [
            names.differentiable,
            names.backward_differentiable,
            names.maybe_differentiable,
        ];
        let around = self.kind(f).is_accessor().then(|| self.syms[f].parent);
        let is_both = both
            .iter()
            .any(|&n| says(f, n) || around.is_some_and(|p| says(p, n)));
        if is_both { Level::Both } else { Level::Forward }
    }
    /// Which derivatives a function has for its callers.
    pub fn level(&mut self, f: Sym) -> Res<Level> {
        match self.made.get(&f) {
            // A derivative can be differentiated as often as the function that it was made from, or as the one that the program gives for it.
            Some(&Made::Derived(Derived::Forward, f)) => {
                let given = self.any_custom(Custom::Forward, f)?;
                let given = match given.filter(|&by| !self.is_made(by)) {
                    Some(by) => self.level(by)?,
                    None => Level::None,
                };
                return Ok(given.max(self.level(f)?));
            }
            Some(Made::Derived(..) | Made::Given(..)) => return Ok(Level::Forward),
            Some(&Made::Through(req)) => return self.level(req),
            Some(_) => return Ok(Level::Both),
            None => {}
        }
        if let Some(level) = self.trivial_level(f)? {
            return Ok(level);
        }
        let mut level = self.marked_level(f);
        for (kind, has) in [
            (Custom::Forward, Level::Forward),
            (Custom::Backward, Level::Both),
            (Custom::Apply, Level::Both),
            (Custom::Primal, Level::Both),
        ] {
            if level < has && self.has_custom(kind, f)? {
                level = has;
            }
        }
        Ok(level)
    }
    /// Which derivative a declaration was made for, if it was.
    pub fn how_derived(&self, s: Sym) -> Option<Derived> {
        match self.made.get(&s) {
            Some(&(Made::Derived(how, _) | Made::Given(how, _))) => Some(how),
            _ => None,
        }
    }
    /// Whether a derivative goes through calls of a function.
    pub fn is_differentiable(&mut self, f: Sym) -> Res<bool> {
        match self.made.get(&f) {
            Some(Made::Default(..) | Made::Init(_) | Made::Start(_)) => return Ok(false),
            Some(&Made::Through(req)) => return self.is_differentiable(req),
            Some(_) => return Ok(true),
            None => {}
        }
        if self.is_detach(f) || self.is_trivial(f)? {
            return Ok(false);
        }
        if self.is_marked(f) {
            return Ok(true);
        }
        for kind in Custom::ALL {
            if self.has_custom(kind, f)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Whether the source wants the body of a function in the place of each call.
    fn wants_its_place(&self, f: Sym) -> bool {
        let names = [self.attrs.force_inline, self.attrs.force_inline_early];
        !self.is_made(f) && names.iter().any(|&n| self.has_attr(f, n))
    }
    /// Whether the body of a function without derivatives stands in the place of its calls even before the program is checked for lost ones.
    pub fn is_early(&mut self, f: Sym) -> Res<bool> {
        Ok(self.has_attr(f, self.attrs.force_inline_early) && self.is_in_place(f)?)
    }
    /// Whether derivatives go through calls of a function because its body stands in their place, and not because it promises any.
    ///
    /// What `no_diff` says about its parameters has no meaning then, because the arguments take their place.
    pub fn is_in_place(&mut self, f: Sym) -> Res<bool> {
        Ok(self.wants_its_place(f)
            && !self.is_differentiable(f)?
            && !self.is_trivial(f)?
            && !self.is_detach(f))
    }
    /// Whether the body of a function stands in the place of calls through a requirement, so that the interface hides no derivatives.
    ///
    /// The functions of the library, such as the operators of numbers, are instructions there.
    /// A derivative that the program gives belongs to the function, and callers through the interface do not know of it.
    pub fn takes_place_of(&mut self, req: Sym, f: Sym) -> Res<bool> {
        if self.is_library(f) {
            return Ok(true);
        }
        if !self.wants_its_place(f) || self.differs_in_no_diff(req, f)? {
            return Ok(false);
        }
        for kind in Custom::ALL {
            if self.has_custom(kind, f)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    /// Whether a function has `no_diff` at other places than the requirement that it fulfils.
    ///
    /// 'slangc' puts a function of its own between two such, and that one does not stand in the place of its calls.
    fn differs_in_no_diff(&mut self, req: Sym, f: Sym) -> Res<bool> {
        let (wanted, own) = (self.params_with_this(req)?, self.params_with_this(f)?);
        let mut both = wanted.iter().zip(&own);
        if wanted.len() != own.len() || both.any(|(a, b)| a.no_diff != b.no_diff) {
            return Ok(true);
        }
        let (r, s) = (self.sig(req)?, self.sig(f)?);
        let (r, s) = (&self.sig_table[r], &self.sig_table[s]);
        if r.no_diff_result != s.no_diff_result {
            return Ok(true);
        }
        // A method that promises derivatives leaves out that of an object without one, as if it said so.
        let Some(this) = own.first().filter(|_| s.this.is_some()) else {
            return Ok(false);
        };
        let ty = this.ty;
        let cx = self.generics(f)?;
        Ok(self.is_marked(f) && self.role(cx, ty, false)? == Role::Plain)
    }
    /// Whether a derivative goes through calls of a function with these arguments.
    pub fn takes_part(&mut self, func: TermId) -> Res<bool> {
        let Term::Ref { sym, .. } = self.terms.get(func) else {
            return Ok(false);
        };
        if !self.is_differentiable(sym)? {
            return Ok(false);
        }
        if self.is_made(sym) || self.is_marked(sym) {
            return Ok(true);
        }
        for kind in Custom::ALL {
            if self.custom(kind, func)?.is_some() {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Whether the program only says how to go back through a function.
    ///
    /// Then going forward leaves its derivative out, even where one could be made from the body.
    pub fn only_goes_back(&mut self, func: TermId) -> Res<bool> {
        let Term::Ref { sym, .. } = self.terms.get(func) else {
            return Ok(false);
        };
        Ok(!self.is_made(sym)
            && !self.is_marked(sym)
            && self.custom(Custom::Forward, func)?.is_none()
            && (self.custom(Custom::Backward, func)?.is_some()
                || self.custom(Custom::Apply, func)?.is_some()))
    }
    /// Whether this is the function of the library that gives its argument without a derivative.
    pub fn is_detach(&self, f: Sym) -> bool {
        self.magic
            .get(&f)
            .is_some_and(|&m| self.name(m) == "detach")
    }
    /// Which derivatives of a function are zero because it says so.
    ///
    /// A function that also says how to go back is one that only goes back, because going forward leaves its derivative out in any case.
    pub(crate) fn trivial_level(&mut self, f: Sym) -> Res<Option<Level>> {
        if self.is_made(f) {
            return Ok(None);
        }
        let ast = self.ast_of(f);
        let says = |w: &Self, name| ast.attr(w.syms[f].decl, name).is_some();
        if says(self, self.attrs.treat_as_differentiable) {
            return Ok(Some(Level::Both));
        }
        let goes_back = !says(self, self.attrs.has_trivial_forward)
            || self.has_custom(Custom::Backward, f)?
            || self.has_custom(Custom::Apply, f)?;
        Ok(if goes_back {
            None
        } else {
            Some(Level::Forward)
        })
    }
    /// Whether a function says that all its derivatives are zero.
    pub fn is_trivial(&mut self, f: Sym) -> Res<bool> {
        Ok(self.trivial_level(f)?.is_some())
    }

    // Types.

    /// The type that holds values of these types between the two halves of a reverse derivative.
    pub fn context_type(&mut self, types: &[TermId]) -> TermId {
        let pack = self.terms.pack(types);
        let context = self.library_type("context", |k| k.context);
        self.terms.reference(context, &[pack])
    }
    /// The type of what the first half keeps for the second when it depends on a value of an interface which function this is.
    pub fn context_of(&mut self, func: TermId) -> TermId {
        let context = self.library_type("context_of", |k| k.context_of);
        self.terms.reference(context, &[func])
    }
    /// The type of the box for a value that is kept, when its type depends on a value of an interface.
    ///
    /// The context cannot depend on such a type itself, because it leaves the function in which this value is known.
    pub fn kept_type(&mut self, ty: TermId) -> Res<TermId> {
        // Values of one type get one box, whatever the value is whose type is open there.
        let key = self.replace_opened(ty, &mut |w, _, interface, _| {
            w.terms.add(Term::Dyn(interface))
        })?;
        let kept = self.library_type("kept", |k| k.kept);
        let interface = self.terms.reference(kept, &[key]);
        Ok(self.terms.add(Term::Dyn(interface)))
    }
    /// Whether an interface is one of those that [`World::kept_type`] makes.
    pub fn is_kept(&self, interface: TermId) -> bool {
        let kept = self.known.kept;
        !kept.is_none() && self.head_read(interface).is_some_and(|(s, _)| s == kept)
    }
    /// The function in [`World::context_of`].
    pub fn as_context_of(&self, ty: TermId) -> Option<TermId> {
        let (s, args) = self.head_read(ty)?;
        let func = self.terms.list(args).first().copied();
        func.filter(|_| !s.is_none() && s == self.known.context_of)
    }
    /// Whether values of a type can only be used, not kept: textures, buffers and the like.
    pub fn is_opaque(&self, ty: TermId) -> bool {
        self.is_resource(ty) || matches!(self.magic_word(ty), "ray_query" | "hit_object")
    }
    /// The first word of what the library says about a type that the compiler has to know. Empty for others.
    fn magic_word(&self, ty: TermId) -> &str {
        let magic = self.head_read(ty).and_then(|(s, _)| self.magic.get(&s));
        magic.map_or("", |m| self.name(*m).split(' ').next().unwrap_or(""))
    }
    /// Whether only the host can give a value of a type.
    pub fn is_resource(&self, ty: TermId) -> bool {
        matches!(
            self.magic_word(ty),
            "cbuffer"
                | "tbuffer"
                | "block"
                | "structured"
                | "storage"
                | "bytes"
                | "sampler"
                | "accel"
                | "texture"
        )
    }
    /// The types of the elements of a tuple.
    pub fn tuple_items(&self, ty: TermId) -> List<TermId> {
        let types = self.tuple_pack(ty).and_then(|p| self.elements(p));
        types.map(List::from).unwrap_or_default()
    }
    pub(crate) fn interface(&mut self, s: Sym) -> TermId {
        self.terms.reference(s, &[])
    }
    /// The type of the derivative of a value, and the proof that there is one.
    pub fn differential(&mut self, cx: GenericsId, ty: TermId) -> Res<Option<(TermId, TermId)>> {
        let interface = self.library_type("differentiable", |k| k.differentiable);
        self.differential_by(cx, ty, interface)
    }
    fn differential_by(
        &mut self,
        cx: GenericsId,
        ty: TermId,
        interface: Sym,
    ) -> Res<Option<(TermId, TermId)>> {
        if ty.is_error() || interface.is_none() {
            return Ok(None);
        }
        if self.terms.is_pack_type(ty) {
            return self.differentials(cx, ty, interface);
        }
        let i = self.interface(interface);
        let Some(proof) = self.find_proof(cx, ty, i)? else {
            return Ok(None);
        };
        let Some(&req) = self.named_in(interface, self.attrs.differential).first() else {
            return Ok(None);
        };
        let t = self.terms.add(Term::Proj {
            witness: proof,
            req,
            args: ListId::EMPTY,
        });
        let t = self.norm(t)?;
        Ok((!t.is_error()).then_some((proof, t)))
    }
    /// The same for a pack in which each element has a derivative. Both parts of the answer are packs.
    fn differentials(
        &mut self,
        cx: GenericsId,
        pack: TermId,
        interface: Sym,
    ) -> Res<Option<(TermId, TermId)>> {
        let (mut proofs, mut types) = (List::new(), List::new());
        for entry in self.terms.entries(pack) {
            let (ty, over) = self.terms.repeated(entry);
            let Some((mut proof, mut ty)) = self.differential_by(cx, ty, interface)? else {
                return Ok(None);
            };
            if let Some(over) = over {
                proof = self.terms.expand(proof, over);
                ty = self.terms.expand(ty, over);
            }
            proofs.push(proof);
            types.push(ty);
        }
        if types.is_empty() {
            return Ok(None);
        }
        let proof = self.terms.pack(&proofs);
        Ok(Some((proof, self.terms.pack_type(&types))))
    }
    /// The proof that a value of an interface has a derivative, because every value that it can hold has one.
    ///
    /// The derivative is a value of `IDifferentiable`, since each type has another type for its derivative.
    pub(crate) fn prove_box(
        &mut self,
        cx: GenericsId,
        inner: TermId,
        interface: TermId,
    ) -> Res<Option<TermId>> {
        let wanted = self.head_read(interface).map(|(s, _)| s);
        if wanted.is_none() || wanted != Some(self.known.differentiable) {
            return Ok(None);
        }
        let inside = self.terms.add(Term::Opened {
            id: u32::MAX,
            interface: inner,
            proof: false,
        });
        if self.find_proof(cx, inside, interface)?.is_none() {
            return Ok(None);
        }
        let boxed = self.library_type("boxed", |k| k.boxed);
        let boxed = self.interface(boxed);
        self.find_proof(cx, boxed, interface)
    }
    /// The type that values of `IDifferentiable` have when there is no derivative, and its proof. `None` for other interfaces.
    pub fn null_differential(&mut self, interface: TermId) -> Res<Option<(TermId, TermId)>> {
        let is_it = self
            .head_read(interface)
            .is_some_and(|(s, _)| !s.is_none() && s == self.known.differentiable);
        if !is_it {
            return Ok(None);
        }
        let null = self.library_type("null_differential", |k| k.null_differential);
        let null = self.interface(null);
        let proof = self.find_proof(GenericsId(0), null, interface)?;
        Ok(proof.map(|p| (null, p)))
    }
    pub fn is_null_differential(&self, ty: TermId) -> bool {
        let null = self.known.null_differential;
        !null.is_none() && self.head_read(ty).is_some_and(|(s, _)| s == null)
    }
    /// The library function that takes the derivative of a value of this type out of that of a box.
    pub fn derivative_inside(&mut self, ty: TermId, proof: TermId) -> TermId {
        let f = self.library_type("derivative_inside", |k| k.derivative_inside);
        self.terms.reference(f, &[ty, proof])
    }
    /// How a value of this type takes part in a derivative.
    pub fn role(&mut self, cx: GenericsId, ty: TermId, no_diff: bool) -> Res<Role> {
        if no_diff || ty == TermId::VOID {
            return Ok(Role::Plain);
        }
        if let Some((proof, differential)) = self.differential(cx, ty)? {
            return Ok(Role::Value {
                proof,
                differential,
            });
        }
        let pointer = self.library_type("differentiable_ptr", |k| k.differentiable_ptr);
        if let Some((proof, differential)) = self.differential_by(cx, ty, pointer)? {
            return Ok(Role::Pointer {
                proof,
                differential,
            });
        }
        Ok(Role::Plain)
    }
    /// The type of a value together with its derivative. `None` for a value without one.
    pub fn pair_type(&mut self, ty: TermId, role: Role) -> Option<TermId> {
        let (sym, proof) = match role {
            Role::Plain => return None,
            Role::Value { proof, .. } => (self.library_type("pair", |k| k.pair), proof),
            Role::Pointer { proof, .. } => (self.library_type("ptr_pair", |k| k.ptr_pair), proof),
        };
        if !self.terms.is_pack_type(ty) {
            return Some(self.terms.reference(sym, &[ty, proof]));
        }
        // The pair of a pack is a pack of pairs.
        let mut pairs = List::new();
        let proofs = self.terms.entries(proof);
        for (entry, proof) in self.terms.entries(ty).into_iter().zip(proofs) {
            let (ty, over) = self.terms.repeated(entry);
            let (proof, _) = self.terms.repeated(proof);
            let pair = self.terms.reference(sym, &[ty, proof]);
            pairs.push(match over {
                Some(over) => self.terms.expand(pair, over),
                None => pair,
            });
        }
        Some(self.terms.pack_type(&pairs))
    }

    // Signatures.

    /// The parameters of a function as its derivatives see them: `this` is an ordinary one, in front of the others.
    pub fn params_with_this(&mut self, f: Sym) -> Res<List<Param>> {
        let sig = self.sig(f)?;
        let sig = self.sig_table[sig].clone();
        let mut out = List::new();
        if let Some(pass) = sig.this {
            out.push(Param {
                name: self.attrs.this,
                ty: sig.this_type,
                pass,
                is_shared: false,
                is_constant: false,
                has_default: false,
                no_diff: sig.no_diff_this,
                span: self.syms[f].span,
                decl: None,
            });
        }
        out.extend(sig.params);
        Ok(out)
    }
    /// The same without those that take functions. The arguments of the function say which functions these are, so nothing is passed.
    pub fn passed_params(&mut self, f: Sym) -> Res<List<Param>> {
        let mut params = self.params_with_this(f)?;
        params.retain(|p| !self.is_function(p.ty));
        Ok(params)
    }
    /// A function as its derivatives see it, for the arguments that it has.
    ///
    /// Its declaration decides what is differentiable: a parameter of a type `T` that need not be has no derivative, whatever `T` is.
    /// But functions of the library stand for instructions, a `__func_extension` is written for certain types, and a body in the place of a call is not generic any more, so for these the real types count.
    pub fn view(&mut self, func: TermId) -> Res<View> {
        let Term::Ref { sym, args } = self.terms.get(func) else {
            // No function has been found, which has been reported.
            return Ok(View {
                cx: GenericsId(0),
                args: ListId::EMPTY,
                params: List::new(),
                result: TermId::ERROR,
                no_diff_result: true,
                has_this: false,
                throws: TermId::ERROR,
                variadic: false,
                span: Span::NONE,
            });
        };
        // What a derivative looks like is known for the arguments of the function that it was made from.
        if let Some((how, inner)) = self.original(sym, args)? {
            return self.derived_at(how, inner);
        }
        let cx = self.generics(sym)?;
        let mut v = self.own_view(sym, cx)?;
        let is_in_place = self.is_in_place(sym)?;
        if is_in_place {
            v.params.iter_mut().for_each(|p| p.no_diff = false);
        }
        if is_in_place || self.is_library(sym) || self.is_extended(func)? {
            v.fill(self, args)?;
            v.cx = GenericsId(0);
            v.args = ListId::EMPTY;
        } else {
            v.args = args;
        }
        Ok(v)
    }
    /// The signature of a function with `this` as its first parameter.
    pub(crate) fn plain_sig(&mut self, f: Sym) -> Res<Sig> {
        let sig = self.sig(f)?;
        let sig = self.sig_table[sig].clone();
        Ok(Sig {
            params: self.params_with_this(f)?,
            ..sig
        })
    }
    /// The same with arguments for the generic parameters. These may be parameters of someone else.
    pub(crate) fn plain_sig_at(&mut self, f: Sym, args: ListId) -> Res<Sig> {
        let mut sig = self.plain_sig(f)?;
        for p in sig.params.iter_mut() {
            p.ty = self.fill(p.ty, args)?;
        }
        sig.result = self.fill(sig.result, args)?;
        Ok(sig)
    }
    /// A function as its derivatives see it, with its own parameters.
    pub(crate) fn own_view(&mut self, f: Sym, cx: GenericsId) -> Res<View> {
        let mut params = self.params_with_this(f)?;
        // A `ref` gets the address of `this` also when it only reads it, and a derivative only copies what is read.
        if self.syms[f].kind == Kind::RefGet
            && !self.changes_this(f)
            && let Some(this) = params.first_mut()
        {
            this.pass = Pass::ConstRef;
        }
        let sig = self.sig(f)?;
        let sig = &self.sig_table[sig];
        Ok(View {
            cx,
            args: ListId::EMPTY,
            params,
            result: sig.result,
            no_diff_result: sig.no_diff_result,
            has_this: sig.this.is_some(),
            throws: sig.throws,
            variadic: sig.variadic,
            span: self.syms[f].span,
        })
    }
    /// The derivative of a function for the arguments that it has.
    pub fn derived_at(&mut self, how: Derived, func: TermId) -> Res<View> {
        let v = self.view(func)?;
        let sig = self.derived_from(how, &v)?;
        let mut out = View {
            cx: GenericsId(0),
            params: sig.params,
            result: sig.result,
            no_diff_result: sig.no_diff_result,
            has_this: false,
            ..v
        };
        out.fill(self, v.args)?;
        out.args = ListId::EMPTY;
        Ok(out)
    }
    /// The signature of a derivative of `f`, whose types belong to `cx` when `args` are filled in.
    pub(crate) fn derived_sig(
        &mut self,
        how: Derived,
        f: Sym,
        cx: GenericsId,
        args: Option<ListId>,
    ) -> Res<Sig> {
        let mut v = self.own_view(f, cx)?;
        if let Some(args) = args {
            v.fill(self, args)?;
        }
        self.derived_from(how, &v)
    }
    fn derived_from(&mut self, how: Derived, f: &View) -> Res<Sig> {
        let cx = f.cx;
        let mut out = Sig {
            params: List::new(),
            result: TermId::VOID,
            throws: f.throws,
            this: None,
            this_type: TermId::ERROR,
            variadic: f.variadic,
            no_diff_result: false,
            no_diff_this: false,
            gives_place: false,
            place_is_fixed: false,
        };
        let back = how == Derived::Backward;
        for (i, p) in f.params.iter().enumerate() {
            let is_this = i == 0 && f.has_this;
            let role = self.role(cx, p.ty, p.no_diff)?;
            let pair = match p.pass {
                Pass::Ref if !is_this => None,
                _ => self.pair_type(p.ty, role),
            };
            let pass = match (p.pass, pair) {
                (Pass::ConstRef, _) if is_this => Pass::In,
                (Pass::Ref, _) if is_this => Pass::InOut,
                (Pass::InOut, None) if back && !is_this => Pass::In,
                (p, _) => p,
            };
            let mut new = Param {
                ty: pair.unwrap_or(p.ty),
                pass,
                has_default: false,
                no_diff: pair.is_none(),
                decl: None,
                ..*p
            };
            if back {
                match (p.pass, role) {
                    // The caller gives the derivative of what the function would have written.
                    (Pass::Out, Role::Value { differential, .. }) => {
                        new.ty = differential;
                        new.pass = Pass::In;
                    }
                    (Pass::Out, _) => continue,
                    // The derivative of an input is a result, for which the caller gives the place.
                    (_, Role::Value { .. }) if new.pass == Pass::In => new.pass = Pass::InOut,
                    _ => {}
                }
            }
            out.params.push(new);
        }
        let role = self.role(cx, f.result, f.no_diff_result)?;
        if back {
            if let Role::Value { differential, .. } = role {
                out.params.push(f.gradient(self, differential));
            }
        } else {
            let pair = self.pair_type(f.result, role);
            out.result = pair.unwrap_or(f.result);
            out.no_diff_result = pair.is_none();
        }
        Ok(out)
    }

    /// What the function gets that goes the way back from a call of `f`: the derivative of what the call has written, and places for the derivatives of what it has read.
    ///
    /// A parameter without a derivative still takes its place, with a value that says nothing.
    pub fn params_back(&mut self, f: &View) -> Res<List<Param>> {
        let mut out = List::new();
        for p in &f.params {
            let (ty, pass) = match self.role(f.cx, p.ty, p.no_diff)? {
                Role::Value { differential, .. } => match p.pass {
                    Pass::Out => (differential, Pass::In),
                    Pass::In | Pass::ConstRef => (differential, Pass::Out),
                    _ => (differential, Pass::InOut),
                },
                _ => (TermId::NONE, Pass::In),
            };
            out.push(Param {
                ty,
                pass,
                has_default: false,
                decl: None,
                ..*p
            });
        }
        if let Role::Value { differential, .. } = self.role(f.cx, f.result, f.no_diff_result)? {
            out.push(f.gradient(self, differential));
        }
        Ok(out)
    }

    // What the checker writes for a struct that claims to be differentiable and says no more.

    /// The answer for a requirement of `IDifferentiable` to which the type itself has none.
    pub(crate) fn made_answer(
        &mut self,
        owner: Sym,
        cx: GenericsId,
        ty: TermId,
        req: Sym,
        inside: ListId,
    ) -> Res<TermId> {
        let interface = self.syms[req].parent;
        if interface == self.known.hashable {
            return self.made_of_fields(owner, cx, ty, req, inside);
        }
        if interface != self.known.differentiable {
            return Ok(TermId::ERROR);
        }
        let name = self.syms[req].name;
        if name == self.attrs.differential {
            return self.made_differential(owner, cx, ty);
        }
        let made = if name == self.attrs.dzero {
            Made::Zero(ty)
        } else if name == self.attrs.dadd {
            Made::Sum(ty)
        } else {
            return Ok(TermId::ERROR);
        };
        // The zero of a class would have to be an object, and nobody has made one.
        if self.is_class(ty) && self.differential(cx, ty)?.is_some_and(|(_, d)| d == ty) {
            return Ok(TermId::ERROR);
        }
        self.answer_with(owner, cx, req, inside, made)
    }
    /// Declares a function that nobody wrote as the answer for a requirement.
    pub(crate) fn answer_with(
        &mut self,
        owner: Sym,
        cx: GenericsId,
        req: Sym,
        inside: ListId,
        made: Made,
    ) -> Res<TermId> {
        let sig = self.sig(req)?;
        let mut sig = self.fill_sig(sig, inside)?;
        for p in sig.params.iter_mut() {
            p.decl = None;
        }
        let (d, r) = (self.syms[owner], self.syms[req]);
        let s = self.syms.push(SymData {
            kind: Kind::Func,
            name: r.name,
            parent: owner,
            flags: d.flags & flag::LIBRARY | flag::MADE | r.flags & flag::STATIC,
            ..d
        });
        if self.terms.is_decided_later(owner) {
            self.terms.decide_later(s);
        }
        self.made.insert(s, made);
        self.generics.insert(s, Some(cx));
        let id = self.sig_table.push(sig);
        self.sigs.insert(s, Fact::Done(id));
        let n = self.generics_table[cx].params.len() as u32;
        let args = self.terms.identity(n);
        Ok(self.terms.add(Term::Ref { sym: s, args }))
    }
    /// The struct behind a type, unless the library says that it is more than its fields.
    pub(crate) fn struct_of(&mut self, ty: TermId) -> Option<(Sym, ListId)> {
        self.head(ty)
            .filter(|&(s, _)| self.kind(s) == Kind::Struct && !self.magic.contains_key(&s))
    }
    /// The fields of a struct with their types, and for those with a derivative also its type.
    pub fn differentiable_fields(
        &mut self,
        cx: GenericsId,
        ty: TermId,
    ) -> Res<List<(Sym, TermId, Option<TermId>)>> {
        let mut out = List::new();
        let Some((s, args)) = self.head(ty) else {
            return Ok(out);
        };
        for f in self.fields_of(s)? {
            let t = self.type_of(f)?;
            let t = self.fill(t, args)?;
            let d = match self.has_derivative(f) {
                true => self.differential(cx, t)?.map(|(_, d)| d),
                false => None,
            };
            out.push((f, t, d));
        }
        Ok(out)
    }
    /// Whether a field takes part in the derivative of its struct.
    pub fn has_derivative(&self, field: Sym) -> bool {
        let d = &self.syms[field];
        let ast = &self.units[d.unit].ast;
        !ast.has(d.decl, Word::NoDiff) && !is_no_diff(ast, ast.decls[d.decl].ty)
    }
    /// The type of the derivative, which the compiler makes: a struct with the derivatives of all fields that have one.
    ///
    /// It is the type itself when that would be the same, and has no fields when the type is no struct.
    fn made_differential(&mut self, owner: Sym, cx: GenericsId, ty: TermId) -> Res<TermId> {
        let Some((s, _)) = self.head(ty) else {
            return Ok(TermId::ERROR);
        };
        if self.is_class(ty) {
            // A derivative is a value, and an object with the same fields would be shared by all that hold it.
            let fields = self.differentiable_fields(cx, ty)?;
            if fields.iter().any(|(.., d)| d.is_some()) {
                return Ok(TermId::ERROR);
            }
        }
        let is_struct = self.struct_of(ty).is_some();
        let base = match is_struct {
            true => self.struct_base(s)?,
            false => None,
        };
        // Nothing here has a place for the derivative of what is inherited.
        if let Some(b) = base {
            let t = self.type_of(b)?;
            if self.differential(cx, t)?.is_some() {
                return Ok(TermId::ERROR);
            }
        }
        // Everything that may have to wait comes before the first new declaration.
        let fields = match is_struct {
            true => self.differentiable_fields(cx, ty)?,
            false => List::new(),
        };
        let mut is_same = is_struct && base.is_none();
        for &(_, t, d) in &fields {
            is_same &= match d {
                Some(d) => self.equal(cx, t, d)?,
                None => false,
            };
        }
        if is_same {
            return Ok(ty);
        }
        // An extension says that the struct has a derivative, but not what a struct looks like.
        let around = SymData {
            span: self.syms[owner].span,
            flags: self.syms[owner].flags,
            ..self.syms[s]
        };
        // Whoever may use the struct or a field may also use its derivative.
        let access = |w: &World, s: Sym| match w.access_of(s) {
            Access::Public => flag::PUBLIC,
            Access::Internal => flag::INTERNAL,
            Access::Private => flag::PRIVATE,
        };
        let n = self.syms.push(SymData {
            kind: Kind::Struct,
            name: self.attrs.differential,
            parent: s,
            flags: around.flags & flag::LIBRARY | flag::MADE | access(self, s),
            ..around
        });
        self.generics.insert(n, Some(cx));
        let base = self.add_sym(SymData {
            kind: Kind::Base,
            name: Name::NONE,
            parent: n,
            index: u32::MAX,
            flags: flag::MADE,
            ..around
        });
        // Another module can say what the struct is, and then its derivative is that of the other struct.
        if self.terms.is_decided_later(s) {
            self.terms.decide_later(n);
            self.terms.decide_later(base);
        }
        let i = self.interface(self.known.differentiable);
        self.types.insert(base, Fact::Done(i));
        let with = fields.iter().filter_map(|&(f, _, d)| Some((f, d?)));
        for (i, (f, d)) in with.enumerate() {
            let old = self.syms[f];
            let new = self.add_sym(SymData {
                parent: n,
                index: i as u32,
                flags: flag::MADE | access(self, f),
                ..old
            });
            self.types.insert(new, Fact::Done(d));
        }
        let count = self.generics_table[cx].params.len() as u32;
        let args = self.terms.identity(count);
        Ok(self.terms.add(Term::Ref { sym: n, args }))
    }
    /// The name in the `[DerivativeMember(D.name)]` of a field. An extension can add it to a field that it repeats with `extern`.
    pub(crate) fn written_place(&mut self, field: Sym) -> Res<Option<Name>> {
        self.settle_extensions()?;
        let (name, owner) = (self.syms[field].name, self.syms[field].parent);
        let mut all = list![field];
        for &e in self.extensions.get(&owner).into_iter().flatten() {
            let repeated = self.named_in(e, name).iter().copied();
            all.extend(repeated.filter(|&f| self.has(f, flag::EXTERN)));
        }
        for f in all {
            let ast = self.ast_of(f);
            if let Some(m) = ast.attr(self.syms[f].decl, self.attrs.derivative_member)
                && let Some(&e) = ast.args(m.args).first()
                && let Expr::Member { name, .. } = ast.exprs[e]
            {
                return Ok(Some(name));
            }
        }
        Ok(None)
    }
    /// The field of the differential type that holds the derivative of a field.
    pub fn derivative_field(&mut self, field: Sym, differential: TermId) -> Res<Option<Sym>> {
        let Some((d, _)) = self.head(differential) else {
            return Ok(None);
        };
        if self.syms[field].parent == d {
            return Ok(Some(field));
        }
        let name = match self.written_place(field)? {
            Some(name) => name,
            // The compiler takes the names over when it makes the type.
            None if self.has(d, flag::MADE) => self.syms[field].name,
            None => return Ok(None),
        };
        let found = self.named_in(d, name).iter().copied();
        Ok(found.into_iter().find(|&f| self.kind(f) == Kind::Field))
    }
}

impl Fx<'_> {
    /// `fwd_diff(f)` or `bwd_diff(f)`.
    pub(crate) fn derivative(&mut self, how: Derived, f: ExprId, span: Span) -> Res<NodeId> {
        // Whoever calls the derivative checks whether the function may be used.
        let any = core::mem::replace(&mut self.sees_all, true);
        let n = self.function_name(f);
        self.sees_all = any;
        self.derivative_of(how, n?, span)
    }
    /// Whether an expression names functions, and not what they give.
    pub(crate) fn is_function(&self, n: NodeId) -> bool {
        match self.t.nodes[n].kind {
            NodeKind::Overload(set) => self
                .t
                .cands(set)
                .first()
                .is_some_and(|c| self.w.kind(c.sym) == Kind::Func),
            _ => false,
        }
    }
    /// `f.fwd_diff` and `f.bwd_diff`, the only members that a function has.
    pub(crate) fn member_of_function(&mut self, f: NodeId, name: Name, span: Span) -> Res<NodeId> {
        let names = &self.w.attrs;
        let how = match name {
            n if n == names.fwd_diff => Derived::Forward,
            n if n == names.bwd_diff => Derived::Backward,
            _ => {
                let (name, what) = (text!("{}", self.w.name(name)), self.describe(f));
                let at = self.token_of(span);
                self.error(30027, at, text!("'{name}' is not a member of {what}"));
                return Ok(self.error_node(span));
            }
        };
        self.derivative_of(how, f, span)
    }
    fn derivative_of(&mut self, how: Derived, n: NodeId, span: Span) -> Res<NodeId> {
        if self.is_error(n) {
            return Ok(self.error_node(span));
        }
        let NodeKind::Overload(set) = self.t.nodes[n].kind else {
            let what = self.describe(n);
            self.error(
                33070,
                self.span(n),
                text!("a derivative needs a function, but this is {what}"),
            );
            return Ok(self.error_node(span));
        };
        let mut out: List<Cand> = List::new();
        let (mut bound, mut without): (_, List<Cand>) = (None, List::new());
        let at = self.w.sources.first_word(span);
        for c in List::from(self.t.cands(set)) {
            // What announces a function again is not another function.
            if self.w.first_of(c.sym)? != c.sym {
                continue;
            }
            let kind = self.w.kind(c.sym);
            if !matches!(kind, Kind::Func | Kind::Ctor) && !kind.is_accessor() {
                continue;
            }
            let sig = self.w.sig(c.sym)?;
            if self.w.sig_table[sig].this.is_some() && c.this.is_some() {
                bound = Some(c.sym);
                continue;
            }
            if self.given_candidates(how, c, &mut out)? {
                continue;
            }
            if let Some(by) = self.w.any_custom(how.given_by(), c.sym)?
                && !self.w.is_visible(by, self.scope, self.unit)?
            {
                self.not_visible(by, at);
                return Ok(self.error_node(span));
            }
            if !self.w.has_mode(c.sym, how != Derived::Forward)? {
                without.push(c);
                continue;
            }
            // The declaration of such a function has the message, and no call of the derivative can be right.
            let has_message =
                self.w.can_throw(c.sym)? || !self.w.reference_params(c.sym)?.is_empty();
            if has_message && !self.w.has(c.sym, flag::LIBRARY) {
                return Ok(self.error_node(span));
            }
            self.check_promised(c.sym, at);
            let sym = self.w.derived(how, c.sym)?;
            let by = self.w.any_custom(how.given_by(), c.sym)?;
            if let Some(by) = by.filter(|&by| !self.w.own_requires(by).is_empty()) {
                self.w.needy.insert(sym, by);
            }
            out.push(Cand { sym, ..c });
        }
        if out.is_empty() {
            let d = match (without.last(), bound) {
                (Some(c), _) if self.w.is_given_wrongly(how, c.sym)? => {
                    return Ok(self.error_node(span));
                }
                (Some(c), _) => self.lacks_derivative(how, c.sym, at)?,
                (None, Some(s)) => {
                    let name = text!("{}", self.w.sym_name(s));
                    Diag::error(
                        30098,
                        self.span(n),
                        text!("'{name}' belongs to a value, so it has no derivative on its own"),
                    )
                    .help(text!("name it through its type and give the value as the first argument, as in 'fwd_diff(Type::{name})(value, ...)'"))
                }
                _ => Diag::error(33070, self.span(n), "a derivative needs a function"),
            };
            self.report(d);
            return Ok(self.error_node(span));
        }
        // The arguments may mean one of those without a derivative, which a call has to say.
        for c in without {
            let sym = self.w.derived(how, c.sym)?;
            out.push(Cand { sym, ..c });
        }
        let range = self.t.cands.extend(out);
        let set = self.t.sets.push(range);
        Ok(self.node(NodeKind::Overload(set), TermId::OVERLOAD, span))
    }
    fn lacks_derivative(&mut self, how: Derived, f: Sym, at: Span) -> Res<Diag> {
        let name = text!("{}", self.w.sym_name(f));
        let (way, mark) = match how {
            Derived::Forward => ("forward", "ForwardDifferentiable"),
            _ => ("backward", "Differentiable"),
        };
        let place = self.w.syms[f].span;
        let help = match self.w.reference_params(f)?.first() {
            // An attribute would be refused, too.
            Some(p) => {
                let what = text!("let '{name}' receive '{}' by value", self.w.name(p.name));
                match self.w.offers_of(how, f).is_empty() {
                    true => text!("{what}, and write '[{mark}]' in front of it"),
                    false => what,
                }
            }
            None => text!("write '[{mark}]' in front of '{name}'"),
        };
        Ok(
            Diag::error(30027, at, text!("'{name}' has no {way} derivative"))
                .note(place, text!("'{name}' is declared here"))
                .help(help),
        )
    }
    /// Reports a call of the derivative of a function that has none. `name` is the expression that names the derivative.
    pub(crate) fn check_derived(&mut self, f: Sym, name: Span) -> Res<bool> {
        let Some((how, of)) = self.w.origin(f) else {
            return Ok(true);
        };
        let at = self.w.sources.first_word(name);
        if self.w.gives_place(of)? {
            // A derivative gives values, and the place would be lost.
            let what = "the derivative of a function that returns a place";
            let help = "return the value instead of a 'Ref'";
            self.report(Diag::unsupported(at, what, help));
            return Ok(false);
        }
        if self.w.has_mode(of, how != Derived::Forward)? {
            let sig = self.w.sig(f)?;
            let mut params = self.w.sig_table[sig].params.iter();
            let writes = params.any(|p| p.pass.writes() && self.w.terms.is_pack_type(p.ty));
            if writes {
                // Nothing can stand for the places of several arguments at once.
                let what = "'bwd_diff' of a function that takes a pack";
                let help = "call it in a function without a pack, and differentiate that";
                self.report(Diag::unsupported(at, what, help));
            }
            return Ok(!writes);
        }
        if !self.w.is_given_wrongly(how, of)? {
            let d = self.lacks_derivative(how, of, at)?;
            self.report(d);
        }
        Ok(false)
    }

    /// An interface can leave it open whether a function has a derivative.
    fn check_promised(&mut self, f: Sym, at: Span) {
        let maybe = self.w.attrs.maybe_differentiable;
        if self.w.is_made(f) || self.w.has(f, flag::LIBRARY) {
            return;
        }
        if self.w.ast_of(f).attr(self.w.syms[f].decl, maybe).is_some() {
            let name = text!("{}", self.w.sym_name(f));
            self.report(
                Diag::error(
                    30403,
                    at,
                    text!("the interface does not promise that '{name}' has a derivative"),
                )
                .help(
                    "write '[Differentiable]' instead of '[MaybeDifferentiable]' in the interface",
                ),
            );
        }
    }
    /// The expression of a statement that starts with `no_diff`.
    ///
    /// 'slangc' reads the word there as one in front of a declaration and forgets it, so it is no mistake whatever follows.
    pub(crate) fn marked_statement(&mut self, mods: &[Modifier], n: NodeId) -> NodeId {
        let is_marked = mods.iter().any(|m| m.kind == ModKind::Word(Word::NoDiff));
        if !is_marked || !self.differentiable || self.is_error(n) {
            return n;
        }
        let span = self.span(n);
        if let NodeKind::Call { .. } = self.t.nodes[n].kind {
            return self.node(NodeKind::NoDiff(n), self.ty(n), span);
        }
        let what = "'no_diff' changes nothing at the start of a statement that is no call";
        let d = Diag::warning(38032, span, what);
        self.report(d.help("put it directly in front of the call that it is about, or remove it"));
        n
    }
    /// Whether `no_diff` can stand in front of an expression, because it calls something or reads an element.
    fn takes_mark(&mut self, mut e: ExprId, mut n: NodeId) -> bool {
        loop {
            let inner = match self.ast.exprs[e] {
                Expr::Paren(inner) => {
                    e = inner;
                    continue;
                }
                Expr::Index { .. } | Expr::Select { .. } => return true,
                Expr::Cast { value, .. } => value,
                Expr::Call { args, .. } => match self.ast.args(args) {
                    &[only] => only,
                    _ => return true,
                },
                // On numbers these are no calls, but on other types somebody has written a function for them.
                Expr::Unary { .. } | Expr::Binary { .. } => {
                    return !matches!(
                        self.t.nodes[n].kind,
                        NodeKind::Op { .. } | NodeKind::Const(_) | NodeKind::Cast(_)
                    );
                }
                _ => return false,
            };
            // A conversion to the type that the value has already is as if it were not there.
            match self.t.nodes[n].kind {
                NodeKind::Retype(of) if self.w.same_type(self.ty(of), self.ty(n)) => n = of,
                NodeKind::Op { .. } => {}
                _ => return true,
            }
            e = inner;
        }
    }
    /// `no_diff value`
    pub(crate) fn no_diff(&mut self, e: ExprId, span: Span) -> Res<NodeId> {
        let n = self.expr(e)?;
        if self.is_error(n) {
            return Ok(n);
        }
        if !self.takes_mark(e, n) {
            let d = Diag::error(
                38031,
                span,
                "'no_diff' belongs in front of a call or subscript",
            );
            self.report(d.help("use 'detach(...)' to take any other value as constant"));
        } else if !self.differentiable {
            let d = Diag::error(
                38033,
                span,
                "'no_diff' has no meaning here, because this function has no derivative",
            );
            self.report(d.help("remove 'no_diff', or mark the function with '[Differentiable]'"));
        }
        let ty = self.ty(n);
        Ok(self.node(NodeKind::NoDiff(n), ty, span))
    }

    /// The zero of a differential type, made from those of its fields.
    pub(crate) fn made_zero(&mut self, ty: TermId, result: TermId, span: Span) -> Res<NodeId> {
        if !self.w.same_type(ty, result) {
            return self.differential_call(result, self.w.attrs.dzero, &[], span);
        }
        let mut items = self.zero_of_base(ty, span)?;
        for (_, t, d) in self.w.differentiable_fields(self.cx, ty)? {
            items.push(match d {
                Some(_) => self.differential_call(t, self.w.attrs.dzero, &[], span)?,
                None => self.node(NodeKind::Zero, t, span),
            });
        }
        let items = self.refs(&items);
        Ok(self.node(NodeKind::Make(items), result, span))
    }
    /// What stands in front of the fields of a derivative that is a struct with a base. It takes no part in the derivative.
    fn zero_of_base(&mut self, ty: TermId, span: Span) -> Res<List<NodeId>> {
        let mut items = List::new();
        if let Some((s, args)) = self.w.head(ty)
            && let Some(base) = self.w.struct_base(s)?
        {
            let t = self.w.type_of(base)?;
            let t = self.w.fill(t, args)?;
            items.push(self.node(NodeKind::Zero, t, span));
        }
        Ok(items)
    }
    /// The sum of two values of a differential type, made from those of its fields.
    pub(crate) fn made_sum(
        &mut self,
        ty: TermId,
        result: TermId,
        args: &[NodeId],
        span: Span,
    ) -> Res<NodeId> {
        let dadd = self.w.attrs.dadd;
        if !self.w.same_type(ty, result) {
            return self.differential_call(result, dadd, args, span);
        }
        let outer = self.w.head(ty).map_or(ListId::EMPTY, |(_, a)| a);
        let mut items = self.zero_of_base(ty, span)?;
        for (f, t, d) in self.w.differentiable_fields(self.cx, ty)? {
            if d.is_none() {
                items.push(self.node(NodeKind::Zero, t, span));
                continue;
            }
            let mut parts = List::new();
            for &a in args {
                parts.push(self.field(a, f, outer, span)?);
            }
            items.push(self.differential_call(t, dadd, &parts, span)?);
        }
        let items = self.refs(&items);
        Ok(self.node(NodeKind::Make(items), result, span))
    }
    /// Calls `dzero` or `dadd` of a type.
    fn differential_call(
        &mut self,
        ty: TermId,
        name: Name,
        args: &[NodeId],
        span: Span,
    ) -> Res<NodeId> {
        let interface = self.w.interface(self.w.known.differentiable);
        let Some(proof) = self.w.find_proof(self.cx, ty, interface)? else {
            return Ok(self.error_node(span));
        };
        let Some(&sym) = self.w.named_in(self.w.known.differentiable, name).first() else {
            return Ok(self.error_node(span));
        };
        let outer = self.w.inside(interface, ty, proof);
        let cand = Cand {
            sym,
            outer,
            proof: Some(proof),
            this: None,
            given: Range::EMPTY,
            free: false,
            distance: 0,
        };
        self.resolve(List::from([cand]), args, span, span)
    }
}
