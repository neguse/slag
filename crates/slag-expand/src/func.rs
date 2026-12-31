//! Copies the generic body of a function for one set of arguments.

use crate::bits::Order;
use crate::known::Known;
use crate::packs::Element;
use crate::places::Places;
use crate::pointers::has_to_stay;
use crate::targets::Use;
use crate::{Expansion, Instance};
use slag_base::{Diag, List, Map, Name, Set, Severity, Span, Stop, Text, text};
use slag_ir::spirv::Block;
use slag_ir::*;
use slag_sema::{Kind, Made, Res, World, flag};

pub(crate) type Copying<'a> = Copier<'a, Generic, Mono>;

/// How many generic functions may call each other with new arguments each time. Upstream has the same limit.
pub(crate) const MAX_DEPTH: u32 = 512;

/// Replaces terms by what they are for the arguments of one instance.
pub(crate) struct Replace<'a> {
    pub x: &'a mut Expansion,
    pub w: &'a mut World,
    pub args: ListId,
    /// Copying cannot stop in the middle, so the reason to stop waits here until the end.
    pub stop: Option<Stop>,
    /// Where the function that called this one stands. Library code has no place of its own that a user could look at.
    pub outside: Option<Span>,
    /// The function was made as a derivative, so the order of its instructions is not that of the program.
    pub is_derivative: bool,
    /// The function opens a value of an interface type, so its types can depend on what is inside.
    pub opens: bool,
    /// The boxes of which the function itself says what is in them.
    pub known: Known,
    /// The value that was opened under each number.
    pub opened: Map<u32, Val>,
    /// Those of them that come from a variable that never gets a value.
    pub unset: Map<u32, ()>,
    /// What the constants of the instruction are that depend on the type of an opened value.
    pub chosen: Map<TermId, Val>,
    /// The parts of values of such types to which steps lead that wait for the instruction that uses them.
    pub places: Places,
    /// The elements for which the `expand` around are copied, the innermost last.
    pub elements: List<Element>,
    /// How many copies the `expand` of this function have made.
    pub copies: u32,
    /// Whether a borrowed place is passed itself, and what is read from such a place to be copied back.
    pub lent: Map<ValueId, bool>,
    /// The places in the memory of this function of which a call gets a copy.
    pub borrowed: Map<ValueId, Val>,
    /// The blocks of the new function that only give constants.
    pub idle: Set<InstId>,
    /// How many instructions of the new function have been counted as work.
    pub counted: usize,
}

impl<'a> Replace<'a> {
    pub(crate) fn new(x: &'a mut Expansion, w: &'a mut World, args: ListId) -> Self {
        Replace {
            x,
            w,
            args,
            stop: None,
            outside: None,
            is_derivative: false,
            opens: false,
            known: Known::default(),
            opened: Map::new(),
            unset: Map::new(),
            chosen: Map::new(),
            places: Places::new(),
            elements: List::new(),
            copies: 0,
            lent: Map::new(),
            borrowed: Map::new(),
            idle: Set::new(),
            counted: 0,
        }
    }
    /// Whether the function has to end here, because the host allows no more work or no more memory.
    ///
    /// Some instructions become thousands, so what they are replaced by counts as well.
    fn is_over(&mut self, c: &Copying<'_>) -> bool {
        let made = c.out.body().insts.len();
        self.w.meter.work(1 + made.saturating_sub(self.counted));
        self.counted = made;
        if self.w.meter.is_due() {
            self.x.weigh(self.w, c.out.body().bytes());
        }
        let over = self.w.meter.check();
        self.stop = self.stop.or(over.err());
        over.is_err()
    }
}

