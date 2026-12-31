//! What a struct gets for `__IHashable` when it does not say how its values are compared.
//!
//! `slang.collections` has the interface under the name `IHashable`, and dictionaries want it for their keys.
//! Two values are identical when all their fields are, so both methods can be made from the fields.

use crate::check::Fx;
use crate::tree::*;
use crate::unlike::Duty;
use crate::world::*;
use slag_base::{Diag, List, Name, Range, Span, Text, text};
use slag_ir::{ListId, Sym, Term, TermId};

impl World {
    /// The method of a struct for a requirement that it does not fulfil itself.
    ///
    /// It is made even when a field lacks what it needs. That is reported once, where the struct claims to conform.
    pub(crate) fn made_of_fields(
        &mut self,
        owner: Sym,
        cx: GenericsId,
        ty: TermId,
        req: Sym,
        inside: ListId,
    ) -> Res<TermId> {
        // What a sampler or a texture is does not show in its fields.
        if self.struct_of(ty).is_none() {
            return Ok(TermId::ERROR);
        }
        let sig = self.sig(req)?;
        let made = match self.sig_table[sig].params.is_empty() {
            true => Made::Hash(ty),
            false => Made::Identical(ty),
        };
        self.answer_with(owner, cx, req, inside, made)
    }
    /// Reports what keeps the fields of a struct from giving it a method.
    pub(crate) fn check_made_of_fields(&mut self, duty: Duty) -> Res<()> {
        let cx = self.generics(duty.owner)?;
        let Some((ty, _)) = self.proven(cx, duty.proof)? else {
            return Ok(());
        };
        let Some((s, args)) = self.struct_of(ty) else {
            return Ok(());
        };
        let interface = self.interface(duty.interface);
        let (name, wanted) = (self.show_there(cx, ty), self.base_text(duty.base));
        let (missing, wished) = self.methods_to_declare(duty)?;
        let declare = text!("declare {wished} in '{name}'");
        if let Some(base) = self.struct_base(s)? {
            let t = self.type_of(base)?;
            let what = text!(
                "'{name}' gets {missing} from its fields, because it also has those of '{}'",
                self.show_for(base, t)
            );
            self.diags
                .push(Diag::error(30825, self.syms[s].span, what).help(declare));
            return Ok(());
        }
        for f in self.written_fields(s) {
            let t = self.type_of(f)?;
            let t = self.fill(t, args)?;
            if self.terms.has_error(t) || self.find_proof(cx, t, interface)?.is_some() {
                continue;
            }
            // An array conforms when its elements do.
            let mut one = t;
            while let Some((inside, _)) = self.as_array(one) {
                one = inside;
            }
            let (field, one) = (text!("{}", self.sym_name(f)), self.show_there(cx, one));
            let what = text!(
                "'{name}' gets {missing} from its fields, because '{}', the type of '{field}', does not conform to '{wanted}'",
                self.show_there(cx, t)
            );
            let help = text!("make '{one}' conform to '{wanted}', or {declare}");
            self.diags
                .push(Diag::error(30824, self.syms[f].span, what).help(help));
        }
        Ok(())
    }
    /// The methods of an interface that a type leaves to the compiler: how a message says that there are none, and that they are wanted.
    fn methods_to_declare(&mut self, duty: Duty) -> Res<(Text, Text)> {
        let mut names = List::new();
        for r in List::from(self.children_of(duty.interface)) {
            if self.kind(r) == Kind::Func && self.is_made_of_fields(duty.proof, r)? {
                names.push(text!("'{}'", self.sym_name(r)));
            }
        }
        Ok(match &names[..] {
            [one, other, ..] => (
                text!("neither {one} nor {other}"),
                text!("{one} and {other}"),
            ),
            [one] => (text!("no {one}"), one.clone()),
            [] => (Text::new(), Text::new()),
        })
    }
    /// Whether the compiler makes the method for a requirement from the fields of the type.
    pub(crate) fn is_made_of_fields(&mut self, proof: TermId, req: Sym) -> Res<bool> {
        let answer = self.stored_answer(proof, req)?;
        Ok(match self.terms.get(answer) {
            Term::Ref { sym, .. } => {
                matches!(
                    self.made.get(&sym),
                    Some(Made::Hash(_) | Made::Identical(_))
                )
            }
            _ => false,
        })
    }
    /// The name of a base as the source has it.
    fn base_text(&self, base: Sym) -> Text {
        Text::from(self.sources.text(self.base_token(base)))
    }

