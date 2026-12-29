//! Values and types that are packs: `expand`, `each`, and packs among the arguments of a call.
//!
//! The value of a pack is one value. Its type has an entry for each element, or for a pack inside of it whose elements are not known yet.
//! Where several values are asked for, such as in a call, a pack with known entries gives them one by one.

use crate::check::Fx;
use crate::convert::Site;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Span, text};
use slag_ir::{Calc, Pass, Scalar, Term, TermId};
use slag_syntax::{BinaryOp, Expr, ExprId, ModKind, Modifier, Word};

impl World {
    /// Whether a term can be the argument for a pack parameter, as far as its form says.
    pub(crate) fn may_be_pack(&self, t: TermId) -> bool {
        self.terms.is_pack_type(t)
            || matches!(
                self.terms.get(t),
                Term::Param(_) | Term::Proj { .. } | Term::Trim { .. } | Term::Shape { .. }
            )
    }
    /// Whether a term is a pack for the declaration with these generic parameters.
    pub(crate) fn is_pack(&self, cx: GenericsId, t: TermId) -> bool {
        let params = &self.generics_table[cx].params;
        let mut t = t;
        loop {
            match self.terms.get(t) {
                Term::Pack(_) | Term::Expand { .. } | Term::Trim { .. } | Term::Shape { .. } => {
                    return true;
                }
                // A proof about a pack is a pack of proofs, and has a pack of answers.
                Term::Proj { witness, .. } => t = witness,
                Term::Param(i) => match params.get(i as usize) {
                    Some(p) if p.kind.is_proof() && p.subject != t => t = p.subject,
                    p => return p.is_some_and(|p| p.kind.is_pack()),
                },
                _ => return false,
            }
        }
    }
    /// The argument for a pack parameter that consists of several terms, some of which can be packs themselves.
    pub(crate) fn join_packs(&mut self, cx: GenericsId, items: &[TermId]) -> TermId {
        let mut out = List::new();
        for &t in items {
            if self.is_pack(cx, t) {
                out.extend(self.terms.entries(t));
            } else {
                out.push(t);
            }
        }
        self.terms.pack(&out)
    }
    /// What a constraint on a pack is about: each of its elements.
    pub(crate) fn each_of(&mut self, cx: GenericsId, t: TermId) -> TermId {
        match self.is_pack(cx, t) {
            true => self.terms.each(t, 0),
            false => t,
        }
    }
    /// Two terms that a constraint compares, once for each element of the packs in them.
    pub(crate) fn pairs(&mut self, a: TermId, b: TermId) -> List<(TermId, TermId)> {
        if !self.terms.has_each(a) && !self.terms.has_each(b) {
            return List::from([(a, b)]);
        }
        // One term with both in it is repeated for the packs of both.
        let params = self.terms.add_list(&[a]);
        let pair = self.terms.add(Term::Func {
            params,
            result: b,
            throws: TermId::VOID,
        });
        let all = self.terms.expand(pair, TermId::ERROR);
        let mut out = List::new();
        for t in self.terms.entries(all) {
            let t = match self.terms.get(t) {
                Term::Expand { pattern, .. } => pattern,
                _ => t,
            };
            if let Term::Func { params, result, .. } = self.terms.get(t) {
                out.push((self.terms.list(params)[0], result));
            }
        }
        out
    }
    /// Reports a parameter for a pack that the function could change. The elements have no places of their own.
    pub(crate) fn check_pack_pass(&mut self, pass: Pass, mods: &[Modifier], name: Span) {
        if !pass.writes() {
            return;
        }
        let at = mods.iter().find(|m| {
            matches!(
                m.kind,
                ModKind::Word(Word::Out | Word::InOut | Word::Ref | Word::In)
            )
        });
        self.diags.push(
            Diag::error(
                30107,
                at.map_or(name, |m| m.span),
                "a parameter that is a pack cannot be changed by the function",
            )
            .help("remove this word, and return a tuple with the new values"),
        );
    }
    /// The parameters of a function with one for each element of the packs that are known.
    pub(crate) fn spread_params(&self, params: &[Param]) -> List<Param> {
        let mut out = List::new();
        for p in params {
            match self.elements(p.ty) {
                Some(types) => out.extend(types.iter().map(|&ty| Param { ty, ..*p })),
                None => out.push(*p),
            }
        }
        out
    }
    /// The type as that of a value outside of a pack, and the same for an address. Both forms are the same struct in the end.
    pub fn as_tuple(&mut self, t: TermId) -> TermId {
        if let Term::Mode { pass, ty } = self.terms.get(t) {
            let ty = self.as_tuple(ty);
            return self.terms.add(Term::Mode { pass, ty });
        }
        if !self.terms.is_pack_type(t) {
            return t;
        }
        let tuple = self.library_type("tuple", |k| k.tuple);
        self.terms.reference(tuple, &[t])
    }
    pub fn is_tuple(&self, t: TermId) -> bool {
        self.tuple_pack(t).is_some()
    }
    /// The pack of the elements of a tuple.
    pub(crate) fn tuple_pack(&self, t: TermId) -> Option<TermId> {
        match self.terms.get(t) {
            Term::Ref { sym, args } if sym == self.known.tuple && !sym.is_none() => {
                self.terms.list(args).first().copied()
            }
            _ => None,
        }
    }
    /// The entries of a pack, when each of them is one element.
    pub(crate) fn elements(&self, pack: TermId) -> Option<&[TermId]> {
        match self.terms.get(pack) {
            Term::Pack(items) => {
                let items = self.terms.list(items);
                let is_known = items.iter().all(|&t| !self.terms.is_pack_type(t));
                is_known.then_some(items)
            }
            _ => None,
        }
    }
    /// The type of something that holds a value, which `void` does not have.
    pub(crate) fn not_void(&mut self, t: TermId, at: Span) -> TermId {
        if t != TermId::VOID {
            return t;
        }
        let what = "'void' has no values, so nothing can be declared to hold one";
        let d = Diag::error(30009, at, what);
        self.diags
            .push(d.help("remove this declaration, or give it the type of its value"));
        TermId::ERROR
    }
    /// A pack can only be the type of a parameter or a result. Everything else needs a tuple.
    pub(crate) fn no_pack(&mut self, cx: GenericsId, t: TermId, at: Span) -> TermId {
        if !self.terms.is_pack_type(t) {
            return t;
        }
        let name = self.show_in(t, Some(&self.generics_table[cx]));
        self.diags.push(
            Diag::error(
                30106,
                at,
                text!("'{name}' is a pack, and only a parameter can be declared as one"),
            )
            .help(text!("'Tuple<{name}>' is a type with these elements")),
        );
        TermId::ERROR
    }
}