impl Replace<'_> {
    pub(crate) fn caught<T>(&mut self, r: Res<T>) -> Option<T> {
        match r {
            Ok(x) => Some(x),
            Err(stop) => {
                self.stop = Some(stop);
                None
            }
        }
    }
    pub(crate) fn fill(&mut self, t: TermId) -> TermId {
        let t = self.as_asked(t);
        let r = self.w.agreed(t);
        self.caught(r).unwrap_or(TermId::ERROR)
    }
    /// The same with the claims that this function knows, although others may count in the program.
    fn as_asked(&mut self, t: TermId) -> TermId {
        let r = self.w.fill(t, self.args);
        let t = self.caught(r).unwrap_or(TermId::ERROR);
        let r = self.known.replace(self.w, t);
        let t = self.caught(r).unwrap_or(TermId::ERROR);
        let t = self.at_element(t);
        match self.w.check_shapes(t, self.x.at) {
            Some(d) => {
                // Everything that is made from it has the same mistake.
                if !core::mem::replace(&mut self.x.has_bad_shape, true) {
                    self.w.diags.push(d);
                }
                TermId::ERROR
            }
            None => t,
        }
    }
    /// How many rounds a loop with `[ForceUnroll(t)]` may begin. The last of them only finds out that the loop is over.
    fn rounds(&mut self, t: TermId) -> u32 {
        let t = self.fill(t);
        let n = self.x.number(self.w, Some(t));
        match self.caught(n) {
            // Zero stands for no number.
            None | Some(0) => 0,
            Some(n) => n.clamp(0, i32::MAX as i64) as u32 + 1,
        }
    }
    pub(crate) fn val_type(&mut self, c: &Copying<'_>, v: Val) -> TypeId {
        match v.as_value() {
            Some(v) => c.out.ty(v),
            None => match v.as_const() {
                Some(k) => self.x.module.const_type(k),
                None => self.x.void(),
            },
        }
    }
    pub(crate) fn type_at(&mut self, c: &Copying<'_>, v: Val) -> Type {
        let t = self.val_type(c, v);
        self.x.module.types.get(t)
    }
    /// The type behind an address.
    pub(crate) fn pointee(&mut self, t: TermId) -> TypeId {
        let t = self.fill(t);
        let r = match (self.w.terms.get(t), self.w.pointee(t)) {
            (Term::Mode { ty, .. }, _) => self.x.ty(self.w, ty),
            (_, Some(to)) => self.x.ty_or_void(self.w, to),
            _ => self.x.ty(self.w, t),
        };
        self.caught(r).unwrap_or(TypeId(0))
    }
    /// Appends an instruction that gives an address in a known kind of memory.
    fn address(
        &mut self,
        c: &mut Copying<'_>,
        id: InstId,
        op: Op,
        data: u32,
        args: &[Val],
        space: Space,
    ) {
        let r = c.src.insts[id].results.at(0);
        let to = self.pointee(c.src.values[r]);
        let ty = self.x.module.types.ptr(to, space);
        let v = c.out.val(op, data, args, ty);
        c.map(r, v);
    }
    pub(crate) fn instead(&mut self, c: &mut Copying<'_>, id: InstId, v: Val) {
        if let Some(r) = c.src.insts[id].results.first() {
            c.map(r, v);
        }
    }
    pub(crate) fn result_type(&mut self, c: &Copying<'_>, id: InstId) -> TypeId {
        match c.src.insts[id].results.first() {
            Some(r) => Edit::<Generic, Mono>::ty(self, c.src.values[r]),
            None => self.x.void(),
        }
    }
    pub(crate) fn consts(&self, args: &[Val]) -> Option<List<ConstId>> {
        args.iter().map(|a| a.as_const()).collect()
    }
    fn is_scalar(&self, t: TypeId) -> bool {
        matches!(self.x.module.types.get(t), Type::Scalar(_))
    }
    /// Whether an operand is a vector that has become its only element, or the address of one. `ty` is the type of the vector now.
    fn is_single(&mut self, src: &Body<Generic>, v: Val, ty: TypeId) -> bool {
        if self.is_scalar(ty) {
            return true;
        }
        let Some(v) = v.as_value().filter(|_| self.x.has_singles) else {
            return false;
        };
        let t = self.fill(src.values[v]);
        let t = match self.w.terms.get(t) {
            Term::Mode { ty, .. } => ty,
            _ => self.w.pointee(t).unwrap_or(t),
        };
        let one = self.w.terms.int(1);
        self.w.as_vector(t).is_some_and(|(_, n)| n == one)
    }

    fn call(&mut self, c: &mut Copying<'_>, id: InstId, args: List<Val>) {
        let inst = c.src.insts[id];
        let func = self.as_asked(TermId(inst.data));
        let r = self.w.agreed_callee(func);
        let func = self.caught(r).unwrap_or(TermId::ERROR);
        let Term::Ref { sym, args: given } = self.w.terms.get(func) else {
            // Nobody knows which function this is, and that has been reported.
            if !func.is_error() && func != TermId::VOID {
                let name = self.w.show(func);
                self.x.unsupported(
                    self.w,
                    text!("a call of '{name}', which is not known here"),
                    "call the function itself, and not a value that stands for it",
                );
            }
            self.x.leave_out();
            self.give_nothing(c, id);
            return;
        };
        let r = self.w.exported_for(sym);
        let (sym, func) = match self.caught(r) {
            Some(s) if s != sym => (
                s,
                self.w.terms.add(Term::Ref {
                    sym: s,
                    args: given,
                }),
            ),
            _ => (sym, func),
        };
        // The caller knows only the type of a function that it was given.
        let is_given = matches!(self.w.terms.get(TermId(inst.data)), Term::Param(_));
        let args = if is_given {
            self.one_by_one(c, id, args)
        } else {
            args
        };
        if self.magic(sym) == "static_assert" {
            self.check_assertion(c, &args);
            return;
        }
        if self.magic(sym) == "aligned" {
            self.check_promise(c, id, &args);
        }
        let r = self.this_as_wanted(c, TermId(inst.data), sym, args);
        let Some(args) = self.caught(r) else {
            return;
        };
        let results: List<TypeId> = inst
            .results
            .iter()
            .map(|r| Edit::<Generic, Mono>::ty(self, c.src.values[r]))
            .collect();
        let magic = Text::from(self.magic(sym));
        if !magic.is_empty() {
            let to = results.first().copied();
            let to = to.unwrap_or_else(|| self.x.void());
            if let Some(v) = self.answer(c, &magic, func, &args, to) {
                self.instead(c, id, v);
                return;
            }
        }
        if let Some(&(op, data)) = self.w.ops.get(&sym) {
            if op.names_function() {
                self.instruction_with_function(c, id, op, func, args, results);
            } else {
                self.instruction(c, id, sym, (op, data), args, results);
            }
            return;
        }
        let spaces: List<Space> = args
            .iter()
            .filter_map(|&a| match self.type_at(c, a) {
                Type::Ptr { space, .. } => Some(space),
                _ => None,
            })
            .collect();
        let r = self.given_constants(c, sym, &args);
        let Some(Some(consts)) = self.caught(r) else {
            self.give_nothing(c, id);
            return;
        };
        let instance = Instance {
            consts,
            ..Instance::new(func, spaces)
        };
        let r = self.x.instance(self.w, instance);
        let Some(mut f) = self.caught(r) else {
            self.give_nothing(c, id);
            return;
        };
        if is_given && let Term::Ref { sym, args } = self.w.terms.get(func) {
            let r = self.w.sig(sym);
            let r = r.and_then(|sig| self.w.fill_sig(sig, args));
            let r = r.and_then(|sig| self.without_packs(&sig, f));
            let Some(new) = self.caught(r) else {
                self.give_nothing(c, id);
                return;
            };
            f = new;
        }
        let mut results = results;
        // Which memory a returned address points into is only known from the body.
        if let Some(r) = inst.results.first()
            && matches!(self.w.terms.get(c.src.values[r]), Term::Mode { .. })
        {
            let r = self.x.returned(self.w, f);
            if let Some(t) = self.caught(r) {
                results[0] = t;
            }
        }
        // A generic result can turn out to be nothing.
        if let Some(r) = inst.results.first()
            && self.fill(c.src.values[r]) == TermId::VOID
        {
            c.out.emit(Op::Call, f.0, &args, &[]);
            let nothing = Val::constant(self.x.nothing(self.w));
            self.instead(c, id, nothing);
            return;
        }
        let new = c.out.emit(Op::Call, f.0, &args, &results);
        for (o, n) in inst.results.iter().zip(c.out.results(new).iter()) {
            c.map(o, Val::value(n));
        }
    }
    /// The numbers that a call gives for `constexpr` parameters.
    ///
    /// The function gets a copy for them, because it can choose types and instructions by them, or make assertions about them.
    /// Without an answer, one of them can never be known, which has been reported.
    fn given_constants(
        &mut self,
        c: &Copying<'_>,
        sym: Sym,
        args: &[Val],
    ) -> Res<Option<List<(u32, ConstId)>>> {
        let sig = self.w.sig(sym)?;
        let sig = &self.w.sig_table[sig];
        let first = sig.this.is_some() as usize;
        let mut given = List::new();
        if first + sig.params.len() != args.len() {
            return Ok(Some(given));
        }
        let wanted = (first..).zip(&sig.params).filter(|(_, p)| p.is_constant);
        let wanted: List<_> = wanted.map(|(n, p)| (n, p.name)).collect();
        for (n, name) in wanted {
            let is_scalar = matches!(self.type_at(c, args[n]), Type::Scalar(_));
            match self.x.constant_of(self.w, &c.out, args[n])? {
                Some(k) if matches!(self.x.module.consts.get(k), Const::Scalar(..)) => {
                    given.push((n as u32, k));
                }
                // A function of the library may hand on what it got. Whoever needs the number asks again after that function is put into the place of its call.
                None if is_scalar && self.outside.is_none() && self.is_never_known(c, args[n]) => {
                    let name = self.w.name(name);
                    self.w.diags.push(
                        Diag::error(
                            40013,
                            self.x.at,
                            text!("'{name}' has to be known when the program is compiled"),
                        )
                        .help("give a constant for it, or a parameter that is 'constexpr' itself"),
                    );
                    return Ok(None);
                }
                _ => {}
            }
        }
        Ok(Some(given))
    }
    /// Whether a value comes from outside of the function, so that no optimization finds out what it is.
    fn is_never_known(&mut self, c: &Copying<'_>, v: Val) -> bool {
        let Some(def) = c.out.def(v) else {
            return true;
        };
        let i = c.out.body().insts[def];
        i.op == Op::Load
            && match self.type_at(c, c.out.body().args(def)[0]) {
                Type::Ptr { space, .. } => space != Space::Local,
                _ => true,
            }
    }
    /// Leaves out a load or store of the type `void`, which even a pointer without a type can lead to.
    fn moves_nothing(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        let i = c.src.insts[id];
        let moved = match i.results.first() {
            Some(r) => Val::value(r),
            None => c.src.args(id)[1],
        };
        if !self.gives_nothing(c, moved) {
            return false;
        }
        let nothing = Val::constant(self.x.nothing(self.w));
        self.instead(c, id, nothing);
        true
    }
    /// Whether a value of a generic type is of the type `void` here.
    fn gives_nothing(&mut self, c: &Copying<'_>, v: Val) -> bool {
        let t = self.term_of(c, v);
        t == TermId::VOID
    }
    fn gives_box(&mut self, c: &Copying<'_>, v: ValueId) -> bool {
        let t = self.term_of(c, Val::value(v));
        matches!(self.w.terms.get(t), Term::Dyn(_))
    }
    /// Reads `this` for a method that does not change it, although the requirement that it fulfils may. The call passes an address then.
    fn this_as_wanted(
        &mut self,
        c: &mut Copying<'_>,
        asked: TermId,
        found: Sym,
        mut args: List<Val>,
    ) -> Res<List<Val>> {
        let asked = slag_lower::callee_of(self.w, asked);
        if asked == found || args.is_empty() {
            return Ok(args);
        }
        let mut this = |s: Sym| -> Res<Option<Pass>> {
            let sig = self.w.sig(s)?;
            Ok(self.w.sig_table[sig].this)
        };
        if this(asked)?.is_some_and(Pass::writes)
            && this(found)? == Some(Pass::In)
            && let Type::Ptr { to, .. } = self.type_at(c, args[0])
        {
            args[0] = c.out.val(Op::Load, 0, &[args[0]], to);
        }
        Ok(args)
    }
    pub(crate) fn magic(&self, s: Sym) -> &str {
        self.w.magic.get(&s).map_or("", |&m| self.w.name(m))
    }
    /// Reports a wrong index into a vector that is gone after this, because it has become its only component.
    ///
    /// The passes look for all others, once everything that never runs is gone.
    fn check_index(&mut self, c: &Copying<'_>, id: InstId, index: Val) {
        let index = index.as_const().map(|c| self.x.module.consts.get(c));
        let Some(&Const::Scalar(_, bits @ 1..)) = index else {
            return;
        };
        let t = self.term_of(c, c.src.args(id)[0]);
        let t = match self.w.terms.get(t) {
            Term::Mode { ty, .. } => ty,
            _ => t,
        };
        let parts = index::Parts {
            whole: text!("'{}'", self.w.show(t)),
            part: "component",
            count: Some(1),
        };
        let d = parts.refuse(Severity::Error, self.x.at, bits as i64);
        self.w.diags.push(d);
    }
    /// A call that turns out to be a single instruction only now, because the type that has the function was a parameter.
    fn instruction(
        &mut self,
        c: &mut Copying<'_>,
        id: InstId,
        sym: Sym,
        (op, data): (Op, u32),
        args: List<Val>,
        results: List<TypeId>,
    ) {
        let r = slag_lower::passes(self.w, sym, args.len());
        let Some(passes) = self.caught(r) else {
            return;
        };
        let mut results = results;
        let own = results.len();
        let mut plain = List::new();
        let mut outs: List<Val> = List::new();
        for (&a, p) in args.iter().zip(passes) {
            if p == Pass::Out {
                // The instruction gives this value as a further result.
                if let Type::Ptr { to, .. } = self.type_at(c, a) {
                    results.push(to);
                    outs.push(a);
                }
            } else {
                plain.push(a);
            }
        }
        let new = c.out.emit(op, data, &plain, &results);
        for (o, n) in c.src.insts[id]
            .results
            .iter()
            .zip(c.out.results(new).iter())
        {
            c.map(o, Val::value(n));
        }
        for (i, a) in outs.into_iter().enumerate() {
            let v = c.out.result(new, own + i);
            c.out.emit(Op::Store, 0, &[a, v], &[]);
        }
    }
    /// Gives an undefined value for each result of an instruction that could not be copied.
    pub(crate) fn give_nothing(&mut self, c: &mut Copying<'_>, id: InstId) {
        for r in c.src.insts[id].results.iter() {
            let t = Edit::<Generic, Mono>::ty(self, c.src.values[r]);
            let v = self.x.module.consts.add(Const::Undef(t));
            c.map(r, Val::constant(v));
        }
    }
    /// Copies an instruction whose operands or results need another type.
    pub(crate) fn emit(&mut self, c: &mut Copying<'_>, id: InstId, args: &[Val], ty: TypeId) {
        let i = c.src.insts[id];
        let v = c.out.val(i.op, i.data, args, ty);
        if let Some(d) = c.out.def(v) {
            c.out.set_flags(d, i.flags);
        }
        self.instead(c, id, v);
    }
}

