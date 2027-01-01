//! Values whose type is an interface.
//!
//! Such a value is a box with something of any type that conforms.
//! Using a member opens the box: the content gets a type of its own, [`Term::Opened`], of which only the interface is known.

use crate::check::Fx;
use crate::convert::Site;
use crate::init::Parts;
use crate::threads::beyond_32_bits;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Set, Span, text};
use slag_ir::{Calc, ListId, Op, Sym, Term, TermId};

/// The largest number that `[anyValueSize]` takes.
const MAX_SIZE: i64 = 0x7fff;

impl World {
    /// Where the type of a field stands.
    pub(crate) fn type_place(&self, field: Sym) -> Span {
        let d = &self.syms[field];
        let ast = &self.units[d.unit].ast;
        ast.decls[d.decl].ty.map_or(d.span, |e| ast.expr_spans[e])
    }
    /// The number in `[anyValueSize(...)]` of an interface, and its place.
    fn limit_as_written(&mut self, interface: Sym) -> Res<Option<(i64, Span)>> {
        let ast = self.ast_of(interface);
        let Some(m) = ast.attr(self.syms[interface].decl, self.attrs.value_size) else {
            return Ok(None);
        };
        let &[size] = ast.args(m.args) else {
            return Ok(None);
        };
        let mut fx = Fx::for_decl(self, interface)?;
        let n = fx.value(size)?;
        let v = fx.constant_as_written(n)?;
        Ok(self.terms.as_int(v).map(|n| (n, ast.expr_spans[size])))
    }
    /// How many bytes an interface says that its values may have.
    ///
    /// Upstream keeps 32 bits with a sign, and nothing fits into a negative size.
    /// A size beyond the limit must not get out of here, because the values are laid out with that many bytes.
    pub fn value_size(&mut self, interface: Sym) -> Res<Option<u64>> {
        let size = self.limit_as_written(interface)?.map(|(n, _)| n as i32);
        let size = size.filter(|&n| i64::from(n) <= MAX_SIZE);
        Ok(size.map(|n| u64::try_from(n).unwrap_or(0)))
    }
    pub(crate) fn check_value_size(&mut self, interface: Sym) -> Res<()> {
        let Some((n, number)) = self.limit_as_written(interface)? else {
            return Ok(());
        };
        if n > MAX_SIZE {
            let ast = self.ast_of(interface);
            let Some(m) = ast.attr(self.syms[interface].decl, self.attrs.value_size) else {
                return Ok(());
            };
            let d = Diag::error(
                31121,
                m.span,
                text!("'anyValueSize' cannot be larger than {MAX_SIZE}"),
            );
            let name = Span::at(m.span.start, self.name(m.name).len());
            self.diags.push(d.token(name));
        } else if n < i64::from(i32::MIN) {
            let rest = i64::from(n as i32);
            self.diags.push(if rest > MAX_SIZE {
                let what =
                    text!("{n} does not fit into 32 bits, so 'anyValueSize' does nothing here");
                Diag::warning(40016, number, what)
            } else {
                beyond_32_bits(number, n, rest)
            });
        }
        Ok(())
    }
}

