//! Checks what declarations say about derivatives. Functions that belong to others are checked where they are looked up.

use crate::check::Fx;
use crate::custom::Custom;
use crate::diff::{Derived, Level, Role};
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Loc, Name, Span, Text, text};
use slag_ir::{ListId, Sym, Term, TermId};
use slag_syntax::{Ast, DeclId, Expr, ExprId, ModKind, Modifier, Word};

/// Whether a function has the derivatives that an interface promises.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Kept {
    Yes,
    /// It has none at all, so it is another function than the one that the interface asks for.
    Unlike,
    /// It is a constructor without one that another function calls, and a derivative that goes into it gets lost.
    Lost,
    No,
}

impl World {
    pub(crate) fn check_marks(&mut self, s: Sym) -> Res<()> {
        if self.has(s, flag::LIBRARY) || self.is_made(s) {
            return Ok(());
        }
        let ast = self.ast_of(s);
        let d = self.syms[s].decl;
        let kind = self.kind(s);
        let is_function = matches!(kind, Kind::Func | Kind::Ctor) || kind.is_accessor();
        match kind {
            Kind::Struct => self.check_both_kinds(s),
            Kind::Field | Kind::Global => {
                self.check_counter(s)?;
                self.check_member(s, &ast, d)
            }
            _ if is_function => {
                self.check_trivial(s, &ast, d);
                self.check_requirement_marks(s, &ast, d);
                self.check_reference_params(s, &ast, d)?;
                if self.is_marked(s) {
                    // The types of the derivatives are made from all parts of these.
                    for p in self.passed_params(s)? {
                        self.is_endless(p.ty)?;
                    }
                }
                if self.derivative_mark(&ast, d).is_some() && self.can_throw(s)? {
                    self.report_throwing(s);
                }
                self.check_borrows(s, &ast, d)
            }
            _ => Ok(()),
        }
    }
    /// A derivative cannot be zero and follow the body at the same time.
    fn check_trivial(&mut self, f: Sym, ast: &Ast, d: DeclId) {
        if !self.is_marked(f) {
            return;
        }
        if let Some(m) = ast.attr(d, self.attrs.treat_as_differentiable) {
            self.diags.push(
                Diag::error(
                    39999,
                    self.mark_span(m),
                    "this makes the derivative zero, but another attribute asks for one that follows the body",
                )
                .help("keep only one of the two attributes"),
            );
        } else if let Some(m) = ast.attr(d, self.attrs.has_trivial_forward) {
            let what = "a function whose forward derivative is zero, but whose reverse derivative follows the body";
            let help = "write '[TreatAsDifferentiable]' to make both zero, or remove this to get both from the body";
            self.diags
                .push(Diag::unsupported(self.mark_span(m), what, help));
        }
    }
    fn check_requirement_marks(&mut self, f: Sym, ast: &Ast, d: DeclId) {
        let owner = self.syms[f].parent;
        let is_requirement = self.kind(owner) == Kind::Interface
            || self.kind(f).is_accessor() && self.kind(self.syms[owner].parent) == Kind::Interface;
        if is_requirement && let Some(m) = ast.attr(d, self.attrs.treat_as_differentiable) {
            self.diags.push(
                Diag::error(
                    30313,
                    self.mark_span(m),
                    "'[TreatAsDifferentiable]' cannot be used for a function that an interface asks for",
                )
                .help("write it at the functions of the types, and '[Differentiable]' here"),
            );
        }
        if !is_requirement && let Some(m) = ast.attr(d, self.attrs.maybe_differentiable) {
            self.diags.push(
                Diag::error(
                    30314,
                    self.mark_span(m),
                    "'[MaybeDifferentiable]' can only be used for a function that an interface asks for",
                )
                .help("write '[Differentiable]', or remove the attribute"),
            );
        }
    }
    /// The name of an attribute, which is what the messages about it point to.
    pub(crate) fn mark_span(&self, m: &Modifier) -> Span {
        match m.kind {
            // `vk::` in front says only where the name comes from.
            ModKind::Attribute | ModKind::Unread => self.sources.token(Loc(m.data)),
            _ => m.span,
        }
    }
    /// Whether an attribute of a function says anything about its derivatives.
    /// The body can leave them out for a part then.
    pub fn speaks_of_derivatives(&self, f: Sym) -> bool {
        self.is_marked(f)
            || !self.is_made(f)
                && self
                    .derivative_mark(&self.ast_of(f), self.syms[f].decl)
                    .is_some()
    }
    /// The attribute that asks for a derivative of a function or gives one.
    pub(crate) fn derivative_mark<'a>(&self, ast: &'a Ast, d: DeclId) -> Option<&'a Modifier> {
        let n = &self.attrs;
        let marks = [
            n.differentiable,
            n.forward_differentiable,
            n.backward_differentiable,
            n.treat_as_differentiable,
            n.has_trivial_forward,
            n.forward_derivative,
            n.forward_derivative_of,
            n.backward_derivative,
            n.backward_derivative_of,
        ];
        ast.mods(d)
            .iter()
            .find(|m| m.kind == ModKind::Attribute && marks.contains(&m.name))
    }
    /// The parameters of a function that name a variable of the caller. A derivative would have to use it in another order.
    pub(crate) fn reference_params(&mut self, f: Sym) -> Res<List<Param>> {
        let ast = self.ast_of(f);
        let sig = self.sig(f)?;
        let is_reference = |p: &Param| {
            p.decl.is_some_and(|d| {
                [
                    Word::Ref,
                    Word::RefReadOnly,
                    Word::RefWriteOnly,
                    Word::GroupShared,
                ]
                .iter()
                .any(|&w| ast.has(d, w))
            })
        };
        let params = self.sig_table[sig].params.iter();
        Ok(params.filter(|p| is_reference(p)).cloned().collect())
    }
    fn check_reference_params(&mut self, f: Sym, ast: &Ast, d: DeclId) -> Res<()> {
        let Some(m) = self.derivative_mark(ast, d) else {
            return Ok(());
        };
        let n = &self.attrs;
        let is_given = [n.forward_derivative_of, n.backward_derivative_of].contains(&m.name);
        for p in self.reference_params(f)? {
            let (f, name) = (
                text!("{}", self.sym_name(f)),
                text!("{}", self.name(p.name)),
            );
            let d = if is_given {
                Diag::error(
                    38044,
                    p.span,
                    text!("the derivative '{f}' cannot receive '{name}' by reference"),
                )
                .note_code(
                    38044,
                    self.mark_span(m),
                    "this makes the function a derivative",
                )
                .help("pass the parameter by value, or use a global variable directly")
            } else {
                Diag::error(
                    38038,
                    p.span,
                    text!("'{f}' cannot be differentiated, because it receives '{name}' by reference"),
                )
                .note_code(38038, self.mark_span(m), "this asks for a derivative")
                .help("remove that attribute if nobody needs the derivative, or pass the parameter by value")
            };
            self.diags.push(d);
        }
        Ok(())
    }
    pub(crate) fn can_throw(&mut self, f: Sym) -> Res<bool> {
        let sig = self.sig(f)?;
        Ok(self.sig_table[sig].throws != TermId::VOID)
    }
    /// A derivative and what the reverse derivative keeps for it have no place for an error.
    pub(crate) fn report_throwing(&mut self, f: Sym) {
        let what = text!(
            "'{}' can throw an error, which no derivative and no function with a derivative can do",
            self.sym_name(f)
        );
        let d = Diag::error(38105, self.syms[f].span, what);
        self.diags.push(d.help(
            "return a value that says what went wrong, or remove what asks for the derivative",
        ));
    }
    /// A borrowed value has no room for the derivative that a caller gets back.
    fn check_borrows(&mut self, f: Sym, ast: &Ast, d: DeclId) -> Res<()> {
        if self.derivative_mark(ast, d).is_none() {
            return Ok(());
        }
        let cx = self.generics(f)?;
        let id = self.sig(f)?;
        let sig = self.sig_table[id].clone();
        for p in &sig.params {
            let Some(d) = p.decl else { continue };
            let word = |m: &&Modifier| {
                matches!(
                    m.kind,
                    ModKind::Word(Word::Borrow) | ModKind::Word(Word::ConstRef)
                )
            };
            let Some(m) = ast.mods(d).iter().find(word) else {
                continue;
            };
            if self.role(cx, p.ty, p.no_diff)? != Role::Plain {
                let name = text!("{}", self.name(p.name));
                self.diags.push(
                    Diag::error(
                        38034,
                        self.mark_span(m),
                        text!("'{name}' has a derivative, so it cannot be borrowed"),
                    )
                    .help("remove this word, or write 'no_diff' in front of the parameter"),
                );
            }
        }
        let (borrowed, referred) = (self.attrs.constref, self.attrs.by_ref);
        let this = ast.attr(d, borrowed).or_else(|| ast.attr(d, referred));
        if let Some(m) = this
            && sig.this.is_some()
            && self.role(cx, sig.this_type, false)? != Role::Plain
        {
            let name = text!("{}", self.name(m.name));
            let ty = self.show(sig.this_type);
            self.diags.push(
                Diag::error(
                    38036,
                    self.mark_span(m),
                    text!(
                        "'{ty}' has a derivative, so a differentiable method cannot use '[{name}]'"
                    ),
                )
                .help("remove the attribute"),
            );
        }
        Ok(())
    }

    // Functions that an interface asks for.

    /// Whether a function has a derivative in this direction for its callers.
    pub(crate) fn has_mode(&mut self, f: Sym, is_backward: bool) -> Res<bool> {
        self.has_mode_after(f, is_backward, 0)
    }
    /// The same after `steps` functions that name others. They can name each other in a circle, which leads to no derivative.
    fn has_mode_after(&mut self, f: Sym, is_backward: bool, steps: u32) -> Res<bool> {
        /// More steps than anybody writes, and few enough for the stack.
        const MOST: u32 = 32;
        if steps > MOST {
            return Ok(false);
        }
        match self.made.get(&f) {
            Some(&Made::Derived(Derived::Forward, f)) => {
                return match self.named_custom(Custom::Forward, f)? {
                    Some(t) => match self.head(t) {
                        Some((by, _)) => self.has_mode_after(by, is_backward, steps + 1),
                        None => Ok(true),
                    },
                    None => Ok(true),
                };
            }
            Some(Made::Derived(..)) => return Ok(false),
            Some(&Made::Given(_, by)) => return self.has_mode_after(by, is_backward, steps + 1),
            Some(_) => return Ok(true),
            None => {}
        }
        if let Some(level) = self.trivial_level(f)? {
            return Ok(level == Level::Both || !is_backward);
        }
        let ast = self.ast_of(f);
        // Its forward derivative is zero, and it also says how to go back.
        let is_zero = |w: &Self| {
            ast.attr(w.syms[f].decl, w.attrs.has_trivial_forward)
                .is_some()
        };
        if !is_backward && is_zero(self) {
            return Ok(true);
        }
        let is_marked = self.derivative_mark(&ast, self.syms[f].decl).is_some();
        if !is_marked && (self.can_throw(f)? || !self.reference_params(f)?.is_empty()) {
            return Ok(false);
        }
        let level = self.marked_level(f);
        if level == Level::Both || level == Level::Forward && !is_backward {
            return Ok(true);
        }
        let given: &[Custom] = match is_backward {
            true => &[Custom::Backward, Custom::Apply],
            false => &[Custom::Forward],
        };
        for &kind in given {
            if self.has_custom(kind, f)? {
                return Ok(true);
            }
        }
        match self.any_custom(Custom::Primal, f)? {
            // A name that leads to nothing has been reported.
            Some(by) if by == f => Ok(true),
            Some(by) => self.has_mode_after(by, is_backward, steps + 1),
            None => Ok(false),
        }
    }
    /// Whether the function `f` of a type has the derivatives that an interface promises for `r`. If not, this has been reported.
    ///
    /// `is_direct` says that it is the answer itself, and not a member of a base or one that another function has to call.
    pub(crate) fn keeps_promise(&mut self, f: Sym, r: Sym, is_direct: bool) -> Res<Kept> {
        if matches!(self.kind(r), Kind::Property | Kind::Subscript) {
            for a in self.accessors(r) {
                if let Some(m) = self.accessor(f, self.kind(a))
                    && self.keeps_promise(m, a, is_direct)? != Kept::Yes
                {
                    return Ok(Kept::No);
                }
            }
            return Ok(Kept::Yes);
        }
        let kind = self.kind(r);
        let is_function = matches!(kind, Kind::Func | Kind::Ctor) || kind.is_accessor();
        let maybe = self.attrs.maybe_differentiable;
        if !is_function || self.ast_of(r).attr(self.syms[r].decl, maybe).is_some() {
            return Ok(Kept::Yes);
        }
        let level = self.marked_level(r);
        for (is_backward, needed) in [(false, Level::Forward), (true, Level::Both)] {
            if level >= needed && !self.has_mode(f, is_backward)? {
                return self.report_mode(f, r, is_backward, is_direct);
            }
        }
        if level != Level::None && self.hides_change(f, r)? {
            self.hidden_changes.insert(f, r);
        }
        Ok(Kept::Yes)
    }
    /// Whether a function changes something together with its derivative, which callers of the requirement never see.
    fn hides_change(&mut self, f: Sym, r: Sym) -> Res<bool> {
        let (own, asked) = (self.passed_params(f)?, self.passed_params(r)?);
        let (inside, outside) = (self.generics(f)?, self.generics(r)?);
        for (p, q) in own.iter().zip(&asked) {
            if p.pass.writes()
                && self.role(inside, p.ty, p.no_diff)? != Role::Plain
                && self.role(outside, q.ty, q.no_diff)? == Role::Plain
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Whether an interface asks for a function with other types than this one has, when each type also says whether it has a derivative.
    ///
    /// What has no derivative in the interface is passed without one, and a function without a mark has to say so itself.
    fn differs_in_derivatives(&mut self, f: Sym, r: Sym) -> Res<bool> {
        let (own, asked) = (self.sig(f)?, self.sig(r)?);
        let no_diff = self.sig_table[own].no_diff_result;
        let result = &self.sig_table[asked];
        let (result, no_diff_result) = (result.result, result.no_diff_result);
        let inside = self.generics(r)?;
        if result != TermId::VOID
            && no_diff != (self.role(inside, result, no_diff_result)? == Role::Plain)
        {
            return Ok(true);
        }
        let (own, asked) = (self.passed_params(f)?, self.passed_params(r)?);
        for (p, q) in own.iter().zip(&asked) {
            if p.no_diff != (self.role(inside, q.ty, q.no_diff)? == Role::Plain) {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Whether two functions with the same types also agree in what takes part in derivatives.
    pub(crate) fn agrees_in_derivatives(&mut self, f: Sym, r: Sym) -> Res<bool> {
        Ok(self.left_out(f)? == self.left_out(r)?)
    }
    /// For each value that goes into a function or comes out of it whether it takes no part in derivatives.
    ///
    /// A function with a derivative leaves out what has none. Any other one leaves out what its declaration says, because nobody looks at the types.
    fn left_out(&mut self, f: Sym) -> Res<List<bool>> {
        let (cx, sig) = (self.generics(f)?, self.sig(f)?);
        let has_derivative = self.level(f)? != Level::None;
        let sig = self.sig_table[sig].clone();
        let mut values: List<(TermId, bool)> = List::from([(sig.result, sig.no_diff_result)]);
        values.extend(sig.this.map(|_| (sig.this_type, sig.no_diff_this)));
        values.extend(sig.params.iter().map(|p| (p.ty, p.no_diff)));
        let mut out = List::new();
        for (ty, no_diff) in values {
            out.push(match has_derivative && ty != TermId::VOID {
                true => self.role(cx, ty, no_diff)? == Role::Plain,
                false => no_diff,
            });
        }
        Ok(out)
    }
    /// Whether a constructor without a derivative gets something with one, which the interface promises to find in the object again.
    fn loses_change(&mut self, f: Sym, r: Sym) -> Res<bool> {
        let (inside, asked) = (self.generics(r)?, self.sig(r)?);
        let made = self.sig_table[asked].result;
        if self.role(inside, made, false)? == Role::Plain {
            return Ok(false);
        }
        let (own, asked) = (self.passed_params(f)?, self.passed_params(r)?);
        for (p, q) in own.iter().zip(&asked) {
            if !p.no_diff && self.role(inside, q.ty, q.no_diff)? != Role::Plain {
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn report_mode(&mut self, f: Sym, r: Sym, is_backward: bool, is_direct: bool) -> Res<Kept> {
        let can_differ = !self.kind(f).is_accessor() && self.level(f)? == Level::None;
        let differs = can_differ && (!is_direct || self.differs_in_derivatives(f, r)?);
        if differs && self.kind(r) == Kind::Ctor {
            // Another function calls it, which is only wrong when a derivative goes in.
            return Ok(match self.loses_change(f, r)? {
                true => Kept::Lost,
                false => Kept::Yes,
            });
        }
        let number = if differs { 38105 } else { 38110 };
        let name = self.called(f);
        let mark = match self.marked_level(r) {
            Level::Forward => "ForwardDifferentiable",
            _ => "Differentiable",
        };
        let way = if is_backward { "backward" } else { "forward" };
        let asks = text!("'{}' asks for it", self.sym_name(self.interface_around(r)));
        self.diags.push(
            Diag::error(
                number,
                self.syms[f].span,
                text!("{name} has no {way} derivative, but the interface promises one"),
            )
            .note(self.syms[r].span, asks)
            .help(text!("write '[{mark}]' in front of {name}")),
        );
        Ok(if number == 38110 {
            Kept::No
        } else {
            Kept::Unlike
        })
    }

    /// The interface that a requirement belongs to. An accessor stands inside of another requirement.
    pub fn interface_around(&self, r: Sym) -> Sym {
        let mut at = r;
        while !matches!(self.kind(at), Kind::Interface | Kind::Module) {
            at = self.syms[at].parent;
        }
        at
    }
    /// Whether a derivative of a function is made from its body.
    pub(crate) fn is_followed(&mut self, f: Sym) -> Res<bool> {
        let level = self.marked_level(f);
        Ok(
            level >= Level::Forward && self.any_custom(Custom::Forward, f)?.is_none()
                || level == Level::Both && self.any_custom(Custom::Backward, f)?.is_none(),
        )
    }

    // Types with derivatives.

    fn check_both_kinds(&mut self, s: Sym) -> Res<()> {
        let (value, pointer) = (self.known.differentiable, self.known.differentiable_ptr);
        if value.is_none() || pointer.is_none() {
            return Ok(());
        }
        let cx = self.generics(s)?;
        let ty = self.self_ref(s)?;
        for i in [value, pointer] {
            let i = self.terms.reference(i, &[]);
            if self.find_proof(cx, ty, i)?.is_none() {
                return Ok(());
            }
        }
        let name = text!("{}", self.sym_name(s));
        self.diags.push(
            Diag::error(
                30311,
                self.syms[s].span,
                text!("'{name}' conforms to 'IDifferentiable' and to 'IDifferentiablePtrType'"),
            )
            .help("keep the first one for a value, and the second one for something that points to values"),
        );
        Ok(())
    }
    /// Checks what the compiler adds to a type whose declaration `s` says in `base` that it is differentiable.
    pub(crate) fn check_differential(&mut self, s: Sym, base: Sym, proof: TermId) -> Res<()> {
        if self.has(s, flag::LIBRARY) {
            return Ok(());
        }
        let cx = self.generics(s)?;
        let ty = match self.kind(s) {
            Kind::Extension => self.type_of(s)?,
            _ => self.self_ref(s)?,
        };
        let Some((_, differential)) = self.differential(cx, ty)? else {
            return Ok(());
        };
        if self.terms.has_error(ty) || self.is_endless(ty)? {
            return Ok(());
        }
        let name = self.attrs.differential;
        let written = self.named_in(s, name).first().copied();
        let alias = written.filter(|&a| self.kind(a) == Kind::Alias);
        let asked = self.named_in(self.known.differentiable, name).first();
        let mut is_written = written.is_some();
        if let (Some(a), Some(&req)) = (alias, asked) {
            if self.is_left_to_compiler(a, req) {
                is_written = false;
                if self.kind(s) != Kind::Extension {
                    let shown = text!("{}", self.sym_name(s));
                    let what =
                        text!("'{shown}' declares its 'Differential' as 'Differential' itself");
                    self.diags.push(
                        Diag::error(30200, self.syms[s].span, what)
                            .note(self.syms[a].span, "it is declared here")
                            .help(text!(
                                "remove that declaration, so that the compiler makes the type, or name the type, as in 'typealias Differential = {shown}'"
                            )),
                    );
                    return Ok(());
                }
            } else {
                let t = self.type_of(a)?;
                if self.names_itself(t, proof, req) {
                    // As upstream has it, only the name alone can say that the compiler makes the type.
                    self.cycle_error(Ask::Type(a));
                    return Ok(());
                }
            }
        }
        let of_differential = self.differential(cx, differential)?.map(|(_, t)| t);
        if let Some(t) = of_differential
            && !self.equal(cx, t, differential)?
        {
            let (d, dd) = (self.show_there(cx, differential), self.show_there(cx, t));
            let place = self.head(differential).map(|(s, _)| self.syms[s].span);
            let e = Diag::error(
                30096,
                self.syms[base].span,
                text!("the derivative of a '{d}' is a '{dd}', so '{d}' cannot be a 'Differential'"),
            )
            .help(text!(
                "use a type that is its own 'Differential', such as '{dd}'"
            ));
            self.diags.push(match place {
                Some(p) => e.note(p, text!("'{d}' is declared here")),
                None => e,
            });
        }
        let is_same = self.equal(cx, ty, differential)?;
        if !is_same && is_written {
            self.check_fields(s, ty, differential)?;
        }
        let mut is_checked = false;
        for name in [self.attrs.dzero, self.attrs.dadd] {
            if !self.named_in(s, name).is_empty() {
                continue;
            }
            if !is_checked {
                is_checked = true;
                self.check_field_types(cx, ty, differential)?;
            }
            self.check_made_method(
                s,
                cx,
                ty,
                name,
                (!is_same && is_written).then_some(differential),
            )?;
        }
        Ok(())
    }
    /// What the compiler writes for `dzero` and `dadd` puts the derivative of each field into its place, so the types have to fit.
    fn check_field_types(&mut self, cx: GenericsId, ty: TermId, differential: TermId) -> Res<()> {
        let Some((_, args)) = self.head(differential) else {
            return Ok(());
        };
        for (f, _, wanted) in self.differentiable_fields(cx, ty)? {
            let Some(wanted) = wanted else {
                continue;
            };
            let Some(place) = self.derivative_field(f, differential)? else {
                continue;
            };
            let t = self.type_of(place)?;
            let t = self.fill(t, args)?;
            if self.equal(cx, t, wanted)? || self.terms.has_error(t) {
                continue;
            }
            // `[DerivativeMember]` has its own message about this.
            if self.written_place(f)?.is_some() {
                continue;
            }
            let (name, t) = (text!("{}", self.sym_name(f)), self.show_there(cx, t));
            let (d, wanted) = (
                self.show_there(cx, differential),
                self.show_there(cx, wanted),
            );
            self.diags.push(
                Diag::error(
                    30019,
                    self.syms[f].span,
                    text!("the derivative of '{name}' is of type '{wanted}', but '{d}' has a '{t}' for it"),
                )
                .help("leave out 'Differential' and let the compiler make a type that fits"),
            );
        }
        Ok(())
    }
    /// Writes a type with the names that the generic parameters have where it is used.
    pub(crate) fn show_there(&self, cx: GenericsId, t: TermId) -> Text {
        self.show_in(t, Some(&self.generics_table[cx]))
    }
    /// Every field with a derivative needs a place in a differential type that the program chose.
    fn check_fields(&mut self, s: Sym, ty: TermId, differential: TermId) -> Res<()> {
        let cx = self.generics(s)?;
        let Some((owner, _)) = self.head(ty) else {
            return Ok(());
        };
        // An extension says nothing about the fields, so the first loss is where the struct sets them.
        let number = if owner == s { 30121 } else { 41031 };
        for (f, _, d) in self.differentiable_fields(cx, ty)? {
            if d.is_none() || self.is_unknown_there(owner, f)? || self.written_place(f)?.is_some() {
                continue;
            }
            let (name, d) = (
                text!("{}", self.sym_name(f)),
                self.show_there(cx, differential),
            );
            self.diags.push(
                Diag::error(
                    number,
                    self.syms[f].span,
                    text!("nothing says where '{d}' keeps the derivative of '{name}'"),
                )
                .help(text!(
                    "write '[DerivativeMember({d}.{name})]' in front of the field with the right name, or 'no_diff'"
                )),
            );
        }
        Ok(())
    }
    /// Whether a field only gets a derivative through what an extension knows about its type.
    fn is_unknown_there(&mut self, owner: Sym, f: Sym) -> Res<bool> {
        let cx = self.generics(owner)?;
        let t = self.type_of(f)?;
        Ok(self.differential(cx, t)?.is_none())
    }
    /// Checks what `dzero` or `dadd` does when the compiler writes it.
    fn check_made_method(
        &mut self,
        s: Sym,
        cx: GenericsId,
        ty: TermId,
        name: Name,
        chosen: Option<TermId>,
    ) -> Res<()> {
        let method = text!("{}", self.name(name));
        if let Some(d) = chosen {
            let fields = self.differentiable_fields(cx, d)?;
            if !fields.iter().any(|(_, _, d)| d.is_some()) {
                let (t, d) = (self.show_there(cx, ty), self.show_there(cx, d));
                let at = match self.kind(s) {
                    Kind::Extension => {
                        let ast = self.ast_of(s);
                        let e = ast.decls[self.syms[s].decl].ty;
                        e.map_or(self.syms[s].span, |e| ast.expr_spans[e])
                    }
                    _ => self.syms[s].span,
                };
                self.diags.push(
                    Diag::warning(
                        30123,
                        at,
                        text!("the '{method}' of '{t}' that the compiler writes does nothing, because no field of '{d}' has a derivative"),
                    )
                    .help(text!("write '{method}' in '{t}'")),
                );
            }
        }
        if self.kind(s) != Kind::Extension {
            return Ok(());
        }
        let Some((owner, _)) = self.head(ty) else {
            return Ok(());
        };
        for (f, t, d) in self.differentiable_fields(cx, ty)? {
            if d.is_some() && self.is_unknown_there(owner, f)? && self.written_place(f)?.is_none() {
                let (f, t, at) = (
                    text!("{}", self.sym_name(f)),
                    self.show_there(cx, t),
                    self.syms[f].span,
                );
                self.diags.push(
                    Diag::error(
                        30125,
                        at,
                        text!("the '{method}' that the compiler writes would leave out '{f}', because its type is only differentiable as '{t}'"),
                    )
                    .note(self.syms[s].span, "the type becomes differentiable here")
                    .help(text!("write '{method}' in the extension, or ask for a differentiable type where the struct is declared")),
                );
            }
        }
        Ok(())
    }

    // `[DerivativeMember(D.x)]`

    fn check_member(&mut self, f: Sym, ast: &Ast, d: DeclId) -> Res<()> {
        let Some(m) = ast.attr(d, self.attrs.derivative_member) else {
            return Ok(());
        };
        let &[e] = ast.args(m.args) else {
            return Ok(());
        };
        let owner = self.syms[f].parent;
        let is_repeated = self.kind(owner) == Kind::Extension && self.has(f, flag::EXTERN);
        let is_field = self.kind(owner) == Kind::Struct && self.kind(f) == Kind::Field;
        if !is_field && !is_repeated {
            self.diags.push(
                Diag::error(
                    31132,
                    self.mark_span(m),
                    "'[DerivativeMember]' can only be used for a field",
                )
                .help("remove it"),
            );
            return Ok(());
        }
        let cx = self.generics(owner)?;
        let ty = match is_repeated {
            true => self.type_of(owner)?,
            false => self.self_ref(owner)?,
        };
        // What refers to memory can say it too: its derivative refers to other memory.
        let Some(around) = self.role(cx, ty, false)?.differential() else {
            let name = self.show_there(cx, ty);
            self.diags.push(
                Diag::error(
                    38100,
                    self.mark_span(m),
                    text!("'{name}' has no type 'Differential' that a derivative could be kept in"),
                )
                .help(text!("let '{name}' conform to 'IDifferentiable'")),
            );
            return Ok(());
        };
        let t = self.type_of(f)?;
        let Some(wanted) = self.role(cx, t, false)?.differential() else {
            if !self.terms.has_error(t) {
                let t = self.show_there(cx, t);
                self.diags.push(
                    Diag::error(
                        30310,
                        self.mark_span(m),
                        text!("a value of type '{t}' has no derivative"),
                    )
                    .help("remove the attribute"),
                );
            }
            return Ok(());
        };
        let at = self.mark_span(m);
        self.remember(|w| Fx::for_decl(w, f)?.check_place(e, at, around, wanted))
    }
}

impl Fx<'_> {
    /// Rejects writing to a part of a variable that threads share.
    ///
    /// A derivative reads such a variable, changes the part and writes it back as a whole, so it would undo what other threads write.
    /// `by` is the function that writes, with the declaration of its parameter, or without one for `this`.
    pub(crate) fn check_shared_write(&mut self, place: NodeId, by: Option<(Sym, Option<DeclId>)>) {
        if !self.guards_shared {
            return;
        }
        let mut n = place;
        let var = loop {
            n = match self.t.nodes[n].kind {
                NodeKind::Field { base, .. }
                | NodeKind::Index { base, .. }
                | NodeKind::Swizzle { base, .. }
                | NodeKind::Picks { base, .. } => base,
                NodeKind::Global(t) if n != place => match self.w.terms.get(t) {
                    Term::Ref { sym, .. } if self.w.has(sym, flag::SHARED) => break sym,
                    _ => return,
                },
                _ => return,
            };
        };
        let name = text!("{}", self.w.sym_name(var));
        let at = self.token_of(self.span(place));
        let mut d = Diag::error(
            38039,
            at,
            text!(
                "a derivative of this function would write '{name}' as a whole, and undo what other threads write to it"
            ),
        );
        if let Some((f, param)) = by {
            let ast = self.w.ast_of(f);
            let found = match param {
                Some(p) => ast
                    .mods(p)
                    .iter()
                    .find(|m| matches!(m.kind, ModKind::Word(Word::InOut | Word::Out | Word::Ref))),
                None => ast.attr(self.w.syms[f].decl, self.w.attrs.mutating),
            };
            let place = found.map_or(self.w.syms[f].span, |m| self.w.mark_span(m));
            d = d.note_code(
                38039,
                place,
                "the call writes to its argument because of this",
            );
        }
        self.report(d.help(
            "move this into a function that is not differentiable or has a derivative of its own",
        ));
    }
    /// Checks that `D.x` names a field of the differential type `around` that can keep a derivative of the type `wanted`.
    fn check_place(&mut self, e: ExprId, at: Span, around: TermId, wanted: TermId) -> Res<()> {
        let mut is_there = false;
        if let Expr::Member { base, name, .. } = self.ast.exprs[e] {
            let base = self.type_expr(base)?;
            if base.is_error() {
                return Ok(());
            }
            let span = self.token_of(self.ast.expr_spans[e]);
            let found = self.w.head(base).and_then(|(s, _)| {
                let named = self.w.named_in(s, name).iter().copied();
                named.into_iter().find(|&f| self.w.kind(f) == Kind::Field)
            });
            match found {
                Some(f) => {
                    let args = self
                        .w
                        .head(base)
                        .map(|(_, args)| args)
                        .unwrap_or(ListId::EMPTY);
                    let t = self.w.type_of(f)?;
                    let t = self.w.fill(t, args)?;
                    if !self.w.equal(self.cx, t, wanted)? {
                        let (t, wanted) = (self.show(t), self.show(wanted));
                        self.error(
                            30019,
                            span,
                            text!("this field has the type '{t}', but the derivative has the type '{wanted}'"),
                        );
                        return Ok(());
                    }
                    is_there = self.w.equal(self.cx, base, around)?;
                }
                None => {
                    let (name, ty) = (text!("{}", self.w.name(name)), self.show(base));
                    self.error(30027, span, text!("'{name}' is not a member of '{ty}'"));
                }
            }
        }
        if !is_there {
            let d = self.show(around);
            self.report(
                Diag::error(
                    31130,
                    at,
                    text!("this has to name a field of '{d}', which keeps the derivative"),
                )
                .help(text!(
                    "write '[DerivativeMember({d}.field)]' with the name of a field"
                )),
            );
        }
        Ok(())
    }
}