impl Edit<Generic, Mono> for Replace<'_> {
    fn ty(&mut self, t: TermId) -> TypeId {
        let t = self.fill(t);
        let r = self.x.ty(self.w, t);
        self.caught(r).unwrap_or(TypeId(0))
    }
    fn constant(&mut self, t: TermId) -> Val {
        let t = self.fill(t);
        if let Some(&v) = self.chosen.get(&t) {
            return v;
        }
        let r = self.x.constant(self.w, t);
        match self.caught(r) {
            Some(Some(c)) => Val::constant(c),
            Some(None) if t == TermId::UNSIZED => {
                let what = "this array has no length that the program could ask for";
                let d = Diag::error(56002, self.x.at, what);
                self.w.diags.push(d.help(
                    "pass the number of elements as a parameter, or write a length between '[' and ']'",
                ));
                Val::constant(self.x.module.consts.add(Const::Scalar(Scalar::I32, 0)))
            }
            Some(None) => {
                let name = self.w.show(t);
                self.x.unsupported(
                    self.w,
                    text!("the value '{name}', which is not known here"),
                    "pass the value as a parameter",
                );
                let v = self.x.void();
                Val::constant(self.x.module.consts.add(Const::Undef(v)))
            }
            None => Val::constant(ConstId(0)),
        }
    }
    fn callee(&mut self, _: TermId) -> FuncId {
        unreachable!("calls are handled as a whole")
    }
    fn inst(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        if self.is_over(c) {
            // Nobody sees what is here, but it has to be a function until its end.
            c.out.emit(Op::Unreachable, 0, &[], &[]);
            return true;
        }
        self.x.at = self.outside.unwrap_or(Span::at(c.src.insts[id].loc, 1));
        let is_done = self.replace(c, id);
        // What had no room for its types has become nothing, and a call of it would be left out silently.
        self.x.check_height(self.w);
        is_done
    }
}

