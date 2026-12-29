//! What depends on the target or on the stage of the entry point: `__target_switch` and `__stage_switch`.
//!
//! The cases that are not taken never get into the program, because they may need what the target does not have.

use crate::func::{Copying, Replace};
use crate::{Expansion, Instance};
use slag_base::{Diag, List, Map, Set, Span, Table, Text, list, text};
use slag_ir::*;
use slag_sema::World;

/// A `__requireCapability` that something reaches.
#[derive(Clone, Debug)]
pub(crate) struct Demand {
    /// The function that has it, or the position of the entry point.
    by: Result<FuncId, usize>,
    need: Need,
    at: Span,
}

impl Expansion {
    /// The number of the case to take, for [`Calc::Target`] and [`Calc::Stage`]. `caps` has the numbers of all cases.
    pub(crate) fn choose(&mut self, w: &mut World, op: Calc, caps: ListId) -> i64 {
        let caps: List<Option<Cap>> = w
            .terms
            .list(caps)
            .iter()
            .filter_map(|&t| w.terms.as_int(t))
            .map(|n| u16::try_from(n).ok().map(Cap))
            .collect();
        if op == Calc::Demand {
            let needs = caps.iter().flatten().map(|c| c.need());
            self.demands.push(Demand {
                by: self.current.ok_or(self.entries_done),
                need: needs.fold(Need::default(), |all, n| all.and(&n)),
                at: self.at,
            });
            return Cap::DEFAULT;
        }
        // What the program asked for, which the messages name.
        let mut asked = None;
        let has = if op == Calc::Stage {
            self.uses_stage = true;
            if let Some(f) = self.current {
                self.stage_dependent.insert(f);
            }
            self.stage.map(Need::of_stage).unwrap_or_default()
        } else {
            self.uses_target = true;
            // The core library has its instructions for the interpreter. Modules that a program imports describe the memory of a target.
            let is_library = |t| match w.terms.get(t) {
                Term::Ref { sym, .. } => w.is_library(sym),
                _ => false,
            };
            let target = &self.program.target;
            if !self.owner.is_some_and(is_library) {
                asked = target.stands_for.clone();
            }
            match &asked {
                Some(has) if has.best_case(&caps).is_some() => has.clone(),
                _ => target.has.clone(),
            }
        };
        match has.best_case(&caps) {
            Some(i) => caps[i].map_or(Cap::DEFAULT, |c| c.0 as i64),
            None => {
                if op == Calc::Target {
                    self.report_no_case(w, asked.as_ref().unwrap_or(&has), &caps);
                }
                Cap::DEFAULT
            }
        }
    }
    fn report_no_case(&mut self, w: &mut World, has: &Need, caps: &[Option<Cap>]) {
        let target = has.only_target().map_or("target", Cap::public_name);
        let more: List<List<Cap>> = caps
            .iter()
            .flatten()
            .map(|c| has.missing(&c.need()))
            .filter(|m| !m.is_empty())
            .collect();
        let d = if more.is_empty() {
            let text = text!("this '__target_switch' has no case for '{target}'");
            Diag::error(41009, self.at, text).help(text!(
                "add 'case {target}:', or a 'default:' for all other targets"
            ))
        } else {
            let text = text!(
                "every case for '{target}' in this '__target_switch' needs more than the target has"
            );
            let lang = self.program.target.platform.lang;
            let options = more.iter().map(|m| slag_sema::options_for(m, lang));
            let options = Text::joined(options, "; or with ");
            Diag::error(41011, self.at, text)
                .help(text!("compile with {options}; or add a 'default:'"))
        };
        w.diags.push(d);
    }
    /// Compares what the entry points demand on their way with what the target has.
    pub(crate) fn check_demands(&mut self, w: &mut World) {
        let of_shapes = self.demands_of_shapes();
        if !of_shapes.is_empty() {
            self.uses_target = true;
            if self.program.target.has.only_target() == Cap::find("glsl") {
                self.demands.extend(of_shapes);
            }
        }
        for (i, e) in self.module.entries.iter() {
            if self.demands.is_empty() {
                break;
            }
            let mut reached = Set::from_iter([e.func]);
            let mut open = list![e.func];
            while let Some(f) = open.pop() {
                for (_, i) in self.module.funcs[f].body.insts.iter() {
                    if i.op.names_function() && reached.insert(FuncId(i.data)) {
                        open.push(FuncId(i.data));
                    }
                }
            }
            for d in &self.demands {
                self.uses_target = true;
                let is_reached = match d.by {
                    Ok(f) => reached.contains(&f),
                    Err(entry) => entry == i.0 as usize,
                };
                let Err(missing) = self.program.target.check(e.stage, &d.need) else {
                    continue;
                };
                if is_reached {
                    let place = self.module.funcs[e.func].span;
                    let name = w.name(e.name);
                    let found =
                        slag_sema::shortage(name, e.stage, place, &self.program.target, &missing);
                    let found = found.note(w.sources.word_at(d.at.start), "it is demanded here");
                    w.diags.push(found);
                }
            }
        }
    }
    /// What GLSL needs for some shapes of textures. The functions of the library do not say it, because they do not know the shape.
    fn demands_of_shapes(&self) -> List<Demand> {
        let mut out: List<Demand> = List::new();
        for (f, func) in self.module.funcs.iter() {
            let body = &func.body;
            for (id, i) in body.insts.iter() {
                let texture = body.args(id).first().and_then(|a| a.as_value());
                let Some(Type::Texture(t)) = texture.map(|v| self.module.types.get(body.values[v]))
                else {
                    continue;
                };
                let is_sample = i.op == Op::TexSample;
                let mut caps = List::new();
                if t.shape == TexShape::Cube && t.array {
                    caps.push("GL_ARB_texture_cube_map_array");
                }
                if is_sample && Sample::from_bits(i.data).needs_shadow_lod(&t) {
                    caps.push("GL_EXT_texture_shadow_lod");
                }
                for need in caps.into_iter().map(Need::named) {
                    if !out.iter().rev().any(|d| d.by == Ok(f) && d.need == need) {
                        out.push(Demand {
                            by: Ok(f),
                            need,
                            at: Span::at(i.loc, 1),
                        });
                    }
                }
            }
        }
        out
    }
    /// Gets ready for an entry point of another stage. What depends on the stage has to be copied again for it.
    pub(crate) fn leave_stage(&mut self, w: &mut World) {
        if self.stage.is_some() {
            self.dynamic.note_types();
        }
        let Some(stage) = self.stage.filter(|_| !self.stage_dependent.is_empty()) else {
            return;
        };
        let mut found = core::mem::take(&mut self.stage_dependent);
        let mut callers: Table<FuncId, List<FuncId>> = Table::new();
        callers.resize(self.module.funcs.len(), List::new());
        for (f, func) in self.module.funcs.iter() {
            for (_, i) in func
                .body
                .insts
                .iter()
                .filter(|(_, i)| i.op.names_function())
            {
                callers[FuncId(i.data)].push(f);
            }
        }
        // Whoever calls such a function depends on the stage, too.
        let mut open: List<FuncId> = found.iter().copied().collect();
        while let Some(f) = open.pop() {
            for &c in &callers[f] {
                if found.insert(c) {
                    open.push(c);
                }
            }
        }
        for s in self.starts.clone() {
            if s.func.is_some_and(|f| found.contains(&f)) {
                self.at = w.syms[s.sym].span;
                let what = "a variable with an initial value that depends on the stage, for entry points of several stages";
                let help = "compile the entry points one by one";
                self.unsupported(w, what, help);
            }
        }
        let instances = self.instances.iter().map(|(key, &f)| {
            let mut key = key.clone();
            if key.stage.is_none() && found.contains(&f) {
                key.stage = Some(stage);
            }
            (key, f)
        });
        self.instances = instances.collect::<Map<_, _>>();
        self.dynamic.bind_to_stage(stage, &found);
    }
    /// The copy of a function that the current stage can use.
    pub(crate) fn known_instance(&self, key: &Instance) -> Option<FuncId> {
        let of_stage = || {
            let key = Instance {
                stage: self.stage,
                ..key.clone()
            };
            self.instances.get(&key)
        };
        self.instances.get(key).or_else(of_stage).copied()
    }
}

