//! From a checked tree to generic IR.
//!
//! Variables become memory, and control flow becomes regions. Nothing here depends on the target.

mod asm;
mod bits;
mod errors;

use crate::demand::{self, Demand};
use crate::flat::is_flat;
use crate::lost::{Holder, Write};
use crate::references::{Exit, Outline, Told, check_references};
use crate::unset::{Globals, check_unset};
use errors::Tried;
use slag_base::{Diag, List, Loc, Map, Name, Range, Set, Span, Table, text};
use slag_ir::{
    Atomic, Body, Builder, Calc, Generic, InstId, ListId, Op, Operand, Pass, Scalar, Swizzle, Sym,
    Term, TermId, Val, ValueId, flags,
};
use slag_sema::{
    Bits, Checked, GenericsId, JumpId, Kind, LocalId, NodeId, NodeKind, ParamKind, Picks, RefId,
    Res, Step, StepId, Take, Tree, World,
};

/// A function whose generic parameters are still open.
#[derive(Clone, Debug)]
pub struct GenericFunc {
    /// `this` comes first when there is one.
    pub params: List<GenericParam>,
    pub result: TermId,
    pub body: Body<Generic>,
    pub span: Span,
}

impl GenericFunc {
    pub fn bytes(&self) -> usize {
        let GenericFunc {
            params,
            result: _,
            body,
            span: _,
        } = self;
        params.bytes() + body.bytes()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GenericParam {
    pub name: Name,
    /// Where the source declares it.
    pub loc: Loc,
    pub pass: Pass,
    /// The type of the value, also when the parameter is an address.
    pub ty: TermId,
}

/// Where a variable is.
#[derive(Clone, Copy, Debug)]
enum Slot {
    /// It never changes, so there is no memory for it.
    Value(Val),
    Var(Val),
}

/// The way from a variable to the part of it that an expression means.
#[derive(Clone, Copy, Debug)]
enum Part {
    Field(u32),
    /// The fields with these numbers, as a tuple.
    Fields(ListId),
    /// The index, and the place of its brackets.
    Elem(Val, Loc),
    Swizzle(Swizzle),
    Picks(Picks),
    /// The same number under another type.
    Retype,
    /// The value inside of one that has an interface as its type.
    Open,
    /// Some bits of an integer, as an integer of another type.
    Bits(Bits),
}

#[derive(Clone, Debug)]
enum Root {
    Address(Val),
    Value(Val),
    /// A property or subscript with functions that read and write it.
    Access {
        member: TermId,
        args: List<Val>,
    },
}

/// What a place is for. This decides which accessors of a property or subscript are called.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Wants {
    /// Only its value.
    Value,
    /// To write all of it.
    Whole,
    /// To write a part of it, or its address.
    Address,
    /// Its address, for whoever calls this function. Nothing is written here.
    Returned,
}

impl Wants {
    /// What the place is for that this one is a part of.
    fn around(self) -> Wants {
        match self {
            Wants::Whole => Wants::Address,
            _ => self,
        }
    }
    /// What the object is for whose accessor gives this place.
    fn object(self) -> Wants {
        match self {
            Wants::Address => Wants::Whole,
            _ => self,
        }
    }
}

/// A variable that stands for a place without an address.
#[derive(Clone, Debug)]
struct Copied {
    place: Place,
    temp: Val,
    ty: TermId,
}
/// `data` of a [`Op::PtrCast`] that stands for `__getAddress`.
pub const STRICT: u32 = 1;
/// `data` of a [`Op::PtrCast`] of a place that a function may change.
///
/// The result is the address itself where others see the memory, because a copy would undo what they write during the call.
/// It is also the address where the function may keep it.
/// Elsewhere it is a new variable.
/// The place is copied into it before the call and back afterwards, and expansion drops these copies when nothing was copied.
pub const BORROWED: u32 = 2;

/// Something that can be read and perhaps written. Everything on the way to it has been computed once.
#[derive(Clone, Debug)]
struct Place {
    root: Root,
    ty: TermId,
    /// The steps from the root, each with the type that it leads to.
    parts: List<(Part, TermId)>,
    loc: Loc,
    /// Where the source names the root.
    named: Loc,
    /// What is written here has to be computed as the source says.
    precise: bool,
    /// The copies that the root leads into, because an accessor needs the address of an object that has none.
    /// Whatever is written here is lost unless they are copied back afterwards.
    back: List<Copied>,
}

impl Place {
    fn has_address(&self) -> bool {
        matches!(self.root, Root::Address(_))
            && self
                .parts
                .iter()
                .all(|(part, _)| matches!(part, Part::Field(_) | Part::Elem(..)))
    }
    /// Whether reading the place gives what was written to it.
    fn gives_back(&self) -> bool {
        !matches!(self.root, Root::Access { .. })
            && !self.parts.iter().any(|(p, _)| matches!(p, Part::Bits(_)))
    }
    /// It has an address, or it is one component of a vector or matrix with an address.
    ///
    /// A function gets such a place itself, so it sees what the other arguments have done to it.
    /// Of every other place it gets a copy, which is made when its turn among the arguments comes.
    fn is_in_memory(&self) -> bool {
        matches!(self.root, Root::Address(_))
            && self.back.is_empty()
            && self.parts.iter().all(|(part, _)| match part {
                Part::Field(_) | Part::Elem(..) | Part::Retype => true,
                Part::Swizzle(m) => m.len() == 1,
                Part::Picks(p) => p.len() == 1,
                _ => false,
            })
    }
}

/// What a jump leaves or repeats.
#[derive(Clone, Copy, Debug)]
struct Target {
    inst: InstId,
    /// The deferred statements that were waiting when the statement began.
    defers: usize,
}

pub(crate) struct Lower<'a> {
    pub(crate) w: &'a mut World,
    /// The generic parameters of the function.
    cx: GenericsId,
    t: &'a Tree,
    pub(crate) b: Builder<Generic>,
    locals: Table<LocalId, Option<Slot>>,
    /// Variables that something writes to after their declaration.
    written: Table<LocalId, bool>,
    this: Option<Slot>,
    current: Option<Val>,
    last_call: Option<InstId>,
    jumps: Map<JumpId, Target>,
    defers: List<StepId>,
    /// The type that a constructor makes.
    makes: Option<TermId>,
    result: TermId,
    /// The type of the errors that the function throws. `void` when it does not.
    throws: TermId,
    /// `return` gives the address of a place, not its value.
    returns_place: bool,
    /// What the function gives has to be computed as the source says.
    precise: bool,
    /// The values of first operands that [`Lower::value`] has calculated before the operator itself.
    ready: List<(NodeId, Val)>,
    /// The regions that are open, each with a number of its own.
    regions: List<u32>,
    region_count: u32,
    /// The region in which each variable was declared.
    declared_in: Table<LocalId, u32>,
    /// Variables that are used outside of the region of their declaration, such as in another `case`.
    escaping: &'a mut Set<LocalId>,
    exits: List<Exit>,
    told: Told,
    /// A constructor of a class gives another object than the one that it has made.
    replaces_object: bool,
    /// Every variable of the source gets memory, also one that never changes, so that a debugger can show it.
    /// The code reads the values as if there were no such memory.
    shows: bool,
}

/// Turns the body of a function into generic IR. `None` when it has none.
pub(crate) fn lower_function(
    w: &mut World,
    s: Sym,
    shows: bool,
    globals: &mut Globals,
    writes: &mut List<(Sym, Write)>,
) -> Res<Option<GenericFunc>> {
    // Calls name the first declaration, and the body may be at another one.
    // A body for a single target is asked for by its own declaration.
    let s = match w.decl(s).body {
        Some(_) => s,
        None => w.definition_of(s)?,
    };
    // A module from source can name an instruction by the text for the target in its body. Nobody runs that body.
    if w.ops.contains_key(&s) {
        return instruction(w, s);
    }
    let before = w.diags.errors();
    let Some(checked) = w.check_body(s)? else {
        return instruction(w, s);
    };
    // The tree of a wrong body has holes.
    if w.diags.errors() > before {
        return Ok(None);
    }
    // A variable that turns out to be used outside of its region is declared at the start of the function the next time.
    let mut escaping = Set::new();
    loop {
        let known = escaping.len();
        let f = lower_checked(w, s, &checked, shows, &mut escaping)?;
        if escaping.len() == known {
            for u in &checked.unreached {
                let d = u.message(w);
                w.diags.push(d);
            }
            let Some((mut f, outline)) = f else {
                return Ok(None);
            };
            if !w.has(s, slag_sema::flag::LIBRARY) {
                check_references(w, &f, &outline)?;
                check_unset(w, s, &f, &outline, globals)?;
                crate::known::check(w, &f.body);
                for l in demand::check(w, s, &f, &outline)? {
                    f.body.insts[l].flags |= flags::UNROLL | flags::FORCE_UNROLL;
                }
                writes.extend(outline.told.writes.into_iter().map(|at| (s, at)));
            }
            return Ok(Some(f));
        }
    }
}
/// The body of a function that only names an instruction.
fn instruction(w: &mut World, s: Sym) -> Res<Option<GenericFunc>> {
    let Some((op, operands)) = w.named_instruction(s) else {
        return crate::elements::body(w, s);
    };
    let sig = w.sig(s)?;
    let sig = w.sig_table[sig].clone();
    // The value of a method is the first operand.
    let this = sig.this.map(|pass| GenericParam {
        name: w.names.add("this"),
        loc: Loc::NONE,
        pass,
        ty: sig.this_type,
    });
    let given = sig.params.iter().map(|p| GenericParam {
        name: p.name,
        loc: p.span.start,
        pass: p.pass,
        ty: p.ty,
    });
    let params: List<GenericParam> = this.into_iter().chain(given).collect();
    // The instruction gives only the value, but callers of a function that throws expect more.
    let is_plain = sig.throws == TermId::VOID && params.iter().all(|p| p.pass == Pass::In);
    if !is_plain || params.len() != operands {
        return Ok(None);
    }
    let types: List<TermId> = params.iter().map(|p| p.ty).collect();
    let mut b = Builder::new(&types);
    let args: List<Val> = (0..operands).map(|k| b.param(k)).collect();
    let value = b.val(op, 0, &args, sig.result);
    b.emit(Op::Return, 0, &[value], &[]);
    Ok(Some(GenericFunc {
        params,
        result: sig.result,
        body: b.finish(),
        span: w.syms[s].span,
    }))
}

