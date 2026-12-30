//! What names mean when the modules of a program are put together.
//!
//! `extern` leaves something to another module, `export` gives it, and `struct A : I = B;` says which type stands behind a name.
//! The checker reads one module after the other. There such a name stays what it is: a type of which only the interfaces are known, or a number without a value.
//! Only the finished program knows all modules. [`World::in_program`] answers questions as it sees them, and then [`World::norm`] puts what a name means in its place.

use crate::agreed::Agreed;
use crate::custom::Custom;
use crate::knowledge::Knowledge;
use crate::storage::Storage;
use crate::world::*;
use core::cmp::Reverse;
use slag_base::{Code, Diag, List, Map, Name, Severity, Text, bytes_in, list, text};
use slag_ir::{Calc, ListId, Sym, Term, TermId};

/// Several modules export the same name.
const UNUSED: Code = Code::own(200);

/// What is known about one program. What is known about single declarations holds for every program, so the [`World`] keeps it.
#[derive(Clone, Default)]
pub struct Links {
    /// The modules that the request names.
    main: List<ModuleId>,
    /// The declarations with `extern` or `export` by their names, each list in the order in which its members are asked for a meaning.
    shared: Map<Text, List<Sym>>,
    /// What a declaration means, with its own parameters.
    pub(crate) meanings: Map<Sym, Fact<TermId>>,
    /// Exports that stand back behind others, and have been reported.
    unused: List<Sym>,
    /// Which claims count. `None` where no two of them say the same.
    pub agreed: Option<Agreed>,

    // The answers about types that the world has in fields with the same names. While one view is in use, the answers of the other one are here.
    nesting: Map<TermId, Option<usize>>,
    storages: Map<TermId, Storage>,
    facets: Map<(GenericsId, TermId), Facets>,
    open_facets: List<OpenFacets>,
    norms: Map<TermId, Fact<TermId>>,
    knowledge: Map<GenericsId, Knowledge>,
}

impl Links {
    pub fn bytes(&self) -> usize {
        let Links {
            main,
            shared,
            meanings,
            unused,
            agreed,
            nesting,
            storages,
            facets,
            open_facets,
            norms,
            knowledge,
        } = self;
        let names: usize = shared.keys().map(Text::bytes).sum();
        let tables = [
            main.bytes(),
            shared.bytes() + names + bytes_in(shared.values()),
            meanings.bytes(),
            unused.bytes(),
            agreed.as_ref().map_or(0, Agreed::bytes),
            nesting.bytes(),
            storages.bytes(),
            facets.bytes()
                + facets
                    .values()
                    .map(|f| f.list.bytes(List::bytes))
                    .sum::<usize>(),
            open_facets.bytes() + open_facets.iter().map(OpenFacets::bytes).sum::<usize>(),
            norms.bytes(),
            knowledge.bytes() + knowledge.values().map(Knowledge::bytes).sum::<usize>(),
        ];
        tables.into_iter().sum()
    }
}