impl Fx<'_> {
    /// The value inside when an expression has an interface as its type, otherwise the expression itself.
    pub(crate) fn open(&mut self, n: NodeId) -> NodeId {
        let node = self.t.nodes[n];
        let Term::Dyn(interface) = self.w.terms.get(node.ty) else {
            return n;
        };
        // A variable that never changes always has the same thing inside, so what one use gives fits into the next one.
        // Any other expression can have something else the next time.
        let id = match node.kind {
            NodeKind::Local(l) if node.place == Place::Fixed => l.0 * 2,
            _ => n.0 * 2 + 1,
        };
        let ty = self.w.terms.add(Term::Opened {
            id,
            interface,
            proof: false,
        });
        if let NodeKind::Local(l) = node.kind
            && node.place == Place::Fixed
        {
            self.t.locals[l].opened = Some(ty);
        }
        self.placed(NodeKind::Open(n), ty, node.span, node.place)
    }
    /// Puts a value into a box, or takes it as it is when it was only opened. `None` when its type does not conform.
    pub(crate) fn make_dyn(&mut self, n: NodeId, to: TermId) -> Res<Option<NodeId>> {
        let Term::Dyn(interface) = self.w.terms.get(to) else {
            return Ok(None);
        };
        let n = self.open(n);
        if let NodeKind::Open(b) = self.t.nodes[n].kind
            && self.w.same_type(self.ty(b), to)
        {
            return Ok(Some(b));
        }
        let from = self.ty(n);
        let Some(proof) = self.w.find_proof(self.cx, from, interface)? else {
            return Ok(None);
        };
        let span = self.span(n);
        let args = self.refs(&[n]);
        let kind = NodeKind::Op {
            op: Op::MakeDyn,
            data: proof.0,
            args,
        };
        Ok(Some(self.node(kind, to, span)))
    }
    /// The box around an opened value, when a function wants to write to the box itself.
    pub(crate) fn boxed(&self, n: NodeId, wanted: TermId) -> NodeId {
        match self.t.nodes[n].kind {
            NodeKind::Open(b) if self.w.same_type(self.ty(b), wanted) => b,
            _ => n,
        }
    }

    /// Whether some value of an interface is left open when nothing in the type gets a value.
    pub(crate) fn needs_object(&mut self, ty: TermId) -> Res<bool> {
        self.is_left_open(ty, |w, t| matches!(w.terms.get(t), Term::Dyn(_)))
    }
    /// Whether some part for which `is_it` holds is left open when nothing in the type gets a value.
    pub(crate) fn is_left_open(
        &mut self,
        ty: TermId,
        is_it: impl Fn(&World, TermId) -> bool,
    ) -> Res<bool> {
        if self.w.is_endless(ty)? {
            return Ok(false);
        }
        let mut seen = Set::new();
        let mut open = List::from([ty]);
        while let Some(ty) = open.pop() {
            // Structs can contain the same types very often.
            if !seen.insert(ty) {
                continue;
            }
            self.w.meter.work(1);
            if is_it(self.w, ty) {
                return Ok(true);
            }
            match self.parts(ty)? {
                Parts::Same(e, _) => open.push(e),
                Parts::Items(types) => open.extend_from_slice(&types),
                Parts::Fields(base, fields) => {
                    let ctors = self.members(ty, None, self.w.attrs.ctor)?;
                    if ctors.iter().any(|c| c.proof.is_none()) {
                        continue;
                    }
                    open.extend(base);
                    let fields = fields.iter();
                    let empty = fields.filter(|(f, _)| self.w.decl(*f).init.is_none());
                    open.extend(empty.map(|&(_, t)| t));
                }
                Parts::None => {}
            }
        }
        Ok(false)
    }
    /// Reports that an empty value leaves values of interfaces open. Returns whether that is an error.
    ///
    /// Older versions of the language only advise against it.
    pub(crate) fn no_object(&mut self, ty: TermId, at: Span) -> Res<bool> {
        self.report_objects(ty, at, &mut Set::new())
    }
    /// The fields of a struct are reported once, however often the struct is somewhere inside.
    fn report_objects(&mut self, ty: TermId, at: Span, seen: &mut Set<TermId>) -> Res<bool> {
        let is_error = self.ast.version >= 2026;
        if let Term::Dyn(_) = self.w.terms.get(ty) {
            let t = self.show(ty);
            let help = text!(
                "give it a value of a type that conforms to '{t}', or leave out the initial value"
            );
            let d = match is_error {
                true => Diag::error(
                    30524,
                    at,
                    text!("there is no empty value of the interface '{t}'"),
                ),
                false => Diag::warning(
                    30521,
                    at,
                    text!(
                        "an empty value of the interface '{t}' has no type, so nothing can be called on it"
                    ),
                ),
            };
            self.report(d.help(help));
            return Ok(is_error);
        }
        match self.parts(ty)? {
            Parts::Same(e, _) => return self.report_objects(e, at, seen),
            Parts::Items(types) => {
                for t in types {
                    if self.needs_object(t)? && self.report_objects(t, at, seen)? {
                        return Ok(true);
                    }
                }
            }
            Parts::Fields(..) if is_error => {
                if let Some(given) = self.given(ty)? {
                    self.report_field_count(ty, &given, 0, at)?;
                }
                return Ok(true);
            }
            // With initial values for other fields, the empty value is made field by field, and each field comes back here.
            Parts::Fields(..) if self.has_defaults(ty)? => {}
            Parts::Fields(..) if !seen.insert(ty) => {}
            Parts::Fields(base, fields) => {
                if let Some(b) = base
                    && self.needs_object(b)?
                {
                    self.report_objects(b, at, seen)?;
                }
                for (f, t) in fields {
                    if self.needs_object(t)? {
                        self.report_objects(t, self.w.type_place(f), seen)?;
                    }
                }
            }
            Parts::None => {}
        }
        Ok(false)
    }

    /// Whether a type is an interface whose values would conform to another one, although the interface itself does not.
    pub(crate) fn is_box_of(&mut self, t: TermId, wanted: TermId) -> Res<bool> {
        let Term::Dyn(interface) = self.w.terms.get(t) else {
            return Ok(false);
        };
        let inside = self.w.terms.add(Term::Opened {
            id: u32::MAX,
            interface,
            proof: false,
        });
        Ok(self.w.find_proof(self.cx, inside, wanted)?.is_some())
    }
    pub(crate) fn not_static(&mut self, func: Sym, t: TermId, span: Span) {
        let d = self.w.not_static(func, t, span);
        self.report(d.token(self.token_of(span)));
    }
    /// `value is wanted`
    pub(crate) fn value_is(&mut self, v: NodeId, wanted: TermId, span: Span) -> Res<NodeId> {
        let from = self.ty(v);
        if self.w.terms.has_error(from) || self.w.terms.has_error(wanted) {
            return Ok(self.error_node(span));
        }
        if !self.is_interface(wanted) {
            return self.test(v, wanted, span);
        }
        let inside = self.open(v);
        self.type_is(self.ty(inside), wanted, span)
    }
    /// `T is wanted`
    pub(crate) fn type_is(&mut self, t: TermId, wanted: TermId, span: Span) -> Res<NodeId> {
        if self.w.terms.has_error(t) || self.w.terms.has_error(wanted) {
            return Ok(self.error_node(span));
        }
        if !self.is_interface(wanted) {
            return self.is_same(t, wanted, span);
        }
        let holds = match self.w.find_proof(self.cx, t, wanted)? {
            Some(_) => Some(self.w.terms.bool(true)),
            None => {
                let promise = self.w.optional_promise(self.cx, t, wanted)?;
                promise.map(|j| {
                    let proof = self.w.terms.param(j);
                    self.w.terms.calc(Calc::Holds, TermId::BOOL, &[proof])
                })
            }
        };
        if let Some(yes) = holds {
            return Ok(self.constant_node(yes, TermId::BOOL, span));
        }
        let t = self.show(wanted);
        self.report(
            Diag::error(
                30301,
                span,
                text!("'is' cannot test for the interface '{t}'"),
            )
            .help("test for a type that conforms, or give the type parameter a constraint with 'where optional'"),
        );
        Ok(self.error_node(span))
    }
    /// `value as wanted`, which gives an optional.
    pub(crate) fn value_as(&mut self, v: NodeId, wanted: TermId, span: Span) -> Res<NodeId> {
        if self.w.terms.has_error(self.ty(v)) || self.w.terms.has_error(wanted) {
            return Ok(self.error_node(span));
        }
        if self.is_interface(wanted) {
            let t = self.show(wanted);
            self.report(
                Diag::error(
                    30302,
                    span,
                    text!("'as' cannot turn a value into the interface '{t}'"),
                )
                .help("name a type that conforms, or test 'T is ...' for a type parameter with an optional constraint"),
            );
            return Ok(self.error_node(span));
        }
        let optional = self.w.library_type("optional", |k| k.optional);
        let to = self.w.terms.reference(optional, &[wanted]);
        if !self.can_be_absent(to, span)? {
            return Ok(self.error_node(span));
        }
        if self.base_steps(self.ty(v), wanted)?.is_some() {
            return self.convert(v, to, Site::Explicit);
        }
        let (l, once) = self.hidden_local(v);
        let cond = self.test(once, wanted, span)?;
        if self.is_error(cond) {
            return Ok(cond);
        }
        let args = self.refs(&[once]);
        let kind = NodeKind::Op {
            op: Op::AsType,
            data: 0,
            args,
        };
        let value = self.node(kind, wanted, span);
        let yes = self.w.terms.bool(true);
        let yes = self.constant_node(yes, TermId::BOOL, span);
        let parts = self.refs(&[value, yes]);
        let yes = self.node(NodeKind::Make(parts), to, span);
        let no = self.node(NodeKind::Zero, to, span);
        let r = self.node(NodeKind::Select { cond, yes, no }, to, span);
        Ok(self.node(NodeKind::Bind(l, v, r), to, span))
    }
    fn is_interface(&self, t: TermId) -> bool {
        self.w.interface_of(t).is_some()
    }
    /// Whether the value has a type that is no interface.
    fn test(&mut self, v: NodeId, wanted: TermId, span: Span) -> Res<NodeId> {
        let from = self.ty(v);
        if let Term::Dyn(interface) = self.w.terms.get(from) {
            if self.w.find_proof(self.cx, wanted, interface)?.is_none() {
                let no = self.w.terms.bool(false);
                return Ok(self.constant_node(no, TermId::BOOL, span));
            }
            let args = self.refs(&[v]);
            let kind = NodeKind::Op {
                op: Op::IsDyn,
                data: wanted.0,
                args,
            };
            return Ok(self.node(kind, TermId::BOOL, span));
        }
        self.is_same(from, wanted, span)
    }
    /// Whether two types are the same, or the first one inherits from the second.
    fn is_same(&mut self, from: TermId, wanted: TermId, span: Span) -> Res<NodeId> {
        if self.base_steps(from, wanted)?.is_some() {
            let yes = self.w.terms.bool(true);
            return Ok(self.constant_node(yes, TermId::BOOL, span));
        }
        if self.base_steps(wanted, from)?.is_some() {
            let (a, b) = (self.show(from), self.show(wanted));
            self.report(
                Diag::error(
                    30300,
                    span,
                    text!("a value of type '{a}' does not know whether it was a '{b}'"),
                )
                .help("test a value whose type is an interface"),
            );
            return Ok(self.error_node(span));
        }
        let (a, b) = (self.w.without_proofs(from), self.w.without_proofs(wanted));
        if !self.w.is_open(a) && !self.w.is_open(b) && !self.w.same_type(a, b) {
            let (a, b) = (self.show(from), self.show(wanted));
            self.report(
                Diag::error(30304, span, text!("a value of type '{a}' is never a '{b}'"))
                    .help("test a value whose type is an interface"),
            );
            return Ok(self.error_node(span));
        }
        let same = self.w.terms.calc(Calc::Same, TermId::BOOL, &[a, b]);
        Ok(self.constant_node(same, TermId::BOOL, span))
    }
}