impl Replace<'_> {
    /// Copies an instruction for the arguments of this function. `false` when it gets nothing but other types.
    fn replace(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        let i = c.src.insts[id];
        self.check_choice(c, id);
        self.chosen.clear();
        if self.w.terms.has_reads() {
            self.read_constants(c, id);
        }
        if i.op == Op::Asm {
            let code = Block::read(self.w.names.get(Name(i.data))).unwrap_or_default();
            self.copy_code(c, id, i.data, |n| match code.location(n) {
                Some(what) => Use::Location(what),
                None if code.takes_type(n) => Use::Type,
                None => Use::Value,
            });
            return true;
        }
        if i.op.is_native() {
            self.native(c, id);
            return true;
        }
        if !i.op.has_regions() {
            if self.x.has_no_vectors && self.computes_nothing(c, id) {
                return true;
            }
            return self.packs(c, id)
                || self.dynamic(c, id)
                || self.calculated(c, id)
                || self.special(c, id);
        }
        self.choose_constants(c, id);
        // What a region opens cannot be used behind it, where the same number may have been opened before.
        let before = self.opened.clone();
        if !self.packs(c, id) && !self.special(c, id) {
            c.copy(id, self);
        }
        self.opened = before;
        true
    }
    /// Leaves out an instruction whose result is a vector without components. `false` when it is something else.
    fn computes_nothing(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        let i = c.src.insts[id];
        if i.op.effect() != Effect::Pure || i.results.len() != 1 {
            return false;
        }
        let ty = self.result_type(c, id);
        if !matches!(self.x.module.types.get(ty), Type::Array { len: 0, .. }) {
            return false;
        }
        let nothing = self.undefined(ty);
        self.instead(c, id, nothing);
        true
    }
    /// Replaces an instruction on numbers that are known by its value. `false` when it is something else.
    ///
    /// Later passes would find out the same, but assertions and choices between types are decided here.
    fn calculated(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        let i = c.src.insts[id];
        if !fold::can_wait(i.op) {
            return false;
        }
        let args = c.vals(c.src.args(id), self);
        if args.iter().any(|a| a.as_value().is_some()) {
            return false;
        }
        let ty = self.result_type(c, id);
        if !self.is_scalar(ty) {
            return false;
        }
        // What targets disagree about is no number that is known, and it gets a message when the function is finished.
        if let &[x, y] = &args[..]
            && let Some(kind) = self.x.module.types.get(ty).scalar()
            && let (x, Some(y)) = (self.number(x), self.number(y))
            && fold::depends_on_target(i.op, kind, x, y)
        {
            return false;
        }
        let (mut t, _) = fold::split(&mut self.x.module);
        let Some(v) = fold::instruction(&mut t, i.op, i.data, &args, ty) else {
            return false;
        };
        self.instead(c, id, v);
        true
    }
    /// Makes a variable like an old one, for another type.
    pub(crate) fn variable(&mut self, c: &mut Copying<'_>, old: Inst, ty: TypeId) -> Val {
        let var = c.out.emit(Op::Var, old.data, &[], &[ty]);
        c.out.set_flags(var, old.flags & !flags::ZEROED);
        let v = c.out.result(var, 0);
        // No value of a resource stands for zeros.
        if old.flags & flags::ZEROED != 0
            && let Type::Ptr { to, .. } = self.x.module.types.get(ty)
            && !self.x.holds_handle(to)
            && !self.x.module.has_resource(to)
        {
            let zero = Val::constant(self.x.zero(to));
            c.out.emit(Op::Store, 0, &[v, zero], &[]);
        }
        v
    }
    /// Copies an instruction that needs more than new types. `false` when it does not.
    fn special(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        let src = c.src;
        let i = src.insts[id];
        match i.op {
            Op::Var => {
                let to = self.pointee(src.values[i.results.at(0)]);
                let ty = self.x.module.types.ptr(to, Space::Local);
                let v = self.variable(c, i, ty);
                c.map(i.results.at(0), v);
            }
            Op::FieldPtr | Op::ElemPtr => {
                let args = c.vals(src.args(id), self);
                let Type::Ptr { to, space } = self.type_at(c, args[0]) else {
                    self.give_nothing(c, id);
                    return true;
                };
                // No index leads to an element here. A variable of its own takes what is written, and nothing else reads it.
                // A constant index stays for the passes, which refuse it when the program comes to it.
                if let Type::Array { elem, len: 0, .. } = self.x.module.types.get(to)
                    && i.op == Op::ElemPtr
                    && args[1].as_value().is_some()
                    && !self.x.module.has_resource(elem)
                {
                    let ty = self.x.module.types.ptr(elem, Space::Local);
                    let var = c.out.val(Op::Var, 0, &[], ty);
                    self.instead(c, id, var);
                    return true;
                }
                // A vector of one component has become its component.
                if i.op == Op::ElemPtr && self.is_single(src, src.args(id)[0], to) {
                    if self.is_scalar(to) {
                        self.check_index(c, id, args[1]);
                    }
                    self.instead(c, id, args[0]);
                    return true;
                }
                self.address(c, id, i.op, i.data, &args, space);
            }
            Op::BufPtr | Op::ByteLoad | Op::ByteStore if self.uses_bare_buffer(c, id) => {}
            Op::ConstPtr if let Some(copy) = self.content_copy(c, id) => self.instead(c, id, copy),
            Op::ConstPtr | Op::BufPtr | Op::BytePtr | Op::OutletPtr => {
                let args = c.vals(src.args(id), self);
                let ty = self.val_type(c, args[0]);
                let is_storage =
                    matches!(self.x.module.types.get(ty), Type::StructuredBuffer { .. });
                let space = match i.op {
                    Op::ConstPtr if is_storage => Space::Storage,
                    Op::ConstPtr => Space::Uniform,
                    Op::OutletPtr => Space::Output,
                    _ => Space::Storage,
                };
                self.address(c, id, i.op, i.data, &args, space);
            }
            Op::NodeRecord => {
                let mut args = c.vals(src.args(id), self);
                // Where there is only one record, the source gives no number.
                if args.len() == 1 {
                    let zero = self.x.module.consts.add(Const::Scalar(Scalar::U32, 0));
                    args.push(Val::constant(zero));
                }
                self.address(c, id, i.op, i.data, &args, Space::Record);
            }
            Op::MemoryBarrier => {
                let args = c.vals(src.args(id), self);
                let r = self.barrier_flags(c, &args);
                if let Some(Some(args)) = self.caught(r) {
                    c.out.emit(i.op, 0, &args, &[]);
                }
            }
            Op::PtrCast => self.point(c, id),
            Op::Alloc => return self.make_object(c, id),
            Op::PtrOffset => {
                return self.step(c, id);
            }
            Op::Load | Op::Store if self.moves_nothing(c, id) => {}
            Op::Load | Op::Store if self.copies_lent_place(c, id) => {}
            Op::Load if i.args.len() > 1 => self.access(c, id),
            Op::Store if i.args.len() > 2 => self.access(c, id),
            Op::CoopLoad if i.args.len() > 2 => self.access(c, id),
            Op::CoopStore if i.args.len() > 3 => self.access(c, id),
            Op::Return if !i.args.is_empty() && self.gives_nothing(c, src.args(id)[0]) => {
                c.out.emit(Op::Return, 0, &[], &[]);
            }
            Op::CoopMatLoad if i.args.len() > 4 => self.access(c, id),
            Op::CoopMatStore if i.args.len() > 5 => self.access(c, id),
            Op::Call => {
                let mut args = c.vals(src.args(id), self);
                self.lend(c, id, &mut args);
                self.call(c, id, args);
            }
            Op::If => {
                let args = c.vals(src.args(id), self);
                let known = args[0]
                    .as_const()
                    .map(|k| self.x.module.consts.get(k).clone());
                let Some(Const::Scalar(_, bits)) = known else {
                    return false;
                };
                // The other side may only make sense for other arguments, for which a constraint holds.
                self.only_region(c, id, (bits == 0) as usize);
            }
            Op::Switch => return self.known_switch(c, id),
            Op::Cast => {
                let args = c.vals(src.args(id), self);
                let to = self.result_type(c, id);
                let from = self.val_type(c, args[0]);
                if from == to {
                    self.instead(c, id, args[0]);
                    return true;
                }
                if self.x.is_absent(from) || self.x.is_absent(to) {
                    let zero = self.x.zero(to);
                    self.instead(c, id, Val::constant(zero));
                    return true;
                }
                if let Some(v) = self.resize(c, args[0], from, to) {
                    self.instead(c, id, v);
                    return true;
                }
                if let Type::Array { .. } | Type::LateArray { .. } = self.x.module.types.get(to) {
                    let v = self.cast_array(c, args[0], to);
                    self.instead(c, id, v);
                    return true;
                }
                // Where resources stand is known without their number, but data needs a place that is large enough.
                if let Type::RuntimeArray { elem, .. } = self.x.module.types.get(to)
                    && !self.x.module.has_resource(elem)
                {
                    let what = "an array with a length in the place of one without";
                    self.x.unsupported(
                        self.w,
                        what,
                        "return what changes, or take the elements as parameters of their own",
                    );
                    self.give_nothing(c, id);
                    return true;
                }
                self.emit(c, id, &args, to);
            }
            Op::StringHash => {
                // The host looks the text up in the reflection data.
                let args = c.vals(src.args(id), self);
                if let Some(k) = args[0].as_const()
                    && let &Const::String(text) = self.x.module.consts.get(k)
                {
                    self.x.module.hashed.push(text);
                }
                return false;
            }
            // The constant of an interface may be a variable for one type and a number for another.
            Op::Load if src.args(id)[0].as_value().is_none() => {
                let args = c.vals(src.args(id), self);
                if let Type::Ptr { .. } = self.type_at(c, args[0]) {
                    let ty = self.result_type(c, id);
                    self.emit(c, id, &args, ty);
                } else {
                    self.instead(c, id, args[0]);
                }
            }
            Op::Abs => {
                let args = c.vals(src.args(id), self);
                let ty = self.result_type(c, id);
                match self.x.module.types.get(ty).scalar() {
                    Some(s) if s.is_unsigned() => self.instead(c, id, args[0]),
                    _ => self.emit(c, id, &args, ty),
                }
            }
            // All derivatives have been made, so the quotient is enough from here on.
            Op::TanhSlope => {
                let x = c.vals(src.args(id), self)[0];
                let ty = self.result_type(c, id);
                let y = c.out.val(Op::Cosh, 0, &[x], ty);
                let square = c.out.val(Op::Mul, 0, &[y, y], ty);
                let s = self.x.module.types.get(ty).scalar().unwrap_or(Scalar::F32);
                let one = Const::Scalar(s, s.float_bits(1.0));
                let mut one = Val::constant(self.x.module.consts.add(one));
                if !self.is_scalar(ty) {
                    one = c.out.val(Op::Splat, 0, &[one], ty);
                }
                let v = c.out.val(Op::Div, 0, &[one, square], ty);
                self.instead(c, id, v);
            }
            // Generic code that works for integers and for `bool` has the instructions for integers.
            Op::BitAnd | Op::BitOr | Op::BitXor | Op::BitNot => {
                let args = c.vals(src.args(id), self);
                let ty = self.result_type(c, id);
                let is_bool = self.x.module.types.get(ty).scalar() == Some(Scalar::Bool);
                let op = match i.op {
                    op if !is_bool => op,
                    Op::BitAnd => Op::And,
                    Op::BitOr => Op::Or,
                    Op::BitXor => Op::Ne,
                    _ => Op::Not,
                };
                let v = c.out.val(op, i.data, &args, ty);
                self.instead(c, id, v);
            }
            // A cast to `void` has no result.
            Op::BitCast if i.results.first().is_some_and(|v| self.gives_box(c, v)) => {
                self.w.diags.push(
                    Diag::error(
                        41204,
                        self.x.at,
                        "'bit_cast' cannot make a value of an interface, because its bits do not say which type it has",
                    )
                    .help("use 'createDynamicObject' with the number of the type"),
                );
                self.x.dynamic.is_lost = true;
                let to = self.result_type(c, id);
                let none = Val::constant(self.x.module.consts.add(Const::Undef(to)));
                self.instead(c, id, none);
            }
            Op::BitCast | Op::Reinterpret => {
                let args = c.vals(src.args(id), self);
                let to = self.result_type(c, id);
                let order = match i.op {
                    Op::BitCast => Order::Rows,
                    _ => Order::Memory,
                };
                let v = self.cast_bits(c, args[0], to, order);
                self.instead(c, id, v);
            }
            Op::Field if i.data == 0 && self.reads_optional(src, src.args(id)[0]) => {
                self.check_optional_value(c, id);
                let v = c.vals(src.args(id), self)[0];
                if !self.is_pointer(c, v) {
                    return false;
                }
                self.instead(c, id, v);
            }
            Op::Field if i.data == 1 => {
                let v = c.vals(src.args(id), self)[0];
                let Some(has) = self.has_pointer(c, v) else {
                    return false;
                };
                self.instead(c, id, has);
            }
            Op::Make | Op::Splat => {
                let args = c.vals(src.args(id), self);
                let ty = self.result_type(c, id);
                if let (Type::Ptr { .. }, [v, has]) = (self.x.module.types.get(ty), &args[..]) {
                    let v = self.pointer_if(c, *v, *has, ty);
                    self.instead(c, id, v);
                    return true;
                }
                // A vector of one element is made from the element, which it is itself.
                if self.is_scalar(ty) || args.len() == 1 && self.val_type(c, args[0]) == ty {
                    self.instead(c, id, args[0]);
                    return true;
                }
                // Tables of constants must not be built again at every use.
                if let Some(parts) = self.consts(&args)
                    && let Some(v) = self.x.make_constant(i.op, ty, parts)
                {
                    self.instead(c, id, Val::constant(v));
                    return true;
                }
                self.emit(c, id, &args, ty);
            }
            Op::Elem | Op::WithElem | Op::WithSwizzle | Op::Swizzle | Op::StoreSwizzle => {
                let args = c.vals(src.args(id), self);
                let mut from = self.val_type(c, args[0]);
                if let (Op::StoreSwizzle, Type::Ptr { to, .. }) =
                    (i.op, self.x.module.types.get(from))
                {
                    from = to;
                }
                if !self.is_single(src, src.args(id)[0], from) {
                    return false;
                }
                if matches!(i.op, Op::Elem | Op::WithElem) && self.is_scalar(from) {
                    self.check_index(c, id, args[1]);
                }
                match i.op {
                    Op::Elem => self.instead(c, id, args[0]),
                    Op::WithElem => self.instead(c, id, args[2]),
                    Op::WithSwizzle => self.instead(c, id, args[1]),
                    Op::StoreSwizzle => _ = c.out.emit(Op::Store, 0, &args, &[]),
                    _ => {
                        let ty = self.result_type(c, id);
                        if ty == from {
                            self.instead(c, id, args[0]);
                        } else {
                            let v = c.out.val(Op::Splat, 0, &args, ty);
                            self.instead(c, id, v);
                        }
                    }
                }
            }
            Op::MatMul => return self.single_factor(c, id),
            _ => return false,
        }
        true
    }
    /// Multiplies a matrix with a vector that has one component. `false` when it is another product.
    ///
    /// Such a vector is a number here, for which the instruction means something else.
    fn single_factor(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        let args = c.vals(c.src.args(id), self);
        let types = [0, 1].map(|k| self.val_type(c, args[k]));
        let (matrix, factor) = match types.map(|t| self.is_scalar(t)) {
            [true, false] => (1, args[0]),
            [false, true] => (0, args[1]),
            _ => return false,
        };
        let Type::Matrix {
            scalar, rows, cols, ..
        } = self.x.module.types.get(types[matrix])
        else {
            return false;
        };
        let row = self.x.module.types.vector(scalar, cols as u32);
        let mut lines = List::new();
        for k in 0..rows {
            let k = self
                .x
                .module
                .consts
                .add(Const::Scalar(Scalar::U32, k as u64));
            let k = Val::constant(k);
            lines.push(c.out.val(Op::Elem, 0, &[args[matrix], k], row));
        }
        let ty = self.result_type(c, id);
        let (line, factor) = match self.is_scalar(ty) {
            true => (lines[0], factor),
            false => (
                match lines.len() {
                    1 => lines[0],
                    _ => c.out.val(Op::Make, 0, &lines, ty),
                },
                c.out.val(Op::Splat, 0, &[factor], ty),
            ),
        };
        let product = c.out.val(Op::Mul, 0, &[factor, line], ty);
        self.instead(c, id, product);
        true
    }
}