fn lower_checked(
    w: &mut World,
    s: Sym,
    checked: &Checked,
    shows: bool,
    escaping: &mut Set<LocalId>,
) -> Res<Option<(GenericFunc, Outline)>> {
    let Checked {
        tree, params, root, ..
    } = checked;
    let Some(root) = *root else {
        return Ok(None);
    };
    let sig = w.sig(s)?;
    let sig = w.sig_table[sig].clone();
    let ctor = w.kind(s) == Kind::Ctor;
    let returns_place = w.gives_place(s)?;

    let mut list: List<GenericParam> = List::new();
    if let Some(pass) = sig.this {
        list.push(GenericParam {
            name: w.names.add("this"),
            loc: w.syms[s].span.start,
            pass,
            ty: sig.this_type,
        });
    }
    // A function is no value here, because the generic arguments say which one it is.
    let takes_value = |w: &World, p: &slag_sema::Param| !w.is_function(p.ty);
    for p in sig.params.iter().filter(|p| takes_value(w, p)) {
        list.push(GenericParam {
            name: p.name,
            loc: p.span.start,
            pass: p.pass,
            ty: p.ty,
        });
    }
    let types: List<TermId> = list
        .iter()
        .map(|p| match p.pass {
            Pass::In => p.ty,
            _ => w.terms.add(Term::Mode {
                pass: Pass::Ref,
                ty: p.ty,
            }),
        })
        .collect();
    let mut locals = Table::new();
    locals.resize(tree.locals.len(), None);
    let mut written = Table::new();
    written.resize(tree.locals.len(), false);
    let mut declared_in = Table::new();
    declared_in.resize(tree.locals.len(), 0);
    let early: List<LocalId> = escaping.iter().copied().collect();
    let cx = w.generics(s)?;
    let precise = w.has(s, slag_sema::flag::PRECISE);
    let mut l = Lower {
        w,
        cx,
        t: tree,
        b: Builder::new(&types),
        locals,
        written,
        this: None,
        current: None,
        last_call: None,
        jumps: Map::new(),
        defers: List::new(),
        makes: ctor.then_some(sig.this_type),
        result: if ctor { sig.this_type } else { sig.result },
        throws: sig.throws,
        returns_place,
        precise,
        ready: List::new(),
        regions: List::from([0]),
        region_count: 1,
        declared_in,
        escaping,
        exits: List::new(),
        told: Told::default(),
        replaces_object: false,
        shows,
    };
    let span = l.w.syms[s].span;
    l.b.loc = span.start;
    crate::native::add_headers(l.w, s, &mut l.b);
    l.find_written()?;
    let first = sig.this.is_some() as usize;
    if let Some(pass) = sig.this {
        let v = l.b.param(0);
        let GenericParam { name, loc, ty, .. } = list[0];
        l.b.name(v, name);
        l.this = Some(if pass == Pass::In {
            l.show(name, ty, loc, v);
            Slot::Value(v)
        } else {
            Slot::Var(v)
        });
    } else if ctor {
        l.start_constructor(sig.this_type)?;
    }
    let made = match l.this {
        // Which object is meant by `this` is not followed further when it changes.
        _ if l.replaces_object => None,
        Some(Slot::Value(v) | Slot::Var(v)) if ctor => v.as_value(),
        _ => None,
    };
    let values: List<LocalId> = params
        .iter()
        .filter(|&p| !l.w.is_function(l.t.locals[p].ty))
        .collect();
    for (i, local) in values.into_iter().enumerate() {
        let v = l.b.param(first + i);
        let p = list[first + i];
        l.b.name(v, p.name);
        let slot = match p.pass {
            Pass::In if l.written[local] => {
                let a = l.own_variable(p.name, p.ty, p.loc);
                let v = l.kept(local, v);
                l.b.emit(Op::Store, 0, &[a, v], &[]);
                Slot::Var(a)
            }
            Pass::In => {
                let v = l.kept(local, v);
                l.show(p.name, p.ty, p.loc, v);
                Slot::Value(v)
            }
            _ => Slot::Var(v),
        };
        l.locals[local] = Some(slot);
        l.open_box(local);
    }
    l.told.has_outs = list.iter().any(|p| p.pass == Pass::Out);
    for local in early {
        let v = l.t.locals[local];
        let a = l.own_variable(v.name, v.ty, v.span.start);
        l.told.begin(a, v.span, true);
        l.locals[local] = Some(Slot::Var(a));
    }
    l.step(root)?;
    if !l.b.ended() {
        if ctor || sig.result == TermId::VOID {
            l.leave_function(None)?;
            if let Some(e) = l.exits.last_mut() {
                e.is_end = true;
            }
        } else if !sig.result.is_error() {
            let name = text!("{}", l.w.sym_name(s));
            let what = text!("'{name}' can end without returning a value");
            // Language version 202c makes a mistake of it.
            let d = match l.w.version_of(s) >= 2027 {
                true => Diag::error(40025, span, what),
                false => Diag::warning(41010, span, what),
            };
            l.w.diags.push(d.help("add a 'return' at the end"));
            // Some targets refuse this, but only of functions that the program reaches.
            let end = l.b.emit(Op::Unreachable, 0, &[], &[]);
            l.b.set_flags(end, flags::NO_RETURN);
        }
    }
    let result = match ctor {
        true => sig.this_type,
        false if returns_place => l.address_type(sig.result),
        false => l.w.returned(sig.result, sig.throws),
    };
    let outline = Outline {
        this: made,
        exits: core::mem::take(&mut l.exits),
        told: core::mem::take(&mut l.told),
        end: match ctor {
            true => span.start,
            false => end_of(l.w, s).unwrap_or(span.start),
        },
        makes_struct: ctor && !l.w.is_class(sig.this_type),
    };
    let f = GenericFunc {
        params: list,
        result,
        body: l.b.finish(),
        span,
    };
    Ok(Some((f, outline)))
}

/// The place of the brace that closes the body of a function.
fn end_of(w: &World, s: Sym) -> Option<Loc> {
    let d = &w.syms[s];
    let unit = &w.units[d.unit];
    let last = unit.ast.decls[d.decl].body?.iter().last()?;
    Some(unit.tokens[last].loc)
}

/// How each argument of a call is passed, `this` included.
pub fn passes(w: &mut World, callee: Sym, args: usize) -> Res<List<Pass>> {
    // A function that a parameter stands for takes everything by value.
    if callee.is_none() {
        return Ok(core::iter::repeat_n(Pass::In, args).collect());
    }
    let sig = w.sig(callee)?;
    let sig = &w.sig_table[sig];
    let mut out: List<Pass> = List::new();
    out.extend(sig.this);
    out.extend(sig.params.iter().map(|p| p.pass));
    // Extra arguments of `...` go by value.
    out.resize(args.max(out.len()), Pass::In);
    Ok(out)
}

/// The declaration that a call names.
pub fn callee_of(w: &World, func: TermId) -> Sym {
    match w.terms.get(func) {
        Term::Ref { sym, .. } => sym,
        Term::Proj { req, .. } => req,
        _ => Sym::NONE,
    }
}

