//! Finds places in differentiable functions where a derivative silently gets lost, and reports them.
//!
//! This looks at the functions as they are written, with their generic parameters, so that a mistake is found even when nobody uses the function.
//! Going backward, it finds the values from which a derivative is expected; a call without a derivative must not give one of them.
//! Going forward, it finds the values that carry a derivative; one of them must not be stored where there is no room for it.

use super::make::const_type;
use slag_base::{Code, Diag, List, Map, Set, Severity, Table, Text, text};
use slag_ir::*;
use slag_lower::{Bodies, is_plain};
use slag_sema::{Derived, GenericsId, Kind, Level, Res, Role, World};

/// Which of the variables that are only read and written as a whole have some property at one point of the program.
type State = List<bool>;

/// What a call means for derivatives.
#[derive(Clone, Debug)]
struct Callee {
    level: Level,
    /// How each argument is passed, and whether it can have a derivative.
    params: List<(Pass, bool)>,
    /// The program says that no derivative is wanted, or no argument could have one.
    is_exempt: bool,
    /// Its derivative can come from somewhere else than the arguments, such as a buffer.
    has_source: bool,
    /// It gives an address together with the address of derivatives, which has no way back.
    gives_pointer: bool,
    is_library: bool,
    /// It belongs to a module that comes with the compiler, which can be another one than that of the library.
    is_given: bool,
    /// It is `detach`: the derivative ends there, although one is expected from the argument.
    detaches: bool,
    /// Its result says that it has no derivative.
    gives_nothing: bool,
    /// It comes with the compiler, and what it puts into its arguments has no derivative, as with some operators that assign.
    ///
    /// What a function of the user does to the derivative of such an argument is up to the user.
    replaces: bool,
    /// What gets lost in a body that has taken the place of the call already.
    lost: List<Loss>,
}

/// A derivative that gets lost in a body that stands in the place of its call.
#[derive(Clone, Debug)]
struct Loss {
    to: End,
    what: Diag,
}

/// On the way to what a derivative gets lost.
#[derive(Clone, Copy, PartialEq, Debug)]
enum End {
    Result,
    /// What the caller finds in a variable that it passes.
    Param(usize),
    /// A place without room for a derivative, whatever the caller does.
    Inside,
}

/// The bodies that stand in the place of calls while one function is checked.
#[derive(Default)]
struct Around {
    /// The functions in whose bodies the current one stands, the checked one first.
    funcs: List<Sym>,
    /// What gets lost in those that have been looked at, by the function with its arguments.
    known: Map<TermId, List<Loss>>,
}

struct Flow<'a> {
    w: &'a mut World,
    body: &'a Body<Generic>,
    /// The types of its values, for the caller when the body stands in the place of a call.
    types: Table<ValueId, TermId>,
    /// What its calls call, likewise.
    callees: Map<InstId, TermId>,
    /// The constraints that say which types are differentiable.
    cx: GenericsId,
    level: Level,
    /// The function gives a value with a derivative.
    gives: bool,
    can: Map<TermId, bool>,
    defs: Table<ValueId, Option<InstId>>,
    /// The number of each variable that is only read and written as a whole.
    wholes: Map<ValueId, usize>,
    /// The addresses of places that have room for a derivative.
    rooms: Table<ValueId, bool>,
    /// The variables of parameters without a derivative that the function writes to.
    muted: Set<ValueId>,
    calls: Map<InstId, Callee>,
    /// Calls that put something without a derivative into a variable from which one is expected, and the argument.
    cuts: Set<(InstId, usize)>,
    /// What the caller expects a derivative from. A function on its own does not know its callers.
    end: End,
    /// From which values a derivative is expected, or which values carry one.
    on: Table<ValueId, bool>,
    /// The states where regions start, and where constructs end.
    starts: Map<RegionId, State>,
    ends: Map<InstId, State>,
    changed: bool,
}

