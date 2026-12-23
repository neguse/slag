//! Random programs with nested control flow, variables and calls.
//!
//! Every program ends: a loop counts its rounds in a parameter that nothing else changes.

use slag_base::{Loc, Names};
use slag_ir::*;

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

/// What the programs may contain.
#[derive(Clone, Copy)]
pub struct Options {
    /// Statements of a function, with those inside others.
    pub size: usize,
    pub functions: usize,
    pub fallthrough: bool,
    /// Pass addresses of parts of variables to functions.
    pub part_arguments: bool,
    pub undefined: bool,
    /// Parameters of the module with resources, and values of such types.
    pub resources: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            size: 25,
            functions: 3,
            fallthrough: true,
            part_arguments: true,
            undefined: true,
            resources: false,
        }
    }
}

/// A construct that a jump can leave from here.
#[derive(Clone)]
struct Around {
    inst: InstId,
    op: Op,
    results: Vec<TypeId>,
    /// For a loop: the parameters of its second region, if the code is in the first one.
    step: Option<Vec<TypeId>>,
}

struct Gen<'a> {
    r: Rng,
    m: Module<Mono>,
    names: &'a mut Names,
    o: Options,
    /// The types of variables, parameters and results.
    pool: Vec<TypeId>,
    b: Builder<Mono>,
    vals: Vec<(Val, TypeId)>,
    vars: Vec<(Val, TypeId)>,
    around: Vec<Around>,
    result: TypeId,
    left: usize,
    out: GlobalId,
    /// An index is being made, which must not need another index.
    busy: bool,
    /// Parameters of the module, by the type that a value from them has.
    bound: Vec<(GlobalId, TypeId)>,
    /// Values with resources come out of the same parameters in the whole program.
    /// Where different ones meet, a target cannot express it, and programs that are refused test nothing.
    fixed: bool,
}

const DEPTH: usize = 5;

/// A module with an entry function, which comes last.
pub fn module(seed: u64, o: Options, names: &mut Names) -> Module<Mono> {
    let mut m: Module<Mono> = Module::new();
    let int = m.types.scalar(Scalar::I32);
    let uint = m.types.scalar(Scalar::U32);
    let float = m.types.scalar(Scalar::F32);
    let bool_ = m.types.scalar(Scalar::Bool);
    let float3 = m.types.vector(Scalar::F32, 3);
    let int2 = m.types.vector(Scalar::I32, 2);
    let uint4 = m.types.vector(Scalar::U32, 4);
    let m23 = m.types.add(Type::Matrix {
        scalar: Scalar::F32,
        rows: 2,
        cols: 3,
        major: Major::Row,
    });
    let ints = m.types.array(int, 4);
    let mut field = |n: &str, t| Field::new(names.add(n), t);
    let inner = [field("n", int), field("v", float3)];
    let outer = [field("a", ints), field("k", uint)];
    let nested = names.add("in");
    let mut define = |n: &str, fields: &[Field]| {
        let s = m.structs.push(StructDef {
            name: names.add(n),
            fields: fields.into(),
            memory: None,
            span: slag_base::Span::NONE,
            note: None,
        });
        m.types.add(Type::Struct(s))
    };
    let inner_ty = define("Inner", &inner);
    let [a, k] = outer;
    let outer_ty = define("Outer", &[a, Field::new(nested, inner_ty), k]);
    let trace_ty = m.types.array(uint, 8);
    let out = m.globals.push(Global {
        name: names.add("out"),
        ty: trace_ty,
        kind: GlobalKind::Static,
        space: Space::Private,
        init: None,
        bindings: Default::default(),
        io: None,
        entry: None,
        span: slag_base::Span::NONE,
        note: None,
    });
    let mut g = Gen {
        r: Rng::new(seed),
        m,
        names,
        o,
        pool: vec![
            int, uint, float, bool_, float3, int2, uint4, m23, ints, inner_ty, outer_ty,
        ],
        b: Builder::new(&[]),
        vals: Vec::new(),
        vars: Vec::new(),
        around: Vec::new(),
        result: int,
        left: 0,
        out,
        busy: false,
        bound: Vec::new(),
        fixed: false,
    };
    if o.resources {
        g.parameters([uint, float3, inner_ty, outer_ty]);
    }
    for k in 0..o.functions {
        g.function(k, k + 1 == o.functions);
    }
    g.m
}