impl Replace<'_> {
    /// Copies only the case that is taken, when the value of a `switch` is known. Gives `false` when it is not.
    pub(crate) fn known_switch(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        let src = c.src;
        let value = c.vals(src.args(id), self)[0];
        let Some(value) = self.number(value) else {
            return false;
        };
        let cases: List<Case> = List::from(src.cases_of(id));
        let mut taken = cases.iter().position(|c| c.default);
        for (i, case) in cases.iter().enumerate() {
            let values = c.vals(src.args.slice(case.values), self);
            if values.iter().any(|&v| self.number(v) == Some(value)) {
                taken = Some(i);
            }
        }
        let Some(taken) = taken else {
            return false;
        };
        let end = src.terminator(src.insts[id].regions.at(taken));
        if end.is_some_and(|e| src.insts[e].op == Op::Fallthrough) {
            return false;
        }
        self.only_region(c, id, taken);
        true
    }
    pub(crate) fn number(&self, v: Val) -> Option<u64> {
        match self.x.module.consts.get(v.as_const()?) {
            Const::Scalar(_, bits) => Some(*bits),
            _ => None,
        }
    }
    /// Copies one region of an `if` or a `switch` in the place of the whole.
    pub(crate) fn only_region(&mut self, c: &mut Copying<'_>, id: InstId, region: usize) {
        let results = c.src.insts[id].results;
        let types: List<TypeId> = results
            .iter()
            .map(|r| Edit::<Generic, Mono>::ty(self, c.src.values[r]))
            .collect();
        let new = c.out.begin(Op::Block, 0, &[], 1, &types);
        c.map_target(id, new);
        c.region_to(id, region, new, 0, self);
        // Otherwise a function that calls itself with other arguments until a condition holds would never end.
        c.out.end_unless_left(new);
        // Where nothing but numbers was left, the block gives constants, which assertions and choices behind it need.
        // The blocks in it can be there for a condition such as `a || (b && c)`, whose parts are choices themselves.
        let body = c.out.body();
        let known = match body.insts_of(body.insts[new].regions.at(0)).split_last() {
            Some((&last, before)) if before.iter().all(|i| self.idle.contains(i)) => {
                List::from(body.args(last))
            }
            _ => List::new(),
        };
        if !known.is_empty() && known.iter().all(|v| v.as_value().is_none()) {
            self.idle.insert(new);
        }
        for (n, (o, r)) in results.iter().zip(c.out.results(new).iter()).enumerate() {
            let known = known.get(n).filter(|v| v.as_value().is_none());
            c.map(o, known.copied().unwrap_or(Val::value(r)));
        }
    }
}