impl Fx<'_> {
    /// What the generic arguments are written for, of which the first one is given.
    pub(crate) fn name_before(&self, argument: Span) -> Option<Span> {
        let all = self.ast.exprs.iter().rev();
        all.filter_map(|(_, e)| match *e {
            Expr::Generic { base, args } => Some((base, *self.ast.args(args).first()?)),
            _ => None,
        })
        .find(|&(_, first)| self.ast.expr_spans[first] == argument)
        .map(|(base, _)| self.ast.expr_tokens[base])
    }
    /// `expand pattern`, for types and for values.
    pub(crate) fn expand(&mut self, e: ExprId, span: Span) -> Res<NodeId> {
        self.expansions.push(List::new());
        let n = self.expr(e);
        let packs = self.expansions.pop().unwrap_or_default();
        let mut n = n?;
        if self.t.nodes[n].kind == NodeKind::Error {
            return Ok(self.error_node(span));
        }
        let Some(&over) = packs.first() else {
            self.report(
                Diag::error(
                    30105,
                    span,
                    "'expand' repeats something for each element of a pack, but there is no pack in it",
                )
                .help("write 'each' before the name of the pack"),
            );
            return Ok(self.error_node(span));
        };
        if self.names_type(n) {
            let t = self.as_type(n)?;
            let t = self.w.terms.expand(t, over);
            return Ok(self.node(NodeKind::Type(t), TermId::TYPE, span));
        }
        n = self.need_value(n)?;
        let ty = self.natural_type(n)?;
        if self.is_error(n) || ty.is_error() {
            return Ok(self.error_node(span));
        }
        if self.w.terms.has_opened(ty) {
            let what = "'expand' of values that have the type inside of an interface value";
            return Ok(self.unsupported(
                span,
                what,
                "pass the value to a generic function, and expand there",
            ));
        }
        if let Some((a, b)) = self.unequal_lengths(&packs) {
            self.error(
                39999,
                span,
                text!("the first pack in this 'expand' has {a} elements, but another one only {b}"),
            );
            return Ok(self.error_node(span));
        }
        let ty = self.w.terms.expand(ty, over);
        Ok(self.node(NodeKind::Expand(n), ty, span))
    }
    /// The first pack says how often something is repeated, so no other pack may have fewer elements.
    fn unequal_lengths(&mut self, packs: &[TermId]) -> Option<(i64, i64)> {
        let first = self.length_of(packs[0])?;
        let others = packs[1..].iter().filter_map(|&p| self.length_of(p));
        others
            .into_iter()
            .find(|&n| n < first)
            .map(|less| (first, less))
    }
    fn length_of(&self, pack: TermId) -> Option<i64> {
        self.w.elements(pack).map(|items| items.len() as i64)
    }
    pub(crate) fn names_type(&self, n: NodeId) -> bool {
        match self.t.nodes[n].kind {
            NodeKind::Type(_) => true,
            NodeKind::Overload(set) => self.w.kind(self.t.cands(set)[0].sym).is_type(),
            _ => false,
        }
    }
    /// The pack whose elements `each` gives for something of this type.
    pub(crate) fn pack_in(&mut self, t: TermId) -> Option<TermId> {
        if let Some(pack) = self.w.tuple_pack(t) {
            return Some(pack);
        }
        if !self.w.is_pack(self.cx, t) {
            return None;
        }
        let entries = self.w.terms.entries(t);
        Some(self.w.terms.pack(&entries))
    }
    /// `each pack`, for types and for values.
    pub(crate) fn each(&mut self, e: ExprId, span: Span) -> Res<NodeId> {
        let mut n = self.expr(e)?;
        if self.t.nodes[n].kind == NodeKind::Error {
            return Ok(self.error_node(span));
        }
        if self.is_in_expanded_lambda() {
            return Ok(self.unsupported(
                span,
                "'each' in a lambda that is part of what 'expand' repeats",
                "write a function with the element as a parameter, and call that",
            ));
        }
        if self.expansions.is_empty() {
            self.report(
                Diag::error(
                    30104,
                    span,
                    "'each' stands for one element of a pack, which only makes sense inside of 'expand'",
                )
                .help("write 'expand' before the expression that is repeated"),
            );
            return Ok(self.error_node(span));
        }
        let is_type = self.names_type(n);
        let of = if is_type {
            self.as_type(n)?
        } else {
            n = self.need_value(n)?;
            n = self.auto_deref(n)?;
            self.ty(n)
        };
        if of.is_error() {
            return Ok(self.error_node(span));
        }
        let Some(pack) = self.pack_in(of) else {
            let what = match is_type {
                true => text!("the type '{}'", self.show(of)),
                false => self.describe(n),
            };
            self.error(
                30103,
                span,
                text!("'each' needs a pack or a tuple, but this is {what}"),
            );
            return Ok(self.error_node(span));
        };
        if self.w.terms.has_each(pack) {
            return Ok(self.unsupported(
                span,
                "'each' of something that depends on another 'each'",
                "write a function for the inner 'each', and call that",
            ));
        }
        if let Some(packs) = self.expansions.last_mut() {
            packs.push(pack);
        }
        // Elements of one type are used like any value of it.
        let element = match self.w.elements(pack) {
            Some([first, rest @ ..]) if rest.iter().all(|t| t == first) => *first,
            _ => self.w.terms.each(pack, 0),
        };
        if is_type {
            return Ok(self.node(NodeKind::Type(element), TermId::TYPE, span));
        }
        let element = self.w.canon(self.cx, element)?;
        Ok(self.node(NodeKind::Each(n), element, span))
    }

    /// Several values, with those inside of packs in the place of the packs as far as they are known.
    ///
    /// The second list has what has to be computed first although it gives no value.
    pub(crate) fn spread_values(&mut self, nodes: &[NodeId]) -> (List<NodeId>, List<NodeId>) {
        let (mut out, mut before) = (List::new(), List::new());
        for &n in nodes {
            let Term::Pack(items) = self.w.terms.get(self.ty(n)) else {
                out.push(n);
                continue;
            };
            let items = List::from(self.w.terms.list(items));
            if items.is_empty() && !matches!(self.t.nodes[n].kind, NodeKind::Expand(_)) {
                before.push(n);
            }
            out.extend(self.entries_of(n, &items));
        }
        (out, before)
    }
    /// The entries of one value that is a pack. The first one computes the pack.
    pub(crate) fn entries_of(&mut self, n: NodeId, types: &[TermId]) -> List<NodeId> {
        let span = self.span(n);
        if let NodeKind::Make(parts) = self.t.nodes[n].kind {
            return List::from(self.t.args(parts));
        }
        if types.is_empty() {
            return List::new();
        }
        let (l, once) = self.hidden_local(n);
        let mut base = self.node(NodeKind::Bind(l, n, once), self.ty(n), span);
        let mut out = List::new();
        for (&ty, index) in types.iter().zip(0..) {
            out.push(self.node(NodeKind::Part { base, index }, ty, span));
            base = once;
        }
        out
    }
    /// One value for a pack from its entries.
    pub(crate) fn make_pack(&mut self, entries: &[NodeId], ty: TermId, span: Span) -> NodeId {
        if let &[one] = entries
            && self.w.terms.is_pack_type(self.ty(one))
        {
            return one;
        }
        if let Some(whole) = self.whole_pack(entries, ty) {
            return whole;
        }
        let parts = self.refs(entries);
        self.node(NodeKind::Make(parts), ty, span)
    }
    /// The pack that was taken apart into exactly these entries.
    fn whole_pack(&self, entries: &[NodeId], ty: TermId) -> Option<NodeId> {
        let part = |n: NodeId| match self.t.nodes[n].kind {
            NodeKind::Part { base, index } => Some((self.t.nodes[base].kind, index)),
            _ => None,
        };
        let Some((NodeKind::Bind(l, whole, _), 0)) = part(*entries.first()?) else {
            return None;
        };
        let rest = entries.iter().zip(0..).skip(1);
        let is_whole = self.ty(whole) == ty
            && matches!(self.w.terms.get(ty), Term::Pack(items) if self.w.terms.list(items).len() == entries.len())
            && rest
                .into_iter()
                .all(|(&n, i)| part(n) == Some((NodeKind::Local(l), i)));
        is_whole.then_some(whole)
    }
    /// Converts a pack to another one of the same length, element by element.
    pub(crate) fn convert_pack(
        &mut self,
        n: NodeId,
        to: TermId,
        site: Site,
    ) -> Res<Option<(NodeId, u32)>> {
        let from = self.ty(n);
        let span = self.span(n);
        let ends = (self.w.terms.get(from), self.w.terms.get(to));
        match ends {
            (
                Term::Expand { over, .. },
                Term::Expand {
                    pattern,
                    over: other,
                },
            ) if over == other => {
                if let NodeKind::Expand(inner) = self.t.nodes[n].kind {
                    let inner = self.try_convert(inner, pattern, site)?;
                    return Ok(
                        inner.map(|(n, cost)| (self.node(NodeKind::Expand(n), to, span), cost))
                    );
                }
                let Term::Expand { pattern: ty, .. } = ends.0 else {
                    return Ok(None);
                };
                let (l, once) = self.hidden_local(n);
                let element = self.node(NodeKind::Each(once), ty, span);
                let Some((element, cost)) = self.try_convert(element, pattern, site)? else {
                    return Ok(None);
                };
                let all = self.node(NodeKind::Expand(element), to, span);
                Ok(Some((self.node(NodeKind::Bind(l, n, all), to, span), cost)))
            }
            (Term::Pack(x), Term::Pack(y)) => {
                let (x, y) = (
                    List::from(self.w.terms.list(x)),
                    List::from(self.w.terms.list(y)),
                );
                if x.len() != y.len() {
                    return Ok(None);
                }
                let mut total = 0;
                let mut out = List::new();
                for (n, &ty) in self.entries_of(n, &x).into_iter().zip(&y) {
                    let Some((n, cost)) = self.try_convert(n, ty, site)? else {
                        return Ok(None);
                    };
                    total += cost;
                    out.push(n);
                }
                Ok(Some((self.make_pack(&out, to, span), total)))
            }
            _ => Ok(None),
        }
    }

    /// The value of a pack that has one element, or that can turn out to have one. It is used like that element.
    pub(crate) fn only_element(&mut self, n: NodeId) -> Res<Option<NodeId>> {
        let ty = self.ty(n);
        let span = self.span(n);
        Ok(match self.w.terms.get(ty) {
            Term::Pack(items) => match *self.w.terms.list(items) {
                [one] if !self.w.terms.is_pack_type(one) => self.entries_of(n, &[one]).pop(),
                _ => None,
            },
            Term::Expand { pattern, .. } => {
                let one = self.w.canon(self.cx, pattern)?;
                let is_known = !self.w.terms.has_each(one);
                is_known.then(|| self.node(NodeKind::Only(n), one, span))
            }
            _ => None,
        })
    }

    /// `countof(x)`: the number of elements of a pack, a tuple or an array.
    pub(crate) fn count_of(&mut self, e: ExprId, span: Span) -> Res<NodeId> {
        let int = TermId::scalar(Scalar::I32);
        let n = match self.ast.exprs[e] {
            // The right side can be a type here, which no operator takes.
            Expr::Binary {
                op: BinaryOp::Comma,
                left,
                right,
            } => {
                let left = self.value(left)?;
                self.warn_about_comma(self.ast.expr_spans[e]);
                if self.is_error(left) {
                    return Ok(left);
                }
                self.expr(right)?
            }
            _ => self.expr(e)?,
        };
        let t = if self.names_type(n) {
            self.as_type(n)?
        } else {
            let n = self.need_value(n)?;
            let n = self.auto_deref(n)?;
            self.ty(n)
        };
        let token = self.token_of(span);
        if t.is_error() {
            // Like upstream, this also says what would be right here.
            let what = "'countof' needs a pack, a tuple or an array with a length";
            self.report(Diag::error(30083, self.ast.expr_spans[e], what).token(token));
            return Ok(self.error_node(span));
        }
        let t = self.w.canon(self.cx, t)?;
        let count = match self.pack_in(t) {
            Some(pack) => Some(self.w.terms.calc(Calc::Count, int, &[pack])),
            None => self
                .w
                .as_array(t)
                .or_else(|| self.w.as_vector(t))
                .map(|(_, n)| n)
                .filter(|&n| n != TermId::UNSIZED),
        };
        let Some(count) = count else {
            let what = self.show(t);
            let what = text!(
                "'countof' needs a pack, a tuple or an array with a length, but this is '{what}'"
            );
            self.report(Diag::error(30083, self.ast.expr_spans[e], what).token(token));
            return Ok(self.error_node(span));
        };
        let count = self.w.norm(count)?;
        Ok(self.constant_node(count, int, span))
    }
    /// The numbers in a tuple. As an argument for a pack of values it stands for them, so they have to be known while the program is compiled.
    ///
    /// `None` for anything else than a tuple.
    pub(crate) fn known_numbers(&mut self, n: NodeId) -> Res<Option<List<NodeId>>> {
        if self.names_type(n) || self.w.tuple_pack(self.ty(n)).is_none() {
            return Ok(None);
        }
        let span = self.span(n);
        let mut out = List::new();
        let Some(all) = self.fold(n)? else {
            self.not_constant(n)?;
            out.push(self.error_node(span));
            return Ok(Some(out));
        };
        // A tuple in a tuple adds its numbers in its place.
        let mut open = List::from([(all, self.ty(n))]);
        while let Some((t, ty)) = open.pop() {
            let Some(types) = self.w.tuple_pack(ty) else {
                out.push(self.constant_node(t, ty, span));
                continue;
            };
            let (values, types) = (self.w.terms.entries(t), self.w.terms.entries(types));
            // With an unknown pack in it, the types may not belong to the numbers one by one.
            if values.len() != types.len() {
                let what = "this tuple as an argument for a pack of values";
                return Ok(Some(List::from([self.unsupported(
                    span,
                    what,
                    "write its numbers one by one",
                )])));
            }
            open.extend(values.into_iter().zip(types).rev());
        }
        Ok(Some(out))
    }
    /// The type of a tuple with elements of these types.
    pub(crate) fn tuple_of(&mut self, elements: &[TermId]) -> Option<TermId> {
        let tuple = self.w.library_type("tuple", |k| k.tuple);
        if tuple.is_none() {
            return None;
        }
        let pack = self.w.join_packs(self.cx, elements);
        Some(self.w.terms.reference(tuple, &[pack]))
    }
}