impl World {
    /// Collects what the modules of a program leave to each other. `main` has those that the request names, and `all` also what they import.
    ///
    /// Several modules may export the same name. A module of the request goes before one that is only imported, and a later one before an earlier one.
    /// Several modules may also give a default. The first one counts for all of them, or a type with an `extern` length would not be the same everywhere.
    pub fn links_of(&mut self, main: &[ModuleId], all: &[ModuleId]) -> Links {
        let mut links = Links {
            main: List::from(main),
            ..Links::default()
        };
        if !self.terms.has_late() {
            return links;
        }
        for (s, d) in self.syms.iter() {
            // A derivative has the words of its function, but only the function belongs to other modules.
            let is_shared =
                d.flags & (flag::EXTERN | flag::EXPORT) != 0 && d.flags & flag::MADE == 0;
            if !is_shared || !all.contains(&self.units[d.unit].module) {
                continue;
            }
            if let Some(name) = self.shared_name(s) {
                links.shared.get_or_insert_with(name, List::new).push(s);
            }
        }
        let place = |s: Sym| {
            let m = self.module_of(s);
            let at = all.iter().position(|&x| x == m).unwrap_or(all.len());
            (!main.contains(&m), at)
        };
        for i in 0..links.shared.len() {
            links.shared.value_at_mut(i).sort_by_key(|&s| {
                let (is_imported, at) = place(s);
                match self.has(s, flag::EXPORT) {
                    true => (false, is_imported, Reverse(at), 0, s),
                    false => (true, is_imported, Reverse(0), at, s),
                }
            });
        }
        links
    }
    /// The modules of a program: those that the request names, then level by level what they import.
    pub fn modules_behind(&self, main: &[ModuleId]) -> List<ModuleId> {
        let mut out = List::from(main);
        let mut i = 0;
        while i < out.len() {
            for &m in &self.modules[out[i]].imports {
                if !out.contains(&m) {
                    out.push(m);
                }
            }
            i += 1;
        }
        out
    }
    /// Gives every module its place in the program. It decides when two of them say how a type conforms to an interface.
    pub fn place_modules(&mut self, main: &[ModuleId]) {
        for (at, m) in self.modules_behind(main).iter().enumerate() {
            self.modules[*m].turn = Turn {
                is_imported: !main.contains(m),
                at: at as u32,
            };
        }
    }
    /// Runs a calculation about a whole program, like [`World::run`]. Without a name that waits for the program or claims to agree on, there is nothing to put together.
    pub fn in_program<T>(
        &mut self,
        links: &mut Links,
        f: impl FnMut(&mut World) -> Res<T>,
    ) -> Res<T> {
        if !self.terms.has_late() && links.agreed.is_none() {
            return self.run(f);
        }
        core::mem::swap(&mut self.links, links);
        // Questions that have to be answered first can be about the program too, so none of them may be left for later.
        let r = self.seen_as(true, |w| w.run(f));
        core::mem::swap(&mut self.links, links);
        r
    }
    /// Answers questions as the finished program sees them, or as each module sees them by itself.
    pub(crate) fn seen_as<T>(
        &mut self,
        is_linked: bool,
        f: impl FnOnce(&mut World) -> Res<T>,
    ) -> Res<T> {
        if self.is_linked == is_linked {
            return f(self);
        }
        self.change_view(is_linked);
        let r = f(self);
        self.change_view(!is_linked);
        r
    }
    fn change_view(&mut self, is_linked: bool) {
        use core::mem::swap;
        let other = &mut self.links;
        swap(&mut self.nesting, &mut other.nesting);
        swap(&mut self.storages, &mut other.storages);
        swap(&mut self.facets, &mut other.facets);
        swap(&mut self.open_facets, &mut other.open_facets);
        swap(&mut self.norms, &mut other.norms);
        swap(&mut self.knowledge, &mut other.knowledge);
        self.end_drafts();
        self.is_linked = is_linked;
    }
    /// Whether something in a term is not known yet. What had to wait for the program is known when questions are about it.
    pub(crate) fn is_open(&self, t: TermId) -> bool {
        match self.is_linked {
            true => self.terms.has_params(t) || self.terms.has_opened(t),
            false => self.terms.is_open(t),
        }
    }

    /// Whether only the finished program says what a declaration means.
    pub(crate) fn waits_for_program(&self, s: Sym) -> bool {
        let d = &self.syms[s];
        if d.flags & (flag::LIBRARY | flag::MADE) != 0 {
            return false;
        }
        if self.terms.is_decided_later(d.parent) {
            return true;
        }
        match d.kind {
            Kind::Struct if self.decl(s).ty.is_some() => true,
            Kind::Struct | Kind::Func | Kind::Global => {
                self.has(s, flag::EXTERN) && self.shared_name(s).is_some()
            }
            _ => false,
        }
    }
    /// Whether a struct has no members here, because another type stands behind it.
    pub(crate) fn hides_type(&self, s: Sym) -> bool {
        self.kind(s) == Kind::Struct
            && self.terms.is_decided_later(s)
            && self.decl(s).body.is_none()
    }
    /// The name by which modules find a declaration in each other. `None` for what belongs to a function or an extension.
    fn shared_name(&self, s: Sym) -> Option<Text> {
        let mut name = Text::from(self.sym_name(s));
        let mut around = self.syms[s].parent;
        while self.kind(around) != Kind::Module {
            if !matches!(self.kind(around), Kind::Namespace | Kind::Struct) {
                return None;
            }
            name = text!("{}.{name}", self.sym_name(around));
            around = self.syms[around].parent;
        }
        Some(name)
    }

