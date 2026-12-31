//! Automatic differentiation.
//!
//! The functions that `fwd_diff` and `bwd_diff` name have no body in the source.
//! They get one here, for one set of generic arguments at a time, because only then it is known which values have a derivative.
//! The bodies made here have the same form as those from lowering, so they are copied like any other function and can be differentiated again.
//!
//! What a value has to do with derivatives is kept in tables beside the instructions, never in the instructions themselves.

mod activity;
mod back;
mod close;
mod count;
mod effects;
mod forward;
mod given;
mod loss;
mod make;
mod packs;
mod reverse;
mod rules;
mod straight;
mod walk;
mod zeroed;

pub use effects::check_repeated;
pub use loss::check_derivatives;
use slag_base::{Diag, Holder, List, Loc, Map, Set, Shared, Span, list, text};
use slag_ir::*;
use slag_lower::{Bodies, GenericFunc};
use slag_sema::{Custom, Derived, GenericsId, Level, Res, Role, View, World, flag};

/// How many functions may call each other between a derivative and the function that is being looked at.
/// Each of them takes room on the stack of the compiler.
pub(crate) const DEEPEST: usize = 64;

/// How many instructions the functions for derivatives may have together.
/// The derivative of a derivative is several times as large as the first one, so a few more of them would never end.
const LARGEST: usize = 1 << 18;

/// How many values the first half of a reverse derivative may keep for the second.
/// Functions that call others more than once keep all of theirs each time, so this also grows very fast.
const MOST_KEPT: u64 = 1 << 16;
/// The words that ask for the rounds of a loop one after the other.
///
/// A derivative may take the number of rounds from memory. DXC refuses such a loop with these words, and so do the passes.
const WRITTEN_OUT: u16 = flags::UNROLL | flags::FORCE_UNROLL | flags::COUNTED;

/// What has been made for derivatives.
#[derive(Default)]
pub(crate) struct Diff {
    /// The bodies of functions with all arguments filled in.
    closed: Map<TermId, Option<Shared<GenericFunc>>>,
    splits: Map<TermId, Option<Split>>,
    /// How many values there are in the types of contexts.
    kept: Map<TermId, u64>,
    /// Whether a function calls a way back that the program gives. It may do more than to compute derivatives.
    acts: Map<TermId, bool>,
    /// Whether derivatives go through the calls of a function only because its body stands in their place.
    in_place: Map<Sym, bool>,
    /// The functions whose bodies are being made.
    open: List<TermId>,
    /// The functions that are being split.
    splitting: List<TermId>,
    /// The instructions in all of these functions.
    size: usize,
    /// The functions without a body that have been reported.
    bodiless: Set<Sym>,
    /// Something has been reported, so a function that is missing here has a reason.
    pub has_failed: bool,
    /// What the target has, because a function may have a body for it alone. `None` when nobody knows the target yet.
    pub has: Option<Need>,
    /// Whether some body was chosen by the target.
    pub uses_target: bool,
    /// The bytes of the functions that wait until the one is complete that is made next.
    pub around: usize,
}

/// Counts everything that is there while a function is made that has so many bytes with those around it.
fn weigh(w: &mut World, bodies: &Bodies, d: &Diff, open: usize) {
    let [sources, world] = w.held();
    w.meter.hold(&[
        (Holder::Derivatives, d.bytes() + open),
        (Holder::Bodies, bodies.bytes()),
        sources,
        world,
    ]);
}

impl Diff {
    pub fn bytes(&self) -> usize {
        let Diff {
            closed,
            splits,
            kept,
            acts,
            in_place,
            open,
            splitting,
            size: _,
            bodiless,
            has_failed: _,
            has,
            uses_target: _,
            around: _,
        } = self;
        let halves = splits.values().flatten();
        let halves = halves.flat_map(|s| [&s.apply, &s.propagate]);
        let funcs = closed.values().flatten().chain(halves);
        let tables = [
            closed.bytes(),
            splits.bytes(),
            kept.bytes(),
            acts.bytes(),
            in_place.bytes(),
            open.bytes(),
            splitting.bytes(),
            bodiless.bytes(),
            has.as_ref().map_or(0, Need::bytes),
        ];
        tables
            .into_iter()
            .chain(funcs.map(|f| f.bytes(GenericFunc::bytes)))
            .sum()
    }
    pub fn for_target(has: Need) -> Diff {
        Diff {
            has: Some(has),
            ..Diff::default()
        }
    }
}

