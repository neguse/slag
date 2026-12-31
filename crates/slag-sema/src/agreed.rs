//! Which claims count in one program.
//!
//! Several declarations can say how a type conforms to an interface, and a generic function gets the claim that its caller knows.
//! But a program has only one function for the same types, however they were proven, so all of it has to agree on one of the claims.
//! As upstream has it, there is one for each type and each interface: the first that the program comes to.
//! What says in which order it comes to them is not here. [`World::agreed`] only remembers the first one.

use crate::world::*;
use slag_base::{List, Map, Shared};
use slag_ir::{ListId, Sym, Term, TermId};

/// What a program has agreed on.
#[derive(Clone, Default, Debug)]
pub struct Agreed {
    /// The proof that counts, for a type and an interface that have no proofs in them.
    ///
    /// Some types have two, one that they claim themselves and one of the extensions for many types.
    proofs: Map<(TermId, TermId, bool), TermId>,
    /// Terms with the same term after everybody has agreed.
    terms: Map<TermId, TermId>,
    /// The same with only those claims that were complete from the start.
    linked: Map<TermId, TermId>,
    /// Which arguments the fields of each struct depend on.
    used: Map<Sym, Shared<List<bool>>>,
    /// Terms without the proofs that make no difference to a type in them.
    keys: Map<TermId, TermId>,
    /// The same for the types and variables of the program.
    types: Map<TermId, TermId>,
    /// Whether the program has come to all claims that it needs.
    is_settled: bool,
}

impl Agreed {
    /// The claims that count when the program has come to all of them. What else was found on the way knows only some.
    pub fn settled(self) -> Agreed {
        Agreed {
            proofs: self.proofs,
            is_settled: true,
            ..Agreed::default()
        }
    }
    pub(crate) fn bytes(&self) -> usize {
        let Agreed {
            proofs,
            terms,
            linked,
            used,
            keys,
            types,
            is_settled: _,
        } = self;
        let used_by: usize = used.values().map(|u| u.bytes(List::bytes)).sum();
        let terms_by = terms.bytes() + linked.bytes() + keys.bytes() + types.bytes();
        proofs.bytes() + terms_by + used.bytes() + used_by
    }
}