    /// What a term says that names something which waits for the program. The arguments are complete.
    pub(crate) fn meant(&mut self, sym: Sym, args: ListId) -> Res<TermId> {
        let t = self.meaning(sym)?;
        // Something that stands for itself is finished. Asking about it again would not end.
        if matches!(self.terms.get(t), Term::Ref { sym: s, .. } if s == sym) {
            return Ok(self.terms.add(Term::Ref { sym, args }));
        }
        let t = self.fill(t, args)?;
        // A struct can stand for its own generic parameter, so only the arguments say that it stands for a class.
        if self.kind(sym) == Kind::Struct && self.is_class(t) {
            self.refuse_stand_in(self.syms[sym].span, t);
            return Ok(TermId::ERROR);
        }
        Ok(t)
    }
    /// What a declaration means in the program, with its own parameters.
    pub(crate) fn meaning(&mut self, s: Sym) -> Res<TermId> {
        self.once(
            |w| &mut w.links.meanings,
            Ask::Meaning(s),
            |_| TermId::ERROR,
            |w| w.find_meaning(s),
        )
    }
    fn find_meaning(&mut self, s: Sym) -> Res<TermId> {
        let parent = self.syms[s].parent;
        let found = if self.kind(s) == Kind::Base {
            return self.meant_proof(s, parent);
        } else if self.has(s, flag::MADE) {
            self.meant_answer(s, parent)?
        } else if self.terms.is_decided_later(parent) {
            self.meant_member(s, parent)?
        } else if self.has(s, flag::EXTERN) {
            self.supplier(s)?
        } else {
            self.self_ref(s)?
        };
        let Term::Ref { sym: by, args } = self.terms.get(found) else {
            return Ok(found);
        };
        let t = match self.kind(by) {
            Kind::Struct if self.decl(by).ty.is_some() => {
                let t = self.type_of(by)?;
                self.fill(t, args)?
            }
            Kind::Global if self.is_constant(by) => {
                let ty = self.type_of(s)?;
                if !self.is_countable(ty) {
                    return Ok(found);
                }
                let v = self.written_value(by)?;
                let Some(v) = v.filter(|&v| !self.terms.is_specialized(v)) else {
                    self.report_unknown(by);
                    return Ok(TermId::ERROR);
                };
                let v = self.fill(v, args)?;
                self.terms.calc(Calc::Cast, ty, &[v])
            }
            _ if by == s => return Ok(found),
            _ => found,
        };
        self.seen_as(true, |w| w.norm(t))
    }
    /// The proof that the type behind a struct conforms to an interface that the struct names.
    fn meant_proof(&mut self, base: Sym, owner: Sym) -> Res<TermId> {
        let ty = self.meaning(owner)?;
        let by = match self.terms.get(ty) {
            Term::Ref { sym, .. } if sym == owner => return self.self_ref(base),
            Term::Ref { sym, .. } => Some(sym),
            Term::Error => return Ok(TermId::ERROR),
            _ => None,
        };
        let interface = self.type_of(base)?;
        let cx = self.generics(owner)?;
        let proof = self.seen_as(true, |w| {
            let interface = w.norm(interface)?;
            w.find_proof(cx, ty, interface)
        })?;
        if let Some(proof) = proof {
            return Ok(match self.has_same_derivative(owner, ty)? {
                true => proof,
                false => TermId::ERROR,
            });
        }
        let name = text!("{}", self.sym_name(owner));
        let (ty, interface) = (self.show(ty), self.show(interface));
        let mut d = Diag::error(
            45001,
            self.syms[base].span,
            text!("the program supplies '{ty}' for '{name}', but '{ty}' does not conform to '{interface}'"),
        )
        .label(self.syms[owner].span, text!("'{name}' is declared here"));
        if let Some(by) = by.filter(|&s| !self.has(s, flag::LIBRARY)) {
            d = d.note(self.syms[by].span, text!("'{ty}' is declared here"));
        }
        self.diags.push(d);
        Ok(TermId::ERROR)
    }
    /// Whether the derivative of a struct has the type that the module around it knows. If not, this is reported.
    ///
    /// The module has written that type into its code, so that a type with other fields would be read in the wrong way.
    fn has_same_derivative(&mut self, owner: Sym, ty: TermId) -> Res<bool> {
        if self.hides_type(owner) {
            return Ok(true);
        }
        let cx = self.generics(owner)?;
        let own = self.self_ref(owner)?;
        let Some((_, own)) = self.seen_as(false, |w| w.differential(cx, own))? else {
            return Ok(true);
        };
        let (own, other) = self.seen_as(true, |w| {
            let own = w.norm(own)?;
            Ok((own, w.differential(cx, ty)?))
        })?;
        let is_same = other.is_some_and(|(_, other)| self.same_type(own, other));
        if !is_same && !own.is_error() {
            self.report_other_answer(owner, self.attrs.differential);
        }
        Ok(is_same)
    }
    fn report_other_answer(&mut self, owner: Sym, name: Name) {
        let (at, owner) = (self.syms[owner].span, self.sym_name(owner));
        let name = self.name(name);
        let what = text!("'{name}' of '{owner}' with other fields or parameters in another module");
        self.diags.push(Diag::unsupported(
            at,
            what,
            "declare it with the same fields in both modules",
        ));
    }
    /// What the type that takes the place of a struct has for something that the compiler made for the struct, which is its derivative or a function for it.
    fn meant_answer(&mut self, s: Sym, owner: Sym) -> Res<TermId> {
        let ty = self.meaning(owner)?;
        match self.terms.get(ty) {
            Term::Error => return Ok(ty),
            Term::Ref { sym, .. } if sym == owner => return self.self_ref(s),
            _ => {}
        }
        let (cx, name) = (self.generics(owner)?, self.syms[s].name);
        let interface = self.known.differentiable;
        let requirement = self.named_in(interface, name).first().copied();
        let found = self.seen_as(true, |w| {
            let interface = w.self_ref(interface)?;
            let proof = w.find_proof(cx, ty, interface)?;
            let (Some(witness), Some(req)) = (proof, requirement) else {
                return Ok(None);
            };
            let args = ListId::EMPTY;
            let t = w.terms.add(Term::Proj { witness, req, args });
            let t = w.norm(t)?;
            let Term::Ref { sym, args } = w.terms.get(t) else {
                return Ok(None);
            };
            let fits = w.kind(s) != Kind::Struct || w.has_same_fields(s, sym, args)?;
            Ok(fits.then_some(t))
        })?;
        // A conformance in a generic extension has parameters of its own.
        if let Some(t) = found.filter(|_| self.generics.get(&s) == Some(&Some(cx))) {
            return Ok(t);
        }
        self.report_other_answer(owner, name);
        Ok(TermId::ERROR)
    }
    /// The member with the same name and parameters of the type that takes the place of a struct.
    fn meant_member(&mut self, s: Sym, owner: Sym) -> Res<TermId> {
        let outer = self.meaning(owner)?;
        if outer.is_error() {
            return Ok(outer);
        }
        let (kind, name) = (self.kind(s), self.syms[s].name);
        let mut near = None;
        if let Term::Ref { sym, args } = self.terms.get(outer) {
            if sym == owner && self.is_defined(s)? {
                return self.self_ref(s);
            }
            for m in List::from(self.children_of(sym)) {
                if m == s || self.kind(m) != kind || self.syms[m].name != name {
                    continue;
                }
                if let Some(args) = self.fitted(s, m, args)? {
                    self.check_given_by_member(s)?;
                    return Ok(self.terms.add(Term::Ref { sym: m, args }));
                }
                near = Some(m);
            }
        }
        self.report_unresolved(s, near);
        Ok(TermId::ERROR)
    }