/// A function as the two halves of its reverse derivative.
#[derive(Clone, Debug)]
pub(crate) struct Split {
    /// The type of what the first half keeps for the second.
    pub context: TermId,
    pub apply: Shared<GenericFunc>,
    pub propagate: Shared<GenericFunc>,
}

/// Everything that is needed to look at functions.
pub(crate) struct Env<'a> {
    pub w: &'a mut World,
    pub bodies: &'a mut Bodies,
    pub d: &'a mut Diff,
    /// The place in the source that asked for a derivative.
    pub at: Span,
}

/// The type of a derivative, and that of a value together with it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Dual {
    pub ty: TermId,
    pub pair: TermId,
    /// It is an address, which the caller gives in both directions.
    pub is_pointer: bool,
}

/// A parameter or result, and what derivatives make of it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Part {
    pub pass: Pass,
    pub ty: TermId,
    pub dual: Option<Dual>,
}

#[derive(Clone, Debug)]
pub(crate) struct Shape {
    pub params: List<Part>,
    pub result: Part,
    pub has_this: bool,
}

impl Part {
    fn is_pointer(&self) -> bool {
        self.dual.is_some_and(|d| d.is_pointer)
    }
}
impl Shape {
    /// The shape for a pass that only follows the derivatives of pointers.
    fn of_pointers(mut self) -> Shape {
        for p in self.params.iter_mut().chain([&mut self.result]) {
            p.dual = p.dual.filter(|d| d.is_pointer);
        }
        self
    }
    /// The shape for the two halves of a reverse derivative.
    /// A pointer comes together with its derivative, and both are nothing but values there.
    fn of_values(mut self) -> Shape {
        for p in self.params.iter_mut().chain([&mut self.result]) {
            if let Some(d) = p.dual.take_if(|d| d.is_pointer) {
                p.ty = d.pair;
            }
        }
        self
    }
    fn gives_pointer(&self) -> bool {
        let writes = |p: &Part| p.is_pointer() && p.pass.writes();
        self.result.is_pointer() || self.params.iter().any(writes)
    }
    fn has_values(&self) -> bool {
        let is_value = |p: &Part| p.dual.is_some() && !p.is_pointer();
        self.params.iter().chain([&self.result]).any(is_value)
    }
    fn has_pointers(&self) -> bool {
        self.params
            .iter()
            .chain([&self.result])
            .any(Part::is_pointer)
    }
}

/// Whether no derivative goes through an instruction that is no call, whatever its rule says.
fn is_flat(i: &Inst) -> bool {
    i.flags & (flags::NO_DIFF | flags::FLAT) != 0
}

/// What a call does to derivatives.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Treatment {
    /// No derivative goes through it.
    Constant,
    /// It is differentiated.
    Differentiable,
}

