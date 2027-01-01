//! Checks that the list of bases of a type makes sense, and that the type has everything its interfaces ask for.
//!
//! No other question depends on this. Who uses a member that is missing gets an error term, about which nothing is said, because it is reported here.

use crate::check::Fx;
use crate::marks::Kept;
use crate::stmt::{Forwarded, Unfit};
use crate::unlike::Duty;
use crate::world::*;
use slag_base::{Diag, Diags, List, Set, Text, text};
use slag_ir::{ListId, Sym, Term, TermId};

/// What the checks of one declaration have seen.
#[derive(Default)]
struct Seen {
    /// The interfaces whose requirements have been checked. Several bases can lead to the same one.
    interfaces: Set<TermId>,
    /// The interfaces that a base has only led through. Another base can still be the one that counts for them.
    passed: Set<(Sym, TermId)>,
    /// The members that fulfil a requirement.
    used: Set<Sym>,
    /// The proofs for which the compiler makes methods from the fields.
    fields: Set<TermId>,
    /// The first member that lacks a derivative that is asked for. That only counts when nothing else is wrong.
    lacks_derivative: Option<Diags>,
}

impl World {
    pub(crate) fn check_bases(&mut self, s: Sym) -> Res<()> {
        if self.hides_type(s) {
            return self.check_type_behind(s);
        }
        let bases: List<Sym> = self
            .children_of(s)
            .iter()
            .copied()
            .filter(|&b| self.kind(b) == Kind::Base)
            .collect();
        // What an enum names is the type of its numbers, and another message is about that.
        if !bases.is_empty() && self.kind(s) != Kind::Enum {
            self.check_ways_over_bases(s)?;
        }
        // What an extension has is not found through a type that nobody knows, so everything would look as if it were missing.
        if self.kind(s) == Kind::Extension && {
            let target = self.type_of(s)?;
            self.terms.has_error(target)
        } {
            return Ok(());
        }
        let mut seen = Seen::default();
        for b in bases {
            let (t, at) = (self.type_of(b)?, self.syms[b].index);
            if self.terms.has_error(t) || !self.check_base(s, b, at, t)? {
                continue;
            }
            let Some(i) = self.interface_of(t) else {
                continue;
            };
            self.check_conforming(s, b, i)?;
            if self.kind(s) != Kind::Interface {
                self.check_copies(s, b, i)?;
            }
            // Every enum has the first of these by itself, every class the second one.
            let is_given = [self.known.enum_type, self.known.class_type].contains(&i);
            if self.kind(s) != Kind::Interface && !is_given {
                let cx = self.generics(s)?;
                let n = self.generics_table[cx].params.len() as u32;
                let args = self.terms.identity(n);
                let proof = self.terms.add(Term::Ref { sym: b, args });
                let before = self.diags.errors();
                self.check_promises(s, b, proof, (i, t), true, &mut seen)?;
                if let Some(mut d) = seen.lacks_derivative.take()
                    && self.diags.errors() == before
                {
                    self.diags.append(&mut d);
                }
            }
        }
        if self.kind(s) != Kind::Interface {
            for m in List::from(self.children_of(s)) {
                if self.is_override(m) && !seen.used.contains(&m) {
                    let name = text!("{}", self.sym_name(m));
                    let d = Diag::error(
                        30854,
                        self.syms[m].span,
                        text!("'{name}' is marked 'override', but no interface asks for it"),
                    );
                    self.diags
                        .push(d.help("remove 'override', or check the name and the parameters"));
                }
            }
        }
        Ok(())
    }
    /// Checks that the type behind `struct A : I = B;` can do what `A` promises. Without one, the finished program is checked.
    fn check_type_behind(&mut self, s: Sym) -> Res<()> {
        let behind = match self.decl(s).ty {
            Some(_) => Some(self.type_of(s)?),
            None => None,
        };
        let cx = self.generics(s)?;
        for b in List::from(self.children_of(s)) {
            if self.kind(b) != Kind::Base {
                continue;
            }
            let (t, at) = (self.type_of(b)?, self.syms[b].index);
            if self.terms.has_error(t) || !self.check_base(s, b, at, t)? {
                continue;
            }
            let span = self.syms[b].span;
            if self.interface_of(t).is_none() {
                self.diags.push(Diag::unsupported(
                    span,
                    "a struct that stands for another type and inherits from a struct",
                    "name an interface that has what is needed",
                ));
                continue;
            }
            if let Some(behind) = behind
                && self.find_proof(cx, behind, t)?.is_none()
            {
                let (name, ty) = (text!("{}", self.sym_name(s)), self.show(behind));
                let t = self.show(t);
                let d = Diag::error(
                    38029,
                    span,
                    text!("'{name}' stands for '{ty}', which does not conform to '{t}'"),
                );
                self.diags.push(d.help(text!(
                    "add an extension that makes '{ty}' conform: 'extension {ty} : {t} {{ ... }}'"
                )));
            }
        }
        Ok(())
    }
    pub(crate) fn interface_of(&self, t: TermId) -> Option<Sym> {
        match self.terms.get(t) {
            Term::Ref { sym, .. } if self.kind(sym) == Kind::Interface => Some(sym),
            _ => None,
        }
    }
    /// Whether a type may stand in this place of a list of bases.
    fn check_base(&mut self, s: Sym, b: Sym, at: u32, t: TermId) -> Res<bool> {
        let is_library = self.has(s, flag::LIBRARY);
        if !self.check_sealed(s, b, t) {
            return Ok(false);
        }
        if self.interface_of(t).is_some() {
            return Ok(is_library || self.check_values_only(s, b, t)?);
        }
        if is_library {
            return Ok(true);
        }
        let span = self.syms[b].span;
        let g = self.generics(s)?;
        let base = self.show_in(t, Some(&self.generics_table[g]));
        let name = text!("{}", self.sym_name(s));
        let head = self.head(t).map(|(sym, _)| sym);
        let is_struct = head.is_some_and(|sym| self.kind(sym) == Kind::Struct);
        let is_built_in = head.is_some_and(|sym| self.has(sym, flag::LIBRARY));
        let d = match self.kind(s) {
            Kind::Struct if is_struct && self.version_of(s) < 2026 => {
                let what = match is_built_in {
                    true => "structs that inherit from something else than interfaces will go away",
                    false => "structs that inherit from structs will go away",
                };
                let d = Diag::warning(30816, span, what).token(self.base_token(b));
                self.diags
                    .push(d.help(text!("make a field of type '{base}' instead")));
                if at == 0 {
                    return Ok(self.check_open(s, b, t));
                }
                let d = Diag::error(
                    30820,
                    span,
                    "only the first base of a struct can be a struct",
                );
                self.diags.push(d);
                return Ok(false);
            }
            Kind::Struct if is_struct && !is_built_in => Diag::error(
                30811,
                span,
                text!("the struct '{name}' cannot inherit from the struct '{base}'"),
            )
            .help(text!("make a field of type '{base}' instead")),
            Kind::Class => return Ok(self.check_class_base(b, at, t)),
            Kind::Struct => Diag::error(
                30811,
                span,
                text!("the struct '{name}' cannot inherit from '{base}', which is no interface"),
            ),
            Kind::Interface => Diag::error(
                30810,
                span,
                text!("the interface '{name}' cannot inherit from '{base}', which is no interface"),
            ),
            Kind::Extension => Diag::error(
                30813,
                span,
                text!("an extension can add interfaces, but '{base}' is none"),
            ),
            Kind::Enum if !t.as_scalar().is_some_and(|s| !s.is_float()) => Diag::error(
                match Fx::for_types(self, GenericsId(0)).is_from_host(t)
                    || self.head(t).is_none() && self.terms.is_open(t)
                {
                    true => 30812,
                    false => 32000,
                },
                span,
                text!("'{base}' is no integer type, so it cannot store an enum"),
            )
            .help("name the integer type that stores the enum, for example 'uint'"),
            Kind::Enum if at > 0 => Diag::error(
                30821,
                span,
                "the integer type of an enum has to be the first in the list",
            ),
            _ => return Ok(true),
        };
        self.diags.push(d.token(self.base_token(b)));
        if self.is_class(t) {
            self.refuse_class(span, t);
        }
        Ok(false)
    }
    /// Refuses a class that claims to conform to an interface to which it conforms already.
    fn check_values_only(&mut self, s: Sym, b: Sym, t: TermId) -> Res<bool> {
        let is_class = match self.kind(s) {
            Kind::Class => true,
            Kind::Extension => {
                let of = self.this_type(s)?;
                self.is_class(of)
            }
            _ => false,
        };
        if !is_class || !self.is_for_values_only(t)? {
            return Ok(true);
        }
        let at = self.base_token(b);
        let what = text!(
            "a class cannot conform to '{}' in a way of its own, because each object is identical only to itself",
            self.sources.text(at)
        );
        let d = Diag::error(30823, self.syms[b].span, what).token(at);
        let is_itself = self
            .interface_of(t)
            .is_some_and(|i| self.has_attr(i, self.attrs.values_only));
        self.diags.push(d.help(match is_itself {
            true => "leave it out, because every class conforms already, or use a struct",
            false => "use a struct",
        }));
        Ok(false)
    }
    /// Where the name of a base is, without what stands before it.
    pub(crate) fn base_token(&self, b: Sym) -> slag_base::Span {
        let data = &self.syms[b];
        let ast = self.ast_of(b);
        match crate::query::bases_in(&ast, data.decl).get(data.index as usize) {
            Some(&e) => ast.expr_tokens[e],
            None => data.span,
        }
    }
    /// Checks the requirements of an interface and of those that it inherits from.
    ///
    /// Without `counts` another claim gives the members of the interface itself. This one can still give those of an interface behind it, because an extension with a constraint hands on what it was given.
    fn check_promises(
        &mut self,
        s: Sym,
        base: Sym,
        proof: TermId,
        (interface, term): (Sym, TermId),
        counts: bool,
        seen: &mut Seen,
    ) -> Res<()> {
        let is_new = match counts {
            true => seen.interfaces.insert(term),
            false => seen.passed.insert((base, term)),
        };
        if !is_new {
            return Ok(());
        }
        if counts {
            self.check_shader(s, base, interface)?;
        }
        let errors = self.diags.errors();
        let cx = self.generics(s)?;
        let duty = |requirement| Duty {
            owner: s,
            base,
            proof,
            interface,
            requirement,
        };
        for r in List::from(self.children_of(interface)) {
            match self.kind(r) {
                kind if !counts && kind != Kind::Base => {}
                Kind::Base => {
                    let inherited = self.terms.add(Term::Proj {
                        witness: proof,
                        req: r,
                        args: ListId::EMPTY,
                    });
                    if let Some((ty, t)) = self.proven(cx, inherited)?
                        && let Some(i) = self.interface_of(t)
                        && let Some(counts) = self.counts(cx, base, ty, t)?
                    {
                        self.check_promises(s, base, inherited, (i, t), counts, seen)?;
                    }
                }
                Kind::Constraint => self.check_claim(base, proof, interface, cx, r)?,
                Kind::Func | Kind::Ctor | Kind::Subscript | Kind::Property => {
                    self.check_requirement(duty(r), seen)?;
                }
                Kind::Assoc => {
                    self.check_requirement(duty(r), seen)?;
                    for c in List::from(self.children_of(r)) {
                        if self.kind(c) == Kind::Base {
                            self.check_claim(base, proof, interface, cx, c)?;
                        }
                    }
                }
                Kind::Global if self.has(r, flag::STATIC) => {
                    self.check_requirement(duty(r), seen)?;
                }
                _ => {}
            }
        }
        // With a wrong member it is not known which derivative is meant.
        let is_right = self.diags.errors() == errors && seen.lacks_derivative.is_none();
        if counts && interface == self.known.differentiable && is_right {
            self.check_differential(s, base, proof)?;
        }
        Ok(())
    }
    /// Whether a type has its members for an interface from this claim. `None` behind the limit, which has been reported.
    ///
    /// Several declarations can claim one interface, directly or through others. All uses take the members of one claim, which is checked where it stands.
    /// A type parameter has everything already that its constraints promise, unless the claim only repeats one of them.
    fn counts(
        &mut self,
        cx: GenericsId,
        base: Sym,
        ty: TermId,
        interface: TermId,
    ) -> Res<Option<bool>> {
        let Some(mut proof) = self.find_proof(cx, ty, interface)? else {
            return Ok((!self.has_too_many_bases).then_some(true));
        };
        loop {
            match self.terms.get(proof) {
                Term::Proj { witness, .. } => proof = witness,
                Term::Ref { sym, .. } => return Ok(Some(sym == base)),
                Term::Param(_) => {
                    let claim = self.self_ref(base)?;
                    return self.repeats(cx, claim, proof).map(Some);
                }
                _ => return Ok(Some(true)),
            }
        }
    }
    /// Checks something that an interface says about its associated types.
    fn check_claim(
        &mut self,
        base: Sym,
        proof: TermId,
        interface: Sym,
        cx: GenericsId,
        r: Sym,
    ) -> Res<()> {
        let (Some(c), Some((ty, i))) = (self.claim(r)?, self.proven(cx, proof)?) else {
            return Ok(());
        };
        let inside = self.inside(i, ty, proof);
        let subject = self.fill(c.subject, inside)?;
        let bound = self.fill(c.bound, inside)?;
        if self.terms.has_error(subject) || self.terms.has_error(bound) {
            return Ok(());
        }
        let holds = match c.equal {
            true => self.equal(cx, subject, bound)?,
            false => self.find_proof(cx, subject, bound)?.is_some(),
        };
        if !holds {
            let i = text!("{}", self.sym_name(interface));
            let (subject, bound) = (self.show(subject), self.show(bound));
            let what = match c.equal {
                true => text!(
                    "'{i}' asks for two equal types here, but they are '{subject}' and '{bound}'"
                ),
                false => text!("'{subject}' does not conform to '{bound}', as '{i}' asks for"),
            };
            let d = Diag::error(38029, self.syms[base].span, what).token(self.base_token(base));
            self.diags
                .push(d.note(self.syms[r].span, "it is asked for here"));
        }
        Ok(())
    }
    fn check_requirement(&mut self, duty: Duty, seen: &mut Seen) -> Res<()> {
        let (s, r, interface) = (duty.owner, duty.requirement, duty.interface);
        if let Some(&by) = self.named_in(s, self.syms[r].name).first() {
            self.check_listed_once(s, r, by)?;
        }
        let found = self.stored_answer(duty.proof, r)?;
        // Another declaration may answer: the one that a member was made for, or the default of the interface.
        let answer = match self.terms.get(found) {
            Term::Ref { sym, .. }
                if matches!(
                    self.made.get(&sym),
                    Some(Made::Forward(..) | Made::Promised(_))
                ) =>
            {
                self.forwards(sym)?
            }
            Term::Ref { sym, .. }
                if matches!(
                    self.made.get(&sym),
                    Some(Made::Hash(_) | Made::Identical(_))
                ) =>
            {
                // Both methods need the same of the fields.
                if seen.fields.insert(duty.proof) {
                    self.check_made_of_fields(duty)?;
                }
                return Ok(());
            }
            Term::Ref { sym, args } => {
                let is_called = matches!(self.kind(r), Kind::Func | Kind::Ctor);
                let differs = is_called && !self.has_same_directions(sym, r)?;
                Forwarded {
                    member: Some((sym, args)),
                    unfit: differs.then_some((sym, Unfit::Passing)),
                }
            }
            // A constant is its value.
            _ if found != TermId::ERROR => Forwarded {
                member: None,
                unfit: None,
            },
            _ => return self.report_missing(duty, None, &mut seen.used),
        };
        if answer.unfit.is_some() {
            return self.report_missing(duty, Some(answer), &mut seen.used);
        }
        if matches!(self.kind(r), Kind::Assoc | Kind::Global) {
            if let Some(&own) = self.named_in(s, self.syms[r].name).first() {
                seen.used.insert(own);
            }
            return Ok(());
        }
        let Some((m, _)) = answer.member else {
            return Ok(());
        };
        self.fulfilled.push((m, r));
        if let Term::Ref { sym, .. } = self.terms.get(found)
            && self.accessor(r, Kind::RefGet).is_some()
        {
            self.given_by_ref.push((sym, r));
        }
        let is_made = |t| matches!(t, Term::Ref { sym, .. } if sym != m);
        let is_direct = !is_made(self.terms.get(found)) && {
            let (of, by) = (self.this_type(self.syms[m].parent)?, self.this_type(s)?);
            let owner = |w: &mut World, t| w.head(t).map(|(s, _)| s);
            owner(self, of) == owner(self, by)
        };
        let before = self.diags.len();
        let mut kept = self.keeps_promise(m, r, is_direct)?;
        if kept == Kept::Lost {
            let (cx, ty) = (self.generics(s)?, self.this_type(s)?);
            let (name, i) = (self.show_there(cx, ty), self.sym_name(interface));
            let what = text!(
                "a derivative gets lost in a constructor of '{name}', although '{i}' promises to keep it"
            );
            self.diags.push(
                Diag::error(41022, self.syms[s].span, what)
                    .note(self.place_of(m), "this constructor has no derivative")
                    .note(self.place_of(r), "it answers what is asked for here")
                    .help("write '[Differentiable]' in front of the constructor"),
            );
            kept = Kept::Yes;
        }
        if kept == Kept::No {
            let d = self.diags.split_off(before);
            seen.lacks_derivative.get_or_insert(d);
        }
        if kept != Kept::Yes {
            seen.used.insert(m);
            return Ok(());
        }
        if self.syms[m].parent == s {
            seen.used.insert(m);
            // A property cannot do anything by default, which is reported where it tries.
            let is_replaced = self.kind(m) == self.kind(r) && self.kind(r) != Kind::Property;
            if is_replaced && self.has_default(r) && !self.has(m, flag::OVERRIDE) {
                let (name, i) = (self.called(m), text!("{}", self.sym_name(interface)));
                let what = text!("{name} replaces what '{i}' does by default");
                let (what, help) = match self.kind(m) {
                    Kind::Subscript => (
                        text!("{what}, which only a method can do"),
                        text!("take the default out of '{i}'"),
                    ),
                    _ => (
                        text!("{what}, so it needs 'override'"),
                        Text::from("write 'override' before the declaration"),
                    ),
                };
                let d = Diag::error(30853, self.syms[m].span, what).token(self.place_of(m));
                self.diags.push(
                    d.note(self.place_of(r), "the default is declared here")
                        .help(help),
                );
            }
        }
        Ok(())
    }
}