impl Expansion {
    /// A constant from constant parts, if the result is one.
    pub(crate) fn make_constant(
        &mut self,
        op: Op,
        ty: TypeId,
        parts: List<ConstId>,
    ) -> Option<ConstId> {
        let wanted = match self.module.types.get(ty) {
            Type::Vector(_, n) => n as usize,
            Type::Matrix { rows, .. } => rows as usize,
            Type::Array { len, .. } | Type::CoopVec { len, .. } => len as usize,
            Type::Struct(_) => parts.len(),
            _ => return None,
        };
        let parts = match op {
            Op::Splat => {
                let part = match self.module.types.get(ty) {
                    Type::Matrix { scalar, cols, .. } => {
                        let row = self.module.types.vector(scalar, cols as u32);
                        let items = (0..cols).map(|_| parts[0]).collect();
                        self.composite(row, items)
                    }
                    _ => parts[0],
                };
                (0..wanted).map(|_| part).collect()
            }
            _ => {
                // Vectors inside a vector are taken apart.
                let mut out = List::new();
                for p in parts {
                    match (self.module.types.get(ty), self.module.consts.get(p)) {
                        (Type::Vector(..), Const::Composite(_, items)) => {
                            out.extend_from_slice(items)
                        }
                        (Type::Vector(s, _), &Const::Zero(t)) => {
                            let n = self.module.types.get(t).width()?;
                            let zero = self.module.consts.add(Const::Scalar(s, 0));
                            out.extend((0..n).map(|_| zero));
                        }
                        (Type::Vector(..), Const::Scalar(..)) | (_, _) => out.push(p),
                    }
                }
                out
            }
        };
        (parts.len() == wanted).then(|| self.composite(ty, parts))
    }
    /// The number of a function for these arguments. Its body is copied later.
    pub(crate) fn instance(&mut self, w: &mut World, i: Instance) -> Res<FuncId> {
        let i = Instance {
            func: w.agreed_callee(i.func)?,
            ..i
        };
        let key = Instance {
            func: w.instance_key(i.func),
            ..i.clone()
        };
        if let Some(f) = self.known_instance(&key) {
            return Ok(f);
        }
        self.check_height(w);
        let sym = slag_lower::callee_of(w, i.func);
        let depth = match w.terms.get(i.func) {
            Term::Ref { args, .. } if args != ListId::EMPTY || !i.consts.is_empty() => {
                let from = self.current.and_then(|f| self.depths.get(&f));
                from.map_or(0, |d| d + 1)
            }
            _ => 0,
        };
        let void = self.void();
        let name = self.code_name(w, sym)?;
        let id = self.module.funcs.push(Func {
            name,
            params: List::new(),
            result: void,
            result_io: None,
            body: Builder::new(&[]).finish(),
            inline: Inline::Free,
            span: match w.comes_with_compiler(sym) {
                true => Span::NONE,
                false => w.syms[sym].span,
            },
        });
        self.instances.insert(key, id);
        if depth == MAX_DEPTH {
            let name = w.sym_name(sym);
            w.diags.push(
                Diag::error(
                    55207,
                    self.at,
                    text!("'{name}' leads to itself with other generic arguments, and so on without an end"),
                )
                .help(text!("generic functions may call each other with new arguments {MAX_DEPTH} levels deep")),
            );
            return Ok(id);
        }
        self.depths.insert(id, depth);
        let is_generic =
            |t| matches!(w.terms.get(t), Term::Ref { args, .. } if args != ListId::EMPTY);
        let is_library =
            |t| matches!(w.terms.get(t), Term::Ref { sym, .. } if w.comes_with_compiler(sym));
        if is_generic(i.func) && !self.owner.is_some_and(is_library) {
            self.asked_by.insert(id, self.at);
        }
        self.waiting.push((id, i, self.at));
        Ok(id)
    }
    /// The type of the address that a function returns, which its body decides.
    fn returned(&mut self, w: &mut World, f: FuncId) -> Res<TypeId> {
        self.complete(w, f)?;
        Ok(self.module.funcs[f].result)
    }
    /// Copies the body of a function now, if it is still waiting.
    pub(crate) fn complete(&mut self, w: &mut World, f: FuncId) -> Res<()> {
        let Some((_, i, at)) = self.waiting.iter().find(|(id, ..)| *id == f).cloned() else {
            return Ok(());
        };
        let around = (
            self.current.replace(f),
            core::mem::replace(&mut self.at, at),
            self.owner.replace(i.func),
        );
        let func = self.copy(w, &i, &[]);
        (self.current, self.at, self.owner) = around;
        let func = func?;
        if let Some(func) = func {
            let old = &self.module.funcs[f];
            self.module.funcs[f] = Func {
                name: old.name,
                span: old.span,
                ..func
            };
        }
        if let Some(k) = self.waiting.iter().position(|(id, ..)| *id == f) {
            self.waiting.remove(k);
        }
        Ok(())
    }
    /// Copies the function that has been waiting for the longest time. Gives `false` when none is left.
    pub(crate) fn next_function(&mut self, w: &mut World) -> Res<bool> {
        let Some(&(f, ..)) = self.waiting.first() else {
            return Ok(false);
        };
        self.complete(w, f)?;
        Ok(true)
    }
    /// Reports a function of the library that has no code here: only other targets have any, or its meaning is still missing.
    fn report_without_code(&mut self, w: &mut World, s: Sym, func: TermId) -> Res<()> {
        let class = w.owner(s).filter(|&o| w.kind(o) == Kind::Class);
        if let Some(class) = class
            && !self.is_for_cpu()
        {
            // Without the class, nothing is left to say about its members.
            self.check_objects(w, class);
            return Ok(());
        }
        let name = name_of_function(w, func);
        let has = self.program.target.has.clone();
        self.uses_target = true;
        // The interpreter has memory for objects, so what every class needs is no reason there.
        if class.is_some() || !has.excludes(&w.declared_need(s)?) {
            self.unsupported(
                w,
                text!("the function '{name}', which has no body"),
                "give it a body, or import the module that has it",
            );
            return Ok(());
        }
        let target = has.only_target().map_or("target", Cap::public_name);
        let what = text!("'{name}' has no code for '{target}'");
        let d = w.note_needs(Diag::error(41011, self.at, what), s);
        w.diags.push(d);
        Ok(())
    }
    /// Reports a function that can end without a value, where the target has no way to write that.
    fn report_no_return(&mut self, w: &mut World, s: Sym) {
        let Some(target) = self.program.target.has.only_target().map(Cap::public_name) else {
            return;
        };
        let is_refused = matches!(target, "spirv" | "glsl" | "wgsl");
        if !is_refused || w.has(s, flag::LIBRARY) || !self.without_return.insert(s) {
            return;
        }
        let name = text!("{}", w.sym_name(s));
        let what = text!(
            "'{name}' can end without returning a value, which the target '{target}' does not allow"
        );
        w.diags
            .push(Diag::error(41009, w.syms[s].span, what).help("add a 'return' at the end"));
    }
    /// Copies a function. The parameters for which `uniforms` names a variable are no parameters of the copy.
    pub(crate) fn copy(
        &mut self,
        w: &mut World,
        i: &Instance,
        uniforms: &[Option<GlobalId>],
    ) -> Res<Option<Func<Mono>>> {
        let (sym, args) = match w.terms.get(i.func) {
            Term::Ref { sym, args } => (sym, args),
            _ => return Ok(None),
        };
        let is_derivative = w.original(sym, args)?.is_some();
        let generic = match is_derivative {
            true => self.derivatives(w).closed(i.func)?,
            false => match self.body_for_target(w, sym, args)? {
                Ok(f) => f,
                // The function has no code for the target, which has been reported.
                Err(()) => return Ok(None),
            },
        };
        let Some(generic) = generic else {
            // A function without a body has no meaning here. Errors in a body have been reported.
            let has_none = w.decl(sym).body.is_none() || w.is_unwritten(sym);
            if w.kind(sym) != Kind::Global && has_none && !w.is_made(sym) {
                if !self.derivatives(w).report_bodiless(sym)? {
                    self.report_without_code(w, sym, i.func)?;
                }
            } else if w.original(sym, args)?.is_some()
                && !self.diff.has_failed
                && !w.diags.has_errors()
            {
                let name = w.show(i.func);
                self.unsupported(
                    w,
                    text!("this derivative of '{name}'"),
                    "give the function a derivative of its own",
                );
            }
            return Ok(None);
        };
        self.check_references(w, sym, args)?;
        self.check_functions(w, sym, args)?;
        if !self.fits_instruction(w, i.func)? {
            let name = w.show(i.func);
            self.unsupported(
                w,
                text!("the instruction of '{name}' for these types"),
                "convert the arguments to types that it has, such as 'float' or 'int'",
            );
            return Ok(None);
        }
        // A message about the library has to say where the program uses it.
        let caller = w.comes_with_compiler(sym).then_some(self.at);
        let mut r = Replace::new(self, w, args);
        r.outside = caller;
        r.is_derivative = is_derivative;
        r.opens = generic.body.insts.iter().any(|(_, i)| i.op == Op::OpenDyn);
        let mut spaces = i.spaces.iter().copied();
        let mut types = List::new();
        let mut params = List::new();
        for (n, p) in generic.params.iter().enumerate() {
            if uniforms.get(n).is_some_and(|g| g.is_some()) {
                continue;
            }
            let mut ty = Edit::<Generic, Mono>::ty(&mut r, p.ty);
            let is_address = p.pass != Pass::In;
            let is_pointer = matches!(r.x.module.types.get(ty), Type::Ptr { .. });
            if is_address || is_pointer {
                let space = spaces.next().unwrap_or(Space::Local);
                if is_address {
                    ty = r.x.module.types.ptr(ty, space);
                }
            }
            types.push(ty);
            params.push(Param {
                name: p.name,
                loc: p.loc,
                mode: match p.pass {
                    Pass::In => Mode::In,
                    Pass::Out if !has_to_stay(r.x.module.types.get(ty)) => Mode::Out,
                    Pass::InOut if !has_to_stay(r.x.module.types.get(ty)) => Mode::InOut,
                    _ => Mode::Ref,
                },
                ..Param::default()
            });
        }
        let result = r.fill(generic.result);
        let result = r.x.ty_or_void(r.w, result);
        let result = r.caught(result).unwrap_or(TypeId(0));
        let mut c = Copier::new(&generic.body, Builder::new(&types));
        r.find_known(&c);
        let own = generic.body.params().iter().enumerate();
        let own = own.filter(|(n, _)| uniforms.get(*n).is_none_or(|g| g.is_none()));
        for (n, (k, v)) in own.enumerate() {
            let given = i.consts.iter().find(|(p, _)| *p as usize == k);
            let new = given.map_or_else(|| c.out.param(n), |(_, k)| Val::constant(*k));
            c.map(v, new);
        }
        crate::entry::load_uniforms(&mut r, &mut c, &generic.params, uniforms);
        c.region_insts(generic.body.root, &mut r);
        let mut body = c.out.finish();
        for (_, i) in body.insts.iter_mut().filter(|(_, i)| i.op == Op::Loop) {
            let is_promise = i.flags & flags::FORCE_UNROLL != 0 && i.flags & flags::COUNTED != 0;
            i.flags &= !flags::COUNTED;
            // How often another loop runs at most only matters for derivatives.
            let term = core::mem::replace(&mut i.data, 0);
            if is_promise {
                i.data = r.rounds(TermId(term));
            }
        }
        if let Some(stop) = r.stop {
            return Err(stop);
        }
        let mut inline = self.inline_of(w, sym);
        let wants_numbers = |(at, i): (InstId, &Inst)| {
            i.op.is_native() || i.op == Op::Asm && crate::instruction::wants_numbers(w, &body, at)
        };
        if body.insts.iter().any(wants_numbers) {
            // The code can want its arguments as they are written in the call.
            inline = Inline::Always;
        }
        for (_, i) in body.insts.iter_mut() {
            i.flags &= !(flags::NO_DIFF | flags::FLAT | flags::ON_PURPOSE);
            if i.op == Op::Unreachable && i.flags & flags::NO_RETURN != 0 {
                i.flags &= !flags::NO_RETURN;
                self.report_no_return(w, sym);
            }
            if let Some(at) = caller {
                i.loc = at.start;
            }
        }
        let result = match w.terms.get(generic.result) {
            Term::Mode { .. } => self.address_returned(&body).unwrap_or(result),
            _ => result,
        };
        Ok(Some(Func {
            name: slag_base::Name::NONE,
            params,
            result,
            result_io: None,
            body,
            inline,
            span: generic.span,
        }))
    }
    /// Whether the instruction that a function names computes values of its types. The program chose them, and nothing else compares them.
    fn fits_instruction(&mut self, w: &mut World, mut func: TermId) -> Res<bool> {
        // A derivative has the instruction of its function in it, unless the program gives another body.
        while let Term::Ref { sym, args } = w.terms.get(func) {
            if let Some((how, f)) = w.original(sym, args)? {
                if w.custom(how.given_by(), f)?.is_some() {
                    break;
                }
                func = f;
                continue;
            }
            let Some((op, count)) = w.named_instruction(sym) else {
                break;
            };
            let sig = w.sig(sym)?;
            let sig = w.sig_table[sig].clone();
            let this = sig.this.map(|_| sig.this_type);
            let given = this.into_iter().chain(sig.params.iter().map(|p| p.ty));
            let given: List<TermId> = given.collect();
            if given.len() != count {
                // Then it has no body.
                break;
            }
            let mut r = Replace::new(self, w, args);
            let operands: List<TypeId> = given
                .iter()
                .map(|&t| Edit::<Generic, Mono>::ty(&mut r, t))
                .collect();
            let result = Edit::<Generic, Mono>::ty(&mut r, sig.result);
            return match r.stop {
                Some(stop) => Err(stop),
                None => Ok(self.can_compute(op, &operands, result)),
            };
        }
        Ok(true)
    }
    /// Whether an instruction computes such a value from such operands, in every component.
    fn can_compute(&mut self, op: Op, operands: &[TypeId], result: TypeId) -> bool {
        let first = operands[0];
        let ty = self.module.types.get(first);
        let Some(s) = ty.scalar() else {
            return false;
        };
        if ty.width().is_none() && !matches!(ty, Type::CoopVec { .. }) {
            return false;
        }
        if op == Op::BitCast {
            // Upstream gives the same value another type. Nothing says what that means for another number of bits.
            let to = self.module.types.get(result).scalar();
            let fits = to.is_some_and(|to| {
                (to == s || s != Scalar::Bool && to != Scalar::Bool && to.bits() == s.bits())
                    && self.module.types.with_scalar(first, to) == result
            });
            return fits;
        }
        let compared = self.module.types.with_scalar(first, Scalar::Bool);
        let is_number = s != Scalar::Bool;
        let (fits, gives) = match op {
            Op::Cast => match self.module.types.get(result).scalar() {
                Some(to) => (true, self.module.types.with_scalar(first, to)),
                None => return false,
            },
            Op::Eq | Op::Ne => (true, compared),
            Op::Lt | Op::Le | Op::Gt | Op::Ge => (is_number, compared),
            Op::And | Op::Or => (!is_number, first),
            Op::BitAnd | Op::BitOr | Op::BitXor | Op::BitNot => (!s.is_float(), first),
            Op::Shl | Op::Shr => (s.is_int(), first),
            _ => (is_number, first),
        };
        fits && gives == result && operands.iter().all(|&t| t == first)
    }
    pub(crate) fn derivatives<'a>(&'a mut self, w: &'a mut World) -> crate::diff::Env<'a> {
        self.diff.around = 0;
        crate::diff::Env {
            w,
            bodies: &mut self.bodies,
            d: &mut self.diff,
            at: self.at,
        }
    }
    fn address_returned(&mut self, body: &Body<Mono>) -> Option<TypeId> {
        let v = body.insts.iter().find_map(|(id, i)| match i.op {
            Op::Return => body.args(id).first().copied(),
            _ => None,
        })?;
        Some(self.module.val_type(body, v))
    }
    fn inline_of(&self, w: &World, s: Sym) -> Inline {
        let ast = w.ast_of(s);
        let d = w.syms[s].decl;
        let has = |mark| ast.attr(d, mark).is_some();
        let is_library = w.has(s, flag::LIBRARY);
        // The short ones of the library take the place of a call without the names of their parameters, which nobody would know.
        let asks = has(w.attrs.force_inline) || !is_library && has(w.attrs.force_inline_early);
        // The value of a default argument is nearly always a constant, and the callee may need to know it.
        if w.gives_default(s) || asks {
            Inline::Always
        } else if has(w.attrs.noinline) {
            Inline::Never
        } else if is_library {
            Inline::Small
        } else {
            Inline::Free
        }
    }

    /// The function that computes the initial value of a variable.
    pub(crate) fn init_function(&mut self, w: &mut World, s: Sym, args: ListId) -> Res<FuncId> {
        let f = match w.start_function(s)? {
            Some(f) => f,
            None => w.value_function(Made::Init(s))?,
        };
        let func = w.terms.add(Term::Ref { sym: f, args });
        self.instance(w, Instance::new(func, List::new()))
    }
}

/// How messages call a function.
pub(crate) fn name_of_function(w: &World, func: TermId) -> Text {
    match w.terms.get(func) {
        // 'get' or '$init' alone would not say of what.
        Term::Ref { sym, .. } if w.kind(sym).is_accessor() || w.kind(sym) == Kind::Ctor => {
            w.title(sym)
        }
        _ => w.show(func),
    }
}