impl<'a> Env<'a> {
    pub fn again(&mut self) -> Env<'_> {
        Env {
            w: self.w,
            bodies: self.bodies,
            d: self.d,
            at: self.at,
        }
    }
    /// Reports a function that the program uses and nobody has written. Gives `false` for any other.
    ///
    /// A function can be called and differentiated, but its body is missing only once.
    pub fn report_bodiless(&mut self, sym: Sym) -> Res<bool> {
        let w = &mut *self.w;
        // A module that belongs to slag has functions that only some targets can do.
        let is_ours = w.has(sym, flag::LIBRARY)
            || w.modules[w.module_of(sym)].image.is_some()
            || w.is_unwritten(sym);
        if is_ours || w.has_written_body(sym) || w.is_defined_outside(sym) {
            return Ok(false);
        }
        if self.d.bodiless.insert(sym) {
            self.stored(|env| {
                env.w.report_unresolved(sym, None);
                Ok(())
            })?;
        }
        Ok(true)
    }
    pub fn unsupported(&mut self, what: impl core::fmt::Display, help: &str) {
        self.w.diags.push(Diag::unsupported(self.at, what, help));
    }
    /// The body of a function for its arguments. `None` when it has none, or when that has been reported as a mistake.
    pub fn closed(&mut self, func: TermId) -> Res<Option<Shared<GenericFunc>>> {
        let key = self.w.instance_key(func);
        if let Some(f) = self.d.closed.get(&key) {
            return Ok(f.clone());
        }
        let Term::Ref { sym, args } = self.w.terms.get(func) else {
            return Ok(None);
        };
        if self.d.open.len() >= DEEPEST {
            let name = self.w.show(func);
            let help = "give one of these functions a derivative of its own, with '[ForwardDerivative(...)]' or '[BackwardDerivative(...)]'";
            self.unsupported(
                text!("a derivative through more than {DEEPEST} calls, the last of '{name}'"),
                help,
            );
            return Ok(None);
        }
        if self.is_full(func) {
            return Ok(None);
        }
        self.d.open.push(key);
        let f = self.stored(|env| match env.w.original(sym, args)? {
            None => close::closed(env.again(), sym, args),
            Some((how, f)) => env.made_here(how, f),
        });
        self.d.open.pop();
        let f = f?;
        let size = f.as_ref().map_or(0, |f| f.body.insts.len());
        self.d.size = self.d.size.saturating_add(size);
        self.d.closed.insert(key, f.clone());
        Ok(f)
    }
    /// Runs a calculation whose answer is stored together with what it reports.
    fn stored<T>(&mut self, make: impl FnOnce(&mut Env<'_>) -> Res<T>) -> Res<T> {
        let Env { w, bodies, d, at } = self.again();
        w.settle(|w| {
            let r = make(&mut Env { w, bodies, d, at });
            d.has_failed |= r.is_ok() && w.diags.has_errors();
            r
        })
    }
    /// Whether there is no room for another function, which is reported once.
    fn is_full(&mut self, func: TermId) -> bool {
        if self.d.size == usize::MAX {
            return true;
        }
        if self.d.size < LARGEST {
            return false;
        }
        self.d.size = usize::MAX;
        self.d.has_failed = true;
        let name = self.w.show(func);
        let help = "give one of these functions a derivative of its own, with '[ForwardDerivative(...)]' or '[BackwardDerivative(...)]'";
        self.w.report_once(Diag::unsupported(
            self.at,
            text!(
                "derivatives with more than {LARGEST} instructions together, the last of '{name}'"
            ),
            help,
        ));
        true
    }
    /// The function that stands for another one in all derivatives. Mostly it is the function itself.
    pub fn primal(&mut self, func: TermId) -> Res<TermId> {
        Ok(self.w.custom(Custom::Primal, func)?.unwrap_or(func))
    }
    /// The function that the program gives for a derivative, if that one has derivatives of its own.
    ///
    /// The program can give those, too, and then nobody may make others from the body.
    fn given_for(&mut self, func: TermId) -> Res<Option<TermId>> {
        let Term::Ref { sym, args } = self.w.terms.get(func) else {
            return Ok(None);
        };
        let Some((how, f)) = self.w.original(sym, args)? else {
            return Ok(None);
        };
        let kind = match how {
            Derived::Forward => Custom::Forward,
            Derived::Backward => Custom::Backward,
            _ => return Ok(None),
        };
        let Some(by) = self.w.custom(kind, f)? else {
            return Ok(None);
        };
        let Term::Ref { sym, .. } = self.w.terms.get(by) else {
            return Ok(None);
        };
        let has_own = !self.w.is_made(sym) && self.w.level(sym)? != Level::None;
        Ok((has_own && !given::is_wrapped(self, how, f, by)?).then_some(by))
    }
    /// The body from which the derivatives of a function are made.
    fn source(&mut self, func: TermId) -> Res<Option<Shared<GenericFunc>>> {
        let Some(f) = self.closed(func)? else {
            return Ok(None);
        };
        let mut changes = List::new();
        for id in f.body.walk() {
            let i = f.body.insts[id];
            if i.op == Op::Call {
                let new = TermId(i.data);
                let new = self.given_for(new)?.unwrap_or(new);
                let new = self.primal(new)?;
                if new.0 != i.data {
                    changes.push((id, new));
                }
            }
        }
        if changes.is_empty() {
            return Ok(Some(f));
        }
        let mut f = GenericFunc::clone(&f);
        for (id, new) in changes {
            f.body.insts[id].data = new.0;
        }
        Ok(Some(Shared::new(f)))
    }
    /// The derivative of a function that a module names. In the program, another module can have its body.
    fn made_here(&mut self, how: Derived, func: TermId) -> Res<Option<Shared<GenericFunc>>> {
        let meant = self.w.norm(func)?;
        if meant.is_error() {
            self.d.has_failed = true;
            return Ok(None);
        }
        if meant != func && !self.has_same_types(how, func, meant)? {
            let name = self.w.show(func);
            self.unsupported(
                text!("a derivative by name of '{name}', whose body has 'no_diff' at other places"),
                "write 'no_diff' at the same places in both modules",
            );
            return Ok(None);
        }
        self.made(how, meant)
    }
    /// Whether the derivatives of two functions can be called in the same way.
    fn has_same_types(&mut self, how: Derived, f: TermId, g: TermId) -> Res<bool> {
        let (f, g) = (self.w.derived_at(how, f)?, self.w.derived_at(how, g)?);
        let mut both = f.params.iter().zip(&g.params);
        let is_same = |a, b| self.w.same_type(a, b);
        Ok(f.params.len() == g.params.len()
            && is_same(f.result, g.result)
            && both.all(|(p, q)| p.pass == q.pass && is_same(p.ty, q.ty)))
    }
    fn made(&mut self, how: Derived, func: TermId) -> Res<Option<Shared<GenericFunc>>> {
        let func = match self.given_for(func)? {
            // The caller passes what belongs to `func`.
            Some(by) if self.has_same_types(how, func, by)? => by,
            _ => func,
        };
        let func = self.primal(func)?;
        let custom = match how {
            Derived::Forward => self.w.custom(Custom::Forward, func)?,
            Derived::Backward => self.w.custom(Custom::Backward, func)?,
            _ => None,
        };
        if let Some(by) = custom {
            return given::whole(self, how, func, by);
        }
        Ok(match how {
            Derived::Forward => forward::transform(self, func)?.map(Shared::new),
            Derived::Backward => back::whole(self, func)?.map(Shared::new),
            Derived::Apply => self.split(func, self.at.start)?.map(|s| s.apply),
            Derived::Propagate => self.split(func, self.at.start)?.map(|s| s.propagate),
        })
    }
    /// The two halves of the reverse derivative of a function. `None` when there is none, which has been reported.
    ///
    /// `at` is the place of the call.
    pub fn split(&mut self, func: TermId, at: Loc) -> Res<Option<Split>> {
        let key = self.w.instance_key(func);
        if let Some(s) = self.d.splits.get(&key) {
            return Ok(s.clone());
        }
        let name = self.w.show(func);
        if self.d.splitting.contains(&key) {
            // What one call keeps would have to hold what the next one keeps.
            let place = self.w.sources.token(at);
            self.w.diags.push(
                Diag::error(
                    55201,
                    place,
                    text!("'{name}' calls itself, so there is no reverse derivative of it"),
                )
                .help("use a loop with '[MaxIters(n)]' instead"),
            );
            return Ok(None);
        }
        if self.d.splitting.len() >= DEEPEST {
            let help = "give one of these functions a derivative of its own, with '[ForwardDerivative(...)]' or '[BackwardDerivative(...)]'";
            self.unsupported(
                text!("a derivative through more than {DEEPEST} calls, the last of '{name}'"),
                help,
            );
            return Ok(None);
        }
        self.d.splitting.push(key);
        let s = self.stored(|env| {
            let s = match given::split(env, func)? {
                None => reverse::split(env, func)?,
                s => s,
            };
            Ok(s.filter(|s| env.is_small(func, s.context)))
        });
        self.d.splitting.pop();
        let s = s?;
        self.d.splits.insert(key, s.clone());
        Ok(s)
    }
    /// Whether a context has a size that later steps can deal with. If not, this is reported.
    fn is_small(&mut self, func: TermId, context: TermId) -> bool {
        let terms = &self.w.terms;
        let args = |t: TermId| match terms.get(t) {
            Term::Ref { args, .. } => terms.list(args),
            _ => &[],
        };
        let items = match args(context) {
            &[items] => match terms.get(items) {
                Term::Pack(items) => terms.list(items),
                _ => &[],
            },
            _ => &[],
        };
        // Other contexts are in there as they are, or as the elements of an array.
        let kept = |t: TermId| self.d.kept.get(&t).copied();
        let inside = |t: &TermId| kept(*t).or_else(|| args(*t).iter().find_map(|&t| kept(t)));
        let all = items.iter().map(|t| inside(t).unwrap_or(1)).sum();
        self.d.kept.insert(context, all);
        if all > MOST_KEPT {
            let name = self.w.show(func);
            let what = text!(
                "a derivative of '{name}', which has to keep more than {MOST_KEPT} values for the way back"
            );
            let help = "repeat less in its loops, or give it a derivative of its own with '[BackwardDerivative(...)]'";
            self.unsupported(what, help);
        }
        all <= MOST_KEPT
    }
    /// Whether a type, or what an address of it leads to, is a pointer with derivatives behind it.
    fn is_pointer(&mut self, ty: TermId) -> Res<bool> {
        let ty = match self.w.terms.get(ty) {
            Term::Mode { ty, .. } => ty,
            _ => ty,
        };
        let role = self.w.role(GenericsId(0), ty, false)?;
        Ok(matches!(role, Role::Pointer { .. }))
    }
    /// How the parameters and the result of a function take part in its derivatives.
    pub fn shape(&mut self, func: TermId) -> Res<Shape> {
        let v = self.w.view(func)?;
        let mut params = List::new();
        for p in v.params.iter() {
            if !self.w.is_function(p.ty) {
                params.push(self.part(&v, p.ty, p.pass, p.no_diff)?);
            }
        }
        Ok(Shape {
            params,
            result: self.part(&v, v.result, Pass::In, v.no_diff_result)?,
            has_this: v.has_this,
        })
    }
    fn part(&mut self, v: &View, ty: TermId, pass: Pass, no_diff: bool) -> Res<Part> {
        let (cx, args) = (v.cx, v.args);
        let role = self.w.role(cx, ty, no_diff)?;
        let pair = self.w.pair_type(ty, role);
        let dual = match (role, pair) {
            // Nobody can say where the derivative of a plain address would be.
            _ if pass == Pass::Ref => None,
            (Role::Value { differential, .. } | Role::Pointer { differential, .. }, Some(pair)) => {
                let is_pointer = matches!(role, Role::Pointer { .. });
                if is_pointer && self.w.terms.is_pack_type(ty) {
                    self.unsupported(
                        "a pack of pointers with derivatives",
                        "pass the pointers one by one",
                    );
                }
                let (ty, pair) = (self.w.fill(differential, args)?, self.w.fill(pair, args)?);
                Some(Dual {
                    ty: self.w.as_tuple(ty),
                    pair: self.w.as_tuple(pair),
                    is_pointer,
                })
            }
            _ => None,
        };
        let ty = self.w.fill(ty, args)?;
        Ok(Part {
            pass,
            ty: self.w.as_tuple(ty),
            dual,
        })
    }
    /// Whether the way back through a call does something that nobody may leave out.
    pub fn acts_back(&mut self, func: TermId) -> Res<bool> {
        let first = self.w.instance_key(func);
        let mut seen: Set<TermId> = Set::new();
        let mut open = list![func];
        while let Some(func) = open.pop() {
            let key = self.w.instance_key(func);
            let known = self.d.acts.get(&key).copied();
            if known == Some(false) || !seen.insert(key) {
                continue;
            }
            if known == Some(true) || self.calls_back(func, &mut open)? {
                self.d.acts.insert(first, true);
                return Ok(true);
            }
        }
        // Everything that can be reached from here does nothing, so the same is true for each of them.
        for &key in seen.iter() {
            self.d.acts.insert(key, false);
        }
        Ok(false)
    }
    /// Whether the program gives the way back of this function. If not, `next` gets the functions that it calls.
    fn calls_back(&mut self, func: TermId, next: &mut List<TermId>) -> Res<bool> {
        let func = self.w.through(func)?;
        let Term::Ref { sym, .. } = self.w.terms.get(func) else {
            return Ok(false);
        };
        if self.w.is_library(sym) || self.treatment(func, 0)? == Treatment::Constant {
            return Ok(false);
        }
        // Some type may have such a function.
        if self.w.terms.has_opened(func)
            || self.w.custom(Custom::Backward, func)?.is_some()
            || self.w.custom(Custom::Apply, func)?.is_some()
        {
            return Ok(true);
        }
        if let Some(f) = self.source(func)? {
            for id in f.body.walk() {
                let i = f.body.insts[id];
                if i.op == Op::Call && i.flags & flags::NO_DIFF == 0 {
                    next.push(TermId(i.data));
                }
            }
        }
        Ok(false)
    }
    pub fn is_trivial(&mut self, func: TermId) -> Res<bool> {
        match self.w.terms.get(func) {
            Term::Ref { sym, .. } => self.w.is_trivial(sym),
            _ => Ok(false),
        }
    }
    /// Whether derivatives go through the calls of a function because its body stands in their place.
    fn is_in_place(&mut self, func: TermId) -> Res<bool> {
        let Term::Ref { sym, .. } = self.w.terms.get(func) else {
            return Ok(false);
        };
        if let Some(&known) = self.d.in_place.get(&sym) {
            return Ok(known);
        }
        let mut is_in_place = self.w.is_in_place(sym)?;
        if is_in_place {
            // Like 'slangc', this leaves out those that take derivatives themselves or hold code of a target.
            is_in_place = match self.bodies.copying(self.w, sym)? {
                Some(f) => !f.body.insts.iter().any(|(_, i)| match i.op {
                    Op::Asm | Op::Native | Op::NativeRead => true,
                    Op::Call => match self.w.terms.get(TermId(i.data)) {
                        Term::Ref { sym, .. } => self.w.how_derived(sym).is_some(),
                        _ => false,
                    },
                    _ => false,
                }),
                None => false,
            };
        }
        self.d.in_place.insert(sym, is_in_place);
        Ok(is_in_place)
    }
    /// What a call of a function does to derivatives. `flags` are those of the call.
    pub fn treatment(&mut self, func: TermId, flags: u16) -> Res<Treatment> {
        if flags & flags::NO_DIFF != 0 {
            return Ok(Treatment::Constant);
        }
        // `no_diff` cannot take away what the function promises, but the body of one that promises nothing stays where it is.
        let is_wanted = flags & flags::ON_PURPOSE == 0;
        if self.w.takes_part(func)? || is_wanted && self.is_in_place(func)? {
            Ok(Treatment::Differentiable)
        } else {
            Ok(Treatment::Constant)
        }
    }
}