    /// Whether an interface or one that it inherits from is marked `[ValueTypeOnly]`.
    ///
    /// Every class already conforms to such an interface in the same way, by the identity of its objects.
    pub(crate) fn is_for_values_only(&mut self, interface: TermId) -> Res<bool> {
        let mut open = List::from([interface]);
        let mut seen = slag_base::Set::new();
        while let Some(t) = open.pop() {
            let Some(i) = self.interface_of(t).filter(|&i| seen.insert(i)) else {
                continue;
            };
            if self.has_attr(i, self.attrs.values_only) {
                return Ok(true);
            }
            for b in List::from(self.children_of(i)) {
                if self.kind(b) == Kind::Base {
                    open.push(self.type_of(b)?);
                }
            }
        }
        Ok(false)
    }
}

impl Fx<'_> {
    /// Whether every field of `this` is identical to that of the argument.
    pub(crate) fn made_identical(
        &mut self,
        ty: TermId,
        req: Name,
        args: &[NodeId],
        span: Span,
    ) -> Res<NodeId> {
        let mut all: Option<NodeId> = None;
        for one in self.asked_of_fields(ty, req, args, span)? {
            all = Some(match all {
                Some(before) => self.node(NodeKind::And(before, one), TermId::BOOL, span),
                None => one,
            });
        }
        let yes = self.w.terms.bool(true);
        Ok(all.unwrap_or_else(|| self.constant_node(yes, TermId::BOOL, span)))
    }
    /// The hashes of all fields in one. Their order counts, so that two fields can change places without the same hash.
    pub(crate) fn made_hash(
        &mut self,
        ty: TermId,
        req: Name,
        result: TermId,
        span: Span,
    ) -> Res<NodeId> {
        let combine = self.w.attrs.combine_hash;
        let mut all: Option<NodeId> = None;
        for one in self.asked_of_fields(ty, req, &[], span)? {
            all = Some(match all {
                Some(before) => {
                    let mut found = List::new();
                    self.named_in_library(combine, &mut found);
                    self.resolve(found, &[before, one], span, span)?
                }
                None => one,
            });
        }
        Ok(all.unwrap_or_else(|| self.node(NodeKind::Zero, result, span)))
    }
    /// Calls a method of `__IHashable` for every field of `this`, with the same field of each argument.
    ///
    /// The conformance of the type chooses the method, because the type can have another one with the same name.
    fn asked_of_fields(
        &mut self,
        ty: TermId,
        req: Name,
        args: &[NodeId],
        span: Span,
    ) -> Res<List<NodeId>> {
        let hashable = self.w.known.hashable;
        let interface = self.w.interface(hashable);
        let mut out = List::new();
        let (Some((s, outer)), Some(&sym), Some((_, place))) = (
            self.w.struct_of(ty),
            self.w.named_in(hashable, req).first(),
            self.this,
        ) else {
            return Ok(out);
        };
        let this = self.placed(NodeKind::This, ty, span, place);
        // Fields that share an integer are compared one by one, because nothing says what is in the bits between them.
        for f in self.w.written_fields(s) {
            let own = self.field(this, f, outer, span)?;
            let t = self.ty(own);
            let Some(proof) = self.w.find_proof(self.cx, t, interface)? else {
                out.push(self.error_node(span));
                continue;
            };
            let mut same = List::new();
            for &a in args {
                same.push(self.field(a, f, outer, span)?);
            }
            let cand = Cand {
                sym,
                outer: self.w.inside(interface, t, proof),
                proof: Some(proof),
                this: Some(own),
                given: Range::EMPTY,
                free: false,
                distance: 0,
            };
            out.push(self.resolve(List::from([cand]), &same, span, span)?);
        }
        Ok(out)
    }
}