impl Gen<'_> {
    fn parameters(&mut self, [uint, float3, inner, outer]: [TypeId; 4]) {
        let m = &mut self.m;
        let names = &mut *self.names;
        let raw = m.types.add(Type::ByteBuffer {
            access: Access::Read,
        });
        let three = m.types.array(raw, 3);
        let mut define = |m: &mut Module<Mono>, n: &str, fields: &[(&str, TypeId)]| {
            let s = m.structs.push(StructDef {
                name: names.add(n),
                fields: fields
                    .iter()
                    .map(|(n, t)| Field::new(names.add(n), *t))
                    .collect(),
                memory: None,
                span: slag_base::Span::NONE,
                note: None,
            });
            m.types.add(Type::Struct(s))
        };
        let small = define(m, "Small", &[("k", uint), ("r", raw)]);
        let large = define(
            m,
            "Large",
            &[("rs", three), ("v", float3), ("s", small), ("i", inner)],
        );
        let raws = m.types.array(raw, 5);
        let smalls = m.types.array(small, 4);
        let larges = m.types.array(large, 2);
        let grid = m.types.array(smalls, 3);
        let mut buffer = |elem| {
            m.types.add(Type::ConstantBuffer {
                elem,
                rules: Rules::Target,
            })
        };
        let (cb_large, cb_outer, cb_small) = (buffer(large), buffer(outer), buffer(small));
        let cbs = m.types.array(cb_small, 3);
        for (name, ty, gives) in [
            ("raws", raws, raw),
            ("one", raw, raw),
            ("small", small, small),
            ("smalls", smalls, small),
            ("grid", grid, small),
            ("larges", larges, large),
            ("large", large, large),
            ("cbLarge", cb_large, large),
            ("cbOuter", cb_outer, outer),
            ("cbs", cbs, small),
            ("loose", outer, outer),
            ("scale", uint, uint),
        ] {
            let has = m.has_resource(ty);
            let g = m.globals.push(Global {
                name: self.names.add(name),
                ty,
                kind: GlobalKind::Param,
                space: if has { Space::Handle } else { Space::Uniform },
                init: None,
                bindings: Default::default(),
                io: None,
                entry: None,
                span: slag_base::Span::NONE,
                note: None,
            });
            self.bound.push((g, gives));
        }
        // One source for each type.
        self.fixed = self.r.chance(80);
        if self.fixed {
            let mut kept: Vec<(GlobalId, TypeId)> = Vec::new();
            for t in [raw, small, large, outer, uint] {
                let all: Vec<_> = self.bound.iter().copied().filter(|b| b.1 == t).collect();
                kept.push(all[self.r.below(all.len())]);
            }
            self.bound = kept;
        }
        self.pool.extend([raw, small, large]);
    }

    /// A value out of a parameter of the module.
    fn given(&mut self, t: TypeId) -> Option<Val> {
        let fit: Vec<_> = self.bound.iter().copied().filter(|b| b.1 == t).collect();
        if fit.is_empty() {
            return None;
        }
        let (g, _) = fit[self.r.below(fit.len())];
        let mut at = self.m.global_addr(g);
        let mut ty = self.m.globals[g].ty;
        let mut space = self.m.globals[g].space;
        let mut loaded = false;
        while ty != t {
            if !loaded && self.r.chance(20) && !matches!(self.m.ty(ty), Type::ConstantBuffer { .. })
            {
                at = self.b.val(Op::Load, 0, &[at], ty);
                loaded = true;
            }
            match self.m.ty(ty) {
                Type::Array { elem, len, .. } => {
                    let mut i = self.index(len);
                    if self.r.chance(30) {
                        let uint = self.m.types.scalar(Scalar::U32);
                        i = self.b.val(Op::NonUniform, 0, &[i], uint);
                    }
                    ty = elem;
                    let (op, to) = match loaded {
                        true => (Op::Elem, elem),
                        false => (Op::ElemPtr, self.m.types.ptr(elem, space)),
                    };
                    at = self.b.val(op, 0, &[at, i], to);
                }
                Type::ConstantBuffer { elem, .. } => {
                    if !loaded {
                        at = self.b.val(Op::Load, 0, &[at], ty);
                    }
                    loaded = false;
                    space = Space::Uniform;
                    ty = elem;
                    let to = self.m.types.ptr(elem, space);
                    at = self.b.val(Op::ConstPtr, 0, &[at], to);
                }
                t => unreachable!("{t:?}"),
            }
        }
        Some(if loaded {
            at
        } else {
            self.b.val(Op::Load, 0, &[at], t)
        })
    }

    fn function(&mut self, k: usize, last: bool) {
        let mut tys = Vec::new();
        let mut params = slag_base::List::new();
        let n = 1 + self.r.below(4);
        for i in 0..n {
            let t = self.pool[if last {
                self.r.below(3)
            } else {
                self.r.below(self.pool.len())
            }];
            let mode = if last {
                Mode::In
            } else {
                [Mode::In, Mode::In, Mode::InOut, Mode::Out][self.r.below(4)]
            };
            tys.push(if mode == Mode::In {
                t
            } else {
                self.m.types.ptr(t, Space::Local)
            });
            params.push(Param {
                name: self.names.add(&format!("p{i}")),
                mode,
                io: None,
                note: None,
            });
        }
        // The host cannot take a resource from the last function.
        let results = self.pool.len() - if last && self.o.resources { 3 } else { 0 };
        self.result = self.pool[self.r.below(results)];
        self.b = Builder::new(&tys);
        self.b.loc = Loc::NONE;
        self.vals.clear();
        self.vars.clear();
        self.around.clear();
        self.left = self.o.size;
        for (i, p) in params.iter().enumerate() {
            let v = self.b.param(i);
            let t = tys[i];
            if p.mode == Mode::In {
                self.vals.push((v, t));
            } else {
                let Type::Ptr { to, .. } = self.m.ty(t) else {
                    unreachable!()
                };
                self.vars.push((v, to));
            }
        }
        for (i, p) in params.iter().enumerate() {
            if p.mode == Mode::Out && !self.r.chance(10) {
                let v = self.b.param(i);
                let Type::Ptr { to, .. } = self.m.ty(tys[i]) else {
                    unreachable!()
                };
                let x = self.value(to, 2);
                self.b.emit(Op::Store, 0, &[v, x], &[]);
            }
        }
        self.block(0);
        if !self.b.ended() {
            let v = self.value(self.result, 2);
            self.b.emit(Op::Return, 0, &[v], &[]);
        }
        let b = std::mem::replace(&mut self.b, Builder::new(&[]));
        self.m.funcs.push(Func {
            name: self.names.add(&format!("f{k}")),
            params,
            result: self.result,
            result_io: None,
            body: b.finish(),
            inline: Inline::Free,
            span: slag_base::Span::NONE,
        });
    }

    /// Statements up to the end of a region, without its last jump.
    fn block(&mut self, depth: usize) {
        let (vals, vars) = (self.vals.len(), self.vars.len());
        let n = 1 + self.r.below(6);
        for _ in 0..n {
            if self.b.ended() || self.left == 0 {
                break;
            }
            self.left -= 1;
            self.statement(depth);
        }
        if depth > 0 {
            // What was made here is not visible outside, and the caller restores the lists after the last jump.
            let _ = (vals, vars);
        }
    }

    fn statement(&mut self, depth: usize) {
        match self.r.below(if depth < DEPTH { 14 } else { 7 }) {
            0 | 1 => {
                let t = self.pool[self.r.below(self.pool.len())];
                let name = self.names.add(&format!("v{}", self.vars.len()));
                let ty = self.m.types.ptr(t, Space::Local);
                let v = self.b.val(Op::Var, name.0, &[], ty);
                if !(self.o.undefined && self.r.chance(8)) {
                    let x = self.value(t, 2);
                    self.b.emit(Op::Store, 0, &[v, x], &[]);
                }
                self.vars.push((v, t));
            }
            2..=4 => self.store(),
            5 => {
                // Something that can be seen from outside.
                let uint = self.m.types.scalar(Scalar::U32);
                let i = self.index(8);
                let x = self.value(uint, 2);
                let at = self.m.global_addr(self.out);
                let ty = self.m.types.ptr(uint, Space::Private);
                let p = self.b.val(Op::ElemPtr, 0, &[at, i], ty);
                self.b.emit(Op::Store, 0, &[p, x], &[]);
            }
            6 => {
                if self.r.chance(35) && depth > 0 {
                    self.jump();
                } else if self.r.chance(70) {
                    self.call();
                }
            }
            7..=9 => self.branch(depth),
            10 | 11 => self.repeat(depth),
            12 => self.choose(depth),
            _ => self.once(depth),
        }
    }

    fn some_types(&mut self) -> Vec<TypeId> {
        let n = [0, 0, 1, 1, 2][self.r.below(5)];
        (0..n)
            .map(|_| self.pool[self.r.below(self.pool.len())])
            .collect()
    }
    fn values(&mut self, tys: &[TypeId]) -> Vec<Val> {
        tys.iter().map(|&t| self.value(t, 2)).collect()
    }
    fn results(&mut self, id: InstId, tys: &[TypeId]) {
        for (i, &t) in tys.iter().enumerate() {
            let v = self.b.result(id, i);
            self.vals.push((v, t));
        }
    }

    /// Fills a region. The values made in it are forgotten afterwards.
    fn fill(&mut self, depth: usize, a: Around, end: impl FnOnce(&mut Self)) {
        let (vals, vars) = (self.vals.len(), self.vars.len());
        self.around.push(a);
        self.block(depth + 1);
        if !self.b.ended() {
            end(self);
        }
        self.around.pop();
        self.b.close();
        self.vals.truncate(vals);
        self.vars.truncate(vars);
    }

    fn branch(&mut self, depth: usize) {
        let bool_ = self.m.types.scalar(Scalar::Bool);
        let c = self.value(bool_, 2);
        let tys = self.some_types();
        let id = self.b.begin(Op::If, 0, &[c], 2, &tys);
        for k in 0..2 {
            self.b.open(id, k, &[]);
            let a = Around {
                inst: id,
                op: Op::If,
                results: tys.clone(),
                step: None,
            };
            let t = tys.clone();
            self.fill(depth, a, |g| {
                let vs = g.values(&t);
                g.b.jump(Op::Break, id, &vs);
            });
        }
        self.results(id, &tys);
    }

    fn once(&mut self, depth: usize) {
        let tys = self.some_types();
        let id = self.b.begin(Op::Block, 0, &[], 1, &tys);
        self.b.open(id, 0, &[]);
        let a = Around {
            inst: id,
            op: Op::Block,
            results: tys.clone(),
            step: None,
        };
        let t = tys.clone();
        self.fill(depth, a, |g| {
            let vs = g.values(&t);
            g.b.jump(Op::Break, id, &vs);
        });
        self.results(id, &tys);
    }

    fn choose(&mut self, depth: usize) {
        let int = self.m.types.scalar(Scalar::I32);
        let x = self.value(int, 2);
        let three = self.m.int(7);
        let x = self.b.val(Op::BitAnd, 0, &[x, three], int);
        let n = 1 + self.r.below(4);
        let tys = self.some_types();
        let mut labels: Vec<Vec<Val>> = Vec::new();
        let mut next = 0;
        for _ in 0..n {
            let count = self.r.below(3);
            labels.push(
                (0..count)
                    .map(|_| {
                        next += 1;
                        self.m.int(next - 1)
                    })
                    .collect(),
            );
        }
        let default = self.r.below(n);
        let cases: Vec<(&[Val], bool)> = labels
            .iter()
            .enumerate()
            .map(|(k, l)| (&l[..], k == default))
            .collect();
        let id = self.b.begin_switch(x, &cases, &tys);
        for k in 0..n {
            self.b.open(id, k, &[]);
            let a = Around {
                inst: id,
                op: Op::Switch,
                results: tys.clone(),
                step: None,
            };
            let t = tys.clone();
            let falls = self.o.fallthrough && k + 1 < n && self.r.chance(40);
            if falls && self.r.chance(40) {
                self.b.emit(Op::Fallthrough, 0, &[], &[]);
                self.b.close();
                continue;
            }
            self.fill(depth, a, |g| {
                if falls {
                    g.b.emit(Op::Fallthrough, 0, &[], &[]);
                } else {
                    let vs = g.values(&t);
                    g.b.jump(Op::Break, id, &vs);
                }
            });
        }
        self.results(id, &tys);
    }

    fn repeat(&mut self, depth: usize) {
        let int = self.m.types.scalar(Scalar::I32);
        let bool_ = self.m.types.scalar(Scalar::Bool);
        let tys = self.some_types();
        let mut params = vec![int];
        params.extend(self.some_types());
        let step = self.some_types();
        let mut first = vec![self.m.int(0)];
        first.extend(self.values(&params[1..]));
        let id = self.b.begin(Op::Loop, 0, &first, 2, &tys);
        let ps: Vec<Val> = self.b.open(id, 0, &params).iter().map(Val::value).collect();
        let (vals, vars) = (self.vals.len(), self.vars.len());
        for (&p, &t) in ps.iter().zip(&params) {
            self.vals.push((p, t));
        }
        let rounds = self.r.below(4) as i64;
        let limit = self.m.int(rounds);
        let go = self.b.val(Op::Lt, 0, &[ps[0], limit], bool_);
        let test = self.b.begin(Op::If, 0, &[go], 2, &[]);
        self.b.open(test, 0, &[]);
        self.b.jump(Op::Break, test, &[]);
        self.b.close();
        self.b.open(test, 1, &[]);
        self.leave(id, &tys);
        let a = Around {
            inst: id,
            op: Op::Loop,
            results: tys.clone(),
            step: Some(step.clone()),
        };
        let s = step.clone();
        self.fill(depth, a, |g| {
            let vs = g.values(&s);
            g.b.jump(Op::Continue, id, &vs);
        });
        self.vals.truncate(vals);
        self.vars.truncate(vars);
        for (&p, &t) in ps.iter().zip(&params) {
            self.vals.push((p, t));
        }
        let qs: Vec<Val> = self.b.open(id, 1, &step).iter().map(Val::value).collect();
        for (&q, &t) in qs.iter().zip(&step) {
            self.vals.push((q, t));
        }
        if self.r.chance(30) {
            let c = self.value(bool_, 2);
            let test = self.b.begin(Op::If, 0, &[c], 2, &[]);
            self.b.open(test, 0, &[]);
            self.b.jump(Op::Break, test, &[]);
            self.b.close();
            self.b.open(test, 1, &[]);
            self.leave(id, &tys);
        }
        if self.r.chance(40) {
            self.store();
        }
        let one = self.m.int(1);
        let mut next = vec![self.b.val(Op::Add, 0, &[ps[0], one], int)];
        next.extend(self.values(&params[1..]));
        self.b.jump(Op::Next, id, &next);
        self.b.close();
        self.vals.truncate(vals);
        self.vars.truncate(vars);
        self.results(id, &tys);
    }

    /// Ends the current region by leaving a construct.
    fn leave(&mut self, id: InstId, tys: &[TypeId]) {
        let vals = self.vals.len();
        let vs = self.values(tys);
        self.b.jump(Op::Break, id, &vs);
        self.b.close();
        self.vals.truncate(vals);
    }

    fn jump(&mut self) {
        if self.r.chance(20) {
            let v = self.value(self.result, 2);
            self.b.emit(Op::Return, 0, &[v], &[]);
            return;
        }
        let a = self.around[self.r.below(self.around.len())].clone();
        if a.op == Op::Loop
            && let Some(step) = a.step.clone()
            && self.r.chance(50)
        {
            let vs = self.values(&step);
            self.b.jump(Op::Continue, a.inst, &vs);
            return;
        }
        let vs = self.values(&a.results);
        self.b.jump(Op::Break, a.inst, &vs);
    }

    /// An index below `n`, or rarely one that is too large and then only for reading.
    fn index(&mut self, n: u32) -> Val {
        let uint = self.m.types.scalar(Scalar::U32);
        if self.busy || self.r.chance(50) {
            let k = self.r.below(n as usize) as u32;
            return self.m.uint(k);
        }
        self.busy = true;
        let x = self.value(uint, 1);
        self.busy = false;
        let n = self.m.uint(n);
        self.b.val(Op::Rem, 0, &[x, n], uint)
    }

    /// A way to a part of a variable, and the type of the part.
    fn part(&mut self, stop: usize) -> Option<(Val, TypeId)> {
        if self.vars.is_empty() {
            return None;
        }
        let (mut p, mut t) = self.vars[self.r.below(self.vars.len())];
        while !self.r.chance(stop) {
            let (op, data, index, to) = match self.m.ty(t) {
                Type::Struct(s) => {
                    let n = self.m.structs[s].fields.len();
                    let k = self.r.below(n);
                    (Op::FieldPtr, k as u32, None, self.m.structs[s].fields[k].ty)
                }
                Type::Array { elem, len, .. } => {
                    let i = if self.r.chance(70) {
                        let k = self.r.below(len as usize) as u32;
                        self.m.uint(k)
                    } else {
                        self.index(len)
                    };
                    (Op::ElemPtr, 0, Some(i), elem)
                }
                Type::Vector(s, n) => {
                    let i = self.index(n as u32);
                    (Op::ElemPtr, 0, Some(i), self.m.types.scalar(s))
                }
                Type::Matrix { rows, .. } => {
                    let i = self.index(rows as u32);
                    (Op::ElemPtr, 0, Some(i), self.m.elem_type(t).expect("a row"))
                }
                _ => break,
            };
            let ty = self.m.types.ptr(to, Space::Local);
            let mut args = vec![p];
            args.extend(index);
            p = self.b.val(op, data, &args, ty);
            t = to;
        }
        Some((p, t))
    }

    fn store(&mut self) {
        let Some((p, t)) = self.part(30) else {
            return;
        };
        if let Type::Vector(s, n) = self.m.ty(t)
            && self.r.chance(50)
        {
            let mut all: Vec<u32> = (0..n as u32).collect();
            let keep = 1 + self.r.below(n as usize);
            while all.len() > keep {
                let k = self.r.below(all.len());
                all.remove(k);
            }
            if self.r.chance(50) {
                all.reverse();
            }
            let part = self.m.types.vector(s, all.len() as u32);
            let x = self.value(part, 2);
            self.b
                .emit(Op::StoreSwizzle, Swizzle::new(&all).0, &[p, x], &[]);
            return;
        }
        let x = self.value(t, 2);
        self.b.emit(Op::Store, 0, &[p, x], &[]);
    }

    fn call(&mut self) {
        if self.m.funcs.is_empty() {
            return;
        }
        let f = FuncId(self.r.below(self.m.funcs.len()) as u32);
        let params: Vec<(Mode, TypeId)> = {
            let f = &self.m.funcs[f];
            let tys = f.body.params();
            f.params
                .iter()
                .zip(tys.iter())
                .map(|(p, v)| (p.mode, f.body.values[v]))
                .collect()
        };
        let mut args = Vec::new();
        let mut used = Vec::new();
        for (mode, t) in params {
            if mode == Mode::In {
                args.push(self.value(t, 2));
                continue;
            }
            let Type::Ptr { to, .. } = self.m.ty(t) else {
                unreachable!()
            };
            // Two arguments must not name the same variable, because the order of copying back is not defined.
            let mut found = None;
            for _ in 0..4 {
                let stop = if self.o.part_arguments { 40 } else { 100 };
                if let Some((p, pt)) = self.part(stop)
                    && pt == to
                {
                    let root = self.root(p);
                    if !used.contains(&root) {
                        used.push(root);
                        found = Some(p);
                        break;
                    }
                }
            }
            let p = found.unwrap_or_else(|| {
                let v = self.b.val(Op::Var, 0, &[], t);
                let x = self.value(to, 1);
                self.b.emit(Op::Store, 0, &[v, x], &[]);
                self.vars.push((v, to));
                used.push(v);
                v
            });
            args.push(p);
        }
        let result = self.m.funcs[f].result;
        let v = self.b.val(Op::Call, f.0, &args, result);
        self.vals.push((v, result));
    }

    fn root(&self, mut p: Val) -> Val {
        while let Some(d) = self.b.def(p)
            && matches!(self.b.body().insts[d].op, Op::FieldPtr | Op::ElemPtr)
        {
            p = self.b.body().args(d)[0];
        }
        p
    }

    fn constant(&mut self, t: TypeId) -> Val {
        let Type::Scalar(s) = self.m.ty(t) else {
            unreachable!()
        };
        let n = [0, 1, 2, 3, 5, 100, u64::MAX, 7][self.r.below(8)];
        let bits = if s.is_float() {
            let x = [0.0, 1.0, 0.5, -2.0, 3.25, 1e6, -0.0, 7.0][self.r.below(8)];
            super::eval::float_bits(s, x)
        } else {
            n
        };
        self.m.scalar_const(s, bits)
    }

    /// Some value of the type.
    pub fn value(&mut self, t: TypeId, depth: usize) -> Val {
        if self.r.chance(35) {
            let fit: Vec<Val> = self.vals.iter().filter(|v| v.1 == t).map(|v| v.0).collect();
            if !fit.is_empty() {
                return fit[self.r.below(fit.len())];
            }
        }
        let holds = self.m.has_resource(t);
        if (holds && (self.fixed || self.r.chance(50)) || self.r.chance(15))
            && let Some(v) = self.given(t)
        {
            self.vals.push((v, t));
            return v;
        }
        if self.r.chance(35) {
            for _ in 0..3 {
                if let Some((p, pt)) = self.part(25)
                    && pt == t
                {
                    let v = self.b.val(Op::Load, 0, &[p], t);
                    self.vals.push((v, t));
                    return v;
                }
            }
        }
        let bool_ = self.m.types.scalar(Scalar::Bool);
        if depth > 0 && self.r.chance(8) {
            let c = self.value(bool_, depth - 1);
            let a = self.value(t, depth - 1);
            let b = self.value(t, depth - 1);
            return self.b.val(Op::Select, 0, &[c, a, b], t);
        }
        match self.m.ty(t) {
            Type::Struct(s) => {
                let tys: Vec<TypeId> = self.m.structs[s].fields.iter().map(|f| f.ty).collect();
                let parts: Vec<Val> = tys
                    .iter()
                    .map(|&t| self.value(t, depth.saturating_sub(1)))
                    .collect();
                let v = self.b.val(Op::Make, 0, &parts, t);
                if self.r.chance(30) {
                    let k = self.r.below(tys.len());
                    let x = self.value(tys[k], 0);
                    return self.b.val(Op::WithField, k as u32, &[v, x], t);
                }
                v
            }
            Type::Array { elem, len, .. } => {
                let parts: Vec<Val> = (0..len)
                    .map(|_| self.value(elem, depth.saturating_sub(1)))
                    .collect();
                self.b.val(Op::Make, 0, &parts, t)
            }
            Type::Matrix { rows, .. } => {
                let row = self.m.elem_type(t).expect("a row");
                let parts: Vec<Val> = (0..rows)
                    .map(|_| self.value(row, depth.saturating_sub(1)))
                    .collect();
                self.b.val(Op::Make, 0, &parts, t)
            }
            Type::ByteBuffer { .. } => self.given(t).expect("a parameter has this type"),
            Type::Vector(s, n) => {
                let elem = self.m.types.scalar(s);
                if depth > 0 && self.r.chance(50) {
                    return self.arithmetic(s, t, depth);
                }
                match self.r.below(3) {
                    0 => {
                        let x = self.value(elem, depth.saturating_sub(1));
                        self.b.val(Op::Splat, 0, &[x], t)
                    }
                    1 => {
                        let from: Vec<(Val, TypeId)> = self
                            .vals
                            .iter()
                            .copied()
                            .filter(|v| matches!(self.m.ty(v.1), Type::Vector(k, _) if k == s))
                            .collect();
                        if from.is_empty() {
                            let x = self.constant(elem);
                            return self.b.val(Op::Splat, 0, &[x], t);
                        }
                        let (v, vt) = from[self.r.below(from.len())];
                        let width = self.m.ty(vt).width().unwrap() as usize;
                        let c: Vec<u32> = (0..n).map(|_| self.r.below(width) as u32).collect();
                        self.b.val(Op::Swizzle, Swizzle::new(&c).0, &[v], t)
                    }
                    _ => {
                        let parts: Vec<Val> = (0..n)
                            .map(|_| self.value(elem, depth.saturating_sub(1)))
                            .collect();
                        self.b.val(Op::Make, 0, &parts, t)
                    }
                }
            }
            Type::Scalar(s) => {
                if depth == 0 || self.r.chance(25) {
                    return self.constant(t);
                }
                if self.r.chance(25) {
                    return self.taken(t, s, depth);
                }
                if s == Scalar::U32 && self.o.resources && self.r.chance(60) {
                    let raw = self.m.types.add(Type::ByteBuffer {
                        access: Access::Read,
                    });
                    let from = self.value(raw, depth - 1);
                    let at = self.value(t, depth - 1);
                    return self.b.val(Op::ByteLoad, 0, &[from, at], t);
                }
                self.arithmetic(s, t, depth)
            }
            t => unreachable!("{t:?}"),
        }
    }

    /// A scalar taken out of something larger, or converted.
    fn taken(&mut self, t: TypeId, s: Scalar, depth: usize) -> Val {
        let from: Vec<(Val, TypeId)> = self
            .vals
            .iter()
            .copied()
            .filter(|v| matches!(self.m.ty(v.1), Type::Vector(k, _) if k == s))
            .collect();
        if from.is_empty() || self.r.chance(40) {
            let other = [Scalar::I32, Scalar::U32, Scalar::F32, Scalar::Bool][self.r.below(4)];
            let other = self.m.types.scalar(other);
            let x = self.value(other, depth - 1);
            return self.b.val(Op::Cast, 0, &[x], t);
        }
        let (v, vt) = from[self.r.below(from.len())];
        let width = self.m.ty(vt).width().unwrap();
        if self.r.chance(50) {
            let i = self.index(width);
            return self.b.val(Op::Elem, 0, &[v, i], t);
        }
        let c = self.r.below(width as usize) as u32;
        self.b.val(Op::Swizzle, Swizzle::new(&[c]).0, &[v], t)
    }

    fn arithmetic(&mut self, s: Scalar, t: TypeId, depth: usize) -> Val {
        if s == Scalar::Bool {
            if self.r.chance(30) {
                let x = self.value(t, depth - 1);
                return self.b.val(Op::Not, 0, &[x], t);
            }
            if self.r.chance(30) {
                let op = [Op::And, Op::Or][self.r.below(2)];
                let x = self.value(t, depth - 1);
                let y = self.value(t, depth - 1);
                return self.b.val(op, 0, &[x, y], t);
            }
            let other = [Scalar::I32, Scalar::U32, Scalar::F32][self.r.below(3)];
            let other = self.m.types.scalar(other);
            let op = [Op::Lt, Op::Le, Op::Gt, Op::Ge, Op::Eq, Op::Ne][self.r.below(6)];
            let x = self.value(other, depth - 1);
            let y = self.value(other, depth - 1);
            return self.b.val(op, 0, &[x, y], t);
        }
        let ops: &[Op] = if s.is_float() {
            &[
                Op::Add,
                Op::Sub,
                Op::Mul,
                Op::Div,
                Op::Min,
                Op::Max,
                Op::Floor,
                Op::Neg,
                Op::Abs,
                Op::Frac,
                Op::Clamp,
            ]
        } else {
            &[
                Op::Add,
                Op::Sub,
                Op::Mul,
                Op::Div,
                Op::Rem,
                Op::BitAnd,
                Op::BitOr,
                Op::BitXor,
                Op::Shl,
                Op::Shr,
                Op::Min,
                Op::Max,
                Op::BitNot,
                Op::Neg,
                Op::Clamp,
            ]
        };
        let op = ops[self.r.below(ops.len())];
        let n = match op {
            Op::Neg | Op::BitNot | Op::Floor | Op::Abs | Op::Frac => 1,
            Op::Clamp => 3,
            _ => 2,
        };
        let args: Vec<Val> = (0..n).map(|_| self.value(t, depth - 1)).collect();
        self.b.val(op, 0, &args, t)
    }
}

/// Arguments for the entry function that [`module`] makes.
pub fn arguments(m: &Module<Mono>, f: FuncId, r: &mut Rng) -> Vec<super::eval::V> {
    let b = &m.funcs[f].body;
    b.params()
        .iter()
        .map(|v| super::eval::fill(m, b.values[v], &|s| super::eval::V::Num(s, 0)))
        .map(|v| match v {
            super::eval::V::Num(s, _) => super::eval::V::Num(
                s,
                if s.is_float() {
                    super::eval::float_bits(s, r.below(40) as f64 * 0.25 - 4.0)
                } else {
                    s.wrap((r.below(12) as u64).wrapping_sub(3))
                },
            ),
            v => v,
        })
        .collect()
}