    /// Reports a derivative that a member names whose body is in another type. Nobody would find it from there.
    fn check_given_by_member(&mut self, s: Sym) -> Res<()> {
        for kind in Custom::ALL {
            if self.kind(s) == Kind::Func && self.any_custom_of(kind, s)?.is_some() {
                let name = self.sym_name(s);
                let what = text!("a derivative of '{name}' that only the 'extern' struct names");
                self.diags.push(Diag::unsupported(
                    self.syms[s].span,
                    what,
                    "name it at the struct that takes the place of this one as well",
                ));
                break;
            }
        }
        Ok(())
    }

    /// The declaration that says for the whole program what an `extern` one means.
    ///
    /// Values that a user may leave out, such as default arguments and what fields start with, are those of the declaration that the user sees.
    fn supplier(&mut self, s: Sym) -> Res<TermId> {
        let name = self.shared_name(s).unwrap_or_default();
        let all = self.links.shared.get(&name).cloned().unwrap_or_default();
        let (mut found, mut near) = (None, None);
        let is_function = self.kind(s) == Kind::Func;
        for t in all {
            let is_export = self.has(t, flag::EXPORT);
            match found {
                None => match self.fitted(s, t, ListId::EMPTY)? {
                    // Functions with one name can take different arguments. Of everything else there is one, and it was meant.
                    Some(_) if !is_export && !is_function && near.is_some() => break,
                    Some(args) if self.is_defined(t)? => {
                        found = Some((t, self.terms.add(Term::Ref { sym: t, args })));
                    }
                    None if is_export && near.is_none() => near = Some(t),
                    _ => {}
                },
                Some((by, _)) if is_export => {
                    // The request can replace what a module that it imports has. Everything else is a mistake that is hard to find.
                    let is_named = |s: Sym| self.links.main.contains(&self.module_of(s));
                    if is_named(t) == is_named(by) && self.fitted(s, t, ListId::EMPTY)?.is_some() {
                        self.report_unused(t, by);
                    }
                }
                Some(_) => break,
            }
        }
        match found {
            Some((by, _)) if by != s && is_function => self.check_given_twice(s)?,
            Some(_) => {}
            None => self.report_unresolved(s, near),
        }
        Ok(found.map_or(TermId::ERROR, |(_, t)| t))
    }
    /// A function and the declarations of other modules that leave their body to it. All of them can name derivatives for it.
    pub(crate) fn declarations_of(&mut self, f: Sym) -> Res<List<Sym>> {
        let mut out = list![f];
        if !self.is_linked || !self.has(f, flag::EXPORT) || self.kind(f) != Kind::Func {
            return Ok(out);
        }
        let name = self.shared_name(f).unwrap_or_default();
        for s in self.links.shared.get(&name).cloned().unwrap_or_default() {
            // A declaration that does not fit may be unused, and then nobody has to know that it has no meaning.
            if s != f && self.has(s, flag::EXTERN) && self.fitted(s, f, ListId::EMPTY)?.is_some() {
                let t = self.meaning(s)?;
                if matches!(self.terms.get(t), Term::Ref { sym, .. } if sym == f) {
                    out.push(s);
                }
            }
        }
        Ok(out)
    }
    /// Reports declarations of one function that name different derivatives for it, because a call does not say which of them it means.
    fn check_given_twice(&mut self, s: Sym) -> Res<()> {
        let name = self.shared_name(s).unwrap_or_default();
        let all = self.links.shared.get(&name).cloned().unwrap_or_default();
        for kind in Custom::ALL {
            let Some(own) = self.any_custom_of(kind, s)? else {
                continue;
            };
            for &t in all.iter().filter(|&&t| t != s) {
                if self.fitted(s, t, ListId::EMPTY)?.is_some()
                    && let Some(other) = self.any_custom_of(kind, t)?
                    && other != own
                {
                    let what = text!("another derivative of '{name}' in another module");
                    self.diags.push(
                        Diag::unsupported(
                            self.syms[s].span,
                            what,
                            "name the same derivative in both modules",
                        )
                        .note(self.syms[t].span, "this one names it"),
                    );
                    return Ok(());
                }
            }
        }
        Ok(())
    }
    /// Whether two functions say the same about their derivatives. A module that uses one of them relies on what it says.
    fn has_same_marks(&self, a: Sym, b: Sym) -> bool {
        let n = &self.attrs;
        let marks = |s: Sym| {
            let (ast, d) = (self.ast_of(s), self.syms[s].decl);
            let has = |name| ast.attr(d, name).is_some();
            [
                has(n.forward_differentiable),
                has(n.differentiable) || has(n.backward_differentiable),
                has(n.no_diff_this),
            ]
        };
        marks(a) == marks(b)
    }
    /// Whether a declaration says what it declares.
    fn is_defined(&mut self, s: Sym) -> Res<bool> {
        let decl = self.decl(s);
        Ok(match self.kind(s) {
            Kind::Func => {
                let s = self.definition_of(s)?;
                self.decl(s).body.is_some()
            }
            Kind::Struct => decl.body.is_some() || decl.ty.is_some(),
            Kind::Global if self.is_constant(s) => decl.init.is_some(),
            _ => true,
        })
    }
    /// The arguments with which a declaration takes the place of another one, if it can. `outer` has the arguments for what is around it.
    fn fitted(&mut self, wanted: Sym, s: Sym, outer: ListId) -> Res<Option<ListId>> {
        if self.kind(wanted) != self.kind(s) {
            return Ok(None);
        }
        let around = self.generics_len(self.syms[wanted].parent)?;
        let own = |w: &mut World, s: Sym, around: u32| -> Res<List<GenericParam>> {
            let g = w.generics(s)?;
            let all = w.generics_table[g].params.iter();
            Ok(all.skip(around as usize).cloned().collect())
        };
        let given = List::from(self.terms.list(outer));
        let p = own(self, wanted, around)?;
        let q = own(self, s, given.len() as u32)?;
        if p.len() != q.len() {
            return Ok(None);
        }
        let own = (0..p.len() as u32).map(|i| self.terms.param(around + i));
        let own: List<TermId> = own.collect();
        let args: List<TermId> = given.into_iter().chain(own).collect();
        let args = self.terms.add_list(&args);
        let fits = self.seen_as(true, |w| {
            for (p, q) in p.iter().zip(q.iter()) {
                if p.kind != q.kind
                    || !w.is_same_after(p.subject, q.subject, args)?
                    || !w.is_same_after(p.ty, q.ty, args)?
                {
                    return Ok(false);
                }
            }
            match w.kind(s) {
                Kind::Global | Kind::Field => w.has_same_type(wanted, s, args),
                Kind::Struct => w.has_same_fields(wanted, s, args),
                k if k.is_type() => Ok(true),
                _ => {
                    let own = w.self_ref(wanted)?;
                    let Term::Ref { args: own, .. } = w.terms.get(own) else {
                        return Ok(false);
                    };
                    let (a, b) = (w.sig(s)?, w.sig(wanted)?);
                    let (a, b) = (w.fill_sig(a, args)?, w.fill_sig(b, own)?);
                    let cx = w.generics(wanted)?;
                    Ok(w.has_same_marks(wanted, s)
                        && a.no_diff_result == b.no_diff_result
                        && w.same_shape(cx, &a, &b)?)
                }
            }
        })?;
        Ok(fits.then_some(args))
    }
    fn is_same_after(&mut self, a: TermId, b: TermId, args: ListId) -> Res<bool> {
        let (a, b) = (self.norm(a)?, self.fill(b, args)?);
        Ok(self.same_type(a, b))
    }
    fn has_same_type(&mut self, wanted: Sym, s: Sym, args: ListId) -> Res<bool> {
        let (a, b) = (self.type_of(wanted)?, self.type_of(s)?);
        let (a, b) = (self.norm(a)?, self.fill(b, args)?);
        // A constant takes the type that its reader expects, so it does not matter which integer type the other one has.
        let is_number = |t: TermId| t.as_scalar().is_some() && self.is_countable(t);
        let are_numbers = self.is_constant(wanted) && is_number(a) && is_number(b);
        Ok(
            (self.same_type(a, b) || are_numbers)
                && self.is_constant(wanted) == self.is_constant(s),
        )
    }
    /// Whether code for the fields of `wanted` also fits the other struct. An `extern` struct without fields says nothing about them.
    fn has_same_fields(&mut self, wanted: Sym, s: Sym, args: ListId) -> Res<bool> {
        let (a, b) = (self.written_fields(wanted), self.written_fields(s));
        let (x, y) = (self.struct_base(wanted)?, self.struct_base(s)?);
        if a.is_empty() && x.is_none() {
            return Ok(true);
        }
        if a.len() != b.len() || x.is_some() != y.is_some() {
            return Ok(false);
        }
        let bases = x.into_iter().zip(y);
        for (f, g) in bases.chain(a.into_iter().zip(b)) {
            let is_same = self.syms[f].name == self.syms[g].name
                && self.written_bits(f) == self.written_bits(g);
            if !is_same || !self.has_same_type(f, g, args)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Reports something that the program uses and nobody defines. `near` has the same name, but does not fit.
    pub fn report_unresolved(&mut self, s: Sym, near: Option<Sym>) {
        let own = Text::from(self.sym_name(s));
        let name = self.shared_name(s).unwrap_or(own);
        let is_extern = self.terms.is_decided_later(s);
        let help = match self.kind(s) {
            Kind::Struct if near.is_some() => text!(
                "give both the same generic parameters and the same fields in the same order, or leave out the braces here"
            ),
            Kind::Global if near.is_some() => text!("give both the same type"),
            Kind::Func if near.is_some_and(|t| !self.has_same_marks(s, t)) => text!(
                "write '[Differentiable]' or '[ForwardDifferentiable]' in front of both, or of none"
            ),
            Kind::Struct => text!(
                "add a module with 'export struct {name}', or name the type to use without one, as in 'extern struct {name} = ...;'"
            ),
            Kind::Global => text!(
                "add a module with 'export static const' and the value, or give the value to use without one here"
            ),
            _ if is_extern => text!(
                "add a module that defines it with 'export', or give it the body to use without one here"
            ),
            _ => text!(
                "give it a body, or write 'extern' when another module defines it with 'export'"
            ),
        };
        let what = match (is_extern, near) {
            (true, Some(_)) => text!("the program has no '{name}' that fits this one"),
            (true, None) => text!("no module of the program supplies '{name}'"),
            (false, _) => text!("the program uses '{name}', which has no body"),
        };
        let mut d = Diag::error(45001, self.syms[s].span, what).help(help);
        // Upstream misses what the struct promises, and not the struct.
        let mut bases = self.children_of(s).iter();
        if self.kind(s) == Kind::Struct
            && let Some(&b) = bases.find(|&&b| self.kind(b) == Kind::Base)
        {
            d = d.token(self.syms[b].span);
        }
        if let Some(t) = near {
            let how = match self.kind(t) {
                k if k != self.kind(s) => "but it is something else",
                Kind::Global => "but it has another type",
                Kind::Struct => "but it has other fields or generic parameters",
                Kind::Func if !self.has_same_marks(s, t) => {
                    "but it says something else about its derivatives"
                }
                _ => "but its parameters or its result differ",
            };
            d = d.note(self.syms[t].span, text!("there is '{name}' here, {how}"));
        }
        self.diags.push(d);
    }
    /// Warns about an export that is not used because there is another one with its name.
    fn report_unused(&mut self, s: Sym, by: Sym) {
        if self.links.unused.contains(&s) {
            return;
        }
        self.links.unused.push(s);
        let name = text!("{}", self.sym_name(s));
        let module = |s: Sym| text!("{}", self.name(self.modules[self.module_of(s)].name));
        let (own, other) = (module(s), module(by));
        let d = Diag::new(
            Severity::Warning,
            UNUSED,
            self.syms[s].span,
            text!("this '{name}' is not used, because the module '{other}' exports one too"),
        )
        .note(self.syms[by].span, text!("the program uses this one"))
        .help(text!("remove one of them, or write 'extern' instead of 'export' in '{own}' if its value is only meant for programs without another one"));
        self.diags.push(d);
    }
    /// Reports the value of a constant with which other modules may calculate, although it is only known at run time.
    fn report_unknown(&mut self, s: Sym) {
        let name = text!("{}", self.sym_name(s));
        let at = match self.decl(s).init {
            Some(e) => self.ast_of(s).expr_spans[e],
            None => self.syms[s].span,
        };
        let d = Diag::error(
            39999,
            at,
            text!("the value of '{name}' has to be known while compiling"),
        );
        self.diags.push(d.help(
            "other modules may calculate with it, so write a number, or a calculation with numbers",
        ));
    }
}