/// Reports what is wrong with derivatives in a function that says that it is differentiable.
pub fn check_derivatives(w: &mut World, bodies: &mut Bodies, sym: Sym) -> Res<()> {
    if !w.is_differentiable(sym)? {
        return Ok(());
    }
    if let Some(&r) = w.hidden_changes.get(&sym) {
        let interface = text!("{}", w.sym_name(w.interface_around(r)));
        let what = text!(
            "the derivative of what '{}' changes gets lost when it is called through '{interface}', which has none for it",
            w.sym_name(sym)
        );
        let d = Diag::error(41025, w.syms[sym].span, what);
        w.diags.push(d.help(text!(
            "let '{interface}' ask for 'IDifferentiable' for the type that is changed, or leave it out there"
        )));
    }
    let level = w.marked_level(sym);
    let cx = w.generics(sym)?;
    check_body(w, bodies, sym, (cx, None), level, &mut Around::default())?;
    Ok(())
}
/// Reports what gets lost in the body of a function.
///
/// When the body stands in the place of a call, the losses are given back instead, because it depends on the caller which of them count.
/// Then the arguments are those of that call, and the constraints are those of the function around.
fn check_body(
    w: &mut World,
    bodies: &mut Bodies,
    sym: Sym,
    (cx, args): (GenericsId, Option<ListId>),
    level: Level,
    around: &mut Around,
) -> Res<List<Loss>> {
    let mut lost = List::new();
    let Some(f) = bodies.copying(w, sym)? else {
        return Ok(lost);
    };
    let is_in_place = !around.funcs.is_empty();
    let before = w.diags.len();
    let sig = w.sig(sym)?;
    let (mut result, no_diff) = {
        let s = &w.sig_table[sig];
        (s.result, s.no_diff_result)
    };
    let walk = f.body.walk();
    let mut types = f.body.values.clone();
    let mut callees = Map::new();
    if let Some(args) = args {
        result = w.fill_agreed(result, args)?;
        for (_, ty) in types.iter_mut() {
            *ty = w.fill_agreed(*ty, args)?;
        }
        for &id in &walk {
            let i = &f.body.insts[id];
            if i.op == Op::Call {
                callees.insert(id, w.fill_callee(TermId(i.data), args)?);
            }
        }
    }
    let gives = w.role(cx, result, no_diff)? != Role::Plain;
    let mut flow = Flow {
        w,
        body: &f.body,
        types,
        callees,
        cx,
        level,
        gives,
        can: Map::new(),
        defs: f.body.definitions(),
        wholes: Map::new(),
        rooms: Table::new(),
        muted: Set::new(),
        calls: Map::new(),
        cuts: Set::new(),
        end: End::Result,
        on: Table::new(),
        starts: Map::new(),
        ends: Map::new(),
        changed: false,
    };
    let sig = &flow.w.sig_table[sig];
    let (has_this, no_diff_this) = (sig.this.is_some(), sig.no_diff_this);
    // Whoever gives a function its derivative from outside knows what that leaves out.
    if has_this && !no_diff_this && !is_in_place && flow.w.speaks_of_derivatives(sym) {
        flow.members_of_this(&walk)?;
    }
    // A function that only has derivatives of its own is not looked into.
    if level == Level::None || flow.goes_back_twice(&walk) {
        flow.take(before, End::Inside, &mut lost, is_in_place);
        return Ok(lost);
    }
    if !is_in_place {
        flow.loops(&walk);
    }
    around.funcs.push(sym);
    let found = flow.find_calls(&walk, bodies, around);
    around.funcs.pop();
    found?;
    flow.take(before, End::Inside, &mut lost, is_in_place);
    let mut given = w_params(flow.w, sym)?;
    if is_in_place {
        // Without a call, there is nobody whom these marks could tell something.
        given.iter_mut().for_each(|no_diff| *no_diff = false);
        flow.find_wholes(&walk, true);
        let params: List<ValueId> = f.body.params().iter().collect();
        for (k, v) in params.into_iter().enumerate() {
            if flow.wholes.contains_key(&v) && flow.can(flow.types[v])? {
                flow.end = End::Param(k);
                flow.expected(&walk)?;
                flow.take(before, flow.end, &mut lost, true);
            }
        }
        flow.end = End::Result;
    }
    flow.find_wholes(&walk, false);
    flow.find_rooms(&walk, &given)?;
    flow.expected(&walk)?;
    flow.take(before, End::Result, &mut lost, is_in_place);
    flow.carried(&walk, &given)?;
    flow.take(before, End::Inside, &mut lost, is_in_place);
    Ok(lost)
}
/// Whether each parameter says that it has no derivative.
fn w_params(w: &mut World, sym: Sym) -> Res<List<bool>> {
    Ok(w.passed_params(sym)?.iter().map(|p| p.no_diff).collect())
}

fn join(into: &mut State, from: &State) -> bool {
    let mut grew = false;
    for (a, &b) in into.iter_mut().zip(from) {
        grew |= b && !*a;
        *a |= b;
    }
    grew
}

