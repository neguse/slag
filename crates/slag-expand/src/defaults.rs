//! The values that specialization constants have when the host sets none.
//!
//! A pipeline does not exist yet when it needs them, so no code runs that could compute them.
//! They are found here by following the function that computes the initial value.
//! What depends on other specialization constants stays a calculation, which some targets can take.

use crate::Expansion;
use slag_base::{Diag, List, Map, Set, text};
use slag_ir::fold::{self, split};
use slag_ir::*;
use slag_sema::{Res, World};

/// A default value that takes more instructions is refused.
const MAX_STEPS: u32 = 1 << 12;
/// The most default values of which each needs the next one.
const MAX_CHAIN: u32 = 64;
/// The most calls inside of each other.
const MAX_CALLS: u32 = 16;

/// How a region ends.
enum End {
    /// It gives its values to the instruction that contains it, or to one further out.
    Break(InstId, List<ConstId>),
    Return(ConstId),
}

/// The function that is being followed, and what is known about its values.
struct Frame {
    body: Body<Mono>,
    known: Map<ValueId, ConstId>,
    /// The places of variables, whose contents nobody follows.
    variables: Set<ValueId>,
    calls: u32,
}

impl Frame {
    /// Whether an instruction only fills a variable. It matters when somebody reads the variable, and then the value is not known.
    fn only_fills(&mut self, i: InstId) -> bool {
        match self.body.insts[i].op {
            Op::Var => {
                self.variables.insert(self.body.insts[i].results.at(0));
                true
            }
            Op::Store => {
                let to = self.body.args(i)[0].as_value();
                to.is_some_and(|to| self.variables.contains(&to))
            }
            _ => false,
        }
    }
    fn args(&self, i: InstId) -> Option<List<ConstId>> {
        let args = self.body.args(i).iter();
        args.map(|a| match a.operand() {
            Operand::Value(v) => self.known.get(&v).copied(),
            Operand::Const(c) => Some(c),
        })
        .collect()
    }
    fn set(&mut self, i: InstId, values: &[ConstId]) {
        for (v, &c) in self.body.insts[i].results.iter().zip(values) {
            self.known.insert(v, c);
        }
    }
}

