//! Pointers: what may be pointed to, and what a pointer lets a program do.

use crate::check::Fx;
use crate::convert::Site;
use crate::ops::{common, is_bitwise};
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Range, Span, text};
use slag_ir::{Scalar, Sym, Term, TermId};
use slag_syntax::{
    Ast, BinaryOp, DeclId, DeclKind, Expr, ExprId, Kind as Token, ModId, ModKind, Modifier, Word,
};

/// The number of `AddressSpace.GroupShared` in the library.
const GROUP_SHARED: u64 = 3;

impl World {
    /// Whether the program may take the address of something anywhere.
    ///
    /// Then a function may keep the address of an argument that it can change.
    /// The bodies of functions are parsed one by one, so only the tokens can say it at any time.
    pub fn takes_addresses(&mut self) -> bool {
        let (done, _) = self.searched;
        for (_, u) in self.units.iter().skip(done) {
            if self.searched.1 || u.options.library {
                continue;
            }
            // `a & b` stands between two operands. Behind a parenthesis it may also stand after a cast.
            let mut follows_operand = false;
            for (_, t) in u.tokens.iter() {
                let word = match t.kind {
                    Token::Ident => self.names.get(t.text),
                    _ => "",
                };
                self.searched.1 |=
                    t.kind == Token::Amp && !follows_operand || word == "__getAddress";
                follows_operand = match t.kind {
                    Token::Ident => !matches!(word, "return" | "throw"),
                    Token::Int | Token::Float | Token::RBracket => true,
                    _ => false,
                };
            }
        }
        self.searched.0 = self.units.len();
        self.searched.1
    }
    fn is_structured_buffer(&self, t: TermId) -> bool {
        self.head_read(t)
            .and_then(|(s, _)| self.magic.get(&s))
            .is_some_and(|&m| self.name(m).starts_with("structured "))
    }
    /// The type behind a pointer, and whether a program may write there.
    pub(crate) fn points_to(&self, t: TermId) -> Option<(TermId, Place)> {
        let to = self.pointee(t)?;
        let Term::Ref { args, .. } = self.terms.get(t) else {
            return None;
        };
        let access = self.terms.list(args).get(1).copied();
        let can_write = access.is_none_or(|a| match self.terms.get(a) {
            Term::Value { bits, .. } => bits == 0,
            // A function for every kind of access can only do what all of them allow.
            _ => false,
        });
        Some((to, if can_write { Place::Var } else { Place::Fixed }))
    }
    /// Reports `const T*`, which looks as if it could protect what the pointer points to.
    pub(crate) fn check_pointer_modifiers(&mut self, ast: &Ast, d: DeclId) {
        let decl = &ast.decls[d];
        let is_variable = matches!(decl.kind, DeclKind::Var | DeclKind::Let | DeclKind::Param);
        let is_pointer = |e: ExprId| matches!(ast.exprs[e], Expr::PtrType(_));
        if !is_variable || !decl.ty.is_some_and(is_pointer) {
            return;
        }
        for m in ast.mods(d) {
            if let ModKind::Word(Word::Const | Word::ConstExpr) = m.kind {
                let what = "'const' is not allowed before a pointer type with '*'";
                self.diags.push(Diag::error(20017, m.span, what).help(
                    "write 'Ptr<T, Access.Read>' to protect the value, or 'const Ptr<T>' to protect the pointer",
                ));
            }
        }
    }
    /// The same for the parameters of a function.
    pub(crate) fn check_parameter_modifiers(&mut self, s: Sym, ast: &Ast, d: DeclId) -> Res<()> {
        let unit = self.syms[s].unit;
        for &p in ast.members(ast.decls[d].params) {
            let is_attribute =
                |m: &&Modifier| matches!(m.kind, ModKind::Attribute | ModKind::Unread);
            for m in ast.mods(p).iter().filter(is_attribute) {
                if let Some(c) = self.check_attribute(unit, ast, p, m)? {
                    Fx::for_attributes(self, unit, s)?.check_computed(p, c)?;
                }
            }
            self.check_pointer_modifiers(ast, p);
            self.check_words(unit, ast, p);
            self.check_reference_words(unit, ast, p);
            self.check_shared_parameter(ast, p);
        }
        Ok(())
    }
    /// The type of a pointer with the access, memory and layout of another one.
    fn pointer_like(&mut self, like: TermId, to: TermId) -> TermId {
        let Term::Ref { sym, args } = self.terms.get(like) else {
            return TermId::ERROR;
        };
        let mut args = List::from(self.terms.list(args));
        args[0] = to;
        self.terms.reference(sym, &args)
    }
    fn pointer_to_shared(&mut self, to: TermId) -> Res<TermId> {
        let t = self.pointer(to)?;
        let Term::Ref { sym, args } = self.terms.get(t) else {
            return Ok(t);
        };
        let mut args = List::from(self.terms.list(args));
        if let Some(Term::Value { ty, .. }) = args.get(2).map(|&a| self.terms.get(a)) {
            args[2] = self.terms.value(ty, GROUP_SHARED);
            // Messages can name a value only when the values of the cases are known.
            if let Some(e) = self.is_enum(ty) {
                for c in List::from(self.children_of(e)) {
                    if self.kind(c) == Kind::Case {
                        self.value_of(c)?;
                    }
                }
            }
        }
        Ok(self.terms.reference(sym, &args))
    }
}