impl Flow<'_> {
    fn report(&mut self, code: u32, loc: slag_base::Loc, message: Text, help: Text) {
        let d = Diag::error(code, self.w.sources.token(loc), message);
        self.w.diags.push(d.help(help));
    }
    /// Takes back what was reported, for the caller to decide about.
    fn take(&mut self, before: usize, to: End, lost: &mut List<Loss>, is_in_place: bool) {
        if !is_in_place {
            return;
        }
        for d in self.w.diags.split_off(before).iter() {
            lost.push(Loss {
                to,
                what: d.clone(),
            });
        }
    }
    /// Reports at a call what gets lost in the body that stands in its place.
    fn report_inside(&mut self, id: InstId, to: End) {
        let i = self.body.insts[id];
        let Some(c) = self.calls.get(&id) else {
            return;
        };
        let sym = self.callee(id);
        let name = self.w.title(sym);
        // One of them is enough to find the others.
        if let Some(l) = c.lost.iter().find(|l| l.to == to) {
            let mut d = Diag {
                labels: List::new(),
                notes: List::new(),
                token: None,
                ..l.what.clone()
            };
            d = d
                .label(self.w.sources.token(i.loc), "")
                .note(
                    l.what.span(),
                    text!("the body of '{name}' stands in the place of the call, and the derivative gets lost here"),
                );
            d.notes.extend(l.what.notes.iter().take(SHOWN).cloned());
            self.w.diags.push(d);
        }
    }
    /// The function that a call names.
    fn callee(&self, id: InstId) -> Sym {
        slag_lower::callee_of(self.w, self.called(id))
    }
    fn called(&self, id: InstId) -> TermId {
        let written = TermId(self.body.insts[id].data);
        self.callees.get(&id).copied().unwrap_or(written)
    }
    fn ty(&mut self, v: Val) -> Res<TermId> {
        match v.as_value() {
            Some(v) => Ok(self.types[v]),
            None => const_type(self.w, v.as_const().unwrap_or(TermId::ERROR)),
        }
    }
    /// Whether values of a type have derivatives. An address is asked about its content.
    fn can(&mut self, ty: TermId) -> Res<bool> {
        let ty = match self.w.terms.get(ty) {
            Term::Mode { ty, .. } => ty,
            _ => ty,
        };
        if let Some(&c) = self.can.get(&ty) {
            return Ok(c);
        }
        let c = self.w.role(self.cx, ty, false)? != Role::Plain;
        self.can.insert(ty, c);
        Ok(c)
    }
    fn is_address(&self, ty: TermId) -> bool {
        matches!(self.w.terms.get(ty), Term::Mode { .. })
    }

    // What the function consists of.

    /// Warns about members with derivatives where the type around them has none.
    fn members_of_this(&mut self, walk: &[InstId]) -> Res<()> {
        let this = Val::value(self.body.params().at(0));
        let ty = self.ty(this)?;
        if self.can(ty)? {
            return Ok(());
        }
        for &id in walk {
            let i = self.body.insts[id];
            let Some(&base) = self.body.args(id).first() else {
                continue;
            };
            let loaded = base
                .as_value()
                .and_then(|v| self.defs[v])
                .is_some_and(|d| self.body.insts[d].op == Op::Load && self.body.args(d)[0] == this);
            if base != this && !loaded {
                continue;
            }
            let member = match i.op {
                Op::Field | Op::FieldPtr => self.field(base, i.data)?,
                Op::Call => {
                    let callee = self.callee(id);
                    let around = self.w.syms[callee].parent;
                    (self.w.kind(callee).is_accessor() && self.w.kind(around) == Kind::Property)
                        .then_some(around)
                }
                _ => None,
            };
            let Some(member) = member else {
                continue;
            };
            let ty = match (i.op, i.results.first()) {
                (_, Some(r)) => self.types[r],
                // What is written to a property.
                _ => match self.body.args(id).last() {
                    Some(&v) => self.ty(v)?,
                    None => continue,
                },
            };
            if self.can(ty)? {
                let name = text!("{}", self.w.sym_name(member));
                let d = Diag::warning(
                    31159,
                    self.w.sources.token(i.loc),
                    text!(
                        "'{name}' has no derivative here, because the type around it is not differentiable"
                    ),
                );
                self.w.diags.push(d.help(text!("make the type conform to 'IDifferentiable', or write '[NoDiffThis]' in front of the function if that is intended")));
            }
        }
        Ok(())
    }
    /// Reports calls of functions that go back. Their result is no function of which there is a derivative.
    fn goes_back_twice(&mut self, walk: &[InstId]) -> bool {
        let mut found = false;
        for &id in walk {
            let i = self.body.insts[id];
            if i.op != Op::Call {
                continue;
            }
            let callee = self.callee(id);
            if self.w.how_derived(callee) == Some(Derived::Backward) {
                found = true;
                self.report(
                    38037,
                    i.loc,
                    text!("a function that calls a reverse derivative cannot be differentiated"),
                    text!(
                        "nest 'fwd_diff', or use 'bwd_diff' once on a function that uses 'fwd_diff'"
                    ),
                );
            }
        }
        found
    }
    fn loops(&mut self, walk: &[InstId]) {
        for &id in walk {
            let i = self.body.insts[id];
            if i.op != Op::Loop || i.data != 0 || i.flags & flags::FORCE_UNROLL != 0 {
                continue;
            }
            let repeats = walk.iter().any(|&j| {
                let j = self.body.insts[j];
                j.op == Op::Continue && j.data == id.0
            });
            if repeats {
                self.report(
                    30510,
                    i.loc,
                    text!("a derivative has to know how often this loop runs at most"),
                    text!("write '[MaxIters(n)]' or '[ForceUnroll]' in front of the loop"),
                );
            }
        }
    }
    /// Whether the value of an instruction can have a derivative.
    fn gives_value(&mut self, i: &Inst) -> Res<bool> {
        match i.results.first() {
            Some(r) => self.can(self.types[r]),
            None => Ok(false),
        }
    }
    /// Warns about `no_diff` in front of something that has a derivative, because the source looks as if there were none.
    ///
    /// 'slangc' has a number for this, although it says nothing.
    fn warn_of_mark(&mut self, loc: slag_base::Loc, what: &str) {
        let d = Diag::warning(
            38032,
            self.w.sources.token(loc),
            text!("'no_diff' changes nothing here, because {what} has a derivative"),
        );
        self.w.diags.push(d.help(text!(
            "write 'detach(...)' around it if no derivative is wanted, or remove 'no_diff'"
        )));
    }
    fn find_calls(&mut self, walk: &[InstId], bodies: &mut Bodies, around: &mut Around) -> Res<()> {
        for &id in walk {
            let i = self.body.insts[id];
            if i.op != Op::Call {
                // An element that only a variable can give, because nobody knows which one it is, is still one of a value.
                if i.flags & (flags::ON_PURPOSE | flags::FLAT) == flags::ON_PURPOSE
                    && self.gives_value(&i)?
                    && (i.op == Op::Load || self.has_moving_part(id)?)
                {
                    self.warn_of_mark(i.loc, "this value");
                }
                continue;
            }
            let sym = self.callee(id);
            let args = self.body.args(id);
            if let Term::Param(_) = self.w.terms.get(self.called(id)) {
                // The type of a parameter that takes a function does not say that the function has a derivative.
                let mut params = List::new();
                for &a in args {
                    let ty = self.ty(a)?;
                    params.push((Pass::In, self.can(ty)? && !self.is_constant(a)));
                }
                let is_exempt = i.flags & flags::ON_PURPOSE != 0 || !params.iter().any(|p| p.1);
                self.calls.insert(
                    id,
                    Callee {
                        level: Level::None,
                        params,
                        is_exempt,
                        has_source: !is_exempt,
                        gives_pointer: false,
                        is_library: false,
                        is_given: false,
                        detaches: false,
                        gives_nothing: false,
                        replaces: false,
                        lost: List::new(),
                    },
                );
                continue;
            }
            if sym.is_none() {
                continue;
            }
            let is_in_place = self.w.is_in_place(sym)?;
            let is_early = is_in_place && self.w.is_early(sym)?;
            let mut params = List::new();
            let mut is_exempt = true;
            for (p, &a) in self.w.passed_params(sym)?.iter().zip(args) {
                let ty = self.ty(a)?;
                let can = (is_early || !p.no_diff) && self.can(ty)?;
                is_exempt &= !can || self.is_constant(a);
                params.push((p.pass, can));
            }
            let mut gives_pointer = false;
            for r in i.results.iter() {
                let role = self.w.role(self.cx, self.types[r], false)?;
                gives_pointer |= matches!(role, Role::Pointer { .. });
            }
            let is_library = self.w.is_library(sym);
            let stands_for = self.w.ops.get(&sym).map(|&(op, _)| op);
            let is_given = self.w.comes_with_compiler(sym);
            let mut lost = List::new();
            let level = match stands_for {
                // These are written as operators or conversions, and no function is called.
                Some(op) if is_library && is_plain(op) => Level::Both,
                // The body of such a function has taken the place of the call already.
                // One that calls itself has no end, which is reported when the program is put together.
                _ if is_early => {
                    lost = self.lost_inside(id, sym, bodies, around)?;
                    // Nobody can look into what comes with the compiler, so the function as a whole has no derivative there.
                    let has_none = lost.iter().any(|l| l.to != End::Inside);
                    if is_given {
                        lost.clear();
                    }
                    match is_given && has_none {
                        true => Level::None,
                        false => Level::Both,
                    }
                }
                _ => self.w.level(sym)?,
            };
            let sig = self.w.sig(sym)?;
            let gives_nothing = self.w.sig_table[sig].no_diff_result;
            // Whatever else has none leaves the variable the derivative that it had.
            let replaces = is_given && level == Level::None && is_early;
            let has_source = !is_library && {
                let (is_given, is_pure) = self.w.sources_of_derivative(sym)?;
                !is_pure && (!is_exempt || is_given && !params.iter().any(|p| p.1))
            };
            let detaches = self.w.is_detach(sym);
            let is_on_purpose = i.flags & flags::ON_PURPOSE != 0;
            if is_on_purpose
                && !is_in_place
                && !detaches
                && level >= self.level
                && (has_source || !is_exempt)
                && (self.gives_value(&i)? && !gives_nothing
                    || params.iter().any(|&(p, can)| can && p.writes()))
            {
                self.warn_of_mark(i.loc, &text!("'{}'", self.w.title(sym)));
            }
            self.calls.insert(
                id,
                Callee {
                    level,
                    params,
                    is_exempt: is_exempt || is_on_purpose,
                    has_source,
                    gives_pointer,
                    is_library,
                    is_given,
                    detaches,
                    gives_nothing,
                    replaces,
                    lost,
                },
            );
        }
        Ok(())
    }
    /// What gets lost in the body that has taken the place of a call.
    fn lost_inside(
        &mut self,
        id: InstId,
        sym: Sym,
        bodies: &mut Bodies,
        around: &mut Around,
    ) -> Res<List<Loss>> {
        let func = self.called(id);
        if let Some(known) = around.known.get(&func) {
            return Ok(known.clone());
        }
        if around.funcs.contains(&sym) {
            return Ok(List::new());
        }
        if around.funcs.len() > NESTED {
            let at = self.w.sources.token(self.body.insts[id].loc);
            let what = "derivatives through so many functions with '[__unsafeForceInlineEarly]' that call each other";
            let help = "remove the attribute from some of these functions";
            self.w.diags.push(Diag::unsupported(at, what, help));
            return Ok(List::new());
        }
        let args = match self.w.terms.get(func) {
            Term::Ref { args, .. } => args,
            _ => ListId::EMPTY,
        };
        let like = (self.cx, Some(args));
        let lost = check_body(self.w, bodies, sym, like, self.level, around)?;
        around.known.insert(func, lost.clone());
        Ok(lost)
    }
    /// Whether some operand of an instruction can have a derivative and is no constant. What regions give counts as such.
    fn has_moving_part(&mut self, id: InstId) -> Res<bool> {
        if self.body.insts[id].op.has_regions() {
            return Ok(true);
        }
        for &a in self.body.args(id) {
            let ty = self.ty(a)?;
            if !self.is_address(ty) && self.can(ty)? && !self.is_constant(a) {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Whether an instruction stands for a function without a derivative whose arguments could have one.
    fn is_flat(&mut self, id: InstId) -> Res<bool> {
        let i = self.body.insts[id];
        if i.flags & (flags::FLAT | flags::ON_PURPOSE) != flags::FLAT {
            return Ok(false);
        }
        // Memory that other threads change at the same time has no derivative that somebody could expect.
        if matches!(i.op, Op::Atomic | Op::TexAtomic) {
            return Ok(false);
        }
        self.has_moving_part(id)
    }
    /// Whether a value comes out of a call that wrote it for an argument without an address of its own.
    fn is_written_back(&self, v: Val) -> bool {
        let of = |v: Val| self.defs[v.as_value()?].map(|d| (self.body.insts[d], self.body.args(d)));
        let Some((load, args)) = of(v) else {
            return false;
        };
        load.op == Op::Load
            && args[0].as_value().is_some_and(|a| self.is_copy(a))
            && self.whole(args[0]).is_none()
    }
    /// Whether a value is computed from constants alone.
    fn is_constant(&self, v: Val) -> bool {
        let mut open = List::from([v]);
        // Long chains of constants are folded before, so more steps than this say that it is something else.
        for _ in 0..64 {
            let Some(v) = open.pop() else {
                return true;
            };
            let Some(v) = v.as_value() else {
                continue;
            };
            let Some(d) = self.defs[v] else {
                return false;
            };
            let i = &self.body.insts[d];
            if !is_plain(i.op) || i.args.is_empty() {
                return false;
            }
            open.extend_from_slice(self.body.args(d));
        }
        false
    }
    /// Finds the variables that are only read and written as a whole.
    ///
    /// `with_params` counts those of the caller among them, which are the addresses that the function gets.
    fn find_wholes(&mut self, walk: &[InstId], with_params: bool) {
        self.wholes = Map::new();
        let is_var = |f: &Self, a: ValueId| match f.defs[a] {
            Some(d) => f.body.insts[d].op == Op::Var,
            None => with_params && f.is_address(f.types[a]),
        };
        let mut parts: Table<ValueId, bool> = Table::new();
        parts.resize(self.body.values.len(), false);
        // An address that only leads to loads keeps the variable whole. Uses come after definitions, so going backward sees them first.
        for &id in walk.iter().rev() {
            let i = &self.body.insts[id];
            for (n, a) in self.body.args(id).iter().enumerate() {
                let Some(a) = a.as_value() else {
                    continue;
                };
                let keeps = match i.op {
                    Op::Load => true,
                    Op::Store => n == 0 && is_var(self, a),
                    Op::FieldPtr | Op::ElemPtr => n == 0 && !parts[i.results.at(0)],
                    Op::Call => {
                        is_var(self, a)
                            && (self.replaces(id, n) || self.cuts_off(id, n) || self.leaves(id, a))
                    }
                    _ => false,
                };
                parts[a] |= !keeps;
            }
        }
        for v in self.body.params().iter() {
            if is_var(self, v) && !parts[v] {
                self.wholes.insert(v, self.wholes.len());
            }
        }
        for &id in walk {
            let i = &self.body.insts[id];
            if i.op == Op::Var && !parts[i.results.at(0)] {
                let n = self.wholes.len();
                self.wholes.insert(i.results.at(0), n);
            }
        }
    }
    /// Whether a call puts something without a derivative into an argument.
    fn replaces(&self, id: InstId, n: usize) -> bool {
        let c = self.calls.get(&id);
        c.is_some_and(|c| c.replaces && c.params.get(n) == Some(&(Pass::InOut, true)))
    }
    /// Whether a call leaves the derivative of a copy as it was, which goes back to a place without an address of its own.
    ///
    /// Otherwise the copy would seem to carry one, although there may be no room for it in that place.
    fn leaves(&self, id: InstId, copy: ValueId) -> bool {
        self.calls.get(&id).is_some_and(|c| c.level == Level::None) && self.is_copy(copy)
    }
    /// Whether a variable has no name, as only those have that the compiler makes for an argument.
    fn is_copy(&self, address: ValueId) -> bool {
        let var = self.defs[address].map(|d| self.body.insts[d]);
        var.is_some_and(|i| i.op == Op::Var && i.data == 0)
    }
    /// Whether a derivative gets lost in the body of a call on the way to what the caller finds in an argument.
    fn cuts_off(&self, id: InstId, n: usize) -> bool {
        let c = self.calls.get(&id);
        c.is_some_and(|c| c.lost.iter().any(|l| l.to == End::Param(n)))
    }
    /// The variable that an address points into, if that is only written as a whole.
    fn whole(&self, address: Val) -> Option<usize> {
        let mut v = address.as_value()?;
        loop {
            if let Some(&n) = self.wholes.get(&v) {
                return Some(n);
            }
            let d = self.defs[v]?;
            if !matches!(self.body.insts[d].op, Op::FieldPtr | Op::ElemPtr) {
                return None;
            }
            v = self.body.args(d)[0].as_value()?;
        }
    }
    fn find_rooms(&mut self, walk: &[InstId], no_diff: &[bool]) -> Res<()> {
        self.rooms.resize(self.body.values.len(), false);
        for (v, &no_diff) in self.body.params().iter().zip(no_diff) {
            self.rooms[v] = !no_diff && self.can(self.types[v])?;
        }
        self.find_muted(no_diff);
        for &id in walk {
            let i = self.body.insts[id];
            let Some(r) = i.results.first() else {
                continue;
            };
            let base = self.body.args(id).first().copied();
            let has_room = |f: &Self| {
                base.and_then(Val::as_value)
                    .is_some_and(|b: ValueId| f.rooms[b])
            };
            self.rooms[r] = match i.op {
                Op::Var => !self.muted.contains(&r) && self.can(self.types[r])?,
                Op::ElemPtr => has_room(self),
                // The derivative of a struct leaves out the fields whose types have none.
                Op::FieldPtr => {
                    has_room(self)
                        && self.field_has_room(base, i.data)?
                        && self.can(self.types[r])?
                }
                _ => false,
            };
        }
        Ok(())
    }
    /// Lowering stores a parameter that is written to in a variable with its name, before anything else.
    fn find_muted(&mut self, no_diff: &[bool]) {
        let names = &self.body.names;
        for &id in self.body.insts_of(self.body.root) {
            if self.body.insts[id].op != Op::Store {
                continue;
            }
            let args = self.body.args(id);
            let (Some(var), Some(from)) = (args[0].as_value(), args[1].as_value()) else {
                continue;
            };
            let mut params = self.body.params().iter().zip(no_diff);
            if params.any(|(p, &no_diff)| p == from && no_diff)
                && names.get(&var) == names.get(&from)
            {
                self.muted.insert(var);
            }
        }
    }
    /// The struct behind a value or an address.
    fn struct_at(&mut self, base: Val) -> Res<Option<Sym>> {
        let ty = self.ty(base)?;
        let ty = match self.w.terms.get(ty) {
            Term::Mode { ty, .. } => ty,
            _ => ty,
        };
        Ok(self.w.head(ty).map(|(s, _)| s))
    }
    /// The declaration of a field. `None` for the base and for types that have no declared fields.
    fn field(&mut self, base: Val, n: u32) -> Res<Option<Sym>> {
        let Some(sym) = self.struct_at(base)? else {
            return Ok(None);
        };
        let bases = self.w.struct_base(sym)?.is_some() as u32;
        let own = self.w.fields_of(sym)?;
        Ok(n.checked_sub(bases)
            .and_then(|i| own.get(i as usize).copied()))
    }
    fn field_has_room(&mut self, base: Option<Val>, n: u32) -> Res<bool> {
        let Some(base) = base else {
            return Ok(false);
        };
        let Some(sym) = self.struct_at(base)? else {
            return Ok(false);
        };
        let known = &self.w.known;
        if [known.tuple, known.optional, known.pair, known.ptr_pair].contains(&sym) {
            return Ok(true);
        }
        Ok(self
            .field(base, n)?
            .is_none_or(|f| self.w.has_derivative(f)))
    }

    // Both directions.

    fn nothing(&self) -> State {
        let mut s = State::new();
        s.resize(self.wholes.len(), false);
        s
    }
    fn set(&mut self, v: Val) -> Res<()> {
        let ty = self.ty(v)?;
        if let Some(v) = v.as_value()
            && !self.on[v]
            && !self.is_address(ty)
            && self.can(ty)?
        {
            self.on[v] = true;
            self.changed = true;
        }
        Ok(())
    }
    fn is_on(&self, v: Val) -> bool {
        v.as_value().is_some_and(|v| self.on[v])
    }
    fn start(&self, r: RegionId) -> State {
        self.starts
            .get(&r)
            .cloned()
            .unwrap_or_else(|| self.nothing())
    }
    fn end(&self, i: InstId) -> State {
        self.ends.get(&i).cloned().unwrap_or_else(|| self.nothing())
    }
    fn reach_start(&mut self, r: RegionId, s: &State) {
        let mut have = self.start(r);
        self.changed |= join(&mut have, s);
        self.starts.insert(r, have);
    }
    fn reach_end(&mut self, i: InstId, s: &State) {
        let mut have = self.end(i);
        self.changed |= join(&mut have, s);
        self.ends.insert(i, have);
    }
    /// What still carries a derivative where the paths through an instruction meet.
    ///
    /// Upstream gives up what is in a parameter without a derivative there, and does not call that a loss.
    fn joined(&self, by: InstId, s: &State) -> State {
        let mut s = s.clone();
        for &v in self.muted.iter() {
            if let Some(&n) = self.wholes.get(&v)
                && s[n]
                && self.writes(by, v)
            {
                s[n] = false;
            }
        }
        s
    }
    /// Whether something inside of an instruction writes to a variable that is only written as a whole.
    fn writes(&self, by: InstId, var: ValueId) -> bool {
        let mut open = List::from([by]);
        while let Some(id) = open.pop() {
            let i = &self.body.insts[id];
            if i.op == Op::Store && self.body.args(id)[0] == Val::value(var) {
                return true;
            }
            for r in i.regions.iter() {
                open.extend_from_slice(self.body.insts_of(r));
            }
        }
        false
    }
    fn reset(&mut self) {
        self.on = Table::new();
        self.on.resize(self.body.values.len(), false);
        self.starts = Map::new();
        self.ends = Map::new();
    }
    /// Whether a `switch` can go past all of its cases, or a pack has no elements.
    fn can_miss(&self, id: InstId) -> bool {
        match self.body.insts[id].op {
            Op::Switch => !self.body.cases_of(id).iter().any(|c| c.default),
            Op::Expand => true,
            _ => false,
        }
    }

    // Backward: from which values is a derivative expected?

    fn expected(&mut self, walk: &[InstId]) -> Res<()> {
        self.reset();
        loop {
            self.changed = false;
            let end = self.nothing();
            self.up(self.body.root, None, end)?;
            if !self.changed {
                break;
            }
        }
        for &id in walk {
            let i = self.body.insts[id];
            let is_wanted = i.results.first().is_some_and(|r| self.on[r]);
            let is_cut = (0..i.args.len()).any(|k| self.cuts.contains(&(id, k)));
            let Some(c) = self.calls.get(&id).cloned() else {
                if is_wanted && self.is_flat(id)? {
                    let severity = match i.op {
                        // Upstream accepts it without a word, and the derivative is zero.
                        Op::BitCast => Severity::Warning,
                        _ => Severity::Error,
                    };
                    let what =
                        text!("the derivative gets lost here, because this function has none");
                    let at = self.w.sources.token(i.loc);
                    let d = Diag::new(severity, Code::upstream(41022), at, what);
                    self.w.diags.push(d.help(text!(
                        "write 'no_diff' in front of the call if no derivative is wanted"
                    )));
                }
                continue;
            };
            if !c.is_exempt && is_wanted && !c.gives_nothing {
                self.report_inside(id, End::Result);
            }
            for k in 0..i.args.len() {
                if !c.is_exempt && self.cuts.contains(&(id, k)) {
                    self.report_inside(id, End::Param(k));
                }
            }
            let needed = if c.gives_pointer {
                Level::Forward
            } else {
                self.level
            };
            let is_lost = is_wanted && !c.gives_nothing || is_cut;
            if !is_lost || c.is_exempt || c.level >= needed {
                continue;
            }
            let sym = self.callee(id);
            let (name, or) = if let Term::Param(_) = self.w.terms.get(self.called(id)) {
                (
                    text!("the type of a function in a parameter"),
                    text!("take a value of 'IDifferentiableFunc' instead of a function"),
                )
            } else if self.w.is_lambda(sym) {
                (
                    text!("a lambda"),
                    text!("call a function with '[Differentiable]' instead"),
                )
            } else {
                let name = text!("'{}'", self.w.title(sym));
                // Nobody can change a function that comes with the compiler.
                let or = match c.is_given {
                    true => text!("call it in a function that names a '[BackwardDerivative]'"),
                    false => text!("mark {name} with '[Differentiable]'"),
                };
                (name, or)
            };
            let which = match needed {
                Level::Both => "reverse",
                _ => "forward",
            };
            let help = match is_cut {
                true => text!("write the assignment out, as in 'x = x + y'"),
                false => text!(
                    "write 'no_diff' in front of the call if no derivative is wanted, or {or}"
                ),
            };
            self.report(
                41022,
                i.loc,
                text!("the derivative gets lost here, because {name} has no {which} derivative"),
                help,
            );
        }
        Ok(())
    }
    /// Follows a region from its end to its start. `next` is the case after this one.
    fn up(&mut self, r: RegionId, next: Option<RegionId>, end: State) -> Res<()> {
        let mut s = end;
        for &id in self.body.insts_of(r).iter().rev() {
            self.w.meter.work(1);
            let i = self.body.insts[id];
            let args = self.body.args(id);
            match i.op {
                Op::Return => {
                    s = self.nothing();
                    if let End::Param(k) = self.end {
                        let v = self.body.params().at(k);
                        if let Some(&n) = self.wholes.get(&v) {
                            s[n] = true;
                        }
                    } else if self.gives {
                        for &a in args {
                            self.set(a)?;
                        }
                    }
                }
                Op::Unreachable => s = self.nothing(),
                Op::Break => {
                    let target = InstId(i.data);
                    s = self.end(target);
                    if self.body.insts[target].op == Op::Expand {
                        // The next element may follow.
                        join(&mut s, &self.start(self.body.insts[target].regions.at(0)));
                    }
                    for (&a, r) in args.iter().zip(self.body.insts[target].results.iter()) {
                        if self.on[r] {
                            self.set(a)?;
                        }
                    }
                }
                Op::Continue => s = self.start(self.body.insts[InstId(i.data)].regions.at(1)),
                Op::Next => s = self.start(self.body.insts[InstId(i.data)].regions.at(0)),
                Op::Fallthrough => s = next.map_or_else(|| self.nothing(), |r| self.start(r)),
                op if op.has_regions() => {
                    self.reach_end(id, &s);
                    let mut before = if self.can_miss(id) { s } else { self.nothing() };
                    let mut next = None;
                    for r in i.regions.iter().rev() {
                        let none = self.nothing();
                        self.up(r, next, none)?;
                        next = Some(r);
                        // The second region of a loop only runs after the first.
                        if op != Op::Loop || r == i.regions.at(0) {
                            join(&mut before, &self.start(r));
                        }
                    }
                    s = before;
                }
                Op::Var => {
                    if let Some(&n) = self.wholes.get(&i.results.at(0)) {
                        s[n] = false;
                    }
                }
                Op::Load => {
                    if let Some(n) = self.whole(args[0]) {
                        s[n] |= self.on[i.results.at(0)];
                    }
                }
                Op::Store => {
                    if let Some(n) = self.whole(args[0]) {
                        if s[n] {
                            self.set(args[1])?;
                        }
                        s[n] = false;
                    }
                }
                Op::Call => {
                    let Some(c) = self.calls.get(&id).cloned() else {
                        continue;
                    };
                    let is_wanted =
                        !c.gives_nothing && i.results.first().is_some_and(|r| self.on[r]);
                    for (k, &a) in args.iter().enumerate() {
                        if (self.replaces(id, k) || self.cuts_off(id, k))
                            && let Some(n) = self.whole(a)
                        {
                            if s[n] && i.flags & flags::ON_PURPOSE == 0 {
                                self.cuts.insert((id, k));
                            }
                            s[n] = false;
                        }
                    }
                    if i.flags & flags::ON_PURPOSE != 0 || c.level < self.level && !is_wanted {
                        continue;
                    }
                    if c.level < self.level && c.is_exempt {
                        continue;
                    }
                    for (&a, (_, can)) in args.iter().zip(c.params) {
                        if can {
                            self.set(a)?;
                        }
                    }
                }
                _ => {
                    if !is_exempt(&i) && i.results.iter().any(|r| self.on[r]) {
                        for &a in args {
                            self.set(a)?;
                        }
                    }
                }
            }
        }
        self.reach_start(r, &s);
        Ok(())
    }

    // Forward: which values carry a derivative?

    fn carried(&mut self, walk: &[InstId], no_diff: &[bool]) -> Res<()> {
        self.reset();
        for (v, &no_diff) in self.body.params().iter().zip(no_diff) {
            if !no_diff {
                self.set(Val::value(v))?;
            }
        }
        loop {
            self.changed = false;
            self.down(self.body.root, None)?;
            if !self.changed {
                break;
            }
        }
        for &id in walk {
            let i = self.body.insts[id];
            let args = self.body.args(id);
            let has_room = |f: &Self, a: Val| a.as_value().is_some_and(|a| f.rooms[a]);
            if matches!(i.op, Op::Store | Op::StoreSwizzle) {
                let kept = self.whole(args[0]).is_some() || has_room(self, args[0]);
                if self.is_on(args[1]) && !kept && self.is_written_back(args[1]) {
                    self.report(41025, i.loc, text!("{WRITTEN}"), text!("{COPY}"));
                } else if self.is_on(args[1]) && !kept {
                    self.report(
                        41031,
                        i.loc,
                        text!("the derivative gets lost, because there is no room for it where this value goes"),
                        text!("write 'detach(...)' around the value if no derivative is wanted"),
                    );
                }
            }
            if self.enters_matrix(id)? {
                self.report(
                    41031,
                    i.loc,
                    text!(
                        "the derivative gets lost, because a cooperative matrix has no room for it"
                    ),
                    text!("write 'detach(...)' around the value if no derivative is wanted"),
                );
            }
            let Some(c) = self.calls.get(&id).cloned() else {
                continue;
            };
            if c.level == Level::None || i.flags & flags::ON_PURPOSE != 0 {
                continue;
            }
            let passes =
                |(&a, &(p, can)): (&Val, &(Pass, bool))| can && p != Pass::Out && self.is_on(a);
            if args.iter().zip(&c.params).any(passes) {
                self.report_inside(id, End::Inside);
            }
            for (&a, (pass, can)) in args.iter().zip(c.params) {
                let writes = matches!(pass, Pass::Out | Pass::InOut | Pass::Ref);
                if can && writes && !has_room(self, a) {
                    self.report(41025, i.loc, text!("{WRITTEN}"), text!("{COPY}"));
                }
            }
        }
        Ok(())
    }
    /// Whether an instruction or call puts a value that carries a derivative into a cooperative matrix.
    ///
    /// Nobody can write a matrix type with a derivative, so without a report the result would be silently wrong.
    /// A function that says that it has a derivative is looked into itself.
    fn enters_matrix(&mut self, id: InstId) -> Res<bool> {
        let i = self.body.insts[id];
        let args = self.body.args(id);
        let own = self.calls.get(&id).filter(|c| !c.is_library);
        if own.is_some_and(|c| c.level >= self.level) {
            return Ok(false);
        }
        if i.op.has_regions()
            || i.flags & (flags::NO_DIFF | flags::ON_PURPOSE) != 0
            || !args.iter().any(|&a| self.is_on(a))
        {
            return Ok(false);
        }
        if i.results.iter().any(|r| self.is_matrix(self.types[r])) {
            return Ok(true);
        }
        let changed = args.first().filter(|_| i.op == Op::Call);
        Ok(match changed {
            Some(&a) => match self.ty(a).map(|t| self.w.terms.get(t))? {
                Term::Mode { ty, .. } => self.is_matrix(ty),
                _ => false,
            },
            None => false,
        })
    }
    fn is_matrix(&self, ty: TermId) -> bool {
        match self.w.terms.get(ty) {
            Term::Ref { sym, .. } => {
                let magic = self.w.magic.get(&sym);
                magic.is_some_and(|&m| self.w.name(m) == "coopmat")
            }
            _ => false,
        }
    }
    fn down(&mut self, r: RegionId, next: Option<RegionId>) -> Res<()> {
        let mut s = self.start(r);
        for &id in self.body.insts_of(r) {
            self.w.meter.work(1);
            let i = self.body.insts[id];
            let args = self.body.args(id);
            match i.op {
                Op::Break => {
                    let target = InstId(i.data);
                    let s = self.joined(target, &s);
                    self.reach_end(target, &s);
                    if self.body.insts[target].op == Op::Expand {
                        self.reach_start(self.body.insts[target].regions.at(0), &s);
                    }
                    for (&a, r) in args.iter().zip(self.body.insts[target].results.iter()) {
                        if self.is_on(a) {
                            self.set(Val::value(r))?;
                        }
                    }
                }
                Op::Continue | Op::Next => {
                    let n = usize::from(i.op == Op::Continue);
                    let to = InstId(i.data);
                    let s = self.joined(to, &s);
                    self.reach_start(self.body.insts[to].regions.at(n), &s);
                }
                Op::Fallthrough => {
                    // Upstream copies the next case, so no paths meet there.
                    if let Some(r) = next {
                        self.reach_start(r, &s);
                    }
                }
                op if op.has_regions() => {
                    if self.can_miss(id) {
                        self.reach_end(id, &self.joined(id, &s));
                    }
                    if op == Op::Loop {
                        s = self.joined(id, &s);
                    }
                    for (n, r) in i.regions.iter().enumerate() {
                        if op != Op::Loop || n == 0 {
                            self.reach_start(r, &s);
                        }
                        let next = (n + 1 < i.regions.len()).then(|| i.regions.at(n + 1));
                        self.down(r, next)?;
                    }
                    s = self.end(id);
                }
                Op::Var => {
                    if let Some(&n) = self.wholes.get(&i.results.at(0)) {
                        s[n] = false;
                    }
                }
                Op::Load => {
                    let carries = match self.whole(args[0]) {
                        Some(n) => s[n],
                        None => args[0].as_value().is_some_and(|a| self.rooms[a]),
                    };
                    if carries && i.flags & flags::NO_DIFF == 0 {
                        self.set(Val::value(i.results.at(0)))?;
                    }
                }
                Op::Store => {
                    if let Some(n) = self.whole(args[0]) {
                        s[n] = self.is_on(args[1]);
                    }
                }
                _ => {
                    let mut carries = args.iter().any(|&a| self.is_on(a));
                    if let Some(c) = self.calls.get(&id) {
                        carries = !c.detaches
                            && !c.gives_nothing
                            && c.level >= self.level
                            && (c.has_source
                                || args
                                    .iter()
                                    .zip(&c.params)
                                    .any(|(&a, &(p, can))| can && p != Pass::Out && self.is_on(a)));
                    }
                    for (k, &a) in args.iter().enumerate() {
                        let params = self.calls.get(&id).map(|c| &c.params);
                        let is_new = params
                            .and_then(|p| p.get(k))
                            .is_some_and(|p| p.0 == Pass::Out);
                        if is_new && let Some(n) = self.whole(a) {
                            s[n] = false;
                        }
                    }
                    // What `no_diff` reads from a variable and what a function without a derivative gives has none that could get lost.
                    if carries && !is_exempt(&i) && !super::is_flat(&i) {
                        for r in i.results.iter() {
                            self.set(Val::value(r))?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

/// How many bodies may stand inside each other.
const NESTED: usize = 32;
/// How many of these bodies a message shows.
const SHOWN: usize = 7;

const WRITTEN: &str = "the derivative gets lost, because there is no room for it in the variable that this call writes";
const COPY: &str = "pass a local variable, and copy it afterwards";

/// Whether the program says at a function that the derivative of what it gives may get lost.
fn is_exempt(i: &Inst) -> bool {
    i.flags & flags::ON_PURPOSE != 0 && !is_plain(i.op)
}