impl Expansion {
    /// The value that a specialization constant has unless the host sets it. It is undefined when it cannot be found without running code.
    pub(crate) fn default_value(&mut self, w: &mut World, g: GlobalId, f: FuncId) -> Res<ConstId> {
        let mut steps = 0;
        if let Some(c) = self.follow(w, f, &[], 0, &mut steps)? {
            return Ok(c);
        }
        let ty = self.module.globals[g].ty;
        Ok(self.module.consts.add(Const::Undef(ty)))
    }
    /// The initial value of a `static` variable, if it is known before the program runs. `f` computes it.
    pub(crate) fn first_value(&mut self, w: &mut World, f: FuncId) -> Res<Option<ConstId>> {
        let found = self.follow(w, f, &[], 0, &mut 0)?;
        // What the host sets when it makes the pipeline comes too late for the value of a variable.
        Ok(found.filter(|&c| !self.is_calculated_later(c)))
    }
    /// Whether a constant contains a calculation with specialization constants.
    fn is_calculated_later(&self, c: ConstId) -> bool {
        let mut open = List::from([c]);
        let mut seen = Set::new();
        while let Some(c) = open.pop() {
            if !seen.insert(c) {
                continue;
            }
            match self.module.consts.get(c) {
                Const::Calc { .. } => return true,
                Const::Composite(_, parts) => open.extend(parts.iter().copied()),
                _ => {}
            }
        }
        false
    }
    /// The constant that a value of an unfinished function is, whatever calculates it. No branch is followed.
    pub(crate) fn constant_of(
        &mut self,
        w: &mut World,
        b: &Builder<Mono>,
        v: Val,
    ) -> Res<Option<ConstId>> {
        self.constant_within(w, b, v, 0, &mut 0)
    }
    fn constant_within(
        &mut self,
        w: &mut World,
        b: &Builder<Mono>,
        v: Val,
        depth: u32,
        steps: &mut u32,
    ) -> Res<Option<ConstId>> {
        let value = match v.operand() {
            Operand::Const(c) => return Ok(Some(c)),
            Operand::Value(v) => v,
        };
        *steps += 1;
        w.meter.work(1);
        let Some(i) = b.def(v) else {
            return Ok(None);
        };
        let inst = b.body().insts[i];
        if *steps > MAX_STEPS || depth > MAX_CHAIN || !inst.regions.is_empty() {
            return Ok(None);
        }
        let mut args = List::new();
        for &a in b.body().args(i) {
            match self.constant_within(w, b, a, depth + 1, steps)? {
                Some(c) => args.push(c),
                None => return Ok(None),
            }
        }
        self.result_of(w, inst, &args, b.body().values[value], 0, steps)
    }
    /// What an instruction without regions gives for these operands, if it only calculates.
    fn result_of(
        &mut self,
        w: &mut World,
        inst: Inst,
        args: &[ConstId],
        ty: TypeId,
        calls: u32,
        steps: &mut u32,
    ) -> Res<Option<ConstId>> {
        match inst.op {
            Op::Load => self.stored(w, args[0], ty, calls, steps),
            Op::Call => self.follow(w, FuncId(inst.data), args, calls + 1, steps),
            op => {
                let (mut t, _) = split(&mut self.module);
                Ok(fold::calculation(&mut t, op, inst.data, args, ty))
            }
        }
    }
    /// What a function returns for these arguments, if it only calculates.
    fn follow(
        &mut self,
        w: &mut World,
        f: FuncId,
        args: &[ConstId],
        calls: u32,
        steps: &mut u32,
    ) -> Res<Option<ConstId>> {
        if calls > MAX_CALLS {
            return Ok(None);
        }
        self.complete(w, f)?;
        let body = self.module.funcs[f].body.clone();
        let known = body.params().iter().zip(args.iter().copied()).collect();
        let root = body.root;
        let mut frame = Frame {
            body,
            known,
            variables: Set::new(),
            calls,
        };
        Ok(match self.region(w, &mut frame, root, steps)? {
            Some(End::Return(c)) => Some(c),
            _ => None,
        })
    }
    fn region(
        &mut self,
        w: &mut World,
        frame: &mut Frame,
        r: RegionId,
        steps: &mut u32,
    ) -> Res<Option<End>> {
        for i in List::from(frame.body.insts_of(r)) {
            w.meter.work(1);
            // A parameter that a debugger shows has such a variable, and must not change what is known.
            if frame.only_fills(i) {
                continue;
            }
            *steps += 1;
            let inst = frame.body.insts[i];
            let Some(args) = frame.args(i).filter(|_| *steps <= MAX_STEPS) else {
                return Ok(None);
            };
            match inst.op {
                Op::Return => return Ok(args.first().map(|&c| End::Return(c))),
                Op::Break => return Ok(Some(End::Break(InstId(inst.data), args))),
                Op::Block => {
                    let inside = inst.regions.at(0);
                    match self.region(w, frame, inside, steps)? {
                        Some(End::Break(to, values)) if to == i => frame.set(i, &values),
                        end => return Ok(end),
                    }
                }
                Op::If => {
                    let [yes, no] = [inst.regions.at(0), inst.regions.at(1)];
                    let (t, _) = split(&mut self.module);
                    let cond = fold::numbers(&t, args[0]).map(|n| n.bits()[0] != 0);
                    if let Some(cond) = cond {
                        match self.region(w, frame, if cond { yes } else { no }, steps)? {
                            Some(End::Break(to, values)) if to == i => frame.set(i, &values),
                            end => return Ok(end),
                        }
                        continue;
                    }
                    // Nothing here has an effect, so both sides can be calculated.
                    let a = self.region(w, frame, yes, steps)?;
                    let b = self.region(w, frame, no, steps)?;
                    let (Some(End::Break(to, a)), Some(End::Break(other, b))) = (a, b) else {
                        return Ok(None);
                    };
                    if to != i || other != i {
                        return Ok(None);
                    }
                    let mut values = List::new();
                    for ((v, a), b) in inst.results.iter().zip(a).zip(b) {
                        let ty = frame.body.values[v];
                        let (mut t, _) = split(&mut self.module);
                        match fold::calculation(&mut t, Op::Select, 0, &[args[0], a, b], ty) {
                            Some(c) => values.push(c),
                            None => return Ok(None),
                        }
                    }
                    frame.set(i, &values);
                }
                _ => {
                    let Some(result) = inst.results.first() else {
                        return Ok(None);
                    };
                    let ty = frame.body.values[result];
                    match self.result_of(w, inst, &args, ty, frame.calls, steps)? {
                        Some(c) => frame.set(i, &[c]),
                        None => return Ok(None),
                    }
                }
            }
        }
        Ok(None)
    }
    /// The value of a variable that never changes.
    fn stored(
        &mut self,
        w: &mut World,
        address: ConstId,
        ty: TypeId,
        calls: u32,
        steps: &mut u32,
    ) -> Res<Option<ConstId>> {
        let Const::Global(g) = *self.module.consts.get(address) else {
            return Ok(None);
        };
        Ok(match self.module.globals[g].kind {
            GlobalKind::Specialization(_) => Some(self.module.consts.add(Const::Calc {
                op: Op::Load,
                ty,
                args: List::from([address]),
            })),
            GlobalKind::Const => self.module.globals[g].init,
            GlobalKind::Static => {
                let start = self.starts.iter().find(|s| s.global == g).copied();
                let Some(s) = start.filter(|s| w.is_constant(s.sym)) else {
                    return Ok(None);
                };
                let f = match s.func {
                    Some(f) => f,
                    None => self.init_function(w, s.sym, s.args)?,
                };
                self.follow(w, f, &[], calls + 1, steps)?
            }
            _ => None,
        })
    }
    /// Reports the default values that nobody can calculate, if an entry point needs them.
    pub(crate) fn check_defaults(&mut self, w: &mut World) {
        let circles = self.report_circles(w);
        let mut used: Set<GlobalId> = Set::new();
        let mut open: List<GlobalId> = List::new();
        for f in self.module.roots() {
            open.extend(self.reached_globals(f).iter().copied());
        }
        for (_, e) in self.module.entries.iter() {
            open.extend(e.threads.iter().filter_map(|t| match t {
                Count::Constant(g, _) => Some(*g),
                Count::Known(_) => None,
            }));
        }
        while let Some(g) = open.pop() {
            if used.insert(g)
                && let Some(c) = self.module.globals[g].init
            {
                let mut inside = Set::new();
                self.globals_in(c, &mut |g| _ = inside.insert(g));
                open.extend(inside.iter().copied());
            }
        }
        for (g, global) in self.module.globals.iter() {
            let is_unknown = |c| matches!(self.module.consts.get(c), Const::Undef(_));
            if matches!(global.kind, GlobalKind::Specialization(_))
                && global.init.is_some_and(is_unknown)
                && used.contains(&g)
                && !circles.contains(&g)
            {
                let name = w.name(global.name);
                let what = text!(
                    "the default value of '{name}' cannot be calculated before the shader runs"
                );
                let d = Diag::error(57008, global.span, what);
                w.diags.push(d.help(
                    "write the number, or use only operators, conversions and other constants",
                ));
            }
        }
    }
    /// Reports default values that need themselves, and takes these values away. Gives the constants to which they belong.
    fn report_circles(&mut self, w: &mut World) -> Set<GlobalId> {
        let mut out = Set::new();
        // What each value needs, and how many others it needs one after the other.
        let mut needs: List<(GlobalId, Set<GlobalId>)> = List::new();
        let mut chains: Map<GlobalId, u32> = Map::new();
        for (g, global) in self.module.globals.iter() {
            if let (GlobalKind::Specialization(_), Some(c)) = (global.kind, global.init) {
                let mut found = Set::new();
                self.globals_in(c, &mut |g| _ = found.insert(g));
                needs.push((g, found));
                chains.insert(g, 0);
            }
        }
        for _ in 0..=MAX_CHAIN {
            let mut changed = false;
            for (g, found) in &needs {
                let lengths = found.iter().filter_map(|n| chains.get(n));
                let longest = lengths.map(|n| n + 1).max().unwrap_or(0);
                changed |= chains.insert(*g, longest) != Some(longest);
            }
            if !changed {
                return out;
            }
        }
        for (g, _) in needs {
            if chains.get(&g).is_none_or(|n| *n <= MAX_CHAIN) {
                continue;
            }
            let global = &mut self.module.globals[g];
            let name = w.name(global.name);
            let d = Diag::error(
                57008,
                global.span,
                text!(
                    "the default value of '{name}' needs itself, or more than {MAX_CHAIN} other constants one after the other"
                ),
            );
            w.diags
                .push(d.help("give one of these constants a number as its default value"));
            global.init = Some(self.module.consts.add(Const::Undef(global.ty)));
            out.insert(g);
        }
        out
    }
}