impl Fx<'_> {
    /// Reports `const` inside of a type, as in `Ptr<const int>`.
    pub(crate) fn refuse_const(&mut self, mods: Range<ModId>) {
        let ast = self.ast.clone();
        for m in ast.mods.slice(mods) {
            if m.kind == ModKind::Word(Word::Const) {
                let what = "'const' is no part of a type";
                self.report(Diag::error(20018, m.span, what).help(
                    "remove it, or write 'Ptr<T, Access.Read>' for a pointer that is only for reading",
                ));
            }
        }
    }
    /// `&place`, which works for everything that can be changed.
    pub(crate) fn address_of(&mut self, n: NodeId, span: Span) -> Res<NodeId> {
        if self.is_error(n) {
            return Ok(self.error_node(span));
        }
        let of = self.span(n);
        if self.t.nodes[n].place != Place::Var {
            let at = self.token_of(of);
            let d = Diag::error(30079, of, "only something that can change has an address");
            let d = d.token(at);
            self.report(d.help("store the value in a variable and point to that"));
            self.not_a_place(n, of, 30047, "&");
            return Ok(self.error_node(span));
        }
        if let Some(what) = self.has_no_address(n) {
            return Ok(self.unsupported(
                of,
                what,
                "point to the whole value, or copy the part to a variable and point to that",
            ));
        }
        if let Term::Dyn(_) = self.w.terms.get(self.ty(n)) {
            // A name stands for the value inside, whose type is not the one of the variable.
            let what = text!(
                "'&' gives no pointer to a value of the interface type '{}'",
                self.show(self.ty(n))
            );
            let d = Diag::error(30019, of, what).token(self.token_of(of));
            self.report(
                d.help("write '__getAddress(...)', or store a value of a type that conforms"),
            );
            return Ok(self.error_node(span));
        }
        let ty = self.w.pointer(self.ty(n))?;
        let kind = NodeKind::AddressOf {
            of: n,
            strict: false,
        };
        Ok(self.node(kind, ty, span))
    }
    /// What keeps a place that can change from being pointed to.
    fn has_no_address(&self, n: NodeId) -> Option<&'static str> {
        match self.t.nodes[n].kind {
            NodeKind::Field { field, .. } if self.w.kind(field) == Kind::Bits => {
                Some("a pointer to a field of some bits")
            }
            NodeKind::Swizzle { mask, .. } if mask.len() > 1 => {
                Some("a pointer to several components of a vector")
            }
            NodeKind::Picks { picks, .. } if picks.len() == 1 => None,
            NodeKind::Picks { .. } | NodeKind::Parts { .. } => {
                Some("a pointer to several elements of a value")
            }
            _ => None,
        }
    }
    /// `__getAddress(place)`, which knows only some forms of expressions, but also takes what cannot be changed.
    pub(crate) fn get_address(&mut self, n: NodeId, of: ExprId, span: Span) -> Res<NodeId> {
        if self.is_error(n) {
            return Ok(self.error_node(span));
        }
        // The name of a constant stands for its value here, although upstream has a variable for it.
        if let (NodeKind::Const(_), Expr::Name(..)) = (self.t.nodes[n].kind, self.ast.exprs[of]) {
            return Ok(self.unsupported(
                self.span(n),
                "the address of a constant",
                "store the value in a variable and point to that",
            ));
        }
        let Some(ty) = self.address_type(n)? else {
            let d = Diag::error(
                31160,
                span,
                "'__getAddress' needs a variable, a field, or an element of an array, a pointer or an 'RWStructuredBuffer'",
            )
            .token(self.token_of(span));
            self.report(d.help("store the value in a variable first"));
            return Ok(self.error_node(span));
        };
        let kind = NodeKind::AddressOf {
            of: n,
            strict: true,
        };
        Ok(self.node(kind, ty, span))
    }
    fn address_type(&mut self, n: NodeId) -> Res<Option<TermId>> {
        let to = self.ty(n);
        let mut at = n;
        loop {
            at = match self.t.nodes[at].kind {
                NodeKind::Local(l) if self.t.locals[l].is_shared => {
                    return self.w.pointer_to_shared(to).map(Some);
                }
                NodeKind::Local(_) => return self.w.pointer(to).map(Some),
                NodeKind::Global(t) => {
                    let is_shared = self
                        .w
                        .head(t)
                        .is_some_and(|(s, _)| self.w.has(s, flag::SHARED));
                    return match is_shared {
                        true => self.w.pointer_to_shared(to),
                        false => self.w.pointer(to),
                    }
                    .map(Some);
                }
                NodeKind::Field { field, .. } => {
                    return match self.w.kind(field) {
                        Kind::Bits => Ok(None),
                        _ => self.w.pointer(to).map(Some),
                    };
                }
                NodeKind::Index { base, .. } => {
                    let of = self.ty(base);
                    if self.w.pointee(of).is_some() {
                        let is_named = matches!(
                            self.t.nodes[base].kind,
                            NodeKind::Local(_) | NodeKind::Global(_) | NodeKind::Field { .. }
                        );
                        return Ok(is_named.then(|| self.w.pointer_like(of, to)));
                    }
                    base
                }
                NodeKind::Swizzle { base, mask } if mask.len() == 1 => base,
                NodeKind::Access { args, .. } => {
                    let of = self.t.args(args).first().map(|&b| self.ty(b));
                    let is_element = of.is_some_and(|of| self.w.is_structured_buffer(of));
                    return match is_element && self.t.nodes[at].place == Place::Var {
                        true => self.w.pointer(to).map(Some),
                        false => Ok(None),
                    };
                }
                _ => return Ok(None),
            };
        }
    }

    /// `(int)pointer`, which says only whether the pointer is null, as `bool` does.
    ///
    /// The types that can hold an address have constructors for it.
    pub(crate) fn convert_pointer(
        &mut self,
        n: NodeId,
        to: TermId,
        site: Site,
    ) -> Res<Option<(NodeId, u32)>> {
        let is_number = to.as_scalar().is_some_and(|s| s != Scalar::Bool);
        if !site.is_explicit() || !is_number || self.w.pointee(self.ty(n)).is_none() {
            return Ok(None);
        }
        let Some((flag, _)) = self.try_convert(n, TermId::BOOL, Site::Argument)? else {
            return Ok(None);
        };
        self.try_convert(flag, to, site)
    }
    /// Whether an operator has no meaning for two types together, but one for `bool`.
    pub(crate) fn sees_flags(&mut self, op: BinaryOp, a: TermId, b: TermId) -> Res<bool> {
        let compares = matches!(op, BinaryOp::Eq | BinaryOp::Ne);
        // Two pointers of the same type are compared as addresses.
        if compares && self.w.same_type(a, b) || !compares && !is_bitwise(op) {
            return Ok(false);
        }
        if let Some((x, y)) = self.w.is_enum(a).zip(self.w.is_enum(b)) {
            return Ok(x != y && self.w.tag_type(x)? != self.w.tag_type(y)?);
        }
        Ok([a, b].iter().any(|&t| self.w.pointee(t).is_some()))
    }
    /// The operands of such an operator as `bool`.
    ///
    /// A pointer says by itself only whether it is null, and two enums have only that in common if different types store them.
    /// Upstream calculates with it, and turns whatever is on the other side into `bool` as well.
    pub(crate) fn as_flags(
        &mut self,
        op: BinaryOp,
        l: NodeId,
        r: NodeId,
        span: Span,
    ) -> Res<Option<(NodeId, NodeId)>> {
        let (a, b) = (self.ty(l), self.ty(r));
        if !self.sees_flags(op, a, b)? {
            return Ok(None);
        }
        let Some(flags) = self.both_as_flags(l, r)? else {
            return Ok(None);
        };
        let compares = !is_bitwise(op);
        let pointers = [a, b].map(|t| self.w.pointee(t).is_some());
        let enums = self.w.is_enum(a).zip(self.w.is_enum(b));
        let (a, b) = self.show_two(a, b);
        let said = match (enums, pointers) {
            (Some((x, y)), _) => {
                let tags = (self.w.tag_type(x)?, self.w.tag_type(y)?);
                let number = self.show(common(tags.0, tags.1).unwrap_or(tags.0));
                Some((
                    text!(
                        "different types store '{a}' and '{b}', so '{}' only sees whether they are 0",
                        op.text()
                    ),
                    text!("write '{number}(...)' around both to calculate with the numbers"),
                ))
            }
            (_, [true, true]) if compares => Some((
                text!(
                    "'{a}' and '{b}' are different types, so '{}' only sees whether they are null",
                    op.text()
                ),
                text!("write '({a})' before the right side to compare the addresses"),
            )),
            // Comparing with 0 means just that.
            _ if compares => None,
            _ => Some((
                text!("'{}' only sees whether a pointer is null", op.text()),
                "write '(uint64_t)' before the pointer to calculate with the address".into(),
            )),
        };
        if let Some((what, help)) = said
            && !self.w.units[self.unit].options.library
        {
            let d = Diag::warning(30081, span, what).token(self.token_of(span));
            self.report(d.help(help));
        }
        Ok(Some(flags))
    }
}