impl World {
    /// The first type argument of a call that is only known when the program runs, and of which the function asks nothing.
    ///
    /// Without a constraint there is no interface through which the function could use such a value.
    /// Only code that is used has to follow this rule, so it is the later stages that ask.
    pub fn unbound_argument(&mut self, func: Sym, args: ListId) -> Res<Option<TermId>> {
        let is_open = |&t: &TermId| self.terms.has_opened(t);
        if !self.terms.list(args).iter().any(is_open) || self.has(func, flag::LIBRARY) {
            return Ok(None);
        }
        let g = self.generics(func)?;
        let g = &self.generics_table[g];
        let is_asked = |i: usize| {
            let me = Term::Param(i as u32);
            let mut proofs = g.params.iter().filter(|p| p.kind.is_proof());
            proofs.any(|p| self.terms.get(p.subject) == me)
        };
        let own = self.terms.list(args).iter().enumerate();
        let found = own.skip(g.outer as usize).find(|&(i, &t)| {
            let kind = g.params.get(i).map(|p| p.kind);
            kind == Some(ParamKind::Type) && self.terms.has_opened(t) && !is_asked(i)
        });
        Ok(found.map(|(_, &t)| t))
    }
    pub fn not_static(&mut self, func: Sym, t: TermId, span: Span) -> Diag {
        let (name, t) = (text!("{}", self.sym_name(func)), self.show(t));
        Diag::error(
            33180,
            span,
            text!("'{name}' needs a type that is known while compiling, but '{t}' depends on a value of an interface"),
        )
        .help("give the type parameter an interface as its constraint, and let the argument say what it is")
    }
}
