//! Says why a type does not have what an interface asks for.
//!
//! Every member with the right name could be the answer, wherever it stands: in the type, in an extension or in the base.
//! When only one can be meant, the message points at it and says what to change there, and else at the interface in the list of bases.

use crate::Level;
use crate::call::LISTED;
use crate::check::Fx;
use crate::stmt::{Forwarded, Unfit};
use crate::world::*;
use slag_base::{Diag, List, Set, Span, Text, text};
use slag_ir::{ListId, Pass, Sym, Term, TermId};

/// A requirement that a type has to fulfil.
#[derive(Clone, Copy)]
pub(crate) struct Duty {
    /// The declaration that claims to conform.
    pub owner: Sym,
    /// The base in its list that leads to the interface.
    pub base: Sym,
    /// The proof that the type conforms to the interface.
    pub proof: TermId,
    pub interface: Sym,
    pub requirement: Sym,
}

/// A requirement as this type sees it.
struct Wanted {
    /// The parameters of the type, and behind them those of the requirement.
    cx: GenericsId,
    args: ListId,
    /// The name of the interface.
    by: Text,
    requirement: Sym,
}

impl World {
    /// Reports that nothing fulfils a requirement. `answer` is what a member that was made for it finds in the type.
    pub(crate) fn report_missing(
        &mut self,
        duty: Duty,
        answer: Option<Forwarded>,
        used: &mut Set<Sym>,
    ) -> Res<()> {
        let r = duty.requirement;
        let cx = self.generics(duty.owner)?;
        let Some((ty, interface)) = self.proven(cx, duty.proof)? else {
            return Ok(());
        };
        let near = self.members_like(cx, ty, duty)?;
        // The compiler writes what is missing for a derivative, if it can.
        if near.is_empty() && duty.interface == self.known.differentiable {
            return self.report_underivable(duty, cx, ty);
        }
        for &(m, _) in &near {
            used.insert(m);
        }
        for &(m, _) in &near {
            // Nobody knows whether it would fit, and what is wrong with it has been reported.
            if self.is_reported(m)? {
                return Ok(());
            }
        }
        let by = match self.terms.get(interface) {
            Term::Ref { sym, .. } if sym == duty.interface => self.show_there(cx, interface),
            _ => Text::from(self.sym_name(duty.interface)),
        };
        let wanted = self.wanted(cx, ty, duty, interface, by)?;
        let shown = self.requirement_text(r)?;
        let (i, t) = (&wanted.by, self.show_there(cx, ty));
        let asks = text!("'{i}' asks for '{shown}'");
        let used_one = answer.and_then(|a| a.member);
        let why = answer.and_then(|a| a.unfit);
        // Among functions, the types of the arguments tell which one is meant.
        let chosen = used_one.filter(|_| matches!(self.kind(r), Kind::Func | Kind::Ctor));
        let single = match near[..] {
            [m] => Some(m),
            _ => None,
        };
        // Arrays, vectors and pointers have elements without a declaration, or with one that nobody can see.
        let is_built_in = self.kind(r) == Kind::Subscript
            && near.iter().all(|&(m, _)| self.comes_with_compiler(m));
        let d = match (chosen.or(single), why) {
            (_, Some((by, why))) if is_built_in && !matches!(why, Unfit::Unusable) => {
                let what = self.explain_use(&text!("an element of '{t}'"), by, why, i)?;
                self.missing(duty, i, what)
            }
            (Some((m, args)), _) => {
                let name = self.name_of_member(m, &t);
                let d = self.explain_member(&wanted, m, args, &name, why)?;
                let d = d.unwrap_or_else(|| {
                    let what = text!("{name} cannot be used in the way that '{i}' asks for");
                    Diag::error(38105, self.syms[m].span, what).token(self.place_of(m))
                });
                let lacks_derivative = self.kind(m) == Kind::Func
                    && self.level(m)? == Level::None
                    && self.marked_level(r) != Level::None;
                match self.comes_with_compiler(m) {
                    // That is no place that a user could change.
                    true => self.missing(duty, i, d.message),
                    false if lacks_derivative => d.note(
                        self.syms[m].span,
                        "it also needs '[Differentiable]', because the interface promises a derivative",
                    ),
                    false => d,
                }
            }
            _ if near.is_empty() => {
                let what = match self.kind(r) {
                    Kind::Ctor => Text::from("a constructor"),
                    Kind::Subscript => Text::from("a subscript"),
                    _ => text!("'{}'", self.sym_name(r)),
                };
                let what = text!("'{i}' asks for {what}, which '{t}' does not have");
                let d = self.missing(duty, i, what);
                self.diags
                    .push(d.note(self.place_of(r), text!("add '{shown}'")));
                return Ok(());
            }
            _ => {
                let what = match self.kind(r) {
                    Kind::Ctor => Text::from("constructor"),
                    Kind::Subscript => Text::from("subscript"),
                    _ => text!("'{}'", self.sym_name(r)),
                };
                let what = text!("no {what} of '{t}' is what '{i}' asks for");
                let mut d = self.missing(duty, i, what);
                for &(m, args) in near.iter().take(LISTED) {
                    let name = self.name_of_member(m, &t);
                    let is_used = used_one.is_none_or(|(s, _)| s == m);
                    let why = why.filter(|_| is_used);
                    let what = match self.explain_member(&wanted, m, args, &name, why)? {
                        Some(d) => d.message,
                        None if is_used => text!("{name} cannot be used in this way"),
                        None => text!("{name} fits the arguments less well"),
                    };
                    let at = match self.comes_with_compiler(m) {
                        true => Span::NONE,
                        false => self.place_of(m),
                    };
                    d = d.note(at, what);
                }
                if near.len() > LISTED {
                    let left = near.len() - LISTED;
                    d = d.note(Span::NONE, text!("and {left} more do not fit"));
                }
                d
            }
        };
        self.diags.push(d.note(self.place_of(r), asks));
        Ok(())
    }
    /// Says why the compiler cannot make the derivative of a type.
    fn report_underivable(&mut self, duty: Duty, cx: GenericsId, ty: TermId) -> Res<()> {
        // All parts are missing for the same reason, so only the first one is reported.
        for &r in List::from(self.children_of(duty.interface)).iter() {
            if r == duty.requirement {
                break;
            }
            let other = Duty {
                requirement: r,
                ..duty
            };
            if self.members_like(cx, ty, other)?.is_empty() {
                return Ok(());
            }
        }
        let name = self.show_there(cx, ty);
        let d = match self.head(ty) {
            Some((s, _)) if self.kind(s) == Kind::Class => {
                let what =
                    text!("the derivative of the class '{name}' cannot be made from its variables");
                Diag::error(41046, self.syms[duty.owner].span, what).help(
                    "write 'Differential', 'dzero' and 'dadd' in the class, or make it a struct",
                )
            }
            Some((s, _)) if let Some(base) = self.struct_base(s)? => {
                let t = self.type_of(base)?;
                let base = self.show_for(base, t);
                let what = text!(
                    "the derivative of '{name}' has no room for what it inherits from '{base}'"
                );
                Diag::error(41031, self.syms[s].span, what)
                    .help(text!("make a field of type '{base}' instead"))
            }
            _ => return Ok(()),
        };
        self.diags.push(d);
        Ok(())
    }
    /// An error at the interface in the list of bases. `i` is the name of the one that asks.
    fn missing(&self, duty: Duty, i: &str, what: Text) -> Diag {
        let d =
            Diag::error(38100, self.syms[duty.base].span, what).token(self.base_token(duty.base));
        // The type may never name the interface that asks, only another one that builds on it.
        match self.terms.get(duty.proof) {
            Term::Proj { req, .. }
                if self.kind(req) == Kind::Base && !self.comes_with_compiler(req) =>
            {
                let what = text!("whatever conforms here also has to conform to '{i}'");
                d.label(self.base_token(req), what)
            }
            _ => d,
        }
    }
    /// How a message calls a member of the type `t`. What comes with slag cannot be shown, so its name has to say where it belongs.
    fn name_of_member(&self, m: Sym, t: &str) -> Text {
        if !self.comes_with_compiler(m) {
            return self.called(m);
        }
        match self.kind(m) {
            Kind::Ctor => text!("a constructor of '{t}'"),
            Kind::Subscript => text!("a subscript of '{t}'"),
            _ => text!("'{}' of '{t}'", self.sym_name(m)),
        }
    }
    /// The members of a type that have the name of a requirement, with the arguments for what stands around them.
    fn members_like(&mut self, cx: GenericsId, ty: TermId, duty: Duty) -> Res<List<(Sym, ListId)>> {
        let r = self.syms[duty.requirement];
        let mut near: List<(Sym, ListId)> = List::new();
        for f in self.places(cx, ty, duty.owner, duty.proof)? {
            // A constructor of the base makes only a part of the value.
            if r.kind == Kind::Ctor && f.up > 0 {
                continue;
            }
            for &s in self.named_in(f.scope, r.name) {
                if !near.iter().any(|&(m, _)| m == s) {
                    near.push((s, f.args));
                }
            }
        }
        Ok(near)
    }
    /// Whether a mistake in the declaration of a member keeps everybody from saying whether it fits.
    fn is_reported(&mut self, s: Sym) -> Res<bool> {
        let kind = self.kind(s);
        if kind == Kind::Subscript && !self.has(s, flag::LIBRARY) && self.has_wrong_index(s) {
            return Ok(true);
        }
        if kind.is_variable() || kind == Kind::Alias {
            let t = self.type_of(s)?;
            return Ok(self.terms.has_error(t));
        }
        if !kind.is_overloadable() && kind != Kind::Property {
            return Ok(false);
        }
        let sig = self.sig(s)?;
        let sig = &self.sig_table[sig];
        let mut types = sig
            .params
            .iter()
            .map(|p| p.ty)
            .chain([sig.result, sig.throws]);
        Ok(types.any(|t| self.terms.has_error(t)))
    }
    fn wanted(
        &mut self,
        cx: GenericsId,
        ty: TermId,
        duty: Duty,
        interface: TermId,
        by: Text,
    ) -> Res<Wanted> {
        let r = duty.requirement;
        let inside = self.inside(interface, ty, duty.proof);
        let (base, given) = (
            self.generics_table[cx].params.len(),
            self.terms.list(inside).len(),
        );
        let g = self.generics(r)?;
        let own = self.generics_table[g].params.len().saturating_sub(given);
        let mut args = List::from(self.terms.list(inside));
        args.extend((base..base + own).map(|i| self.terms.param(i as u32)));
        let args = self.terms.add_list(&args);
        Ok(Wanted {
            cx: self.around_requirement(cx, r, args, own)?,
            args,
            by,
            requirement: r,
        })
    }
    /// A requirement as somebody would write it.
    fn requirement_text(&mut self, r: Sym) -> Res<Text> {
        let name = text!("{}", self.sym_name(r));
        let written = match self.kind(r) {
            Kind::Assoc => return Ok(text!("typealias {name} = ...")),
            Kind::Global | Kind::Property => {
                let g = self.generics(r)?;
                let ty = match self.kind(r) {
                    Kind::Global => self.type_of(r)?,
                    _ => {
                        let sig = self.sig(r)?;
                        self.sig_table[sig].result
                    }
                };
                let ty = self.show_there(g, ty);
                match self.kind(r) {
                    Kind::Global => return Ok(text!("static const {ty} {name}")),
                    _ => text!("property {ty} {name}"),
                }
            }
            kind => {
                let written = self.signature(r, ListId::EMPTY)?;
                // These have a word where others have a name.
                let word = match kind {
                    Kind::Ctor => "__init",
                    Kind::Subscript => "__subscript",
                    _ => "",
                };
                let start = written.find(['<', '(']).filter(|_| !word.is_empty());
                let rest = &written[start.unwrap_or(0)..];
                match self.has(r, flag::STATIC) {
                    true => text!("static {word}{rest}"),
                    false => text!("{word}{rest}"),
                }
            }
        };
        let mut accessors = Text::new();
        for a in self.accessors(r) {
            // Only a word that says something else than usual tells the reader anything.
            let is_mutating = self.changes_this(a);
            accessors.push_str(match (self.kind(a), is_mutating) {
                (Kind::Get, false) => "get; ",
                (Kind::Get, true) => "[mutating] get; ",
                (Kind::Set, true) => "set; ",
                (Kind::Set, false) if self.this_pass(a).is_some() => "[nonmutating] set; ",
                (Kind::Set, false) => "set; ",
                (_, true) => "[mutating] ref; ",
                _ => "ref; ",
            });
        }
        Ok(match accessors.is_empty() {
            true => written,
            false => text!("{written} {{ {accessors}}}"),
        })
    }
    /// Says in what a member differs from the requirement with its name, if that can be seen.
    ///
    /// `args` are the arguments for what stands around the member, `name` is how the message calls it, and `why` is what keeps the member that was made for the requirement from using this one.
    fn explain_member(
        &mut self,
        wanted: &Wanted,
        m: Sym,
        args: ListId,
        name: &str,
        why: Option<(Sym, Unfit)>,
    ) -> Res<Option<Diag>> {
        let (i, r) = (&wanted.by, wanted.requirement);
        let (span, token) = (self.syms[m].span, self.place_of(m));
        let other = |what: Text| Diag::error(38105, span, what).token(token);
        let (has, asked) = (self.kind(m), self.kind(r));
        let is_alike = match asked {
            Kind::Assoc => has.is_type(),
            Kind::Global => has.is_variable(),
            Kind::Property => has == asked || has.is_variable(),
            _ => has == asked,
        };
        if !is_alike {
            let (has, asked) = (self.sort_of_member(m), self.sort_of_member(r));
            let what = text!("{name} is {has}, but '{i}' asks for {asked}");
            return Ok(Some(other(what)));
        }
        if asked == Kind::Global {
            return Ok(Some(other(match self.is_static_const(m) {
                false => text!("{name} has to be 'static const', as '{i}' asks for"),
                true => {
                    let (a, b) = (self.type_of(m)?, self.type_of(r)?);
                    let (a, b) = (self.fill(a, args)?, self.fill(b, wanted.args)?);
                    let (a, b) = (self.show_there(wanted.cx, a), self.show_there(wanted.cx, b));
                    text!("{name} has the type '{a}' instead of '{b}'")
                }
            })));
        }
        let is_function = matches!(asked, Kind::Func | Kind::Ctor);
        // Of a generic function or a subscript, upstream only says that it differs.
        let of_result = match asked == Kind::Func && !self.has(r, flag::HAS_GENERICS) {
            true => 38106,
            false => 38105,
        };
        Ok(Some(match why {
            Some((by, Unfit::Type(has))) if is_function => {
                let sig = self.sig(by)?;
                let (g, asked) = (self.generics(by)?, self.sig_table[sig].result);
                let a = self.show_there(g, has);
                let b = if self.terms.has_error(asked) {
                    // Nobody knows the type here, so the interface has to say it.
                    let (g, sig) = (self.generics(r)?, self.sig(r)?);
                    self.show_there(g, self.sig_table[sig].result)
                } else {
                    self.show_there(g, asked)
                };
                let what = text!("{name} returns '{a}' instead of '{b}'");
                Diag::error(of_result, span, what).token(token)
            }
            Some((_, Unfit::Passing)) => match self.other_direction(wanted, m, name)? {
                Some(d) => d,
                None => other(text!(
                    "{name} takes its parameters in another way than '{i}' says"
                )),
            },
            Some((_, Unfit::Lacks(kind))) => {
                let word = match kind {
                    Kind::Get => "get",
                    Kind::Set => "set",
                    _ => "ref",
                };
                other(text!("{name} has no '{word}', which '{i}' asks for"))
                    .help(text!("add '{word} {{ ... }}' to {name}"))
            }
            Some((_, Unfit::Fixed)) if self.is_constant(m) || self.has(m, flag::CONST) => {
                other(text!("{name} is constant, but '{i}' asks for a 'set'"))
            }
            Some((by, why)) if !matches!(why, Unfit::Unusable) => {
                let is_element = asked == Kind::Subscript && matches!(why, Unfit::Type(_));
                let what = match is_element {
                    true => text!("the result of {name}"),
                    false => Text::from(name),
                };
                other(self.explain_use(&what, by, why, i)?)
            }
            _ => {
                let mut why = match asked {
                    Kind::Property => List::new(),
                    _ => self.other_signature(wanted, m, args, name)?,
                }
                .into_iter();
                let Some((is_result, what)) = why.next() else {
                    // What a requirement only reads cannot be handed on to a function that may change it.
                    return match is_function {
                        true => self.other_direction(wanted, m, name),
                        false => Ok(None),
                    };
                };
                let number = if is_result { of_result } else { 38105 };
                let d = Diag::error(number, span, what).token(token);
                why.fold(d, |d, (_, what)| d.note(token, what))
            }
        }))
    }
    /// Why the use of something that has a value does not do what an accessor of a requirement says.
    fn explain_use(&mut self, what: &str, by: Sym, why: Unfit, i: &str) -> Res<Text> {
        let Unfit::Type(has) = why else {
            return Ok(match self.kind(by) {
                Kind::Get => text!("{what} cannot be read, but '{i}' asks for a 'get'"),
                Kind::RefGet => text!(
                    "writing to {what} changes the value that it belongs to, but '{i}' asks for a 'ref' without '[mutating]'"
                ),
                _ => text!(
                    "setting {what} changes the value that it belongs to, but '{i}' asks for a '[nonmutating] set'"
                ),
            });
        };
        let sig = self.sig(by)?;
        let sig = &self.sig_table[sig];
        // What a `set` stores is its last parameter.
        let asked = match self.kind(by) {
            Kind::Set => sig.params.last().map_or(TermId::ERROR, |p| p.ty),
            _ => sig.result,
        };
        let g = self.generics(by)?;
        let (a, b) = (self.show_there(g, has), self.show_there(g, asked));
        Ok(match self.kind(by) {
            Kind::Set => text!("{what} has the type '{a}', to which '{b}' does not convert"),
            Kind::RefGet => text!("{what} has the type '{a}', but a 'ref' needs exactly '{b}'"),
            _ => text!("{what} has the type '{a}', which does not convert to '{b}'"),
        })
    }
    /// What a member is, for a sentence that says that something else is needed.
    fn sort_of_member(&self, s: Sym) -> &'static str {
        let is_required = self.kind(self.syms[s].parent) == Kind::Interface;
        match self.kind(s) {
            Kind::Func => "a method",
            Kind::Ctor => "a constructor",
            Kind::Subscript => "a subscript",
            Kind::Property => "a property",
            Kind::Field | Kind::Bits => "a field",
            Kind::Case => "a case of an enum",
            Kind::Global if is_required || self.is_constant(s) => "a constant",
            Kind::Global => "a static variable",
            _ => "a type",
        }
    }
    /// Points at the first parameter that a function takes in another way than the requirement says.
    fn other_direction(&mut self, wanted: &Wanted, m: Sym, name: &str) -> Res<Option<Diag>> {
        let r = wanted.requirement;
        let (has, asked) = (self.sig(m)?, self.sig(r)?);
        let (has, asked) = (&self.sig_table[has], &self.sig_table[asked]);
        // A method can take the first argument of a static requirement as its `this`.
        let first = usize::from(has.this.is_some() && asked.this.is_none());
        let pairs = has.params.iter().zip(asked.params.iter().skip(first));
        let mut pairs = pairs.filter(|(p, q)| !self.directions_fit(m, p, r, q));
        // Two words for the same way only count when nothing else is wrong.
        let Some((p, q)) = pairs
            .clone()
            .find(|(p, q)| p.pass != q.pass)
            .or(pairs.next())
        else {
            return Ok(None);
        };
        let (a, b) = (self.passing_words(m, p), self.passing_words(r, q));
        let param = self.name(p.name);
        let what = text!("the parameter '{param}' of {name} is '{a}' instead of '{b}'");
        Ok(Some(Diag::error(38108, p.span, what)))
    }
    /// What keeps a function from being called with what a requirement passes, as far as that can be seen in its declaration.
    ///
    /// The most important reason comes first. Each one says whether it is about the result.
    fn other_signature(
        &mut self,
        wanted: &Wanted,
        m: Sym,
        args: ListId,
        name: &str,
    ) -> Res<List<(bool, Text)>> {
        let (i, r, cx) = (&wanted.by, wanted.requirement, wanted.cx);
        let only = |what: Text| Ok(List::from([(false, what)]));
        let args = match self.args_from(cx, m, args)? {
            Ok(args) => args,
            Err(why) if self.has(m, flag::HAS_GENERICS) || self.has(r, flag::HAS_GENERICS) => {
                return only(text!("{name} {why}"));
            }
            Err(_) => return Ok(List::new()),
        };
        let (has, asked) = (self.sig(m)?, self.sig(r)?);
        let (has, asked) = (
            self.fill_sig(has, args)?,
            self.fill_sig(asked, wanted.args)?,
        );
        if has.this.is_some() && asked.this.is_none() {
            return only(text!("{name} has to be 'static', as '{i}' asks for"));
        }
        let (own, others) = (
            self.spread_params(&has.params),
            self.spread_params(&asked.params),
        );
        if own.len() != others.len() {
            let (n, s) = (others.len(), if others.len() == 1 { "" } else { "s" });
            return only(text!(
                "{name} has to take {n} parameter{s}, as '{i}' asks for"
            ));
        }
        // Nothing is made for a subscript without a value, so it has to have the same types itself.
        let is_exact = self.kind(m) == Kind::Subscript && asked.this.is_none();
        let mut out = List::new();
        let writes = |s: &Sig| s.this.is_some_and(Pass::writes);
        if writes(&has) && !writes(&asked) {
            let what = text!("{name} is '[mutating]', but '{i}' promises that it changes nothing");
            out.push((false, what));
        }
        let fits = match is_exact {
            true => self.equal(cx, has.result, asked.result)?,
            false => {
                let mut fx = Fx::for_types(self, cx);
                fx.conversion_cost(has.result, asked.result, true)?
                    .is_some()
            }
        };
        if !fits {
            let (a, b) = (
                self.show_there(cx, has.result),
                self.show_there(cx, asked.result),
            );
            out.push((true, text!("{name} returns '{a}' instead of '{b}'")));
        }
        for (p, q) in own.iter().zip(others.iter()) {
            let fits = match p.pass {
                Pass::In if !is_exact => {
                    let mut fx = Fx::for_types(self, cx);
                    fx.conversion_cost(q.ty, p.ty, true)?.is_some()
                }
                _ => self.equal(cx, p.ty, q.ty)?,
            };
            let param = self.name(p.name);
            if !fits {
                let (a, b) = (self.show_there(cx, p.ty), self.show_there(cx, q.ty));
                let what =
                    text!("the parameter '{param}' of {name} has the type '{a}' instead of '{b}'");
                out.push((false, what));
            } else if p.is_shared && !q.is_shared {
                let what = text!(
                    "the parameter '{param}' of {name} refers to 'groupshared' memory, but '{i}' allows any"
                );
                out.push((false, what));
            }
        }
        if has.throws != TermId::VOID && !self.equal(cx, has.throws, asked.throws)? {
            let a = self.show_there(cx, has.throws);
            let what = match asked.throws {
                TermId::VOID => text!("{name} throws '{a}', but '{i}' promises that it does not"),
                b => text!(
                    "{name} throws '{a}' instead of '{}'",
                    self.show_there(cx, b)
                ),
            };
            out.push((false, what));
        }
        Ok(out)
    }
}