impl Lower<'_> {
    fn ty(&self, n: NodeId) -> TermId {
        self.t.nodes[n].ty
    }
    fn address_type(&mut self, ty: TermId) -> TermId {
        self.w.terms.add(Term::Mode {
            pass: Pass::Ref,
            ty,
        })
    }
    pub(crate) fn variable(&mut self, name: Name, ty: TermId) -> Val {
        let t = self.address_type(ty);
        let v = self.b.val(Op::Var, name.0, &[], t);
        self.b.name(v, name);
        v
    }
    /// A variable of the source.
    fn own_variable(&mut self, name: Name, ty: TermId, declared: Loc) -> Val {
        if !self.shows {
            return self.variable(name, ty);
        }
        let around = core::mem::replace(&mut self.b.loc, declared);
        let t = self.address_type(ty);
        let var = self.b.emit(Op::Var, name.0, &[], &[t]);
        self.b.set_flags(var, flags::SHOWN);
        let v = self.b.result(var, 0);
        self.b.name(v, name);
        self.b.loc = around;
        v
    }
    /// Lets a debugger show a variable that is only a value, because nothing changes it.
    fn show(&mut self, name: Name, ty: TermId, declared: Loc, v: Val) {
        if self.shows {
            let a = self.own_variable(name, ty, declared);
            self.b.emit(Op::Store, 0, &[a, v], &[]);
        }
    }
    /// Reports what a `ref` accessor cannot return although it can be written to.
    fn no_address(&mut self, n: NodeId, p: &Place) -> Val {
        let (span, at) = (self.t.nodes[n].span, self.t.nodes[n].at);
        if let Root::Value(_) = p.root {
            return self.unsupported(
                span,
                "a 'ref' accessor for this value",
                "write 'get' and 'set' instead of 'ref'",
            );
        }
        let what = match p.root {
            Root::Access { .. } => {
                "this is written with 'set', so it has no address that a 'ref' accessor could return"
            }
            _ => "this has no address of its own that a 'ref' accessor could return",
        };
        let d = Diag::error(40027, span, what).token(self.w.sources.word_at(at));
        self.w
            .diags
            .push(d.help("write 'get' and 'set' instead of 'ref'"));
        Val::constant(TermId::ERROR)
    }
    fn unsupported(&mut self, span: Span, what: &str, help: &str) -> Val {
        self.w.diags.push(Diag::unsupported(span, what, help));
        Val::constant(TermId::ERROR)
    }

    /// Finds the variables that need memory.
    fn find_written(&mut self) -> Res<()> {
        for (_, n) in self.t.nodes.iter() {
            match n.kind {
                NodeKind::Assign { place, .. } | NodeKind::Update { place, .. } => self.mark(place),
                NodeKind::AddressOf { of, .. } | NodeKind::PlaceOf(of) => self.mark(of),
                NodeKind::Call { func, args } => {
                    let callee = callee_of(self.w, func);
                    let args = self.t.args(args);
                    let passes = passes(self.w, callee, args.len())?;
                    for (&a, p) in args.iter().zip(passes) {
                        if p != Pass::In {
                            self.mark(a);
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    fn mark(&mut self, n: NodeId) {
        let mut n = n;
        loop {
            n = match self.t.nodes[n].kind {
                NodeKind::Local(l) => {
                    self.written[l] = true;
                    return;
                }
                NodeKind::This if self.w.is_class(self.ty(n)) => {
                    self.replaces_object = true;
                    return;
                }
                // The object changes, and what refers to it stays the same.
                NodeKind::Field { base, .. } if self.w.is_class(self.ty(base)) => return,
                NodeKind::Field { base, .. }
                | NodeKind::Index { base, .. }
                | NodeKind::Swizzle { base, .. }
                | NodeKind::Picks { base, .. }
                | NodeKind::Super(base)
                | NodeKind::Part { base, .. }
                | NodeKind::Parts { base, .. }
                | NodeKind::Open(base)
                | NodeKind::Retype(base) => base,
                NodeKind::Access { args, .. } => match self.t.args(args).first() {
                    // Writing to a property may change the value that has it.
                    Some(&this) => this,
                    None => return,
                },
                _ => return,
            };
        }
    }

    // Values.

    /// The value of what stands after `no_diff`.
    fn no_diff(&mut self, n: NodeId, ty: TermId) -> Res<Val> {
        let before = self.b.body().insts.len();
        let v = self.value(n)?;
        // Nothing but the instruction that gives the value is meant. What the arguments do counts as usual.
        let by = match ty {
            TermId::VOID => self.last_call,
            _ => self.b.def(v),
        };
        // A conversion that changes nothing gives an older value, which keeps its derivative everywhere else.
        if let Some(i) = by.filter(|i| i.0 as usize >= before) {
            let flag = match self.reads_memory(n) {
                true => flags::NO_DIFF,
                false => flags::ON_PURPOSE,
            };
            self.b.add_flags(i, flag);
        }
        Ok(v)
    }
    /// Whether an expression reads a part of a variable or of a buffer, and not of a value that has no name or cannot change.
    ///
    /// Only there upstream takes the derivative away, which the instruction alone does not say: a variable that nothing changes is a value here.
    fn reads_memory(&self, mut n: NodeId) -> bool {
        let mut is_part = false;
        loop {
            n = match self.t.nodes[n].kind {
                // A conversion to the type that something has already still names the place of it.
                NodeKind::Retype(of) => {
                    n = of;
                    continue;
                }
                NodeKind::Index { base, .. }
                | NodeKind::Field { base, .. }
                | NodeKind::Super(base)
                | NodeKind::Part { base, .. } => base,
                NodeKind::Swizzle { base, mask } if mask.len() == 1 => base,
                NodeKind::Local(l) => {
                    let l = &self.t.locals[l];
                    // A constant with a value of its own is a variable upstream, and one with `let` is not.
                    return is_part && (l.place == slag_sema::Place::Var || l.init.is_some());
                }
                NodeKind::This | NodeKind::Global(_) => return is_part,
                NodeKind::Deref(_) => return true,
                // An accessor either computes a value or says where it is.
                NodeKind::Access { member, .. } => {
                    let callee = callee_of(self.w, member);
                    return self.address_accessor(callee, Wants::Value).is_some();
                }
                _ => return false,
            };
            is_part = true;
        }
    }

    /// Runs an expression whose value nobody wants.
    fn effect(&mut self, n: NodeId) -> Res<()> {
        match self.t.nodes[n].kind {
            NodeKind::Assign { place, value } => {
                let loc = core::mem::replace(&mut self.b.loc, self.t.nodes[n].at);
                self.assign(place, value)?;
                self.b.loc = loc;
            }
            _ => _ = self.value(n)?,
        }
        Ok(())
    }
    fn assign(&mut self, place: NodeId, value: NodeId) -> Res<(Place, Val)> {
        let p = self.place(place, Wants::Whole)?;
        let NodeKind::Assign { place, value: new } = self.t.nodes[value].kind else {
            let v = self.value(value)?;
            self.store(&p, v)?;
            return Ok((p, v));
        };
        let loc = core::mem::replace(&mut self.b.loc, self.t.nodes[value].at);
        let (from, mut v) = self.assign(place, new)?;
        // Upstream reads the inner place again only when it needs the value, which is after the rest of the outer one.
        let rest = self.rest_of(&p)?;
        if !from.gives_back() {
            v = self.load(&from)?;
        }
        self.b.loc = loc;
        self.store_beside(&p, rest, v)?;
        Ok((p, v))
    }
    fn args(&mut self, r: Range<RefId>) -> Res<List<Val>> {
        let mut out = List::new();
        for &a in self.t.args(r) {
            out.push(self.value(a)?);
        }
        Ok(out)
    }
    /// The value of an expression.
    ///
    /// The first operand is calculated first anyway. A loop does it before the operator is looked at, so that a sum of thousands of values needs no more of the stack than one of two.
    fn value(&mut self, n: NodeId) -> Res<Val> {
        if let Some(i) = self.ready.iter().rposition(|&(m, _)| m == n) {
            return Ok(self.ready.remove(i).1);
        }
        let mut chain = List::from([n]);
        let mut first = n;
        while let Some(a) = self.first_operand(first)? {
            // What is known already must not be calculated again.
            if self.ready.iter().any(|&(m, _)| m == a) {
                break;
            }
            chain.push(a);
            first = a;
        }
        let mut v = self.value_at(first)?;
        for link in chain.windows(2).rev() {
            self.ready.push((link[1], v));
            v = self.value_at(link[0])?;
            // Whoever does not take the value from there calculates it a second time, with all of its effects.
            debug_assert!(self.ready.iter().all(|&(m, _)| m != link[1]));
        }
        Ok(v)
    }
    /// What the calculation of an expression begins with in all cases, if that is the value of another expression.
    fn first_operand(&mut self, n: NodeId) -> Res<Option<NodeId>> {
        Ok(match self.t.nodes[n].kind {
            NodeKind::Retype(a)
            | NodeKind::Cast(a)
            | NodeKind::Splat(a)
            | NodeKind::Only(a)
            | NodeKind::Take(_, a)
            | NodeKind::And(a, _)
            | NodeKind::Or(a, _) => Some(a),
            // Nobody wants the value of the left side, and an assignment runs without one.
            NodeKind::Comma(a, _) => {
                let is_run = matches!(self.t.nodes[a].kind, NodeKind::Assign { .. });
                (!is_run).then_some(a)
            }
            NodeKind::Each(a) => Some(self.untrimmed(a).0),
            // What stands in the text of an instruction may be a type or a place, which has no value.
            NodeKind::Op { op, .. } if op == Op::Asm || op.is_native() => None,
            NodeKind::Op { args, .. } => self.t.args(args).first().copied(),
            NodeKind::Call { func, args } => {
                let first = self.t.args(args).first().copied();
                let callee = callee_of(self.w, func);
                match passes(self.w, callee, 1)?.first() {
                    // The call makes a default argument itself, because it may need what stands in front of it.
                    Some(Pass::In) => first.filter(|&n| {
                        let is_default =
                            matches!(self.t.nodes[n].kind, NodeKind::DefaultArg { .. });
                        !is_default && !self.w.is_function(self.ty(n))
                    }),
                    _ => None,
                }
            }
            _ => None,
        })
    }
    fn value_at(&mut self, n: NodeId) -> Res<Val> {
        let node = self.t.nodes[n];
        let ty = node.ty;
        self.w.meter.work(1);
        self.w.check(|| self.t.bytes() + self.b.body().bytes())?;
        if ty.is_error() {
            self.w.given_up.get_or_insert(node.span);
        }
        let loc = core::mem::replace(&mut self.b.loc, node.at);
        let v = match node.kind {
            // `none` and `nullptr` say everything with their type.
            NodeKind::Const(t @ (TermId::NONE | TermId::NULL)) => self.zero(t),
            NodeKind::Const(t) => Val::constant(t),
            NodeKind::Local(_)
            | NodeKind::This
            | NodeKind::Global(_)
            | NodeKind::Field { .. }
            | NodeKind::Super(_)
            | NodeKind::Part { .. }
            | NodeKind::Parts { .. }
            | NodeKind::Index { .. }
            | NodeKind::Swizzle { .. }
            | NodeKind::Picks { .. }
            | NodeKind::Deref(_)
            | NodeKind::Open(_)
            | NodeKind::Access { .. } => {
                let p = self.place(n, Wants::Value)?;
                self.load(&p)?
            }
            NodeKind::Retype(a) => {
                let v = self.value(a)?;
                self.retype(v, self.ty(a), ty)
            }
            NodeKind::Cast(a) => {
                let v = self.value(a)?;
                match ty {
                    TermId::VOID => Val::constant(ty),
                    _ => self.b.val(Op::Cast, 0, &[v], ty),
                }
            }
            NodeKind::NoDiff(a) => self.no_diff(a, ty)?,
            NodeKind::Splat(a) => {
                let v = self.value(a)?;
                self.b.val(Op::Splat, 0, &[v], ty)
            }
            NodeKind::Fill(a) => self.filled(a, ty)?,
            NodeKind::Make(items) if self.w.is_class(ty) => {
                let object = self.b.val(Op::Alloc, 0, &[], ty);
                for (i, v) in self.args(items)?.into_iter().enumerate() {
                    self.set_field(object, i as u32, v, self.ty(self.t.args(items)[i]));
                }
                object
            }
            NodeKind::Make(items) => {
                let mut args = self.args(items)?;
                if let Some((s, _)) = self.w.head(ty)
                    && self.w.syms[s].kind == Kind::Struct
                {
                    let first = self.w.struct_base(s)?.is_some() as usize;
                    for (k, f) in self.w.fields_of(s)?.into_iter().enumerate() {
                        if let (true, Some(v)) = (self.is_precise(f), args.get_mut(first + k)) {
                            let t = self.ty(self.t.args(items)[first + k]);
                            *v = self.exact(*v, t);
                        }
                    }
                }
                self.b.val(Op::Make, 0, &args, ty)
            }
            NodeKind::Zero => self.zero(ty),
            NodeKind::Op {
                op: Op::Asm,
                data,
                args,
            } => self.asm(data, args, ty)?,
            NodeKind::Op { op, data, args } if op.is_native() => self.native(op, data, args, ty)?,
            NodeKind::Op { op, data, args } => {
                let args = self.args(args)?;
                self.b.val(op, data, &args, ty)
            }
            NodeKind::Call { func, .. } if self.names_place(callee_of(self.w, func))? => {
                let p = self.place(n, Wants::Value)?;
                self.load(&p)?
            }
            NodeKind::Call { func, args } => self.call(func, args, ty, None)?,
            NodeKind::Try { call, throws, to } => self.try_call(call, Tried { throws, to })?,
            NodeKind::DefaultArg { func, index } => {
                self.default_arg(func, index, ty, None, self.t.nodes[n].span)?
            }
            NodeKind::AddressOf { of, strict } => {
                let mut place = self.place(of, Wants::Address)?;
                self.name_component(&mut place, node.at);
                match self.lasting_address(&place) {
                    Some(a) => {
                        let data = if strict { STRICT } else { 0 };
                        self.b.val(Op::PtrCast, data, &[a], ty)
                    }
                    None => self.unsupported(
                        node.span,
                        "the address of this value",
                        "store the value in a variable and point to that",
                    ),
                }
            }
            // Expansion reports this, because the values do not say which functions they are.
            NodeKind::Select { cond, .. } if self.w.is_function(ty) => {
                let c = self.value(cond)?;
                let any = self.zero(ty);
                self.b.val(Op::Select, 0, &[c, any, any], ty)
            }
            NodeKind::Select { cond, yes, no } => {
                self.choose(cond, ty, |s| s.value(yes), |s| s.value(no))?
            }
            NodeKind::And(a, b) => {
                let no = Val::constant(self.w.terms.bool(false));
                self.choose(a, ty, |s| s.value(b), |_| Ok(no))?
            }
            NodeKind::Or(a, b) => {
                let yes = Val::constant(self.w.terms.bool(true));
                self.choose(a, ty, |_| Ok(yes), |s| s.value(b))?
            }
            NodeKind::Assign { place, value } => {
                let p = self.assign(place, value)?;
                // Reading it again can give something else, or have an effect of its own.
                match p.0.gives_back() {
                    true => p.1,
                    false => self.load(&p.0)?,
                }
            }
            NodeKind::Update {
                place,
                by,
                value,
                post,
            } => {
                let p = self.place(place, Wants::Whole)?;
                let (old, new) = self.update(&p, by, value)?;
                if post { old } else { new }
            }
            NodeKind::Current => self
                .current
                .expect("the current value only exists inside an update"),
            NodeKind::Comma(a, b) => {
                self.effect(a)?;
                self.value(b)?
            }
            NodeKind::Let(l, a) => {
                // An optional is a struct of the value and a `bool`.
                let v = self.value(a)?;
                let inner = self.t.locals[l].ty;
                let x = self.b.val(Op::Field, 0, &[v], inner);
                let has = self.b.val(Op::Field, 1, &[v], TermId::BOOL);
                self.declare(l, Some(x));
                has
            }
            NodeKind::Bind(l, a, b) => {
                let v = self.value(a)?;
                self.declare(l, Some(v));
                self.value(b)?
            }
            NodeKind::Expand(a) => {
                let i = self.b.begin(Op::Expand, 0, &[], 1, &[ty]);
                self.open(i, 0);
                let v = self.value(a)?;
                let given = (self.ty(a) != TermId::VOID) as usize;
                self.b.jump(Op::Break, i, &[v][..given]);
                self.close();
                self.b.result(i, 0)
            }
            NodeKind::Each(a) => {
                let (a, data) = self.untrimmed(a);
                let v = self.value(a)?;
                match ty {
                    TermId::VOID => Val::constant(ty),
                    _ => self.b.val(Op::Each, data, &[v], ty),
                }
            }
            NodeKind::Take(take, a) => {
                let v = self.value(a)?;
                self.b.val(Op::Take, take as u32, &[v], ty)
            }
            NodeKind::Only(a) => {
                let v = self.value(a)?;
                self.b.val(Op::Each, 1, &[v], ty)
            }
            // Nobody can ask such a value which function it is.
            NodeKind::Func(_) => self.zero(ty),
            NodeKind::Error
            | NodeKind::Type(_)
            | NodeKind::PlaceOf(_)
            | NodeKind::Scope(_)
            | NodeKind::Overload(_)
            | NodeKind::Unclear(_)
            | NodeKind::List(_) => Val::constant(TermId::ERROR),
        };
        self.b.loc = loc;
        Ok(v)
    }
    /// The pack of which some elements at the ends are left out, and how [`Op::Each`] says how many.
    ///
    /// Each copy of what `expand` repeats would make the shorter pack again.
    fn untrimmed(&self, pack: NodeId) -> (NodeId, u32) {
        let (mut pack, mut data) = (pack, 0);
        while let NodeKind::Take(take, whole) = self.t.nodes[pack].kind {
            data += match take {
                Take::WithoutFirst => 1 << 1,
                Take::WithoutLast => 1 << 16,
                Take::First | Take::Last => break,
            };
            pack = whole;
        }
        (pack, data)
    }
    fn zero(&mut self, ty: TermId) -> Val {
        // A constant without parts is zero in every part.
        Val::constant(self.w.terms.add(Term::Composite {
            ty,
            items: ListId::EMPTY,
        }))
    }
    /// The same value under another type. Expansion drops the instruction when both types become one.
    fn retype(&mut self, v: Val, from: TermId, to: TermId) -> Val {
        if from == to {
            return v;
        }
        self.b.val(Op::Cast, 0, &[v], to)
    }
    /// Computes only one of two values.
    fn choose(
        &mut self,
        cond: NodeId,
        ty: TermId,
        yes: impl FnOnce(&mut Self) -> Res<Val>,
        no: impl FnOnce(&mut Self) -> Res<Val>,
    ) -> Res<Val> {
        let i = self.branch(cond, &[ty])?;
        self.open(i, 0);
        let a = yes(self)?;
        self.b.jump(Op::Break, i, &[a]);
        self.close();
        self.open(i, 1);
        let b = no(self)?;
        self.b.jump(Op::Break, i, &[b]);
        self.close();
        Ok(self.b.result(i, 0))
    }
    /// `x += f()` is a function that gets `x` and the value of `f()`, so it adds to what `f` has left in `x`.
    fn update(&mut self, p: &Place, by: NodeId, value: NodeId) -> Res<(Val, Val)> {
        let ready = self.ready.len();
        if p.is_in_memory() {
            let v = self.value(by)?;
            self.ready.push((by, v));
        }
        let old = self.load(p)?;
        let outer = self.current.replace(old);
        let new = self.value(value)?;
        self.current = outer;
        // The checker can have made a constant of the operand, and then nobody has asked for it.
        self.ready.truncate(ready);
        self.store(p, new)?;
        Ok((old, new))
    }
    /// `this` is what the call passes for the value that the function belongs to.
    fn default_arg(
        &mut self,
        func: TermId,
        index: u32,
        ty: TermId,
        this: Option<Val>,
        span: Span,
    ) -> Res<Val> {
        let callee = callee_of(self.w, func);
        if callee.is_none() {
            // The type lacks what its interface asks for, which has been reported.
            return Ok(self.zero(ty));
        }
        let s = self.w.default_function(callee, index)?;
        let sig = self.w.sig(s)?;
        let reads_this = self.w.sig_table[sig].this.is_some();
        if reads_this && this.is_none() {
            let what = "a default that uses 'this' at this place";
            let help = "write the argument in the call";
            self.w.diags.push(Diag::unsupported(span, what, help));
            return Ok(self.zero(ty));
        }
        let this: List<Val> = this.filter(|_| reads_this).into_iter().collect();
        let args = match self.w.terms.get(func) {
            Term::Ref { args, .. } => args,
            // The default of a requirement is written in the interface, which sees the type and the proof.
            Term::Proj { witness, args, .. } => self.w.requirement_args(self.cx, witness, args)?,
            _ => ListId::EMPTY,
        };
        let f = self.w.terms.add(Term::Ref { sym: s, args });
        Ok(self.b.val(Op::Call, f.0, &this, ty))
    }

    // Calls.

    fn call(
        &mut self,
        func: TermId,
        args: Range<RefId>,
        ty: TermId,
        tried: Option<Tried>,
    ) -> Res<Val> {
        let callee = callee_of(self.w, func);
        let nodes = List::from(self.t.args(args));
        let passes = passes(self.w, callee, nodes.len())?;
        let constants = demand::constants_of(self.w, callee)?;
        // Expansion makes an instruction with a function out of the call, because only then it is known which one.
        let op = self.w.ops.get(&callee).copied();
        let mut op = op.filter(|(op, _)| !op.names_function());
        let mut vals = List::new();
        let mut back: List<Copied> = List::new();
        let mut late: List<usize> = List::new();
        let mut outs: List<(Place, TermId)> = List::new();
        let mut used: List<Val> = List::new();
        // How many operands name the texel, when the source writes it as an element of its texture.
        let mut texel = None;
        for (k, (&n, &pass)) in nodes.iter().zip(&passes).enumerate() {
            // The callee itself says which function it gets.
            if self.w.is_function(self.ty(n)) {
                if !matches!(
                    self.t.nodes[n].kind,
                    NodeKind::Func(_) | NodeKind::DefaultArg { .. }
                ) {
                    self.value(n)?;
                }
                continue;
            }
            match pass {
                Pass::In if let NodeKind::DefaultArg { func, index } = self.t.nodes[n].kind => {
                    let (node, around) = (self.t.nodes[n], self.b.loc);
                    let this = vals.first().copied();
                    self.b.loc = node.at;
                    vals.push(self.default_arg(func, index, node.ty, this, node.span)?);
                    self.b.loc = around;
                }
                Pass::In => {
                    let value = self.value(n)?;
                    vals.push(value);
                    if let Some(&(_, param)) = constants.iter().find(|(c, _)| *c == k) {
                        self.told.demands.push(Demand {
                            value,
                            given: self.t.nodes[n].span,
                            call: self.b.loc,
                            callee,
                            param,
                        });
                    }
                }
                // The instruction names an input by its value.
                Pass::ConstRef if matches!(op, Some((Op::Attribute, _))) => {
                    vals.push(self.value(n)?);
                }
                // An instruction gives such a value as a further result.
                Pass::Out if op.is_some() => {
                    let p = self.place(n, Wants::Whole)?;
                    outs.push((p, self.ty(n)));
                }
                Pass::Out | Pass::InOut => {
                    let p = self.place(n, Wants::Whole)?;
                    // A whole variable is passed directly, unless the same call uses it twice.
                    if let (Root::Address(a), true, false) =
                        (&p.root, p.parts.is_empty(), p.precise)
                        && self.is_variable(*a)
                        && !used.contains(a)
                    {
                        used.push(*a);
                        vals.push(*a);
                        continue;
                    }
                    let ty = self.ty(n);
                    let mut p = p;
                    let is_lent = match p.root {
                        Root::Address(a) => self.w.takes_addresses() || self.may_be_shared(a),
                        _ => false,
                    };
                    if is_lent {
                        self.name_component(&mut p, self.t.nodes[n].at);
                    }
                    let temp = match is_lent.then(|| self.address(&p)).flatten() {
                        Some(a) => {
                            let to = self.address_type(ty);
                            self.b.val(Op::PtrCast, BORROWED, &[a], to)
                        }
                        None => self.variable(Name::NONE, ty),
                    };
                    let copied = Copied { place: p, temp, ty };
                    if pass == Pass::InOut {
                        match copied.place.is_in_memory() {
                            true => late.push(back.len()),
                            false => self.copy_in(&copied)?,
                        }
                    }
                    vals.push(temp);
                    back.push(copied);
                }
                Pass::Ref | Pass::ConstRef => {
                    let wants = match pass {
                        Pass::ConstRef => Wants::Value,
                        _ => Wants::Address,
                    };
                    let mut p = self.place(n, wants)?;
                    self.name_component(&mut p, self.t.nodes[n].at);
                    if let Some((Op::Atomic, data)) = op
                        && let Root::Access { member, args, .. } = &p.root
                        && p.parts.is_empty()
                        && self.is_texel(*member)
                    {
                        // A texel has no address, so its texture and location take that place.
                        op = Some((Op::TexAtomic, data));
                        texel = Some(args.len());
                        vals.extend(args.iter().copied());
                        continue;
                    }
                    if pass == Pass::ConstRef {
                        vals.push(self.lent(&p, self.ty(n))?);
                        continue;
                    }
                    match self.address(&p) {
                        Some(a) => {
                            vals.push(a);
                            back.append(&mut p.back);
                        }
                        None => {
                            self.w.diags.push(
                                Diag::error(
                                    30047,
                                    self.t.nodes[n].span,
                                    "this argument has no address of its own",
                                )
                                .help("use a variable, an element of an array or a field"),
                            );
                            vals.push(Val::constant(TermId::ERROR));
                        }
                    }
                }
            }
        }
        for k in late {
            self.copy_in(&back[k])?;
        }
        let returned = match tried {
            Some(t) => self.w.returned(ty, t.throws),
            None => ty,
        };
        let mut results: List<TermId> = List::new();
        if returned != TermId::VOID {
            results.push(returned);
        }
        let first = results.len();
        results.extend(outs.iter().map(|(_, t)| *t));
        // The name of a texel is as long as its texture needs, and a function that is an instruction takes just its operands.
        let place = match op {
            Some((Op::TexAtomic, data)) => {
                texel.unwrap_or_else(|| vals.len() + 1 - Atomic::from_bits(data).operands())
            }
            _ => 1,
        };
        if let Some((Op::Atomic | Op::TexAtomic, data)) = op {
            // The instruction always gives the old value, also where the function does not.
            if results.is_empty() {
                results.extend(nodes.first().map(|&n| self.ty(n)));
            }
            // Some functions take a signed number for a place of unsigned ones. The instruction has one type.
            let to = nodes.first().map(|&n| self.ty(n));
            if let Some(to) = to.filter(|t| t.as_scalar().is_some()) {
                for (v, &n) in vals[place..].iter_mut().zip(&nodes[1..]) {
                    let ty = self.ty(n);
                    if ty != to && ty.as_scalar().is_some() {
                        *v = self.b.val(Op::Cast, 0, &[*v], to);
                    }
                }
            }
            // The source names the value to compare with first.
            if Atomic::from_bits(data) == Atomic::CompareExchange && vals.len() > place + 1 {
                vals.swap(place, place + 1);
            }
        }
        if let Some((Op::Load | Op::Store, _)) = op {
            vals.extend(self.numbers_of_access(func)?);
        }
        let i = match op {
            Some((op, data)) => self.b.emit(op, data, &vals, &results),
            None => self.b.emit(Op::Call, func.0, &vals, &results),
        };
        if let Some((op, _)) = op {
            let from = nodes.first().map(|&n| self.ty(n));
            if is_flat(self.w, callee, op, from, results.first().copied())? {
                self.b.add_flags(i, flags::FLAT);
            }
        }
        self.last_call = Some(i);
        for (k, (p, _)) in outs.iter().enumerate() {
            let v = self.b.result(i, first + k);
            self.store(p, v)?;
        }
        let mut value = match first {
            1 => self.b.result(i, 0),
            _ => Val::constant(TermId::VOID),
        };
        if let Some(t) = tried {
            // A function writes to a place with an address right away, so the change stays when it throws afterwards.
            let (direct, others): (List<_>, List<_>) =
                back.into_iter().partition(|c| c.place.is_in_memory());
            self.copy_back(&direct)?;
            value = self.unpack(value, ty, t)?;
            back = others;
        }
        self.copy_back(&back)?;
        Ok(value)
    }
    /// The generic arguments in front of the type tell the alignment and the scope of an access.
    ///
    /// They can depend on parameters of the function around the call, so expansion makes numbers of them.
    fn numbers_of_access(&mut self, func: TermId) -> Res<List<Val>> {
        let Term::Ref { sym, args, .. } = self.w.terms.get(func) else {
            return Ok(List::new());
        };
        let g = self.w.generics(sym)?;
        let params = &self.w.generics_table[g].params;
        let n = params
            .iter()
            .take_while(|p| p.kind == ParamKind::Value)
            .count();
        let args = self.w.terms.list(args);
        Ok(args.iter().take(n).map(|&a| Val::constant(a)).collect())
    }
    /// Gives a variable what the place holds that it stands for.
    fn copy_in(&mut self, c: &Copied) -> Res<()> {
        let around = core::mem::replace(&mut self.b.loc, c.place.loc);
        let first = self.b.body().insts.len();
        let v = self.load(&c.place)?;
        self.told.keep(self.b.body(), first);
        self.b.emit(Op::Store, 0, &[c.temp, v], &[]);
        self.b.loc = around;
        Ok(())
    }
    /// Writes what variables have now to the places that they stand for.
    fn copy_back(&mut self, all: &[Copied]) -> Res<()> {
        for c in all {
            // A message about what a call wrote leads to the argument.
            let around = core::mem::replace(&mut self.b.loc, c.place.loc);
            let v = self.b.val(Op::Load, 0, &[c.temp], c.ty);
            self.store(&c.place, v)?;
            self.b.loc = around;
        }
        Ok(())
    }
    /// Whether a library function is an instruction that gives an address.
    fn gives_address(&self, s: Sym) -> bool {
        self.w.ops.get(&s).is_some_and(|(op, _)| op.gives_address())
    }
    /// Whether a call of the function is a place.
    fn names_place(&mut self, s: Sym) -> Res<bool> {
        Ok(self.gives_address(s) || self.w.gives_place(s)?)
    }
    /// The accessor to call for the address of what a property or subscript names. `None` when other accessors read and write it.
    ///
    /// One that only reads can give an address as well. Then a program reads just the part of the element that it uses.
    /// A program can also say with `get` and `set` how all of a value is read and written, although there is a place for its parts.
    fn address_accessor(&self, s: Sym, wants: Wants) -> Option<Sym> {
        let get = self.w.accessor(s, Kind::Get);
        let by_ref = self
            .w
            .accessor(s, Kind::RefGet)
            .or_else(|| get.filter(|&get| self.gives_address(get)));
        let other = match wants {
            Wants::Value => get,
            Wants::Whole => self.w.accessor(s, Kind::Set),
            Wants::Address | Wants::Returned => None,
        };
        by_ref.filter(|&a| other.is_none_or(|o| o == a))
    }
    /// Whether a subscript names a texel of a storage texture.
    fn is_texel(&self, member: TermId) -> bool {
        self.w
            .accessor(callee_of(self.w, member), Kind::Set)
            .and_then(|a| self.w.ops.get(&a))
            .is_some_and(|(op, _)| *op == Op::TexStore)
    }
    /// Whether the code so far may have changed a variable after it got its first value.
    fn is_changed(&self, l: LocalId) -> bool {
        let Some(Slot::Var(v)) = self.locals[l] else {
            return false;
        };
        let body = self.b.body();
        // Most variables that count belong to their loop, so this looks at little more than the loop.
        let start = self.b.def(v).map_or(0, |i| i.0);
        Range::<InstId>::new(start, body.insts.len() as u32)
            .iter()
            .filter(|&i| body.insts[i].op != Op::Load && body.args(i).contains(&v))
            .nth(1)
            .is_some()
    }
    /// Whether an address may lead to memory that others see. A parameter leads wherever the caller says.
    fn may_be_shared(&self, a: Val) -> bool {
        match a.as_const() {
            Some(t) => match self.w.terms.get(t) {
                Term::Ref { sym, .. } => self.w.has(sym, slag_sema::flag::SHARED),
                _ => false,
            },
            None => {
                let by = self.b.def(a);
                by.is_none_or(|i| self.b.body().insts[i].op != Op::Var)
            }
        }
    }
    /// Whether an address is that of a variable of this function.
    fn is_variable(&self, a: Val) -> bool {
        self.locals
            .iter()
            .map(|(_, s)| s)
            .chain([&self.this])
            .any(|s| matches!(s, Some(Slot::Var(v)) if *v == a))
    }

    // Places.

    fn place(&mut self, n: NodeId, wants: Wants) -> Res<Place> {
        let node = self.t.nodes[n];
        let ty = node.ty;
        if ty.is_error() {
            self.w.given_up.get_or_insert(node.span);
        }
        let precise = match node.kind {
            NodeKind::Local(l) => self.t.locals[l].is_precise,
            NodeKind::Global(t) => self.is_precise(callee_of(self.w, t)),
            NodeKind::Field { field, .. } => self.is_precise(field),
            _ => false,
        };
        let at = |root| Place {
            root,
            ty,
            parts: List::new(),
            loc: self.t.nodes[n].at,
            named: self.t.nodes[n].at,
            precise,
            back: List::new(),
        };
        let slot = |s: Option<Slot>| match s {
            Some(Slot::Value(v)) => Root::Value(v),
            Some(Slot::Var(a)) => Root::Address(a),
            None => Root::Value(Val::constant(TermId::ERROR)),
        };
        Ok(match node.kind {
            NodeKind::Local(l) => {
                // A declaration behind a jump is never reached, and another `case` can still use its variable.
                let is_there =
                    self.locals[l].is_some() && self.regions.contains(&self.declared_in[l]);
                if !is_there {
                    self.escaping.insert(l);
                }
                at(slot(self.locals[l]))
            }
            NodeKind::This => at(slot(self.this)),
            NodeKind::Global(t) => {
                let s = callee_of(self.w, t);
                if self.w.starts_unset(s) {
                    self.told.globals.insert(s);
                }
                at(Root::Address(Val::constant(t)))
            }
            NodeKind::Field { base, field } => {
                let mut p = match self.w.is_class(self.ty(base)) {
                    true => {
                        let object = self.value(base)?;
                        self.told.use_at(object, node.at);
                        at(Root::Address(object))
                    }
                    false => self.place(base, wants.around())?,
                };
                p.precise |= precise;
                let bits = self.w.bits_of(field)?;
                let within = bits.map_or(field, |b| b.within);
                let i = self.w.field_position(within)?;
                match bits {
                    Some(b) => {
                        let whole = self.w.type_of(b.within)?;
                        p.parts.push((Part::Field(i), whole));
                        p.parts.push((Part::Bits(b), ty));
                    }
                    None => p.parts.push((Part::Field(i), ty)),
                }
                p.loc = self.t.nodes[n].at;
                p
            }
            NodeKind::Super(base) => {
                let mut p = self.place(base, wants.around())?;
                p.parts.push((Part::Field(0), ty));
                p
            }
            NodeKind::Part { base, index } => {
                let mut p = self.place(base, wants.around())?;
                p.parts.push((Part::Field(index), ty));
                p.loc = self.t.nodes[n].at;
                p
            }
            NodeKind::Parts { base, picks } => {
                let mut p = self.place(base, wants.around())?;
                p.parts.push((Part::Fields(picks), ty));
                p.loc = self.t.nodes[n].at;
                p
            }
            NodeKind::Index { base, index } => {
                if self.w.pointee(self.ty(base)).is_some() {
                    let a = self.value(base)?;
                    let i = self.value(index)?;
                    let a = self.b.val(Op::PtrOffset, 0, &[a, i], self.ty(base));
                    return Ok(at(Root::Address(a)));
                }
                let mut p = self.place(base, wants.around())?;
                let i = self.value(index)?;
                p.parts.push((Part::Elem(i, node.at), ty));
                p
            }
            // `x.x` of a number is the number itself, which can be a texel that no part of has a name.
            NodeKind::Swizzle { base, mask } if mask.len() == 1 && self.ty(base) == ty => {
                self.place(base, wants)?
            }
            NodeKind::Swizzle { base, mask } => {
                let mut p = self.place(base, wants.around())?;
                // The components of an element that is a vector are not those of the vector around it.
                if mask.len() == 1 && self.w.as_vector(ty).is_some() {
                    let i = self.w.terms.int(mask.get(0) as i64);
                    p.parts.push((Part::Elem(Val::constant(i), node.at), ty));
                    return Ok(p);
                }
                let mut mask = mask;
                // `v.zyx.x` is `v.z`.
                if let Some(&(Part::Swizzle(before), _)) = p.parts.last() {
                    let c: List<u32> = mask.iter().map(|i| before.get(i as usize)).collect();
                    mask = Swizzle::new(&c);
                    p.parts.pop();
                }
                p.parts.push((Part::Swizzle(mask), ty));
                p
            }
            NodeKind::Picks { base, picks } => {
                let mut p = self.place(base, wants.around())?;
                p.parts.push((Part::Picks(picks), ty));
                p
            }
            NodeKind::Retype(base) => {
                let mut p = self.place(base, wants)?;
                if self.ty(base) != ty {
                    p.parts.push((Part::Retype, ty));
                }
                p
            }
            NodeKind::Open(base) => {
                let mut p = self.place(base, wants)?;
                p.parts.push((Part::Open, ty));
                p
            }
            NodeKind::Deref(base) => {
                let v = self.value(base)?;
                if self.w.buffer_content(self.ty(base)).is_some() {
                    let t = self.address_type(ty);
                    let a = self.b.val(Op::ConstPtr, 0, &[v], t);
                    return Ok(at(Root::Address(a)));
                }
                at(Root::Address(v))
            }
            NodeKind::Access { member, args } => {
                let callee = callee_of(self.w, member);
                let by_ref = self.address_accessor(callee, wants);
                let is_written = matches!(wants, Wants::Whole | Wants::Address);
                if let Some(a) = by_ref.filter(|_| is_written) {
                    self.note_write(a, n, args);
                }
                let (args, back) = self.access_args(callee, args, by_ref, wants)?;
                let root = match by_ref {
                    Some(a) => {
                        let func = self.accessor_term(member, a)?;
                        let t = self.address_type(ty);
                        Root::Address(match self.w.ops.get(&a).copied() {
                            Some((op, data)) => self.b.val(op, data, &args, t),
                            None => self.b.val(Op::Call, func.0, &args, t),
                        })
                    }
                    None => Root::Access { member, args },
                };
                Place { back, ..at(root) }
            }
            NodeKind::Call { func, args } if self.gives_address(callee_of(self.w, func)) => {
                let callee = callee_of(self.w, func);
                let nodes = List::from(self.t.args(args));
                let mut args = List::new();
                let mut back = List::new();
                for (&n, pass) in nodes.iter().zip(passes(self.w, callee, nodes.len())?) {
                    // The address of an element starts at that of the whole.
                    let whole = match pass {
                        Pass::Ref => {
                            let mut p = self.place(n, wants.around())?;
                            back.append(&mut p.back);
                            self.address(&p)
                        }
                        _ => None,
                    };
                    args.push(match whole {
                        Some(a) => a,
                        None => self.value(n)?,
                    });
                }
                let t = self.address_type(ty);
                let root = match self.w.ops.get(&callee_of(self.w, func)).copied() {
                    Some((op, data)) => Root::Address(self.b.val(op, data, &args, t)),
                    None => Root::Value(Val::constant(TermId::ERROR)),
                };
                Place { back, ..at(root) }
            }
            NodeKind::Call { func, args } if self.w.gives_place(callee_of(self.w, func))? => {
                let t = self.address_type(ty);
                at(Root::Address(self.call(func, args, t, None)?))
            }
            NodeKind::Assign { place, value } => self.assign(place, value)?.0,
            _ => at(Root::Value(self.value(n)?)),
        })
    }
    /// The address of what a function only looks at. A value that is nowhere in memory gets a variable.
    fn lent(&mut self, p: &Place, ty: TermId) -> Res<Val> {
        if let Some(a) = self.address(p) {
            return Ok(a);
        }
        let v = self.load(p)?;
        let temp = self.variable(Name::NONE, ty);
        self.b.emit(Op::Store, 0, &[temp, v], &[]);
        Ok(temp)
    }
    /// Remembers a write through a `ref` accessor to a value that cannot be changed.
    /// The checker has already refused it for an accessor that says that it changes this value.
    fn note_write(&mut self, accessor: Sym, n: NodeId, args: Range<RefId>) {
        let w = &*self.w;
        let Some(&this) = self.t.args(args).first() else {
            return;
        };
        // An instruction leads to resources.
        let is_open = w.ops.contains_key(&accessor)
            || w.has(w.syms[accessor].parent, slag_sema::flag::STATIC)
            || w.is_class(self.ty(this));
        if !is_open && self.t.nodes[this].place != slag_sema::Place::Var {
            self.told.writes.push(Write {
                accessor,
                value: self.t.nodes[this].span,
                holder: Holder::of(w, self.t, this),
                at: self.t.nodes[n].at,
            });
        }
    }
    /// The arguments of a property or subscript, and what has to be copied back after a change.
    ///
    /// `this` stays an address when an accessor changes it.
    fn access_args(
        &mut self,
        callee: Sym,
        args: Range<RefId>,
        by_ref: Option<Sym>,
        wants: Wants,
    ) -> Res<(List<Val>, List<Copied>)> {
        let nodes = List::from(self.t.args(args));
        let writes = |w: &mut World, a: Option<Sym>| -> Res<bool> {
            Ok(match a {
                // An instruction takes the handle of a buffer, which is a value.
                Some(a) if !w.ops.contains_key(&a) => {
                    let sig = w.sig(a)?;
                    w.sig_table[sig].this.is_some_and(|p| p != Pass::In)
                }
                _ => false,
            })
        };
        let has_this = !self.w.has(callee, slag_sema::flag::STATIC) && !nodes.is_empty();
        let needs_address = has_this
            && match by_ref {
                Some(a) => writes(self.w, Some(a))?,
                None => {
                    let (set, get) = (
                        self.w.accessor(callee, Kind::Set),
                        self.w.accessor(callee, Kind::Get),
                    );
                    writes(self.w, set)? || writes(self.w, get)?
                }
            };
        let passes = passes(self.w, callee, nodes.len())?;
        let mut out = List::new();
        let mut back = List::new();
        let mut this = None;
        for (i, (&n, &pass)) in nodes.iter().zip(&passes).enumerate() {
            // Whoever only borrows an index sees what its variable has when an accessor is called.
            if pass == Pass::ConstRef && !(i == 0 && has_this) {
                let p = self.place(n, Wants::Value)?;
                out.push(self.lent(&p, self.ty(n))?);
                continue;
            }
            if i == 0 && needs_address {
                let mut p = self.place(n, wants.object())?;
                if let Some(a) = self.address(&p) {
                    out.push(a);
                    back.append(&mut p.back);
                    continue;
                }
                // What a getter changes in a copy is lost, as in the source language.
                let v = self.load(&p)?;
                let ty = self.ty(n);
                let temp = self.variable(Name::NONE, ty);
                self.b.emit(Op::Store, 0, &[temp, v], &[]);
                out.push(temp);
                back.push(Copied { place: p, temp, ty });
                continue;
            }
            if i == 0 && has_this {
                let p = self.place(n, Wants::Value)?;
                // An index can still change a variable, and the accessor sees that.
                if matches!(p.root, Root::Address(_)) {
                    this = Some(p);
                    out.push(Val::constant(TermId::ERROR));
                    continue;
                }
                out.push(self.load(&p)?);
                continue;
            }
            out.push(self.value(n)?);
        }
        if let Some(p) = this {
            out[0] = self.load(&p)?;
        }
        Ok((out, back))
    }
    /// The accessor of a property or subscript as something that can be called.
    fn accessor_term(&mut self, member: TermId, accessor: Sym) -> Res<TermId> {
        let t = match self.w.terms.get(member) {
            Term::Ref { args, .. } => Term::Ref {
                sym: accessor,
                args,
            },
            Term::Proj { witness, args, .. } => Term::Proj {
                witness,
                req: accessor,
                args,
            },
            t => t,
        };
        let t = self.w.terms.add(t);
        self.w.norm(t)
    }
    fn call_accessor(
        &mut self,
        member: TermId,
        kind: Kind,
        args: &[Val],
        value: Option<Val>,
        ty: TermId,
    ) -> Res<Val> {
        let callee = callee_of(self.w, member);
        let Some(accessor) = self.w.accessor(callee, kind) else {
            let name = text!("{}", self.w.sym_name(callee));
            let what = if kind == Kind::Get { "read" } else { "written" };
            self.w.diags.push(Diag::error(
                30101,
                Span::at(self.b.loc, 1),
                text!("'{name}' cannot be {what}"),
            ));
            return Ok(Val::constant(TermId::ERROR));
        };
        let func = self.accessor_term(member, accessor)?;
        let mut args = List::from(args);
        let sig = self.w.sig(accessor)?;
        let instruction = self.w.ops.get(&accessor).copied();
        let wants_value = instruction.is_some() || self.w.sig_table[sig].this == Some(Pass::In);
        // The other accessor may have asked for the address.
        if wants_value
            && let Some(a) = args.first_mut()
            && let Some(t) = self.behind_address(*a, self.w.sig_table[sig].this_type)?
        {
            *a = self.b.val(Op::Load, 0, &[*a], t);
        }
        args.extend(value);
        let results: &[TermId] = if kind == Kind::Set { &[] } else { &[ty] };
        let i = match instruction {
            Some((op, data)) => self.b.emit(op, data, &args, results),
            None => self.b.emit(Op::Call, func.0, &args, results),
        };
        Ok(if kind == Kind::Set {
            Val::constant(TermId::VOID)
        } else {
            self.b.result(i, 0)
        })
    }
    /// The value of a property or subscript. When only a `ref` says where it is, the value comes from there.
    fn read_access(&mut self, member: TermId, args: &[Val], ty: TermId) -> Res<Val> {
        let callee = callee_of(self.w, member);
        let has = |kind| self.w.accessor(callee, kind).is_some();
        if has(Kind::Get) || !has(Kind::RefGet) {
            return self.call_accessor(member, Kind::Get, args, None, ty);
        }
        let to = self.address_type(ty);
        let a = self.call_accessor(member, Kind::RefGet, args, None, to)?;
        Ok(self.b.val(Op::Load, 0, &[a], ty))
    }
    /// The type of what an address belongs to. `None` for a value of type `of`, which can be a pointer itself.
    fn behind_address(&mut self, v: Val, of: TermId) -> Res<Option<TermId>> {
        let ty = match v.operand() {
            Operand::Value(v) => self.b.ty(v),
            Operand::Const(t) => match self.w.terms.get(t) {
                // A global variable is a constant that stands for its address.
                Term::Ref { sym, args } if self.w.syms[sym].kind == Kind::Global => {
                    let ty = self.w.type_of(sym)?;
                    return Ok(Some(self.w.fill(ty, args)?));
                }
                // A null pointer is a constant too, and it is the address of what it would point to.
                _ => match self.w.terms.type_of_value(t) {
                    Some(ty) => ty,
                    None => return Ok(None),
                },
            },
        };
        Ok(match self.w.terms.get(ty) {
            Term::Mode { ty, .. } => Some(ty),
            _ => (self.w.pointee(ty)).filter(|_| !self.w.same_type(ty, of)),
        })
    }
    /// Follows the steps of a place by address as far as addresses go. Gives the address, its type and the number of steps.
    fn walk(&mut self, a: Val, p: &Place) -> (Val, TermId, usize) {
        let around = core::mem::replace(&mut self.b.loc, p.loc);
        let (mut a, mut ty) = (a, p.ty);
        let mut done = 0;
        for &(part, t) in &p.parts {
            let at = self.address_type(t);
            a = match part {
                Part::Field(f) => self.b.val(Op::FieldPtr, f, &[a], at),
                Part::Elem(e, loc) => self.element_at(loc, Op::ElemPtr, &[a, e], at),
                _ => break,
            };
            ty = t;
            done += 1;
        }
        self.b.loc = around;
        (a, ty, done)
    }
    /// Makes the only component that a place names an element, which has an address.
    ///
    /// Only what needs an address asks for this, because not every target has one for a component.
    fn name_component(&mut self, p: &mut Place, at: Loc) {
        let Some(&(last, ty)) = p.parts.last() else {
            return;
        };
        let mut number = |i: u32| Part::Elem(Val::constant(self.w.terms.int(i as i64)), at);
        match last {
            Part::Swizzle(mask) if mask.len() == 1 => {
                p.parts.pop();
                p.parts.extend(mask.iter().map(|i| (number(i), ty)));
            }
            Part::Picks(picks) if picks.len() == 1 => {
                p.parts.pop();
                let (row, column) = picks.get(0);
                let (row, column) = (number(row), number(column));
                let matrix = p.parts.last().map_or(p.ty, |l| l.1);
                p.parts.push((row, self.row_type(matrix)));
                p.parts.push((column, ty));
            }
            _ => {}
        }
    }
    /// The address of a place, if all of it has one.
    fn address(&mut self, p: &Place) -> Option<Val> {
        let Root::Address(a) = p.root else {
            return None;
        };
        p.has_address().then(|| self.walk(a, p).0)
    }
    /// The same for an address that whoever gets it can write to later.
    fn lasting_address(&mut self, p: &Place) -> Option<Val> {
        self.address(p).filter(|_| p.back.is_empty())
    }
    fn load(&mut self, p: &Place) -> Res<Val> {
        let (mut v, mut ty, done) = match &p.root {
            Root::Address(a) => {
                let (a, ty, n) = self.walk(*a, p);
                let v = self.b.val(Op::Load, 0, &[a], ty);
                if let Some(v) = v.as_value().filter(|_| self.told.has_unset()) {
                    self.told.names.insert(v, p.named);
                }
                (v, ty, n)
            }
            Root::Value(v) => (*v, p.ty, 0),
            Root::Access { member, args } => {
                // The accessor gives all of the value, so a message about it leads to its name and not to the part.
                let around = core::mem::replace(&mut self.b.loc, p.named);
                let v = self.read_access(*member, args, p.ty)?;
                self.b.loc = around;
                (v, p.ty, 0)
            }
        };
        let around = self.b.loc;
        for &(part, t) in &p.parts[done..] {
            // Upstream takes components out where the value is needed.
            self.b.loc = match part {
                Part::Swizzle(_) | Part::Picks(_) => around,
                _ => p.loc,
            };
            v = self.take(v, ty, part, t);
            ty = t;
        }
        self.b.loc = around;
        Ok(v)
    }
    /// An instruction that uses an index. What is wrong with the index is reported where it stands, not where the place is read or written.
    fn element_at(&mut self, loc: Loc, op: Op, args: &[Val], ty: TermId) -> Val {
        let around = core::mem::replace(&mut self.b.loc, loc);
        let v = self.b.val(op, 0, args, ty);
        self.b.loc = around;
        v
    }
    /// One element of a matrix.
    fn element(&mut self, m: Val, ty: TermId, (r, c): (u32, u32)) -> Val {
        let r = Val::constant(self.w.terms.int(r as i64));
        let c = Val::constant(self.w.terms.int(c as i64));
        let row = self.row_type(ty);
        let row = self.b.val(Op::Elem, 0, &[m, r], row);
        let elem = self.w.element(ty);
        self.b.val(Op::Elem, 0, &[row, c], elem)
    }
    fn row_type(&mut self, ty: TermId) -> TermId {
        match self.w.as_matrix(ty) {
            Some([elem, _, cols, _]) => self.w.vector(elem, cols),
            None => TermId::ERROR,
        }
    }
    /// Takes a part of type `ty` out of a value of type `from`.
    fn take(&mut self, v: Val, from: TermId, part: Part, ty: TermId) -> Val {
        match part {
            Part::Field(i) => self.b.val(Op::Field, i, &[v], ty),
            Part::Fields(l) => {
                let fields = self.picked(l, ty);
                let mut items = List::new();
                for (i, t) in fields {
                    items.push(self.b.val(Op::Field, i, &[v], t));
                }
                self.b.val(Op::Make, 0, &items, ty)
            }
            Part::Elem(i, loc) => self.element_at(loc, Op::Elem, &[v, i], ty),
            Part::Swizzle(m) => self.b.val(Op::Swizzle, m.0, &[v], ty),
            Part::Retype => self.b.val(Op::Cast, 0, &[v], ty),
            Part::Open => self.b.val(Op::OpenDyn, 0, &[v], ty),
            Part::Bits(b) => self.take_bits(v, from, b, ty),
            Part::Picks(p) => {
                let items: List<Val> = (0..p.len())
                    .map(|k| self.element(v, from, p.get(k)))
                    .collect();
                if let [one] = items[..] {
                    return one;
                }
                self.b.val(Op::Make, 0, &items, ty)
            }
        }
    }
    /// The numbers of fields and their types, which are those of the elements of the tuple `ty`.
    fn picked(&self, l: ListId, ty: TermId) -> List<(u32, TermId)> {
        let terms = &self.w.terms;
        let types = match terms.get(ty) {
            Term::Ref { args, .. } => match terms.get(terms.list(args)[0]) {
                Term::Pack(types) => types,
                _ => ListId::EMPTY,
            },
            _ => ListId::EMPTY,
        };
        let numbers = terms.list(l).iter().map(|&n| terms.as_int(n).unwrap_or(0));
        let types = terms.list(types).iter();
        numbers.zip(types).map(|(n, &t)| (n as u32, t)).collect()
    }
    fn store(&mut self, p: &Place, v: Val) -> Res<()> {
        let rest = self.rest_of(p)?;
        self.store_beside(p, rest, v)
    }
    /// The whole value of a property or subscript, when a place is only a part of it.
    fn rest_of(&mut self, p: &Place) -> Res<Option<Val>> {
        // The same number under another type is all of the value.
        let is_part = p.parts.iter().any(|(p, _)| !matches!(p, Part::Retype));
        Ok(match &p.root {
            Root::Access { member, args } if is_part => {
                Some(self.read_access(*member, args, p.ty)?)
            }
            _ => None,
        })
    }
    /// Writes to a place. `rest` is what [`Self::rest_of`] has given for it.
    fn store_beside(&mut self, p: &Place, rest: Option<Val>, v: Val) -> Res<()> {
        let v = match p.precise {
            true => self.exact(v, p.parts.last().map_or(p.ty, |part| part.1)),
            false => v,
        };
        match &p.root {
            Root::Address(a) => {
                let (a, ty, n) = self.walk(*a, p);
                let (parts, v) = self.under_own_type(ty, &p.parts[n..], v);
                if !self.store_only(a, ty, parts, v) {
                    let first = self.b.body().insts.len();
                    let old = self.b.val(Op::Load, 0, &[a], ty);
                    self.told.keep(self.b.body(), first);
                    let new = self.replace(old, ty, parts, v);
                    self.b.emit(Op::Store, 0, &[a, new], &[]);
                }
            }
            Root::Access { member, args } => {
                let old = match rest {
                    Some(old) => old,
                    None => self.zero(p.ty),
                };
                let new = self.replace(old, p.ty, &p.parts, v);
                self.call_accessor(*member, Kind::Set, args, Some(new), TermId::VOID)?;
                if rest.is_some() && self.is_texel(*member) {
                    let store = InstId(self.b.body().insts.len() as u32 - 1);
                    self.b.set_flags(store, flags::PART);
                }
            }
            Root::Value(_) => {}
        }
        self.copy_back(&p.back)
    }
    /// The steps to a place without those at the end that only give its number another type, and the value that belongs there.
    fn under_own_type<'p>(
        &mut self,
        ty: TermId,
        mut parts: &'p [(Part, TermId)],
        mut v: Val,
    ) -> (&'p [(Part, TermId)], Val) {
        while let [rest @ .., (Part::Retype, _)] = parts {
            v = self
                .b
                .val(Op::Cast, 0, &[v], rest.last().map_or(ty, |l| l.1));
            parts = rest;
        }
        (parts, v)
    }
    /// Writes the parts of a value in memory that these steps name, and nothing beside them. Gives `false` if they have no addresses.
    ///
    /// Another thread can write the rest at the same time, and what a mesh shader gives cannot be read.
    fn store_only(&mut self, a: Val, ty: TermId, parts: &[(Part, TermId)], v: Val) -> bool {
        let elements: List<(u32, u32)> = match parts {
            [] => {
                self.b.emit(Op::Store, 0, &[a, v], &[]);
                return true;
            }
            [(Part::Swizzle(m), _)] => {
                self.b.emit(Op::StoreSwizzle, m.0, &[a, v], &[]);
                return true;
            }
            [(Part::Fields(l), t)] => {
                for (k, (i, t)) in self.picked(*l, *t).into_iter().enumerate() {
                    let x = self.b.val(Op::Field, k as u32, &[v], t);
                    let to = self.address_type(t);
                    let to = self.b.val(Op::FieldPtr, i, &[a], to);
                    self.b.emit(Op::Store, 0, &[to, x], &[]);
                }
                return true;
            }
            [(Part::Picks(p), _)] => (0..p.len()).map(|k| p.get(k)).collect(),
            [(Part::Picks(p), _), (Part::Swizzle(m), _)] => {
                m.iter().map(|k| p.get(k as usize)).collect()
            }
            _ => return false,
        };
        let (row, elem) = (self.row_type(ty), self.w.element(ty));
        let (row, to) = (self.address_type(row), self.address_type(elem));
        for (k, &(r, c)) in elements.iter().enumerate() {
            let mut number = |n: usize| Val::constant(self.w.terms.int(n as i64));
            let (k, r, c) = (number(k), number(r as usize), number(c as usize));
            let x = match elements.len() {
                1 => v,
                _ => self.b.val(Op::Elem, 0, &[v, k], elem),
            };
            let row = self.b.val(Op::ElemPtr, 0, &[a, r], row);
            let to = self.b.val(Op::ElemPtr, 0, &[row, c], to);
            self.b.emit(Op::Store, 0, &[to, x], &[]);
        }
        true
    }
    /// The value `old` with one part of it replaced.
    fn replace(&mut self, old: Val, ty: TermId, parts: &[(Part, TermId)], v: Val) -> Val {
        let Some((&(part, t), rest)) = parts.split_first() else {
            return v;
        };
        let v = if rest.is_empty() {
            v
        } else {
            let inner = self.take(old, ty, part, t);
            self.replace(inner, t, rest, v)
        };
        match part {
            Part::Field(i) => self.b.val(Op::WithField, i, &[old, v], ty),
            Part::Fields(l) => {
                let mut old = old;
                for (k, (i, t)) in self.picked(l, t).into_iter().enumerate() {
                    let x = self.b.val(Op::Field, k as u32, &[v], t);
                    old = self.b.val(Op::WithField, i, &[old, x], ty);
                }
                old
            }
            Part::Elem(i, loc) => self.element_at(loc, Op::WithElem, &[old, i, v], ty),
            Part::Swizzle(m) => self.b.val(Op::WithSwizzle, m.0, &[old, v], ty),
            Part::Retype => self.b.val(Op::Cast, 0, &[v], ty),
            Part::Open => {
                let proof = match self.w.terms.get(t) {
                    Term::Opened { id, interface, .. } => self.w.terms.add(Term::Opened {
                        id,
                        interface,
                        proof: true,
                    }),
                    _ => TermId::ERROR,
                };
                self.b.val(Op::MakeDyn, proof.0, &[v], ty)
            }
            Part::Bits(b) => self.replace_bits(old, ty, b, v, t),
            Part::Picks(p) => {
                let elem = self.w.element(ty);
                let row_type = self.row_type(ty);
                let mut old = old;
                for k in 0..p.len() {
                    let x = if p.len() == 1 {
                        v
                    } else {
                        let k = Val::constant(self.w.terms.int(k as i64));
                        self.b.val(Op::Elem, 0, &[v, k], elem)
                    };
                    let (r, c) = p.get(k);
                    let r = Val::constant(self.w.terms.int(r as i64));
                    let c = Val::constant(self.w.terms.int(c as i64));
                    let row = self.b.val(Op::Elem, 0, &[old, r], row_type);
                    let row = self.b.val(Op::WithElem, 0, &[row, c, x], row_type);
                    old = self.b.val(Op::WithElem, 0, &[old, r, row], ty);
                }
                old
            }
        }
    }

    // Statements.

    fn open(&mut self, i: InstId, region: usize) {
        self.open_with(i, region, &[]);
    }
    /// Opens a region with parameters, and gives them.
    fn open_with(&mut self, i: InstId, region: usize, params: &[TermId]) -> Range<ValueId> {
        self.regions.push(self.region_count);
        self.region_count += 1;
        self.b.open(i, region, params)
    }
    fn close(&mut self) {
        self.b.close();
        self.regions.pop();
    }
    /// The value that a variable starts with.
    fn kept(&mut self, l: LocalId, v: Val) -> Val {
        let local = self.t.locals[l];
        if local.is_precise {
            self.exact(v, local.ty)
        } else {
            v
        }
    }
    fn declare(&mut self, l: LocalId, init: Option<Val>) {
        let local = self.t.locals[l];
        if local.ty.is_error() {
            self.w.given_up.get_or_insert(local.span);
        }
        if self.escaping.contains(&l) {
            if let (Some(Slot::Var(a)), Some(v)) = (self.locals[l], init) {
                let v = self.kept(l, v);
                self.b.emit(Op::Store, 0, &[a, v], &[]);
            }
            return;
        }
        self.declared_in[l] = *self.regions.last().unwrap_or(&0);
        let init = init.map(|v| self.kept(l, v));
        let is_empty = init.is_some_and(|v| self.is_empty_handle(v, local.ty));
        let slot = match init {
            // An array is read with indices that are only known at run time, which needs memory anyway.
            Some(v) if !self.written[l] && self.w.as_array(local.ty).is_none() => {
                self.b.name(v, local.name);
                if is_empty {
                    self.told.begin(v, local.span, false);
                } else {
                    self.show(local.name, local.ty, local.span.start, v);
                }
                Slot::Value(v)
            }
            _ => {
                let a = self.own_variable(local.name, local.ty, local.span.start);
                if let Some(v) = init {
                    self.b.emit(Op::Store, 0, &[a, v], &[]);
                }
                if init.is_none() || is_empty {
                    self.told.begin(a, local.span, false);
                }
                Slot::Var(a)
            }
        };
        self.locals[l] = Some(slot);
        self.open_box(l);
    }
    /// Whether a value is what the declaration of a ray query or hit object gives, which leads to nothing until something fills it.
    fn is_empty_handle(&mut self, v: Val, ty: TermId) -> bool {
        let is_handle = match self.w.terms.get(ty) {
            Term::Ref { sym, .. } => {
                let magic = self.w.magic.get(&sym).map(|&m| self.w.name(m));
                matches!(magic, Some("ray_query" | "hit_object"))
            }
            _ => false,
        };
        let made = v.as_value().filter(|_| is_handle);
        let Some(i) = self
            .b
            .body()
            .insts
            .as_slice()
            .last()
            .filter(|_| made.is_some())
        else {
            return false;
        };
        let is_call = i.op == Op::Call && i.results.first() == made && i.args.is_empty();
        // The number of any other instruction names no function.
        let callee = match is_call {
            true => callee_of(self.w, TermId(i.data)),
            false => Sym::NONE,
        };
        let is_new = !callee.is_none() && self.w.kind(callee) == Kind::Ctor;
        if let (true, Some(v)) = (is_new, made) {
            self.told.empty.insert(v);
        }
        is_new
    }
    /// Opens a box as soon as the variable has it.
    /// A later expression can name only the type of what is inside, without opening the box itself.
    fn open_box(&mut self, l: LocalId) {
        if let (Some(ty), Some(Slot::Value(v))) = (self.t.locals[l].opened, self.locals[l]) {
            self.b.val(Op::OpenDyn, 0, &[v], ty);
        }
    }
    /// Gives `this` the defaults of its fields before the body of a constructor runs.
    fn start_constructor(&mut self, ty: TermId) -> Res<()> {
        let a = if self.w.is_class(ty) {
            let object = self.b.val(Op::Alloc, 0, &[], ty);
            self.this = Some(Slot::Value(object));
            if self.replaces_object {
                let name = self.w.names.add("this");
                let a = self.own_variable(name, ty, self.b.loc);
                self.b.emit(Op::Store, 0, &[a, object], &[]);
                self.this = Some(Slot::Var(a));
            }
            object
        } else {
            let name = self.w.names.add("this");
            let a = self.own_variable(name, ty, self.b.loc);
            self.this = Some(Slot::Var(a));
            a
        };
        let Some((sym, args)) = self.w.head(ty) else {
            return Ok(());
        };
        let base = self.w.struct_base(sym)?;
        for part in base.into_iter().chain(self.w.fields_of(sym)?) {
            let Some(f) = self.w.start_function(part)? else {
                continue;
            };
            let t = self.w.type_of(part)?;
            let t = self.w.fill(t, args)?;
            let f = self.w.terms.add(Term::Ref { sym: f, args });
            let v = self.b.val(Op::Call, f.0, &[], t);
            let i = match Some(part) == base {
                true => 0,
                false => self.w.field_position(part)?,
            };
            let v = match self.is_precise(part) {
                true => self.exact(v, t),
                false => v,
            };
            self.set_field(a, i, v, t);
        }
        Ok(())
    }
    fn set_field(&mut self, object: Val, field: u32, v: Val, ty: TermId) {
        let at = self.address_type(ty);
        let p = self.b.val(Op::FieldPtr, field, &[object], at);
        self.b.emit(Op::Store, 0, &[p, v], &[]);
    }
    fn break_out(&mut self, i: InstId) {
        if !self.b.ended() {
            self.b.jump(Op::Break, i, &[]);
        }
    }
    /// Runs the deferred statements down to a level, the last one first. They stay registered for other ways out.
    fn run_defers(&mut self, down_to: usize) -> Res<()> {
        let all = self.defers.clone();
        for i in (down_to..all.len()).rev() {
            // A deferred statement does not run the ones after it again.
            self.defers.truncate(i);
            self.step(all[i])?;
        }
        self.defers = all;
        Ok(())
    }
    fn leave_function(&mut self, value: Option<Val>) -> Res<()> {
        self.run_defers(0)?;
        let first = self.b.body().insts.len();
        self.give_back(value);
        self.exits.push(Exit {
            insts: first..self.b.body().insts.len(),
            is_end: false,
        });
        Ok(())
    }
    fn give_back(&mut self, value: Option<Val>) {
        if self.throws != TermId::VOID {
            self.return_value(value);
            return;
        }
        let value = match (self.makes, self.this) {
            (Some(ty), Some(Slot::Var(a))) => Some(self.b.val(Op::Load, 0, &[a], ty)),
            (Some(_), Some(Slot::Value(object))) => Some(object),
            _ => value,
        };
        match value {
            Some(v) if self.result != TermId::VOID => _ = self.b.emit(Op::Return, 0, &[v], &[]),
            _ => _ = self.b.emit(Op::Return, 0, &[], &[]),
        }
    }
    /// The value of a condition that is known while compiling.
    fn known(&self, n: NodeId) -> Option<bool> {
        match self.t.nodes[n].kind {
            NodeKind::Const(t) => self.w.terms.as_int(t).map(|v| v != 0),
            _ => None,
        }
    }
    /// An array of a length that is not known yet, whose elements an expression gives one after the other.
    fn filled(&mut self, elem: NodeId, ty: TermId) -> Res<Val> {
        let Some((_, len)) = self.w.as_array(ty) else {
            return Ok(self.zero(ty));
        };
        let int = TermId::scalar(Scalar::I32);
        let [zero, one] = [0, 1].map(|n| Val::constant(self.w.terms.int(n)));
        let all = self.variable(Name::NONE, ty);
        // As in every other loop, what changes from round to round is a variable. Derivatives depend on that.
        let count = self.variable(Name::NONE, int);
        self.b.emit(Op::Store, 0, &[count, zero], &[]);
        // Nobody wrote this loop, so nobody could tell a derivative how often it runs.
        let l = self.b.begin(Op::Loop, len.0, &[], 2, &[]);
        self.open(l, 0);
        let k = self.b.val(Op::Load, 0, &[count], int);
        let more = self
            .b
            .val(Op::Lt, 0, &[k, Val::constant(len)], TermId::BOOL);
        let i = self.b.begin(Op::If, 0, &[more], 2, &[]);
        self.open(i, 0);
        self.break_out(i);
        self.close();
        self.open(i, 1);
        self.break_out(l);
        self.close();
        let v = self.value(elem)?;
        let to = self.address_type(self.ty(elem));
        let to = self.b.val(Op::ElemPtr, 0, &[all, k], to);
        self.b.emit(Op::Store, 0, &[to, v], &[]);
        self.b.jump(Op::Continue, l, &[]);
        self.close();
        self.open(l, 1);
        let k = self.b.val(Op::Load, 0, &[count], int);
        let next = self.b.val(Op::Add, 0, &[k, one], int);
        self.b.emit(Op::Store, 0, &[count, next], &[]);
        self.b.jump(Op::Next, l, &[]);
        self.close();
        Ok(self.b.val(Op::Load, 0, &[all], ty))
    }
    /// Begins an `if` with the value of a condition.
    fn branch(&mut self, cond: NodeId, results: &[TermId]) -> Res<InstId> {
        let c = self.value(cond)?;
        let i = self.b.begin(Op::If, 0, &[c], 2, results);
        let node = self.t.nodes[cond];
        if c.is_const() && (node.named || !matches!(node.kind, NodeKind::Const(_))) {
            self.told.named.insert(i);
        }
        Ok(i)
    }
    /// Leaves a loop when the condition is false.
    fn test(&mut self, l: InstId, cond: NodeId) -> Res<()> {
        if self.known(cond) == Some(true) {
            return Ok(());
        }
        let i = self.branch(cond, &[])?;
        self.open(i, 0);
        self.break_out(i);
        self.close();
        self.open(i, 1);
        self.break_out(l);
        self.close();
        Ok(())
    }
    fn step(&mut self, s: StepId) -> Res<()> {
        // What follows a jump is never reached. It has been checked, which is all that it needs.
        if self.b.ended() {
            return Ok(());
        }
        let around = core::mem::replace(&mut self.b.loc, self.t.step_locs[s]);
        self.step_here(s)?;
        self.b.loc = around;
        Ok(())
    }
    fn step_here(&mut self, s: StepId) -> Res<()> {
        match self.t.steps[s] {
            Step::Expr(n) => self.effect(n)?,
            Step::Var { local, init } => {
                let v = match init {
                    Some(n) => Some(self.value(n)?),
                    None => None,
                };
                let start = self.t.locals[local].span.start;
                let is_watched = self.w.has_classes || self.told.has_unset();
                if let Some(v) = v.filter(|_| is_watched) {
                    self.told.use_at(v, start);
                }
                let loc = core::mem::replace(&mut self.b.loc, start);
                self.declare(local, v);
                self.b.loc = loc;
            }
            Step::Block(items) => {
                let defers = self.defers.len();
                for &i in self.t.step_refs.slice(items) {
                    self.step(i)?;
                }
                if !self.b.ended() {
                    self.run_defers(defers)?;
                }
                self.defers.truncate(defers);
            }
            Step::If {
                cond,
                yes,
                no,
                hint,
            } => {
                let i = self.branch(cond, &[])?;
                self.b.set_flags(i, hint);
                for (r, side) in [(0, Some(yes)), (1, no)] {
                    self.open(i, r);
                    if let Some(s) = side {
                        self.step(s)?;
                    }
                    self.break_out(i);
                    self.close();
                }
                self.b.end_unless_left(i);
            }
            Step::Loop {
                id,
                cond,
                step,
                body,
                after,
                hint,
                times,
                counted,
            } => {
                let mut bound = times.or(counted.map(|c| c.times));
                // `do { ... } while (false)` is no loop, only a block that `break` can leave, so nobody has to say how often it runs.
                if bound.is_none() && cond.is_some_and(|c| self.known(c) == Some(false)) {
                    bound = Some(self.w.terms.int(i64::from(after)));
                }
                let l = self
                    .b
                    .begin(Op::Loop, bound.map_or(0, |t| t.0), &[], 2, &[]);
                self.b.set_flags(l, hint);
                self.jumps.insert(
                    id,
                    Target {
                        inst: l,
                        defers: self.defers.len(),
                    },
                );
                self.open(l, 0);
                if let (false, Some(c)) = (after, cond) {
                    self.test(l, c)?;
                }
                self.step(body)?;
                if !self.b.ended() {
                    self.b.jump(Op::Continue, l, &[]);
                }
                self.close();
                if let Some(c) = counted {
                    // When the body moves the variable too, the header does not say how often it runs.
                    let holds = !self.is_changed(c.by);
                    if !holds && times.is_none() {
                        self.b.set_data(l, 0);
                    }
                    if let (true, Some(at)) = (holds, c.spare) {
                        let n = self.w.terms.as_int(c.times).unwrap_or(0);
                        self.w.diags.push(
                            Diag::warning(
                                30519,
                                at,
                                text!("this loop runs at most {n} times, which is less than '[MaxIters]' says"),
                            )
                            .help(text!("write '[MaxIters({n})]', or leave the attribute out")),
                        );
                    }
                }
                self.open(l, 1);
                if let Some(s) = step {
                    self.effect(s)?;
                }
                if let (true, Some(c)) = (after, cond) {
                    self.test(l, c)?;
                }
                self.b.jump(Op::Next, l, &[]);
                self.close();
                self.b.end_unless_left(l);
            }
            Step::Switch {
                id,
                value,
                cases,
                hint,
            } => {
                let choice = match self.t.nodes[value].kind {
                    NodeKind::Const(t) => match self.w.terms.get(t) {
                        Term::Calc { op, .. } => Some(op),
                        _ => None,
                    },
                    _ => None,
                };
                let is_choice = matches!(choice, Some(Calc::Target | Calc::Stage));
                let v = self.value(value)?;
                let cases = List::from(self.t.cases.slice(cases));
                let mut list: List<(List<Val>, bool)> = List::new();
                for c in &cases {
                    let values = self.args(c.values)?;
                    list.push((values, c.default));
                }
                let has_default = cases.iter().any(|c| c.default);
                if !has_default {
                    list.push((List::new(), true));
                }
                let refs: List<(&[Val], bool)> = list.iter().map(|(v, d)| (&v[..], *d)).collect();
                let i = self.b.begin_switch(v, &refs, &[]);
                self.b.set_flags(i, hint);
                self.jumps.insert(
                    id,
                    Target {
                        inst: i,
                        defers: self.defers.len(),
                    },
                );
                for r in 0..list.len() {
                    self.open(i, r);
                    if let Some(c) = cases.get(r) {
                        self.step(c.body)?;
                        if r + 1 < cases.len() && !self.b.ended() && !is_choice {
                            self.b.emit(Op::Fallthrough, 0, &[], &[]);
                        }
                    } else if choice == Some(Calc::Target) {
                        // A target without a case is an error, so nothing goes on from here.
                        self.b.emit(Op::Unreachable, 0, &[], &[]);
                    }
                    self.break_out(i);
                    self.close();
                }
                self.b.end_unless_left(i);
            }
            Step::Break(id) => {
                if let Some(&t) = self.jumps.get(&id) {
                    self.run_defers(t.defers)?;
                    self.break_out(t.inst);
                }
            }
            Step::Continue(id) => {
                if let Some(&t) = self.jumps.get(&id) {
                    self.run_defers(t.defers)?;
                    self.b.jump(Op::Continue, t.inst, &[]);
                }
            }
            Step::Return(Some(n)) if self.returns_place => {
                let mut p = self.place(n, Wants::Returned)?;
                for (part, _) in p.parts.iter_mut() {
                    // One component has an address like an element.
                    if let Part::Swizzle(m) = *part
                        && m.len() == 1
                    {
                        let i = self.w.terms.int(m.get(0) as i64);
                        *part = Part::Elem(Val::constant(i), self.t.nodes[n].at);
                    }
                }
                let v = match self.lasting_address(&p) {
                    Some(a) => a,
                    None => self.no_address(n, &p),
                };
                self.leave_function(Some(v))?;
            }
            Step::Return(value) => {
                let v = match value {
                    Some(n) if self.precise => {
                        let v = self.value(n)?;
                        Some(self.exact(v, self.ty(n)))
                    }
                    Some(n) => Some(self.value(n)?),
                    None => None,
                };
                self.leave_function(v)?;
            }
            Step::Discard => _ = self.b.emit(Op::Discard, 0, &[], &[]),
            Step::Defer(s) => self.defers.push(s),
            Step::Throw { value, to } => {
                let v = self.value(value)?;
                self.throw(v, to)?;
            }
            Step::Catch {
                id,
                param,
                body,
                handler,
            } => self.catch(id, param, body, handler)?,
        }
        Ok(())
    }
}