impl World {
    /// Whether an extension for many types claims an interface in one of these modules.
    ///
    /// Without one, all code that knows a type also knows the claim that counts for it.
    /// Whether some type really has two claims must not be asked instead, because what the session has seen before would decide what the program becomes.
    pub fn may_disagree(&self, modules: &[ModuleId]) -> bool {
        let general = self.extensions.get(&Sym::NONE);
        general.is_some_and(|all| {
            all.iter().any(|&e| {
                let m = self.module_of(e);
                // Of a module of the library, only what somebody has asked for is known.
                let is_own = self.modules[m].image.is_none() && modules.contains(&m);
                is_own && !self.decl(e).bases.is_empty()
            })
        })
    }
    /// Starts to agree on claims. What an attempt has found that stopped on the way does not count.
    pub fn start_to_agree(&mut self) {
        self.links.agreed = Some(Agreed::default());
    }
    /// Whether questions are about a program that has to agree on claims.
    pub fn is_agreeing(&self) -> bool {
        self.is_linked && self.links.agreed.is_some()
    }
    /// Whether the program has agreed on all claims that it needs.
    ///
    /// Before that, a claim that only follows from another one has its turn still to come.
    pub(crate) fn has_agreed(&self) -> bool {
        self.is_linked && self.links.agreed.as_ref().is_some_and(|a| a.is_settled)
    }
    /// The term with the claims that count in the program.
    ///
    /// The first proof for a type and an interface that comes here counts from now on.
    pub fn agreed(&mut self, t: TermId) -> Res<TermId> {
        if !self.is_agreeing() || self.is_open(t) || self.terms.has_error(t) {
            return Ok(t);
        }
        if let Some(&known) = self.links.agreed.as_ref().and_then(|a| a.terms.get(&t)) {
            return Ok(known);
        }
        self.meter.work(2);
        let is_pack = matches!(self.terms.get(t), Term::Pack(_));
        let new = match self.is_proof(t) && !is_pack {
            true => self.agreed_proof(t)?,
            false => self.with_parts(t, World::agreed)?,
        };
        if let Some(a) = &mut self.links.agreed {
            a.terms.insert(t, new);
        }
        Ok(new)
    }
    /// The term with those claims that count, as far as declarations without parameters make them.
    pub fn with_linked_claims(&mut self, t: TermId) -> Res<TermId> {
        if let Some(&known) = self.links.agreed.as_ref().and_then(|a| a.linked.get(&t)) {
            return Ok(known);
        }
        self.meter.work(1);
        let new = match self.is_plain_claim(t)? {
            true => {
                // Being named here does not make a claim count. Something may only be looked up in it.
                let key = self.agreed_key(t)?;
                let known = key.and_then(|k| self.links.agreed.as_ref()?.proofs.get(&k));
                known.copied().unwrap_or(t)
            }
            false => match self.own_claim(t)? {
                Some((_, args)) => {
                    let mut new = List::new();
                    for x in List::from(self.terms.list(args)) {
                        new.push(self.with_linked_claims(x)?);
                    }
                    let args = self.terms.add_list(&new);
                    self.claim_with(t, args)
                }
                None => self.with_parts(t, World::with_linked_claims)?,
            },
        };
        if let Some(a) = &mut self.links.agreed {
            a.linked.insert(t, new);
        }
        Ok(new)
    }
    /// The function that a call means in the program, with the claims that count.
    ///
    /// The caller knows the types that follow from its own claims. When others follow from those that count, the call has a function of its own.
    pub fn agreed_callee(&mut self, func: TermId) -> Res<TermId> {
        let new = self.agreed(func)?;
        Ok(match new == func || self.has_same_types(func, new)? {
            true => new,
            false => func,
        })
    }
    /// The term for these arguments, with the claims that count in the program.
    pub fn fill_agreed(&mut self, t: TermId, args: ListId) -> Res<TermId> {
        let t = self.fill(t, args)?;
        self.agreed(t)
    }
    /// The function that a call means for these arguments.
    pub fn fill_callee(&mut self, func: TermId, args: ListId) -> Res<TermId> {
        let func = self.fill(func, args)?;
        self.agreed_callee(func)
    }
    /// What is the same for all calls that share a function.
    ///
    /// How a constraint was proven makes no other function, except where the program has claims that stay beside each other.
    pub fn instance_key(&mut self, func: TermId) -> TermId {
        match self.is_agreeing() {
            true => func,
            false => self.without_proofs(func),
        }
    }
    /// What is the same for all terms that mean one type or one variable of the program.
    ///
    /// Here, too, it matters only beside claims that stay beside each other how an argument was proven, and only to those structs whose fields depend on it.
    pub fn type_key(&mut self, t: TermId) -> Res<TermId> {
        match self.is_agreeing() && !self.is_open(t) {
            true => {
                let t = self.agreed(t)?;
                self.with_used_proofs(t)
            }
            false => Ok(self.without_proofs(t)),
        }
    }
    fn with_used_proofs(&mut self, t: TermId) -> Res<TermId> {
        if let Some(&known) = self.links.agreed.as_ref().and_then(|a| a.types.get(&t)) {
            return Ok(known);
        }
        self.meter.work(1);
        let used = match self.terms.get(t) {
            Term::Ref { sym, .. } => self.used_args(sym)?,
            _ => None,
        };
        let mut used = used.iter().flat_map(|u| u.iter().copied());
        let key = self.with_parts(t, |w, x| {
            let is_used = used.next().unwrap_or(true);
            match w.is_proof(x) {
                true if is_used => Ok(x),
                true => Ok(TermId::REFL),
                false => w.with_used_proofs(x),
            }
        })?;
        if let Some(a) = &mut self.links.agreed {
            a.types.insert(t, key);
        }
        Ok(key)
    }
    /// What is the same for all terms that mean one thing to upstream.
    ///
    /// It drops the parameters of a struct that its fields do not depend on, so there it makes no difference how an argument was proven.
    pub fn linked_key(&mut self, t: TermId) -> Res<TermId> {
        if let Some(&known) = self.links.agreed.as_ref().and_then(|a| a.keys.get(&t)) {
            return Ok(known);
        }
        self.meter.work(1);
        let term = self.terms.get(t);
        let mut dropped: List<bool> = List::new();
        if let Term::Ref { sym, .. } = term
            && let Some(used) = self.used_args(sym)?
        {
            let g = self.generics(sym)?;
            let params = self.generics_table[g].params.iter().zip(used.iter());
            dropped.extend(params.map(|(p, used)| p.kind.is_proof() && !used));
        }
        let mut dropped = dropped.into_iter();
        let mut new = List::new();
        for x in self.terms.parts(term).collect::<List<TermId>>() {
            new.push(match dropped.next().unwrap_or(false) {
                true => TermId::REFL,
                false => self.linked_key(x)?,
            });
        }
        let mut new = new.into_iter();
        let key = self
            .terms
            .rebuild(t, &mut |_, x, _| new.next().unwrap_or(x));
        if let Some(a) = &mut self.links.agreed {
            a.keys.insert(t, key);
        }
        Ok(key)
    }
    /// Which arguments the fields of a struct depend on. Everything can depend on those of other declarations.
    pub fn used_args(&mut self, s: Sym) -> Res<Option<Shared<List<bool>>>> {
        if self.kind(s) != Kind::Struct || self.magic.contains_key(&s) {
            return Ok(None);
        }
        let known = self.links.agreed.as_ref().and_then(|a| a.used.get(&s));
        if let Some(known) = known {
            return Ok(Some(known.clone()));
        }
        let g = self.generics(s)?;
        let count = self.generics_table[g].params.len();
        // A struct that leads back to itself uses all that it gives to itself, as upstream has it.
        self.remember_used(s, (0..count).map(|_| true).collect());
        let used = self.look_at_fields(s, count);
        if used.is_err()
            && let Some(a) = &mut self.links.agreed
        {
            // This starts again later, and then what was only assumed may not count.
            a.used = Map::new();
        }
        let used = self.remember_used(s, used?);
        Ok(Some(used))
    }
    fn remember_used(&mut self, s: Sym, used: List<bool>) -> Shared<List<bool>> {
        let used = Shared::new(used);
        if let Some(a) = &mut self.links.agreed {
            a.used.insert(s, used.clone());
        }
        used
    }
    fn look_at_fields(&mut self, s: Sym, count: usize) -> Res<List<bool>> {
        let mut used: List<bool> = (0..count).map(|_| false).collect();
        let fields = self.fields_of(s)?.into_iter().chain(self.struct_base(s)?);
        for f in fields {
            let mut open = List::from([self.type_of(f)?]);
            while let Some(t) = open.pop() {
                self.meter.work(1);
                let term = self.terms.get(t);
                if let Term::Param(i) = term {
                    used[i as usize] = true;
                }
                if !self.terms.has_params(t) {
                    continue;
                }
                // What another struct does not need is not needed for it here either.
                let needed = match term {
                    Term::Ref { sym, .. } => self.used_args(sym)?,
                    _ => None,
                };
                let is_needed = |i: usize| needed.as_ref().is_none_or(|n| n[i]);
                let parts = self.terms.parts(term).enumerate();
                open.extend(parts.filter(|&(i, _)| is_needed(i)).map(|(_, x)| x));
            }
        }
        Ok(used)
    }
    /// Whether a proof begins with the claim of a declaration without parameters, so that it is complete before any function gets arguments.
    pub fn is_plain_claim(&mut self, proof: TermId) -> Res<bool> {
        let root = self.rooted(proof)?;
        Ok(root.is_some_and(|(_, _, args)| args == ListId::EMPTY))
    }
    /// A proof as the declaration sees it that makes the claim, with the interface that it is about.
    pub fn claim_inside(&mut self, proof: TermId) -> Res<Option<(TermId, Sym)>> {
        let Some((inside, owner, _)) = self.rooted(proof)? else {
            return Ok(None);
        };
        let cx = self.generics(owner)?;
        let interface = self
            .proven(cx, inside)?
            .and_then(|(_, i)| self.interface_of(i));
        Ok(interface.map(|i| (inside, i)))
    }
    /// A claim that a declaration makes itself, as the declaration sees it, and the arguments of the declaration.
    ///
    /// There is none for what follows from the claim. Each side of `A & B` is a claim of its own.
    pub fn own_claim(&mut self, proof: TermId) -> Res<Option<(TermId, ListId)>> {
        let mut first = proof;
        while let Term::Proj { witness, req, .. } = self.terms.get(first)
            && self.syms[req].parent == self.known.both
        {
            first = witness;
        }
        Ok(match self.terms.get(first) {
            Term::Ref { .. } => self.rooted(proof)?.map(|(claim, _, args)| (claim, args)),
            _ => None,
        })
    }
    fn agreed_proof(&mut self, proof: TermId) -> Res<TermId> {
        // The arguments of the claim have proofs in them, on which everybody agrees first.
        let proof = match self.rooted(proof)? {
            Some((_, _, args)) if args != ListId::EMPTY => {
                let mut new = List::new();
                for x in List::from(self.terms.list(args)) {
                    new.push(self.agreed(x)?);
                }
                let args = self.terms.add_list(&new);
                self.claim_with(proof, args)
            }
            _ => proof,
        };
        let key = self.agreed_key(proof)?;
        Ok(match (key, &mut self.links.agreed) {
            (Some(key), Some(a)) => *a.proofs.get_or_insert_with(key, || proof),
            _ => proof,
        })
    }
    /// What the claims have in common of which only one counts.
    fn agreed_key(&mut self, proof: TermId) -> Res<Option<(TermId, TermId, bool)>> {
        let Some((ty, interface)) = self.proven(GenericsId(0), proof)? else {
            return Ok(None);
        };
        let by = self.claimant(proof).1;
        let is_general = !by.is_none() && self.is_general(by);
        let is_kept = !is_general && self.keeps_claims(ty);
        let (ty, interface) = (self.without_proofs(ty), self.without_proofs(interface));
        Ok(Some((ty, interface, is_kept)))
    }
    /// Whether the claims that a type makes itself stay beside those of extensions for many types.
    ///
    /// Upstream compares the types of the claims before it has made the types of generic structs and has put integers in the place of enums.
    fn keeps_claims(&self, ty: TermId) -> bool {
        let Term::Ref { sym, args } = self.terms.get(ty) else {
            return false;
        };
        let is_made = args != ListId::EMPTY && !self.magic.contains_key(&sym);
        is_made || self.kind(sym) == Kind::Enum
    }
    /// Whether a function gives and takes the same types with other proofs.
    fn has_same_types(&mut self, a: TermId, b: TermId) -> Res<bool> {
        let (Term::Ref { sym, args: a }, Term::Ref { args: b, .. }) =
            (self.terms.get(a), self.terms.get(b))
        else {
            return Ok(true);
        };
        let sig = self.sig(sym)?;
        let (a, b) = (self.fill_sig(sig, a)?, self.fill_sig(sig, b)?);
        let types = |s: &Sig| {
            let own = [s.result, s.throws, s.this_type];
            let types: List<TermId> = own
                .into_iter()
                .chain(s.params.iter().map(|p| p.ty))
                .collect();
            types
        };
        let pairs = types(&a).into_iter().zip(types(&b));
        Ok(pairs.into_iter().all(|(a, b)| self.same_type(a, b)))
    }
}
