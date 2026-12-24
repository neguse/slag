//! Checks that the list of bases of a type makes sense, and that the type has everything its interfaces ask for.
//!
//! No other question depends on this. Who uses a member that is missing gets an error term, about which nothing is said, because it is reported here.

use crate::Level;
use crate::check::Fx;
use crate::marks::Kept;
use crate::world::*;
use slag_base::{Diag, Diags, List, Set, Text, text};
use slag_ir::{ListId, Sym, Term, TermId};

/// What the checks of one declaration have seen.
#[derive(Default)]
struct Seen {
    /// The interfaces whose requirements have been checked. Several bases can lead to the same one.
    interfaces: Set<TermId>,
    /// The members that fulfil a requirement.
    used: Set<Sym>,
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
            self.check_circle_of_bases(s)?;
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
            if self.kind(s) != Kind::Interface {
                self.check_conforming(s, b, i)?;
                self.check_copies(s, b, i)?;
            }
            // Every enum has the first of these by itself, and the compiler adds what the second one needs.
            let is_given = [self.known.enum_type, self.known.differentiable].contains(&i);
            if self.kind(s) != Kind::Interface && !is_given {
                let cx = self.generics(s)?;
                let n = self.generics_table[cx].params.len() as u32;
                let args = self.terms.identity(n);
                let proof = self.terms.add(Term::Ref { sym: b, args });
                let before = self.diags.errors();
                self.check_promises(s, b, proof, i, t, &mut seen)?;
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
                self.diags.push(
                    Diag::unsupported(
                        span,
                        "a struct that stands for another type and inherits from a struct",
                    )
                    .help("name an interface that has what is needed"),
                );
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
        if self.interface_of(t).is_some() || is_library {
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
    fn check_promises(
        &mut self,
        s: Sym,
        base: Sym,
        proof: TermId,
        interface: Sym,
        term: TermId,
        seen: &mut Seen,
    ) -> Res<()> {
        if !seen.interfaces.insert(term) {
            return Ok(());
        }
        self.check_shader(s, base, interface)?;
        let cx = self.generics(s)?;
        for r in List::from(self.children_of(interface)) {
            match self.kind(r) {
                Kind::Base => {
                    let inherited = self.terms.add(Term::Proj {
                        witness: proof,
                        req: r,
                        args: ListId::EMPTY,
                    });
                    if let Some((_, t)) = self.proven(cx, inherited)?
                        && let Some(i) = self.interface_of(t)
                        && i != self.known.differentiable
                    {
                        self.check_promises(s, base, inherited, i, t, seen)?;
                    }
                }
                Kind::Constraint => self.check_claim(base, proof, interface, cx, r)?,
                Kind::Func | Kind::Ctor | Kind::Subscript | Kind::Property => {
                    self.check_requirement(s, base, proof, interface, r, seen)?;
                }
                Kind::Assoc => {
                    self.check_requirement(s, base, proof, interface, r, seen)?;
                    for c in List::from(self.children_of(r)) {
                        if self.kind(c) == Kind::Base {
                            self.check_claim(base, proof, interface, cx, c)?;
                        }
                    }
                }
                Kind::Global if self.has(r, flag::STATIC) => {
                    self.check_requirement(s, base, proof, interface, r, seen)?;
                }
                _ => {}
            }
        }
        Ok(())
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
    fn check_requirement(
        &mut self,
        s: Sym,
        base: Sym,
        proof: TermId,
        interface: Sym,
        r: Sym,
        seen: &mut Seen,
    ) -> Res<()> {
        if let Some(&by) = self.named_in(s, self.syms[r].name).first() {
            self.check_listed_once(s, r, by)?;
        }
        let mut found = self.stored_answer(proof, r)?;
        if found != TermId::ERROR && matches!(self.kind(r), Kind::Property | Kind::Subscript) {
            for a in List::from(self.children_of(r)) {
                if !self.kind(a).is_accessor() {
                    continue;
                }
                let t = self.stored_answer(proof, a)?;
                let is_made = matches!(self.terms.get(t), Term::Ref { sym, .. } if matches!(self.made.get(&sym), Some(Made::Forward(..))));
                if t == TermId::ERROR || is_made {
                    found = t;
                    break;
                }
            }
        }
        // Another declaration may answer: the one that a function was made for, or the default of the interface.
        let by = match self.terms.get(found) {
            Term::Ref { sym, .. } => match self.made.get(&sym) {
                Some(&Made::Forward(_, name)) => {
                    if !self.forwards(sym)? {
                        return self.report_missing(s, base, proof, interface, r, seen);
                    }
                    let own = List::from(self.named_in(s, name));
                    let own = own.into_iter().find(|&m| self.kind(m) == self.kind(r));
                    if own.is_none() {
                        return Ok(());
                    }
                    own
                }
                _ => {
                    let is_called =
                        matches!(self.kind(r), Kind::Func | Kind::Ctor | Kind::Subscript);
                    if is_called && !self.has_same_directions(sym, r)? {
                        return self.report_missing(s, base, proof, interface, r, seen);
                    }
                    Some(sym)
                }
            },
            _ => None,
        };
        if let Some(m) = by
            && let Some(why) = self.accessors_differ(m, r, found)?
        {
            seen.used.insert(m);
            let i = text!("{}", self.sym_name(interface));
            let name = self.title(m);
            let what = text!("'{name}' is not what '{i}' asks for, because {why}");
            let shown = self.requirement_text(r)?;
            let d = Diag::error(38105, self.syms[m].span, what).token(self.place_of(m));
            self.diags
                .push(d.note(self.place_of(r), text!("'{i}' asks for '{shown}'")));
            return Ok(());
        }
        let is_value = matches!(self.kind(r), Kind::Assoc | Kind::Global);
        if let Some(m) = by {
            self.fulfilled.push((m, r));
            let before = self.diags.len();
            let kept = self.keeps_promise(m, r)?;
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
                if self.has_default(r)
                    && !self.has(m, flag::OVERRIDE)
                    && !matches!(self.kind(m), Kind::Field | Kind::Bits)
                {
                    let (name, i) = (
                        text!("{}", self.sym_name(m)),
                        text!("{}", self.sym_name(interface)),
                    );
                    let d = Diag::error(
                        30853,
                        self.syms[m].span,
                        text!(
                            "'{name}' replaces what '{i}' does by default, so it needs 'override'"
                        ),
                    );
                    self.diags.push(
                        d.note(self.syms[r].span, "the default is declared here")
                            .help("write 'override' before the declaration"),
                    );
                }
            }
            return Ok(());
        }
        if is_value && found != TermId::ERROR {
            let name = self.syms[r].name;
            let own = self.named_in(s, name).first().copied();
            if let Some(m) = own {
                seen.used.insert(m);
            }
            return Ok(());
        }
        self.report_missing(s, base, proof, interface, r, seen)
    }
    /// What the accessors of a member do that the requirement rules out. `found` is what answers the requirement.
    fn accessors_differ(&mut self, m: Sym, r: Sym, found: TermId) -> Res<Option<&'static str>> {
        if !matches!(self.kind(r), Kind::Property | Kind::Subscript) {
            return Ok(None);
        }
        // Without a value, the call in a function made for the requirement would have nothing to belong to.
        let is_made = matches!(self.terms.get(found), Term::Ref { sym, .. } if matches!(self.made.get(&sym), Some(Made::Forward(..))));
        if is_made && self.has(r, flag::STATIC) {
            return Ok(Some("a 'static' member has to have exactly the same types"));
        }
        let Some(set) = self.accessor(r, Kind::Set) else {
            return Ok(None);
        };
        let writes = |w: &World, s: Sym| w.this_pass(s).is_some_and(|p| p.writes());
        if self.this_pass(set).is_none() || writes(self, set) {
            return Ok(None);
        }
        let changes = match self.kind(m) {
            Kind::Field | Kind::Bits => {
                let owner = self.syms[m].parent;
                self.kind(owner) != Kind::Class
            }
            _ => self.accessor(m, Kind::Set).is_some_and(|s| writes(self, s)),
        };
        Ok(changes.then_some("setting it changes the value that it belongs to, and the requirement is '[nonmutating]'"))
    }
    fn report_missing(
        &mut self,
        s: Sym,
        base: Sym,
        proof: TermId,
        interface: Sym,
        r: Sym,
        seen: &mut Seen,
    ) -> Res<()> {
        let cx = self.generics(s)?;
        let Some((ty, i)) = self.proven(cx, proof)? else {
            return Ok(());
        };
        let (at, name) = (self.syms[r].span, self.syms[r].name);
        let near = List::from(self.named_in(s, name))
            .into_iter()
            .find(|&m| self.kind(m) == self.kind(r));
        let (t, i) = (
            self.show(ty),
            text!("{}", self.interface_name(i, interface)),
        );
        let shown = self.requirement_text(r)?;
        if let Some(m) = near
            && self.kind(r) != Kind::Assoc
        {
            seen.used.insert(m);
            let mut d = self.compare(cx, ty, proof, m, r)?;
            if self.kind(m) == Kind::Func
                && self.marked_level(r) != Level::None
                && self.level(m)? == Level::None
            {
                d = d.note(
                    self.syms[m].span,
                    "it also needs '[Differentiable]', because the interface promises a derivative",
                );
            }
            self.diags
                .push(d.note(at, text!("'{i}' asks for '{shown}'")));
            return Ok(());
        }
        let member = match self.kind(r) {
            Kind::Ctor => Text::from("a constructor"),
            Kind::Subscript => Text::from("a subscript"),
            _ => text!("'{}'", self.name(name)),
        };
        let mut d = Diag::error(
            38100,
            self.syms[base].span,
            text!("'{i}' asks for {member}, which '{t}' does not have"),
        )
        .token(self.base_token(base));
        // The type may never name the interface that asks, only another one that builds on it.
        if let Term::Proj { req, .. } = self.terms.get(proof)
            && self.kind(req) == Kind::Base
            && !self.comes_with_compiler(req)
        {
            let what = text!("whatever conforms here also has to conform to '{i}'");
            d = d.label(self.base_token(req), what);
        }
        self.diags.push(d.note(at, text!("add '{shown}'")));
        Ok(())
    }
    fn interface_name(&self, term: TermId, interface: Sym) -> Text {
        match self.terms.get(term) {
            Term::Ref { sym, .. } if sym == interface => self.show(term),
            _ => text!("{}", self.sym_name(interface)),
        }
    }
    /// A requirement as somebody would write it.
    fn requirement_text(&mut self, r: Sym) -> Res<Text> {
        let name = text!("{}", self.sym_name(r));
        Ok(match self.kind(r) {
            Kind::Assoc => text!("typealias {name} = ..."),
            Kind::Global | Kind::Property => {
                let g = self.generics(r)?;
                let ty = match self.kind(r) {
                    Kind::Global => self.type_of(r)?,
                    _ => {
                        let sig = self.sig(r)?;
                        self.sig_table[sig].result
                    }
                };
                let ty = self.show_in(ty, Some(&self.generics_table[g]));
                match self.kind(r) {
                    Kind::Global => text!("static const {ty} {name}"),
                    _ => text!("property {ty} {name}"),
                }
            }
            _ if self.has(r, flag::STATIC) => {
                text!("static {}", self.signature(r, ListId::EMPTY)?)
            }
            _ => self.signature(r, ListId::EMPTY)?,
        })
    }
    /// Says in what a member differs from the requirement with its name.
    fn compare(&mut self, cx: GenericsId, ty: TermId, proof: TermId, m: Sym, r: Sym) -> Res<Diag> {
        let name = text!("{}", self.sym_name(m));
        let span = self.syms[m].span;
        let other = |what: Text| Diag::error(38105, span, what);
        if self.kind(m) == Kind::Global {
            return Ok(other(text!(
                "'{name}' does not have the type that is asked for"
            )));
        }
        let Some((_, interface)) = self.proven(cx, proof)? else {
            return Ok(other(text!("'{name}' is not what is asked for")));
        };
        let inside = self.inside(interface, ty, proof);
        let (g, h) = (self.generics(m)?, self.generics(r)?);
        let base = self.generics_table[cx].params.len() as u32;
        let own = self.generics_table[g].params.len() as u32 - base;
        let count =
            self.generics_table[h].params.len() as u32 - self.terms.list(inside).len() as u32;
        let mut wanted_args = List::from(self.terms.list(inside));
        wanted_args.extend((0..count).map(|i| self.terms.param(base + i)));
        let wanted_args = self.terms.add_list(&wanted_args);
        let has_id = self.sig(m)?;
        let mut has = self.sig_table[has_id].clone();
        let mut cx = cx;
        if own + count > 0 {
            cx = self.around_requirement(cx, r, wanted_args, count as usize)?;
            let outer = self.terms.identity(base);
            has = match self.args_from(cx, m, outer)? {
                Ok(args) => self.fill_sig(has_id, args)?,
                Err(why) => return Ok(other(text!("'{name}' {why}"))),
            };
        }
        let wanted_id = self.sig(r)?;
        let wanted = self.fill_sig(wanted_id, wanted_args)?;
        let show = |w: &World, t: TermId| w.show_in(t, Some(&w.generics_table[cx]));
        let (has_params, wanted_params) = (
            self.spread_params(&has.params),
            self.spread_params(&wanted.params),
        );
        if has_params.len() != wanted_params.len() {
            let n = wanted_params.len();
            return Ok(other(text!("'{name}' has to take {n} parameters")));
        }
        match (has.this, wanted.this) {
            (Some(_), None) => return Ok(other(text!("'{name}' has to be 'static'"))),
            (None, Some(_)) => return Ok(other(text!("'{name}' must not be 'static'"))),
            (Some(a), Some(b)) if a.writes() && !b.writes() => {
                return Ok(other(text!(
                    "'{name}' is '[mutating]', but the interface promises that it changes nothing"
                )));
            }
            _ => {}
        }
        for (p, q) in has_params.iter().zip(wanted_params.iter()) {
            let param = text!("{}", self.name(p.name));
            if !self.equal(cx, p.ty, q.ty)? {
                let (a, b) = (show(self, p.ty), show(self, q.ty));
                return Ok(other(text!(
                    "the parameter '{param}' of '{name}' has the type '{a}' instead of '{b}'"
                )));
            }
            if !self.directions_fit(m, p, r, q) {
                let (a, b) = (self.direction(m, p), self.direction(r, q));
                return Ok(Diag::error(
                    38108,
                    p.span,
                    text!("the parameter '{param}' of '{name}' is '{a}' instead of '{b}'"),
                ));
            }
        }
        let mut pairs = has.params.iter().zip(wanted.params.iter());
        if let Some((p, _)) = pairs.find(|(p, q)| p.is_shared && !q.is_shared) {
            let param = text!("{}", self.name(p.name));
            return Ok(other(text!(
                "the parameter '{param}' of '{name}' refers to 'groupshared' memory, but the interface allows any"
            )));
        }
        if has.throws != TermId::VOID && !self.equal(cx, has.throws, wanted.throws)? {
            let (a, b) = (show(self, has.throws), show(self, wanted.throws));
            return Ok(other(match wanted.throws {
                TermId::VOID => {
                    text!("'{name}' throws '{a}', but the interface promises that it does not")
                }
                _ => text!("'{name}' throws '{a}' instead of '{b}'"),
            }));
        }
        let (a, b) = (show(self, has.result), show(self, wanted.result));
        Ok(Diag::error(
            38106,
            span,
            text!("'{name}' returns '{a}' instead of '{b}'"),
        ))
    }
}
