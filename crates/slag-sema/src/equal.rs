//! What interfaces claim about their associated types, and whether two proofs are about the same type.

use crate::world::*;
use slag_base::List;
use slag_ir::{ListId, Sym, Term, TermId};

/// What a [`Kind::Base`] or a [`Kind::Constraint`] of an interface says, with the parameters that the members of the interface see.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Claim {
    pub subject: TermId,
    /// The interface, or the equal type.
    pub bound: TermId,
    pub equal: bool,
}

impl World {
    /// Reads a constraint. `None` while it is being read, so that a constraint can only build on those before it.
    pub(crate) fn claim(&mut self, c: Sym) -> Res<Option<Claim>> {
        match self.claims.get(&c) {
            Some(&Fact::Done(k)) => return Ok(Some(k)),
            _ if matches!(self.claims.get(&c), Some(Fact::Busy))
                || matches!(self.types.get(&c), Some(Fact::Busy)) =>
            {
                self.partial_reads += 1;
                return Ok(None);
            }
            _ => {}
        }
        let is_inner = !self.is_at_rest();
        let reads = self.partial_reads;
        self.claims.insert(c, Fact::Busy);
        self.open_claims += 1;
        let outer = core::mem::take(&mut self.diags);
        let r = self.seen_as(false, |w| w.read_claim(c));
        let mut found = core::mem::replace(&mut self.diags, outer);
        self.open_claims -= 1;
        if is_inner && r.is_ok() && found.has_errors() && self.partial_reads != reads {
            // What it could not find may be promised by something that is being read. It is asked again when nothing is.
            self.claims.insert(c, Fact::Open);
            self.unread_claims.push(c);
            self.partial_reads += 1;
            return Ok(None);
        }
        if r.is_ok() {
            self.settled.append(&mut found);
        }
        self.claims.insert(c, r.map_or(Fact::Open, Fact::Done));
        r.map(Some)
    }
    fn read_claim(&mut self, c: Sym) -> Res<Claim> {
        let parent = self.syms[c].parent;
        if self.kind(c) != Kind::Constraint {
            let bound = self.type_of(c)?;
            let (interface, assoc) = match self.kind(parent) {
                Kind::Assoc => (self.syms[parent].parent, Some(parent)),
                _ => (parent, None),
            };
            let n = self.generics_len(interface)?;
            let subject = match assoc {
                Some(req) => {
                    let witness = self.terms.param(n + 1);
                    let args = ListId::EMPTY;
                    self.terms.add(Term::Proj { witness, req, args })
                }
                None => self.terms.param(n),
            };
            return Ok(Claim {
                subject,
                bound,
                equal: false,
            });
        }
        let ast = self.ast_of(c);
        let data = self.syms[c];
        let Some((w, right)) = constraint_at(&ast, data.decl, data.index) else {
            return Ok(Claim {
                subject: TermId::ERROR,
                bound: TermId::ERROR,
                equal: false,
            });
        };
        let equal = w.kind == slag_syntax::WhereKind::Equal;
        let subject = crate::check::Fx::for_decl(self, c)?.value_type(w.left)?;
        let mut fx = crate::check::Fx::for_decl(self, c)?;
        let bound = match equal {
            true => fx.value_type(right)?,
            false => fx.type_expr(right)?,
        };
        Ok(Claim {
            subject,
            bound,
            equal,
        })
    }
    /// The constraints that an interface has itself, on its associated types and in general.
    pub(crate) fn constraints_of(&self, interface: Sym) -> List<Sym> {
        let mut out = List::new();
        for &c in self.children_of(interface) {
            match self.kind(c) {
                Kind::Constraint => out.push(c),
                Kind::Assoc => {
                    let inner = self.children_of(c).iter().copied();
                    out.extend(inner.filter(|&b| self.kind(b) == Kind::Base));
                }
                _ => {}
            }
        }
        out
    }
}

/// One step from a type to one that is named through it.
#[derive(PartialEq)]
enum Step {
    /// An associated type with its arguments.
    Member(Sym, ListId),
    Type(TermId),
    /// A constraint that nobody has read yet, about some type.
    Claim(Sym),
}

/// How many constraints may build on each other before their types count as different.
const MAX_STEPS: usize = 64;

impl World {
    /// Whether two derived proofs start from the same promise and are about the same type.
    ///
    /// `T.A` and `T.B.A` have the same member and the same promise about `T`, and only the way between them tells them apart.
    pub(crate) fn same_owner(&self, a: TermId, b: TermId) -> bool {
        let (mut x, mut y) = (List::new(), List::new());
        self.owner_of(a, 0, &mut x) == self.owner_of(b, 0, &mut y) && x == y
    }
    /// Collects the way to the type that a proof is about, and gives the promise from which it starts.
    fn owner_of(&self, mut proof: TermId, depth: usize, way: &mut List<Step>) -> TermId {
        let mut claims = List::new();
        while let Term::Proj { witness, req, .. } = self.terms.get(proof) {
            claims.push(req);
            proof = witness;
        }
        for &c in claims.iter().rev() {
            let parent = self.syms[c].parent;
            if self.kind(c) == Kind::Base {
                // Where it stands says what it is about, so it need not have been read.
                if self.kind(parent) == Kind::Assoc {
                    way.push(Step::Member(parent, ListId::EMPTY));
                }
                continue;
            }
            match self.claims.get(&c) {
                Some(Fact::Done(claim)) => match self.terms.get(claim.subject) {
                    // What an interface says about all types that conform to it.
                    Term::Param(_) => {}
                    Term::Proj { witness, req, args } if depth < MAX_STEPS => {
                        self.owner_of(witness, depth + 1, way);
                        way.push(Step::Member(req, args));
                    }
                    _ => way.push(Step::Type(claim.subject)),
                },
                _ => way.push(Step::Claim(c)),
            }
        }
        proof
    }
}

/// The constraint with this number among those that a declaration of an interface makes, and what is on its right side.
pub(crate) fn constraint_at(
    ast: &slag_syntax::Ast,
    d: slag_syntax::DeclId,
    index: u32,
) -> Option<(slag_syntax::Where, slag_syntax::ExprId)> {
    constraints_in(ast, d).get(index as usize).copied()
}
/// All of them. The order gives them their numbers.
pub(crate) fn constraints_in(
    ast: &slag_syntax::Ast,
    d: slag_syntax::DeclId,
) -> List<(slag_syntax::Where, slag_syntax::ExprId)> {
    let mut out = List::new();
    for w in ast.wheres.slice(ast.decls[d].wheres) {
        for &r in ast.args(w.right) {
            for r in crate::query::conjuncts(ast, r) {
                out.push((*w, r));
            }
        }
    }
    out
}
