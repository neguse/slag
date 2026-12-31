//! Random programs with nested control flow, variables and calls.
//!
//! Every program ends: a loop counts its rounds in a parameter that nothing else changes.

mod lists;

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
    pub fn one<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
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
    /// Buffers, types that are stored in another form than they have as values, and a compute shader around the last function.
    pub shader: bool,
    /// Pointers to memory of the device, in the parameters of a shader and as values.
    pub pointers: bool,
    /// Push constants for a shader.
    pub push: bool,
    /// How many of a hundred statements are about tables of constants, and variables that hold lists out of them.
    pub lists: usize,
    /// Say of some indices of resources that they can differ between the threads that run together.
    pub marks: bool,
    /// How often a shader calls its last function, each time with other numbers.
    pub calls: u32,
    /// Leave out what gives other results on some machines: the last digit of a quotient of floats, a product that is not rounded before something is added, and shared memory before anything is stored there.
    pub exact: bool,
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
            shader: false,
            pointers: false,
            push: false,
            lists: 0,
            marks: true,
            calls: 1,
            exact: false,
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
    /// Addresses of things that can only be read.
    reads: Vec<(Val, TypeId)>,
    /// Types of lists whose values are mostly constants.
    lists: Vec<TypeId>,
    /// Addresses of constants with lists.
    tables: Vec<(Val, TypeId)>,
    /// Variables that mostly get constants with lists.
    held: Vec<(Val, TypeId)>,
    /// Those of them that get nothing else, but part by part.
    filled: Vec<Val>,
    /// How many different numbers the constants with lists have. The first one is zero.
    different: usize,
    /// Values with resources come out of the same parameters in the whole program, so that it never chooses between different ones.
    fixed: bool,
}

const DEPTH: usize = 5;

/// A module with an entry function, which comes last.
pub fn module(seed: u64, o: Options, names: &mut Names) -> Module<Mono> {
    super::chosen(names, |names| made(seed, o, names))
}

fn made(seed: u64, o: Options, names: &mut Names) -> Module<Mono> {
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
            outside: None,
            keeps: false,
            declared: None,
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
    let mut pool = vec![
        int, uint, float, bool_, float3, int2, uint4, m23, ints, inner_ty, outer_ty,
    ];
    if !o.shader && seed % 2 == 1 {
        // Not every target has these.
        pool.extend([
            m.types.scalar(Scalar::F16),
            m.types.scalar(Scalar::F64),
            m.types.scalar(Scalar::I8),
            m.types.scalar(Scalar::U64),
            m.types.vector(Scalar::I16, 2),
        ]);
    }
    let out = m.globals.push(Global {
        made: false,
        format: Format::UNKNOWN,
        coherent: false,
        memory_words: MemoryWords::default(),
        exchange: None,
        is_kept: false,
        called: None,
        semantic: None,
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
        pool,
        b: Builder::new(&[]),
        vals: Vec::new(),
        vars: Vec::new(),
        around: Vec::new(),
        result: int,
        left: 0,
        out,
        busy: false,
        bound: Vec::new(),
        reads: Vec::new(),
        lists: Vec::new(),
        tables: Vec::new(),
        held: Vec::new(),
        filled: Vec::new(),
        different: 6,
        fixed: false,
    };
    if o.shader {
        g.buffers([uint, float3, bool_, inner_ty]);
    }
    if o.resources {
        g.parameters([uint, float3, bool_, inner_ty, outer_ty]);
    }
    if o.lists > 0 {
        g.tables();
        g.pool.extend(g.lists.clone());
    }
    for k in 0..o.functions {
        g.function(k, k + 1 == o.functions);
    }
    if o.shader {
        g.entry();
    }
    g.m
}

/// Makes a compute shader called `main` of a body with one parameter, the number of the thread.
pub fn entry_point(m: &mut Module<Mono>, names: &mut Names, body: Body<Mono>) {
    let func = m.funcs.push(Func {
        name: names.add("main"),
        params: [Param {
            name: names.add("id"),
            io: Some(Io {
                semantic: names.add("SV_DispatchThreadID"),
                system: Some(System::DispatchThreadId),
                ..Default::default()
            }),
            ..Param::default()
        }]
        .into(),
        result: m.types.add(Type::Void),
        result_io: None,
        body,
        inline: Inline::Free,
        library: false,
        span: slag_base::Span::NONE,
    });
    m.entries.push(EntryPoint {
        name: names.add("main"),
        func,
        stage: Stage::Compute,
        threads: [Count::Known(1); 3],
        early_depth: false,
        wide_indices: false,
        setup: Setup::default(),
        params: Default::default(),
        note: None,
    });
}

pub fn global(name: slag_base::Name, ty: TypeId, kind: GlobalKind, space: Space) -> Global {
    Global {
        made: false,
        format: Format::UNKNOWN,
        coherent: false,
        memory_words: MemoryWords::default(),
        exchange: None,
        is_kept: false,
        called: None,
        semantic: None,
        name,
        ty,
        kind,
        space,
        init: None,
        bindings: Default::default(),
        io: None,
        entry: None,
        span: slag_base::Span::NONE,
        note: None,
    }
}

impl Gen<'_> {
    fn buffers(&mut self, [uint, float3, bool_, inner]: [TypeId; 4]) {
        let m = &mut self.m;
        let names = &mut *self.names;
        let mut define = |m: &mut Module<Mono>, n: &str, fields: &[(&str, TypeId)]| {
            let s = m.structs.push(StructDef {
                outside: None,
                keeps: false,
                declared: None,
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
        let mut matrix = |scalar, rows, cols, major| {
            m.types.add(Type::Matrix {
                scalar,
                rows,
                cols,
                major,
            })
        };
        let by_columns = matrix(Scalar::F32, 3, 2, Major::Column);
        let square = matrix(Scalar::F32, 2, 2, Major::Row);
        let numbers = matrix(Scalar::I32, 2, 3, Major::Column);
        let flags = matrix(Scalar::Bool, 2, 2, Major::Row);
        let line = matrix(Scalar::F32, 1, 3, Major::Column);
        let bool3 = m.types.vector(Scalar::Bool, 3);
        let bools = m.types.array(bool_, 3);
        let floats = m.types.array(float3, 20);
        let empty = define(m, "Empty", &[]);
        let hollow = define(m, "Hollow", &[("e", empty), ("on", bool_), ("f", empty)]);
        let rich = define(
            m,
            "Rich",
            &[
                ("on", bool_),
                ("c", by_columns),
                ("e", empty),
                ("n", numbers),
                ("bs", bools),
                ("h", hollow),
                ("b3", bool3),
                ("l", line),
                ("i", inner),
            ],
        );
        let riches = m.types.array(rich, 2);
        let long = define(m, "Long", &[("k", uint), ("fs", floats), ("fl", flags)]);
        let several = m.types.array(by_columns, 2);
        let pushed = self.o.push.then(|| {
            let fields = [
                ("m", by_columns),
                ("n", square),
                ("i", numbers),
                ("k", uint),
                ("r", riches),
                ("ms", several),
                ("b", bools),
            ];
            define(m, "Push", &fields)
        });
        self.pool.extend([
            by_columns, square, numbers, flags, line, bool3, bools, empty, hollow, rich, long,
        ]);
        if self.o.pointers {
            // A field without data has an address, and one that is an array ends where the next field begins.
            let node = define(m, "Node", &[]);
            let next = m.types.ptr(node, Space::Device);
            let nothing = m.types.ptr(empty, Space::Device);
            let root = define(m, "Root", &[("k", uint), ("first", next), ("n", nothing)]);
            let int = m.types.scalar(Scalar::I32);
            let none = m.types.array(int, 0);
            let float = m.types.scalar(Scalar::F32);
            let Type::Struct(s) = m.ty(node) else {
                unreachable!()
            };
            let fields = [
                ("value", uint),
                ("on", bool_),
                ("tail", none),
                ("last", float),
                ("next", next),
                ("e", empty),
                ("v", float3),
                ("others", m.types.array(next, 2)),
                ("c", by_columns),
                ("i", inner),
            ];
            let fields = fields.iter().map(|(n, t)| Field::new(names.add(n), *t));
            m.structs[s].fields = fields.collect();
            let mut add = |m: &mut Module<Mono>, name: &str, ty: TypeId, space| {
                let g = global(names.add(name), ty, GlobalKind::Param, space);
                m.globals.push(g);
            };
            add(m, "node", next, Space::Uniform);
            let rules = Rules::Target;
            let buffer = m.types.add(Type::ConstantBuffer { elem: root, rules });
            add(m, "cbRoot", buffer, Space::Handle);
            let buffer = m.types.add(Type::StructuredBuffer {
                elem: node,
                access: Access::ReadWrite,
                rules,
                single: false,
            });
            add(m, "nodes", buffer, Space::Handle);
            self.pool.extend([node, next, next, nothing, root]);
        }
        let mut add = |m: &mut Module<Mono>, name: &str, ty: Type| {
            let ty = m.types.add(ty);
            let g = global(self.names.add(name), ty, GlobalKind::Param, Space::Handle);
            m.globals.push(g);
        };
        let buffers = [
            ("items", riches),
            ("longs", long),
            ("threes", float3),
            ("flagged", bool3),
            ("grids", by_columns),
            ("hollows", empty),
        ];
        for (name, elem) in buffers {
            let buffer = Type::StructuredBuffer {
                elem,
                access: Access::ReadWrite,
                rules: Rules::Target,
                single: false,
            };
            add(m, name, buffer);
        }
        let fixed = Type::StructuredBuffer {
            elem: rich,
            access: Access::Read,
            rules: Rules::Target,
            single: false,
        };
        add(m, "fixed", fixed);
        let kept = Type::StructuredBuffer {
            elem: long,
            access: Access::Read,
            rules: Rules::Target,
            single: false,
        };
        add(m, "kept", kept);
        for (name, elem) in [
            ("cbRich", rich),
            ("cbLong", long),
            ("cbGrid", numbers),
            ("cbEmpty", empty),
        ] {
            let buffer = Type::ConstantBuffer {
                elem,
                rules: Rules::Target,
            };
            add(m, name, buffer);
        }
        let raw = Type::ByteBuffer {
            access: Access::ReadWrite,
        };
        add(m, "raw", raw);
        if let Some(elem) = pushed {
            let rules = Rules::Target;
            let ty = m.types.add(Type::ConstantBuffer { elem, rules });
            let name = self.names.add("cbPush");
            let mut g = global(name, ty, GlobalKind::Param, Space::Handle);
            let at = At::PushConstant;
            let (span, word) = (slag_base::Span::NONE, slag_base::Span::NONE);
            g.note = Some(m.notes.push(Note {
                places: [Place { at, span, word }].into(),
                ..Note::default()
            }));
            m.globals.push(g);
        }
        let g = global(
            self.names.add("shared"),
            riches,
            GlobalKind::Shared,
            Space::Shared,
        );
        m.globals.push(g);
    }

    /// Makes the addresses that a function starts with.
    fn open_buffers(&mut self) {
        let find = |g: &Self, n: &str| {
            let mut all = g.m.globals.iter();
            all.find(|(_, x)| g.names.get(x.name) == n).unwrap().0
        };
        // What comes first can say which element of the others is meant.
        let mut all = vec![
            "cbRich", "cbLong", "cbGrid", "cbEmpty", "items", "longs", "threes", "flagged",
            "grids", "hollows", "fixed", "kept",
        ];
        if self.o.pointers {
            all.extend(["cbRoot", "nodes"]);
        }
        if self.o.push {
            all.push("cbPush");
        }
        if self.o.resources {
            all.extend(["cbLarge", "blockLarge", "blockOuter", "blockDeep"]);
        }
        for n in all {
            if self.r.chance(50) {
                continue;
            }
            let g = find(self, n);
            let ty = self.m.globals[g].ty;
            let at = self.m.global_addr(g);
            let h = self.b.val(Op::Load, 0, &[at], ty);
            match self.m.ty(ty) {
                Type::StructuredBuffer { elem, access, .. } => {
                    let i = match self.r.chance(40) {
                        true => self.given_index(4),
                        false => self.index(4),
                    };
                    let to = self.m.types.ptr(elem, Space::Storage);
                    let p = self.b.val(Op::BufPtr, 0, &[h, i], to);
                    match access {
                        Access::Read => self.reads.push((p, elem)),
                        _ => self.vars.push((p, elem)),
                    }
                }
                Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } => {
                    let to = self.m.types.ptr(elem, Space::Uniform);
                    let p = self.b.val(Op::ConstPtr, 0, &[h], to);
                    self.reads.push((p, elem));
                }
                t => unreachable!("{t:?}"),
            }
        }
        if self.o.resources {
            for n in ["keptSmall", "keptRaws"] {
                if self.r.chance(30) {
                    let g = find(self, n);
                    let at = self.m.global_addr(g);
                    self.vars.push((at, self.m.globals[g].ty));
                }
            }
        }
        if self.r.chance(50) {
            let g = find(self, "shared");
            let at = self.m.global_addr(g);
            self.vars.push((at, self.m.globals[g].ty));
        }
    }

    /// Reads or writes a part of a node through its address.
    fn device(&mut self) {
        let mut all = self.m.types.iter();
        let node = all.find(|(_, t)| match t {
            Type::Struct(s) => self.names.get(self.m.structs[*s].name) == "Node",
            _ => false,
        });
        let node = node.unwrap().0;
        drop(all);
        let Type::Struct(s) = self.m.ty(node) else {
            unreachable!()
        };
        let ty = self.m.types.ptr(node, Space::Device);
        let p = self.value(ty, 1);
        let (p, t) = match self.r.below(3) {
            0 => {
                // What has no data begins where the float after it does.
                let empty = |f: &Field| matches!(self.names.get(f.name), "tail" | "e");
                let all = self.m.structs[s].fields.iter().enumerate();
                let all: Vec<(usize, TypeId)> =
                    all.filter(|f| empty(f.1)).map(|(k, f)| (k, f.ty)).collect();
                let (k, t) = all[self.r.below(all.len())];
                let ty = self.m.types.ptr(t, Space::Device);
                let mut p = self.b.val(Op::FieldPtr, k as u32, &[p], ty);
                if let Type::Array { elem, .. } = self.m.ty(t)
                    && let Some(zero) = self.hidden_zero()
                {
                    let ty = self.m.types.ptr(elem, Space::Device);
                    p = self.b.val(Op::ElemPtr, 0, &[p, zero], ty);
                }
                let float = self.m.types.scalar(Scalar::F32);
                let ty = self.m.types.ptr(float, Space::Device);
                (self.b.val(Op::PtrCast, 0, &[p], ty), float)
            }
            _ => self.part_of((p, node), 25).expect("a node has parts"),
        };
        if self.r.chance(50) {
            let v = self.b.val(Op::Load, 0, &[p], t);
            self.vals.push((v, t));
        } else {
            let x = self.value(t, 2);
            self.b.emit(Op::Store, 0, &[p, x], &[]);
        }
    }

    /// Takes a copy of something in memory. Its parts are looked at later, when the memory may have changed.
    fn copy(&mut self) {
        let from = match self.reads.len() {
            n if n > 0 && self.r.chance(60) => self.reads[self.r.below(n)],
            _ if !self.vars.is_empty() => self.vars[self.r.below(self.vars.len())],
            _ => return,
        };
        let Some((p, t)) = self.part_of(from, 40) else {
            return;
        };
        let is_nothing = matches!(self.m.ty(t), Type::Array { len: 0, .. });
        if !is_nothing && !self.m.has_resource(t) {
            let v = self.b.val(Op::Load, 0, &[p], t);
            self.vals.push((v, t));
        }
    }

    /// Moves something from or to a raw buffer.
    fn raw(&mut self, write: bool) {
        let chosen = self.chosen_buffer(true).filter(|_| self.r.chance(60));
        let is_raw = |g: &GlobalId| self.names.get(self.m.globals[*g].name) == "raw";
        let g = self.m.globals.ids().find(is_raw).unwrap();
        let ty = self.m.globals[g].ty;
        // These have the same bytes in every layout.
        let all: Vec<TypeId> = self
            .pool
            .iter()
            .copied()
            .filter(|t| self.is_plain(*t))
            .collect();
        let t = all[self.r.below(all.len())];
        let i = self.index(16);
        let four = self.m.uint(4);
        let uint = self.m.types.scalar(Scalar::U32);
        let i = self.b.val(Op::Mul, 0, &[i, four], uint);
        let h = match chosen {
            Some(ty) => self.chosen(ty),
            None => {
                let at = self.m.global_addr(g);
                self.b.val(Op::Load, 0, &[at], ty)
            }
        };
        if write {
            let v = self.value(t, 2);
            self.b.emit(Op::ByteStore, 4, &[h, i, v], &[]);
        } else {
            let v = self.b.val(Op::ByteLoad, 4, &[h, i], t);
            self.vals.push((v, t));
        }
    }
    fn is_plain(&self, t: TypeId) -> bool {
        match self.m.ty(t) {
            Type::Array { elem, .. } => self.is_plain(elem),
            Type::Struct(s) => {
                let fields = &self.m.structs[s].fields;
                !fields.is_empty() && fields.iter().all(|f| self.is_plain(f.ty))
            }
            t => t.scalar().is_some_and(|s| s != Scalar::Bool),
        }
    }

    /// Stores zeros in the shared memory that the functions use.
    fn clear_shared(&mut self, b: &mut Builder<Mono>) {
        let mut all = self.m.globals.iter();
        let shared = all.find(|(_, g)| g.kind == GlobalKind::Shared);
        let Some((g, ty)) = shared.map(|(g, x)| (g, x.ty)) else {
            return;
        };
        drop(all);
        let at = self.m.global_addr(g);
        let uses = |f: &Func<Mono>| f.body.args.iter().any(|(_, v)| *v == at);
        if self.m.funcs.iter().any(|(_, f)| uses(f)) {
            let zero = Val::constant(self.m.consts.add(Const::Zero(ty)));
            b.emit(Op::Store, 0, &[at, zero], &[]);
        }
    }

    /// A compute shader that calls the last function and writes down what it gives.
    fn entry(&mut self) {
        let uint = self.m.types.scalar(Scalar::U32);
        let uint3 = self.m.types.vector(Scalar::U32, 3);
        let last = FuncId(self.m.funcs.len() as u32 - 1);
        let result = self.m.funcs[last].result;
        let buffer = |elem| Type::StructuredBuffer {
            elem,
            access: Access::ReadWrite,
            rules: Rules::Target,
            single: false,
        };
        let add = |g: &mut Self, name: &str, ty: Type| {
            let ty = g.m.types.add(ty);
            let new = global(g.names.add(name), ty, GlobalKind::Param, Space::Handle);
            g.m.globals.push(new)
        };
        // An array has the same stride in every layout only inside a struct.
        let s = self.m.structs.push(StructDef {
            outside: None,
            keeps: false,
            declared: None,
            name: self.names.add("Result"),
            fields: [
                Field::new(self.names.add("tag"), uint),
                Field::new(self.names.add("value"), result),
            ]
            .into(),
            memory: None,
            span: slag_base::Span::NONE,
            note: None,
        });
        let whole = self.m.types.add(Type::Struct(s));
        let results = add(self, "results", buffer(whole));
        let trace = add(self, "trace", buffer(uint));
        let mut b: Builder<Mono> = Builder::new(&[uint3]);
        let id = b.param(0);
        let x = b.val(Op::Swizzle, Swizzle::new(&[0]).0, &[id], uint);
        if self.o.exact {
            self.clear_shared(&mut b);
        }
        if self.o.resources {
            std::mem::swap(&mut b, &mut self.b);
            self.vals.clear();
            self.vars.clear();
            self.reads.clear();
            for n in ["keptSmall", "keptRaws"] {
                let mut all = self.m.globals.iter();
                let g = all.find(|(_, g)| self.names.get(g.name) == n).unwrap().0;
                drop(all);
                let at = self.m.global_addr(g);
                let x = self.value(self.m.globals[g].ty, 1);
                self.b.emit(Op::Store, 0, &[at, x], &[]);
            }
            std::mem::swap(&mut b, &mut self.b);
        }
        let f = &self.m.funcs[last].body;
        let tys: Vec<TypeId> = f.params().iter().map(|v| f.values[v]).collect();
        let load = |g: &mut Self, b: &mut Builder<Mono>, p: GlobalId| {
            let at = g.m.global_addr(p);
            b.val(Op::Load, 0, &[at], g.m.globals[p].ty)
        };
        for call in 0..self.o.calls {
            let call = self.m.uint(call);
            let x = b.val(Op::Add, 0, &[x, call], uint);
            let mut args = Vec::new();
            for (k, &t) in tys.iter().enumerate() {
                let k = self.m.uint(k as u32 * 3);
                let n = b.val(Op::Add, 0, &[x, k], uint);
                args.push(if t == uint {
                    n
                } else {
                    b.val(Op::Cast, 0, &[n], t)
                });
            }
            let r = b.val(Op::Call, last.0, &args, result);
            let h = load(self, &mut b, results);
            let to = self.m.types.ptr(whole, Space::Storage);
            let p = b.val(Op::BufPtr, 0, &[h, x], to);
            let v = b.val(Op::Make, 0, &[x, r], whole);
            b.emit(Op::Store, 0, &[p, v], &[]);
            let h = load(self, &mut b, trace);
            let out = self.m.global_addr(self.out);
            for k in 0..8 {
                let (k, eight) = (self.m.uint(k), self.m.uint(8));
                let ty = self.m.types.ptr(uint, Space::Private);
                let from = b.val(Op::ElemPtr, 0, &[out, k], ty);
                let v = b.val(Op::Load, 0, &[from], uint);
                let n = b.val(Op::Mul, 0, &[x, eight], uint);
                let n = b.val(Op::Add, 0, &[n, k], uint);
                let ty = self.m.types.ptr(uint, Space::Storage);
                let to = b.val(Op::BufPtr, 0, &[h, n], ty);
                b.emit(Op::Store, 0, &[to, v], &[]);
            }
        }
        b.emit(Op::Return, 0, &[], &[]);
        entry_point(&mut self.m, self.names, b.finish());
        let zero = Const::Zero(self.m.globals[self.out].ty);
        self.m.globals[self.out].init = Some(self.m.consts.add(zero));
    }

    fn parameters(&mut self, [uint, float3, bool_, inner, outer]: [TypeId; 5]) {
        let m = &mut self.m;
        let names = &mut *self.names;
        let raw = m.types.add(Type::ByteBuffer {
            access: Access::Read,
        });
        let three = m.types.array(raw, 3);
        let mut define = |m: &mut Module<Mono>, n: &str, fields: &[(&str, TypeId)]| {
            let s = m.structs.push(StructDef {
                outside: None,
                keeps: false,
                declared: None,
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
        let block = |m: &mut Module<Mono>, elem| {
            m.types.add(Type::ParameterBlock {
                elem,
                rules: Rules::Target,
            })
        };
        let (block_large, block_outer) = (block(m, large), block(m, outer));
        // The way to a value takes the first field.
        let deep = define(
            m,
            "Deep",
            &[
                ("b", block_large),
                ("on", bool_),
                ("rows", grid),
                ("k", uint),
            ],
        );
        let block_deep = block(m, deep);
        let two = m.types.array(raw, 2);
        let pack = define(m, "Pack", &[("rs", two), ("v", float3)]);
        let packs = m.types.array(pack, 3);
        let bag = define(m, "Bag", &[("packs", packs), ("k", uint)]);
        let block_bag = block(m, bag);
        let nothing = define(m, "Nothing", &[]);
        let only = define(m, "Only", &[("r", raw), ("e", nothing)]);
        let block_only = block(m, only);
        let cb_bag = m.types.add(Type::ConstantBuffer {
            elem: bag,
            rules: Rules::Target,
        });
        for (name, ty, gives) in [
            ("raws", raws, raw),
            ("one", raw, raw),
            ("bag", bag, raw),
            ("cbBag", cb_bag, raw),
            ("blockBag", block_bag, raw),
            ("blockOnly", block_only, raw),
            ("small", small, small),
            ("smalls", smalls, small),
            ("grid", grid, small),
            ("larges", larges, large),
            ("large", large, large),
            ("cbLarge", cb_large, large),
            ("cbOuter", cb_outer, outer),
            ("blockLarge", block_large, large),
            ("blockOuter", block_outer, outer),
            ("blockDeep", block_deep, large),
            ("deep", deep, large),
            ("cbs", cbs, small),
            ("loose", outer, outer),
            ("scale", uint, uint),
        ] {
            // Some targets refuse a program that has these, even if nothing uses them.
            if name == "cbs" && self.r.chance(80) {
                continue;
            }
            let has = m.has_resource(ty);
            let g = m.globals.push(Global {
                made: false,
                format: Format::UNKNOWN,
                coherent: false,
                memory_words: MemoryWords::default(),
                exchange: None,
                is_kept: false,
                called: None,
                semantic: None,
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
        if self.o.shader {
            // The entry point sets them, and all functions may use them.
            for (name, ty) in [("keptSmall", small), ("keptRaws", three)] {
                let g = global(self.names.add(name), ty, GlobalKind::Static, Space::Private);
                self.m.globals.push(g);
            }
        }
        let mut kinds = vec![raw, small, large, outer, uint];
        if self.o.shader {
            kinds.extend(self.writable(small, outer));
        }
        // One source for each type.
        self.fixed = self.r.chance(30);
        if self.fixed {
            let mut kept: Vec<(GlobalId, TypeId)> = Vec::new();
            for t in kinds {
                let all: Vec<_> = self.bound.iter().copied().filter(|b| b.1 == t).collect();
                kept.push(all[self.r.below(all.len())]);
            }
            self.bound = kept;
        }
        let four = self.m.types.array(small, 4);
        self.pool.extend([raw, small, large, three, four]);
    }

    /// Adds buffers that a program can choose and then write to, and a struct that brings one of each kind.
    fn writable(&mut self, small: TypeId, outer: TypeId) -> [TypeId; 3] {
        let m = &mut self.m;
        let wide = m.types.add(Type::ByteBuffer {
            access: Access::ReadWrite,
        });
        let cells = m.types.add(Type::StructuredBuffer {
            elem: outer,
            access: Access::ReadWrite,
            rules: Rules::Target,
            single: false,
        });
        let fields = [("w", wide), ("c", cells), ("s", small)];
        let fields = fields.map(|(n, t)| Field::new(self.names.add(n), t));
        let kit = m.structs.push(StructDef {
            outside: None,
            keeps: false,
            declared: None,
            name: self.names.add("Kit"),
            fields: fields.into_iter().collect(),
            memory: None,
            span: slag_base::Span::NONE,
            note: None,
        });
        let kit = m.types.add(Type::Struct(kit));
        for (name, ty, gives) in [
            ("wide", wide, wide),
            ("wider", wide, wide),
            ("wides", m.types.array(wide, 3), wide),
            ("cells", cells, cells),
            ("others", cells, cells),
            ("rows", m.types.array(cells, 2), cells),
            ("kit", kit, kit),
            ("kits", m.types.array(kit, 2), kit),
        ] {
            let name = self.names.add(name);
            let g = global(name, ty, GlobalKind::Param, Space::Handle);
            let g = self.m.globals.push(g);
            self.bound.push((g, gives));
        }
        self.pool.extend([wide, cells, kit]);
        [wide, cells, kit]
    }

    /// The type of a kind of buffer that a program can choose.
    fn chosen_buffer(&self, is_raw: bool) -> Option<TypeId> {
        let mut all = self.pool.iter().copied();
        all.find(|t| match self.m.ty(*t) {
            Type::ByteBuffer { access } => is_raw && access.writes(),
            Type::StructuredBuffer { .. } => !is_raw,
            _ => false,
        })
    }

    /// A value with resources that the program often chooses at this place.
    fn chosen(&mut self, t: TypeId) -> Val {
        if self.r.chance(40) {
            return self.value(t, 2);
        }
        let bool_ = self.m.types.scalar(Scalar::Bool);
        let (a, b) = (self.value(t, 1), self.value(t, 1));
        let c = self.value(bool_, 2);
        let v = self.b.val(Op::Select, 0, &[c, a, b], t);
        self.vals.push((v, t));
        v
    }

    /// Reads a number through a resource and lets it be seen from outside, because nobody misses what is not.
    fn show(&mut self) {
        let uint = self.m.types.scalar(Scalar::U32);
        let all = self.pool.iter().copied();
        let all: Vec<TypeId> = all.filter(|t| self.m.has_resource(*t)).collect();
        let mut t = all[self.r.below(all.len())];
        let mut v = self.chosen(t);
        loop {
            (v, t) = match self.m.ty(t) {
                Type::Struct(s) => {
                    let fields = self.m.structs[s].fields.iter().enumerate();
                    let holds: Vec<(usize, TypeId)> = fields
                        .filter(|f| self.m.has_resource(f.1.ty))
                        .map(|(k, f)| (k, f.ty))
                        .collect();
                    let (k, ty) = holds[self.r.below(holds.len())];
                    (self.b.val(Op::Field, k as u32, &[v], ty), ty)
                }
                Type::Array { elem, len, .. } => {
                    let i = self.index(len);
                    (self.b.val(Op::Elem, 0, &[v, i], elem), elem)
                }
                _ => break,
            }
        }
        let i = self.index(8);
        let seen = match self.m.ty(t) {
            Type::StructuredBuffer { elem, .. } => {
                let Type::Struct(s) = self.m.ty(elem) else {
                    unreachable!()
                };
                let mut fields = self.m.structs[s].fields.iter();
                let k = fields.position(|f| f.ty == uint).expect("it has a number");
                let to = self.m.types.ptr(elem, Space::Storage);
                let p = self.b.val(Op::BufPtr, 0, &[v, i], to);
                let to = self.m.types.ptr(uint, Space::Storage);
                let p = self.b.val(Op::FieldPtr, k as u32, &[p], to);
                self.b.val(Op::Load, 0, &[p], uint)
            }
            _ => {
                let four = self.m.uint(4);
                let i = self.b.val(Op::Mul, 0, &[i, four], uint);
                self.b.val(Op::ByteLoad, 0, &[v, i], uint)
            }
        };
        self.vals.push((seen, uint));
        let i = self.index(8);
        let at = self.m.global_addr(self.out);
        let ty = self.m.types.ptr(uint, Space::Private);
        let p = self.b.val(Op::ElemPtr, 0, &[at, i], ty);
        self.b.emit(Op::Store, 0, &[p, seen], &[]);
    }

    /// Reads or writes a part of an element of a buffer that the program may choose there.
    fn cell(&mut self, buffer: TypeId) {
        let Type::StructuredBuffer { elem, .. } = self.m.ty(buffer) else {
            unreachable!()
        };
        let h = self.chosen(buffer);
        let i = self.index(8);
        let to = self.m.types.ptr(elem, Space::Storage);
        let p = self.b.val(Op::BufPtr, 0, &[h, i], to);
        let (p, t) = self.part_of((p, elem), 25).expect("an element has parts");
        if self.r.chance(50) {
            let v = self.b.val(Op::Load, 0, &[p], t);
            self.vals.push((v, t));
        } else {
            let x = self.value(t, 2);
            self.b.emit(Op::Store, 0, &[p, x], &[]);
        }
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
            let is_buffer = matches!(
                self.m.ty(ty),
                Type::ConstantBuffer { .. } | Type::ParameterBlock { .. }
            );
            if !loaded && !is_buffer && self.r.chance(20) {
                at = self.b.val(Op::Load, 0, &[at], ty);
                loaded = true;
            }
            match self.m.ty(ty) {
                Type::Array { elem, len, .. } => {
                    let mut i = self.index(len);
                    // The number is drawn in any case, so that the rest of the program stays the same without the marks.
                    if self.r.chance(30) && self.o.marks {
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
                Type::Struct(s) => {
                    ty = self.m.structs[s].fields[0].ty;
                    let (op, to) = match loaded {
                        true => (Op::Field, ty),
                        false => (Op::FieldPtr, self.m.types.ptr(ty, space)),
                    };
                    at = self.b.val(op, 0, &[at], to);
                }
                Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } => {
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
        // The references that a function before this takes, so that this one can pass its own on.
        let mut before = Vec::new();
        for (_, f) in self.m.funcs.iter() {
            for (v, p) in f.body.params().iter().zip(f.params.iter()) {
                if let (Mode::Ref, Type::Ptr { to, .. }) = (p.mode, self.m.ty(f.body.values[v])) {
                    before.push(to);
                }
            }
        }
        // Most compilers put all others in the place of their calls.
        let is_apart = self.o.shader && !last && self.r.chance(15);
        let mut pool = self.pool.clone();
        if is_apart && self.r.chance(50) {
            // DXC keeps a function apart only when it passes single numbers and lists of them.
            pool.retain(|&t| self.has_only_numbers(t));
            before.retain(|&t| self.has_only_numbers(t));
        }
        for i in 0..n {
            let mut t = match last {
                true => self.pool[self.r.below(3)],
                false => pool[self.r.below(pool.len())],
            };
            let mode = if last {
                Mode::In
            } else {
                // A reference takes the address of a part as it is, and nothing copies it before.
                let all = [Mode::In, Mode::In, Mode::InOut, Mode::Out, Mode::Ref];
                all[self.r.below(4 + self.o.part_arguments as usize)]
            };
            if mode == Mode::Ref && !before.is_empty() && self.r.chance(60) {
                t = before[self.r.below(before.len())];
            }
            tys.push(if mode == Mode::In {
                t
            } else {
                self.m.types.ptr(t, Space::Local)
            });
            params.push(Param {
                name: self.names.add(&format!("p{i}")),
                mode,
                ..Param::default()
            });
        }
        // The host cannot take a resource from the last function.
        self.result = pool[self.r.below(pool.len())];
        while last && !self.is_result(self.result) {
            self.result = self.pool[self.r.below(self.pool.len())];
        }
        self.b = Builder::new(&tys);
        self.b.loc = Loc::NONE;
        self.vals.clear();
        self.vars.clear();
        self.reads.clear();
        self.held.clear();
        self.filled.clear();
        self.around.clear();
        self.left = self.o.size;
        for (i, p) in params.iter().enumerate() {
            let v = self.b.param(i);
            let t = tys[i];
            match (p.mode, self.m.ty(t)) {
                (Mode::In, _) => self.vals.push((v, t)),
                // Nobody has set it yet.
                (Mode::Out, _) => {}
                (_, Type::Ptr { to, .. }) => self.vars.push((v, to)),
                _ => unreachable!(),
            }
        }
        if self.o.shader {
            self.open_buffers();
        }
        for (i, p) in params.iter().enumerate() {
            let (Mode::Out, Type::Ptr { to, .. }) = (p.mode, self.m.ty(tys[i])) else {
                continue;
            };
            let v = self.b.param(i);
            if !(self.o.undefined && self.r.chance(10)) {
                let x = self.value(to, 2);
                self.b.emit(Op::Store, 0, &[v, x], &[]);
            }
            self.vars.push((v, to));
        }
        self.block(0);
        if !self.b.ended() {
            let v = self.value(self.result, 2);
            self.b.emit(Op::Return, 0, &[v], &[]);
        }
        let b = std::mem::replace(&mut self.b, Builder::new(&[]));
        self.m.funcs.push(Func {
            library: false,
            name: self.names.add(&format!("f{k}")),
            params,
            result: self.result,
            result_io: None,
            body: b.finish(),
            inline: match is_apart {
                true => Inline::Never,
                false => Inline::Free,
            },
            span: slag_base::Span::NONE,
        });
    }

    fn has_only_numbers(&self, mut t: TypeId) -> bool {
        while let Type::Array { elem, .. } = self.m.ty(t) {
            t = elem;
        }
        matches!(self.m.ty(t), Type::Scalar(_))
    }
    fn is_result(&self, t: TypeId) -> bool {
        let has_data = match self.m.ty(t) {
            Type::Struct(s) => !self.m.structs[s].fields.is_empty(),
            _ => true,
        };
        has_data && !self.m.has_resource(t) && !self.has_pointer(t) && !self.lists.contains(&t)
    }
    /// Addresses differ between the forms of a program.
    fn has_pointer(&self, t: TypeId) -> bool {
        match self.m.ty(t) {
            Type::Ptr { .. } => true,
            Type::Struct(s) => {
                let fields = &self.m.structs[s].fields;
                fields.iter().any(|f| self.has_pointer(f.ty))
            }
            Type::Array { elem, .. } => self.has_pointer(elem),
            _ => false,
        }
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
        if self.is_about_lists() {
            return self.listed();
        }
        if self.o.shader && self.o.resources && self.r.chance(25) {
            return match self.r.below(20) {
                0..7 => {
                    let buffer = self.chosen_buffer(false);
                    self.cell(buffer.expect("the parameters have such buffers"));
                }
                7..10 => self.raw(true),
                _ => self.show(),
            };
        }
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
            2 if self.o.shader && self.r.chance(40) => {
                let write = self.r.chance(50);
                self.raw(write);
            }
            2 | 3 if self.o.shader && self.r.chance(40) => self.copy(),
            2..=4 if self.o.pointers && self.r.chance(70) => self.device(),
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
        let (vals, vars, held) = (self.vals.len(), self.vars.len(), self.held.len());
        self.around.push(a);
        self.block(depth + 1);
        if !self.b.ended() {
            end(self);
        }
        self.around.pop();
        self.b.close();
        self.vals.truncate(vals);
        self.vars.truncate(vars);
        self.held.truncate(held);
    }

    fn branch(&mut self, depth: usize) {
        let bool_ = self.m.types.scalar(Scalar::Bool);
        let c = match self.is_about_lists() {
            true => {
                let (i, zero) = (self.late_index(2), self.m.uint(0));
                self.b.val(Op::Eq, 0, &[i, zero], bool_)
            }
            false => self.value(bool_, 2),
        };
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
        let x = match self.is_about_lists() {
            true => {
                let i = self.late_index(5);
                self.b.val(Op::Cast, 0, &[i], int)
            }
            false => {
                let (x, seven) = (self.value(int, 2), self.m.int(7));
                self.b.val(Op::BitAnd, 0, &[x, seven], int)
            }
        };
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
                if g.r.chance(40) {
                    g.go_on();
                }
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
        if depth + 1 < DEPTH && self.r.chance(15) {
            self.repeat(depth + 1);
        }
        // What the last part of a `for` calls ends up here, with all its ways out.
        if depth + 1 < DEPTH && self.r.chance(20) {
            match self.r.below(3) {
                0 => self.branch(depth + 1),
                1 => self.choose(depth + 1),
                _ => self.once(depth + 1),
            }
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

    /// Goes on with the next round of the inner loop under a condition, if the code is in the first part of one.
    ///
    /// Left to chance alone, hardly any `switch` has such a jump, and some targets need another form for it.
    fn go_on(&mut self) {
        let inner = self.around.iter().rfind(|a| a.op == Op::Loop);
        let Some((id, step)) = inner.and_then(|a| Some((a.inst, a.step.clone()?))) else {
            return;
        };
        let bool_ = self.m.types.scalar(Scalar::Bool);
        let c = self.value(bool_, 2);
        let test = self.b.begin(Op::If, 0, &[c], 2, &[]);
        self.b.open(test, 0, &[]);
        let vals = self.vals.len();
        let vs = self.values(&step);
        self.b.jump(Op::Continue, id, &vs);
        self.b.close();
        self.vals.truncate(vals);
        self.b.open(test, 1, &[]);
        self.b.jump(Op::Break, test, &[]);
        self.b.close();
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

    /// A number out of memory that nothing changes, if there is one.
    fn kept_number(&mut self) -> Option<Val> {
        let uint = self.m.types.scalar(Scalar::U32);
        for _ in 0..8 {
            let last = self.reads.len().checked_sub(1)?;
            let from = self.reads[self.r.below(last + 1)];
            if let Some((p, t)) = self.part_of(from, 10)
                && t == uint
            {
                return Some(self.b.val(Op::Load, 0, &[p], uint));
            }
        }
        None
    }

    /// An index out of memory that nothing changes, if there is such a number.
    fn given_index(&mut self, n: u32) -> Val {
        let Some(v) = self.kept_number() else {
            return self.index(n);
        };
        let uint = self.m.types.scalar(Scalar::U32);
        let n = self.m.uint(n);
        self.b.val(Op::Rem, 0, &[v, n], uint)
    }

    /// A 0 that no pass can know, because it takes a look at squares.
    fn hidden_zero(&mut self) -> Option<Val> {
        if self.busy {
            return None;
        }
        self.busy = true;
        let kept = self.kept_number();
        self.busy = false;
        let x = kept?;
        let uint = self.m.types.scalar(Scalar::U32);
        let (two, four) = (self.m.uint(2), self.m.uint(4));
        let square = self.b.val(Op::Mul, 0, &[x, x], uint);
        let rest = self.b.val(Op::Rem, 0, &[square, four], uint);
        Some(self.b.val(Op::Div, 0, &[rest, two], uint))
    }

    /// A way to a part of a variable, and the type of the part.
    fn part(&mut self, stop: usize) -> Option<(Val, TypeId)> {
        if self.vars.is_empty() {
            return None;
        }
        let from = self.vars[self.r.below(self.vars.len())];
        self.part_of(from, stop)
    }
    fn space(&self, p: Val) -> Space {
        let ty = match p.as_value() {
            Some(v) => self.b.ty(v),
            None => {
                let all = self.m.globals.iter();
                let mut all = all.filter(|(_, g)| g.space != Space::Handle);
                let is = |c: ConstId, g| *self.m.consts.get(c) == Const::Global(g);
                let c = p.as_const().expect("the operand is a constant");
                return all.find(|(g, _)| is(c, *g)).unwrap().1.space;
            }
        };
        match self.m.ty(ty) {
            Type::Ptr { space, .. } => space,
            t => unreachable!("{t:?}"),
        }
    }
    fn part_of(&mut self, from: (Val, TypeId), stop: usize) -> Option<(Val, TypeId)> {
        let (mut p, mut t) = from;
        let mut space = self.space(p);
        while !self.r.chance(stop) {
            if let Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } =
                self.m.ty(t)
            {
                let h = self.b.val(Op::Load, 0, &[p], t);
                space = Space::Uniform;
                t = elem;
                let to = self.m.types.ptr(t, space);
                p = self.b.val(Op::ConstPtr, 0, &[h], to);
                continue;
            }
            if let Type::Ptr { to, .. } = self.m.ty(t) {
                p = self.b.val(Op::Load, 0, &[p], t);
                (space, t) = (Space::Device, to);
                continue;
            }
            let (op, data, index, to) = match self.m.ty(t) {
                Type::Array { len: 0, elem, .. } => {
                    if space != Space::Device {
                        break;
                    }
                    // A known index is an error, because there is no element.
                    let Some(i) = self.hidden_zero() else {
                        break;
                    };
                    (Op::ElemPtr, 0, Some(i), elem)
                }
                Type::Struct(s) => {
                    let n = self.m.structs[s].fields.len();
                    if n == 0 {
                        break;
                    }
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
            let ty = self.m.types.ptr(to, space);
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
                let holds = self.o.shader && self.m.has_resource(t);
                args.push(match holds {
                    true => self.chosen(t),
                    false => self.value(t, 2),
                });
                continue;
            }
            let Type::Ptr { to, .. } = self.m.ty(t) else {
                unreachable!()
            };
            // Two arguments must not name the same variable, because the order of copying back is not defined.
            let mut found = None;
            if self.r.chance(40) {
                // An address that this function has got itself.
                let own = self.b.body().params();
                let own: Vec<Val> = own.iter().map(Val::value).collect();
                let fits = |v: &Val| own.contains(v) && !used.contains(v);
                let all: Vec<Val> = self
                    .vars
                    .iter()
                    .filter(|(v, ty)| *ty == to && fits(v))
                    .map(|(v, _)| *v)
                    .collect();
                if !all.is_empty() {
                    let p = all[self.r.below(all.len())];
                    used.push(p);
                    args.push(p);
                    continue;
                }
            }
            for _ in 0..4 {
                let stop = if self.o.part_arguments { 40 } else { 100 };
                if let Some((p, pt)) = self.part(stop)
                    && pt == to
                    && self.space(p) == Space::Local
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
        // What goes over one end of the range goes on at the other end.
        let half = 1u64 << (s.bits().max(1) - 1);
        let ends = [
            half,
            half - 1,
            half + 1,
            half / 2,
            u64::MAX - 1,
            u64::MAX - 100,
        ];
        let n = match self.r.below(5) {
            0 => ends[self.r.below(ends.len())],
            _ => n,
        };
        let bits = if s.is_float() {
            let x = [0.0, 1.0, 0.5, -2.0, 3.25, 1e6, -0.0, 7.0][self.r.below(8)];
            super::eval::float_bits(s, x)
        } else {
            n
        };
        self.m.scalar_const(s, bits)
    }

    /// A field or element of a struct or array that is a value here.
    fn part_of_value(&mut self, t: TypeId, holds: bool) -> Option<Val> {
        let mut found = Vec::new();
        for &(v, ty) in &self.vals {
            match self.m.ty(ty) {
                Type::Struct(s) => {
                    let fields = self.m.structs[s].fields.iter().enumerate();
                    let fit = fields.filter(|(_, f)| f.ty == t);
                    found.extend(fit.map(|(k, _)| (v, Op::Field, k as u32)));
                }
                // Which resource an unknown element is may be impossible to say.
                Type::Array { elem, len, .. } if elem == t && len > 0 && !holds => {
                    found.push((v, Op::Elem, len));
                }
                _ => {}
            }
        }
        if found.is_empty() {
            return None;
        }
        let (v, op, n) = found[self.r.below(found.len())];
        Some(match op {
            Op::Field => self.b.val(op, n, &[v], t),
            _ => {
                let i = self.index(n);
                self.b.val(op, 0, &[v, i], t)
            }
        })
    }

    /// Something that lies several steps inside of a value.
    fn inner_part_of_value(&mut self, t: TypeId) -> Option<Val> {
        for _ in 0..8 {
            let Some(last) = self.vals.len().checked_sub(1) else {
                break;
            };
            let (v, mut ty) = self.vals[self.r.below(last + 1)];
            // The field, or the length of what an index chooses from.
            let mut way: Vec<(Op, u32, TypeId)> = Vec::new();
            while way.is_empty() || ty != t {
                let (op, n, inner) = match self.m.ty(ty) {
                    Type::Struct(s) if !self.m.structs[s].fields.is_empty() => {
                        let k = self.r.below(self.m.structs[s].fields.len());
                        (Op::Field, k as u32, self.m.structs[s].fields[k].ty)
                    }
                    Type::Array { elem, len, .. } if len > 0 => (Op::Elem, len, elem),
                    Type::Matrix { rows, .. } => {
                        let row = self.m.elem_type(ty).expect("a row");
                        (Op::Elem, rows as u32, row)
                    }
                    Type::Vector(s, n) => (Op::Elem, n as u32, self.m.types.scalar(s)),
                    _ => break,
                };
                way.push((op, n, inner));
                ty = inner;
            }
            if ty != t || way.is_empty() {
                continue;
            }
            let mut v = v;
            for (op, n, ty) in way {
                v = match op {
                    Op::Field => self.b.val(op, n, &[v], ty),
                    _ => {
                        let i = self.index(n);
                        self.b.val(op, 0, &[v, i], ty)
                    }
                };
            }
            return Some(v);
        }
        None
    }

    /// Some value of the type.
    pub fn value(&mut self, t: TypeId, depth: usize) -> Val {
        if self.lists.contains(&t) && self.r.chance(85) {
            return self.list_value(t);
        }
        if self.r.chance(35) {
            let fit: Vec<Val> = self.vals.iter().filter(|v| v.1 == t).map(|v| v.0).collect();
            if !fit.is_empty() {
                return fit[self.r.below(fit.len())];
            }
        }
        let holds = self.m.has_resource(t);
        if self.r.chance(15)
            && let Some(v) = self.part_of_value(t, holds)
        {
            self.vals.push((v, t));
            return v;
        }
        if self.o.shader
            && !holds
            && self.r.chance(15)
            && let Some(v) = self.inner_part_of_value(t)
        {
            self.vals.push((v, t));
            return v;
        }
        let some = if self.o.shader { 1 } else { 6 };
        if holds && matches!(self.m.ty(t), Type::Struct(_)) && self.r.chance(some) {
            // The resources in it must not be used, but the data beside them may.
            return Val::constant(self.m.consts.add(Const::Zero(t)));
        }
        if holds && self.r.chance(30) {
            // An element of an array of resources that has been put together here.
            let mut arrays = Vec::new();
            for &(v, ty) in &self.vals {
                if let Type::Array { elem, len, .. } = self.m.ty(ty)
                    && elem == t
                {
                    arrays.push((v, len));
                }
            }
            if !arrays.is_empty() {
                let (v, len) = arrays[self.r.below(arrays.len())];
                let i = self.index(len);
                let v = self.b.val(Op::Elem, 0, &[v, i], t);
                self.vals.push((v, t));
                return v;
            }
        }
        if (holds && (self.fixed || self.r.chance(50)) || self.r.chance(15))
            && let Some(v) = self.given(t)
        {
            self.vals.push((v, t));
            return v;
        }
        if self.r.chance(35) {
            for _ in 0..3 {
                let part = match self.reads.len() {
                    // Only one place may give each kind of resource, or nobody could say which one a variable has.
                    n if n > 0 && !(holds && self.fixed) && self.r.chance(40) => {
                        let from = self.reads[self.r.below(n)];
                        self.part_of(from, 25)
                    }
                    _ => self.part(25),
                };
                if let Some((p, pt)) = part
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
            let c = match self.m.ty(t) {
                // One condition for each element.
                Type::Matrix {
                    rows, cols, major, ..
                } if self.r.chance(50) => {
                    let ty = self.m.types.add(Type::Matrix {
                        scalar: Scalar::Bool,
                        rows,
                        cols,
                        major,
                    });
                    self.value(ty, depth - 1)
                }
                _ => c,
            };
            return self.b.val(Op::Select, 0, &[c, a, b], t);
        }
        if depth > 0 && self.r.chance(12) {
            // Another value with one part changed.
            match self.m.ty(t) {
                Type::Struct(s) if !self.m.structs[s].fields.is_empty() => {
                    let k = self.r.below(self.m.structs[s].fields.len());
                    let part = self.m.structs[s].fields[k].ty;
                    let (v, x) = (self.value(t, depth - 1), self.value(part, depth - 1));
                    return self.b.val(Op::WithField, k as u32, &[v, x], t);
                }
                Type::Array { elem, len, .. } if len > 0 => {
                    let (v, x) = (self.value(t, depth - 1), self.value(elem, depth - 1));
                    let k = match holds && self.r.chance(80) {
                        true => {
                            let k = self.r.below(len as usize) as u32;
                            self.m.uint(k)
                        }
                        false => self.index(len),
                    };
                    return self.b.val(Op::WithElem, 0, &[v, k, x], t);
                }
                _ => {}
            }
        }
        match self.m.ty(t) {
            Type::Struct(s) => {
                let tys: Vec<TypeId> = self.m.structs[s].fields.iter().map(|f| f.ty).collect();
                let parts: Vec<Val> = tys
                    .iter()
                    .map(|&t| self.value(t, depth.saturating_sub(1)))
                    .collect();
                let v = self.b.val(Op::Make, 0, &parts, t);
                if !tys.is_empty() && self.r.chance(30) {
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
            Type::Matrix { .. } if depth > 0 && self.r.chance(50) => self.matrix(t, depth),
            Type::Matrix { rows, .. } => {
                let row = self.m.elem_type(t).expect("a row");
                let parts: Vec<Val> = (0..rows)
                    .map(|_| self.value(row, depth.saturating_sub(1)))
                    .collect();
                self.b.val(Op::Make, 0, &parts, t)
            }
            Type::ByteBuffer { .. } | Type::StructuredBuffer { .. } => {
                self.given(t).expect("a parameter has this type")
            }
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
                    // What lies outside of a buffer leaves the results of a shader open, and so does a place between two numbers.
                    let at = match self.o.shader && self.r.chance(98) {
                        true => self.index(8),
                        false => self.value(t, depth - 1),
                    };
                    let at = match self.o.shader {
                        true => {
                            let four = self.m.uint(4);
                            self.b.val(Op::Mul, 0, &[at, four], t)
                        }
                        false => at,
                    };
                    return self.b.val(Op::ByteLoad, 0, &[from, at], t);
                }
                self.arithmetic(s, t, depth)
            }
            Type::Ptr { to, .. } => {
                let is_node = matches!(self.m.ty(to), Type::Struct(s) if !self.m.structs[s].fields.is_empty());
                if !is_node {
                    let node = self
                        .pool
                        .iter()
                        .copied()
                        .find(|&p| p != t && matches!(self.m.ty(p), Type::Ptr { .. }))
                        .expect("nodes have pointers");
                    let p = self.value(node, 0);
                    return self.b.val(Op::PtrCast, 0, &[p], t);
                }
                let mut all = self.m.globals.iter();
                let g = all
                    .find(|(_, g)| self.names.get(g.name) == "node")
                    .unwrap()
                    .0;
                drop(all);
                let at = self.m.global_addr(g);
                let p = self.b.val(Op::Load, 0, &[at], t);
                match self.r.chance(20) {
                    true => {
                        let k = self.m.uint(1);
                        self.b.val(Op::PtrOffset, 0, &[p, k], t)
                    }
                    false => p,
                }
            }
            t => unreachable!("{t:?}"),
        }
    }

    /// A matrix from an instruction on matrices.
    fn matrix(&mut self, t: TypeId, depth: usize) -> Val {
        let Type::Matrix {
            scalar,
            rows,
            cols,
            major,
        } = self.m.ty(t)
        else {
            unreachable!()
        };
        let like = |g: &mut Self, scalar, rows, cols, major| {
            g.m.types.add(Type::Matrix {
                scalar,
                rows,
                cols,
                major,
            })
        };
        if scalar == Scalar::Bool {
            let numbers = like(self, Scalar::I32, rows, cols, major);
            let x = self.value(numbers, depth - 1);
            let y = self.value(numbers, depth - 1);
            return self.b.val(Op::Lt, 0, &[x, y], t);
        }
        match self.r.below(6) {
            0 => {
                let turned = like(self, scalar, cols, rows, Major::Row);
                let x = self.value(turned, 0);
                self.b.val(Op::Transpose, 0, &[x], t)
            }
            1 => {
                let other = match major {
                    Major::Row => Major::Column,
                    Major::Column => Major::Row,
                };
                let other = like(self, scalar, rows, cols, other);
                let x = self.value(other, 0);
                self.b.val(Op::Cast, 0, &[x], t)
            }
            2 => {
                let k = 1 + self.r.below(3) as u8;
                let left = like(self, scalar, rows, k, Major::Row);
                let right = like(self, scalar, k, cols, Major::Row);
                let x = self.value(left, 0);
                let y = self.value(right, 0);
                self.b.val(Op::MatMul, 0, &[x, y], t)
            }
            3 => {
                let one = self.m.types.scalar(scalar);
                let x = self.value(one, depth - 1);
                self.b.val(Op::Splat, 0, &[x], t)
            }
            n => {
                let op = [Op::Add, Op::Mul][n - 4];
                let x = self.value(t, depth - 1);
                let y = self.value(t, depth - 1);
                self.b.val(op, 0, &[x, y], t)
            }
        }
    }

    /// A scalar taken out of something larger, or converted.
    fn taken(&mut self, t: TypeId, s: Scalar, depth: usize) -> Val {
        if self.o.shader && self.r.chance(40) {
            // An element of a value, which targets can only do in memory when the index is not constant.
            let from = self.vals.iter().copied().filter(
                |v| matches!(self.m.ty(v.1), Type::Array { elem, len, .. } if elem == t && len > 0),
            );
            let from: Vec<_> = from.collect();
            if !from.is_empty() {
                let (v, ty) = from[self.r.below(from.len())];
                let Type::Array { len, .. } = self.m.ty(ty) else {
                    unreachable!()
                };
                let i = self.index(len);
                return self.b.val(Op::Elem, 0, &[v, i], t);
            }
        }
        let from: Vec<(Val, TypeId)> = self
            .vals
            .iter()
            .copied()
            .filter(|v| matches!(self.m.ty(v.1), Type::Vector(k, _) if k == s))
            .collect();
        if from.is_empty() || self.r.chance(40) {
            let all: Vec<TypeId> = self
                .pool
                .iter()
                .copied()
                .filter(|t| matches!(self.m.ty(*t), Type::Scalar(_)))
                .collect();
            let other = all[self.r.below(all.len())];
            let x = self.value(other, depth - 1);
            let from = self.m.ty(other).scalar().expect("a number");
            let same = s.bits() == from.bits() && s != Scalar::Bool && from != Scalar::Bool;
            if same && self.r.chance(30) {
                return self.b.val(Op::BitCast, 0, &[x], t);
            }
            // A number that an integer cannot hold leaves the results of a shader open.
            let is_whole = !s.is_float() && s != Scalar::Bool;
            let x = match from.is_float() && is_whole && self.o.shader && self.r.chance(98) {
                true => {
                    let first = if s.is_signed() { -100.0 } else { 0.0 };
                    let limits = [first, 100.0]
                        .map(|x| self.m.scalar_const(from, super::eval::float_bits(from, x)));
                    self.b.val(Op::Clamp, 0, &[x, limits[0], limits[1]], other)
                }
                false => x,
            };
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

    /// A row of a matrix, a product with one, or an answer about all its elements.
    fn part_of_matrix(&mut self, s: Scalar, n: u8) -> Val {
        let other = 1 + self.r.below(3) as u8;
        let major = [Major::Row, Major::Column][self.r.below(2)];
        let of = |g: &mut Self, scalar, rows, cols| {
            g.m.types.add(Type::Matrix {
                scalar,
                rows,
                cols,
                major,
            })
        };
        let t = self.m.types.vector(s, n as u32);
        if s == Scalar::Bool {
            let of = match n {
                1 => of(self, s, other, 3),
                _ => t,
            };
            let x = self.value(of, 1);
            return match n {
                1 => self.b.val([Op::Any, Op::All][self.r.below(2)], 0, &[x], t),
                _ => x,
            };
        }
        let v = self.m.types.vector(s, other as u32);
        // A product needs a vector on the other side, and a single number is none.
        let products = other > 1 && n > 1;
        match self.r.below(3) {
            0 if products => {
                let of = of(self, s, n, other);
                let (m, v) = (self.value(of, 1), self.value(v, 1));
                self.b.val(Op::MatMul, 0, &[m, v], t)
            }
            1 if products => {
                let of = of(self, s, other, n);
                let (v, m) = (self.value(v, 1), self.value(of, 1));
                self.b.val(Op::MatMul, 0, &[v, m], t)
            }
            _ => {
                let of = of(self, s, other, n);
                let m = self.value(of, 1);
                let i = self.index(other as u32);
                self.b.val(Op::Elem, 0, &[m, i], t)
            }
        }
    }

    fn arithmetic(&mut self, s: Scalar, t: TypeId, depth: usize) -> Val {
        if self.o.shader && self.r.chance(8) {
            let n = self.m.ty(t).width().expect("a number or a vector");
            return self.part_of_matrix(s, n as u8);
        }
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
            let width = self.m.ty(t).width().expect("a number or a vector");
            let other = self.m.types.vector(other, width);
            let op = [Op::Lt, Op::Le, Op::Gt, Op::Ge, Op::Eq, Op::Ne][self.r.below(6)];
            let x = self.value(other, depth - 1);
            let y = self.value(other, depth - 1);
            return self.b.val(op, 0, &[x, y], t);
        }
        if s.is_signed() && !s.is_float() && depth > 1 && self.r.chance(15) {
            return self.undone(s, t, depth);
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
                Op::Round,
                Op::Ceil,
                Op::Trunc,
                Op::Sign,
                Op::Saturate,
                Op::Mad,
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
                Op::Abs,
                Op::Mad,
                Op::CountBits,
                Op::ReverseBits,
                Op::FirstBitLow,
                Op::FirstBitHigh,
            ]
        };
        let op = match ops[self.r.below(ops.len())] {
            Op::Abs if !s.is_signed() && !s.is_float() => Op::BitNot,
            Op::Div if s.is_float() && self.o.exact => Op::Mul,
            op => op,
        };
        let n = match op {
            Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Rem | Op::Min | Op::Max => 2,
            Op::BitAnd | Op::BitOr | Op::BitXor | Op::Shl | Op::Shr => 2,
            Op::Clamp | Op::Mad => 3,
            _ => 1,
        };
        let mut args: Vec<Val> = (0..n).map(|_| self.value(t, depth - 1)).collect();
        // Limits in the wrong order leave the results of a shader open.
        if op == Op::Clamp && self.o.shader && self.r.chance(98) {
            let limits = [Op::Min, Op::Max].map(|op| self.b.val(op, 0, &args[1..], t));
            args[1..].copy_from_slice(&limits);
        }
        if op == Op::Mad && s.is_float() && self.o.exact {
            // Such a product has no more digits than its first factor.
            let x = [1.0, 0.5, -2.0, 4.0][self.r.below(4)];
            let x = self.m.scalar_const(s, super::eval::float_bits(s, x));
            args[1] = match self.m.ty(t) {
                Type::Scalar(_) => x,
                _ => self.b.val(Op::Splat, 0, &[x], t),
            };
        }
        self.b.val(op, 0, &args, t)
    }

    /// Asks a sum, a difference or a product of integers about one of its operands. An integer that has gone over the end of its range has another answer than the exact number.
    fn undone(&mut self, s: Scalar, t: TypeId, depth: usize) -> Val {
        let x = self.value(t, depth - 1);
        let y = self.value(t, depth - 1);
        let done = [Op::Add, Op::Sub, Op::Mul][self.r.below(3)];
        let z = self.b.val(done, 0, &[x, y], t);
        let other = [x, y][self.r.below(2)];
        let width = self.m.ty(t).width().expect("a number or a vector");
        match self.r.below(4) {
            0 => self.b.val(Op::Sub, 0, &[z, other], t),
            1 => {
                // A divisor that is not zero, and not -1 either.
                let two = self.m.scalar_const(s, 2);
                let two = match self.m.ty(t) {
                    Type::Scalar(_) => two,
                    _ => self.b.val(Op::Splat, 0, &[two], t),
                };
                let by = match self.r.below(2) {
                    0 => two,
                    _ => {
                        let half = self.b.val(Op::Shr, 0, &[other, two], t);
                        let half = self.b.val(Op::Abs, 0, &[half], t);
                        self.b.val(Op::Max, 0, &[half, two], t)
                    }
                };
                self.b.val(Op::Div, 0, &[z, by], t)
            }
            _ => {
                let is = self.m.types.vector(Scalar::Bool, width);
                let op = [Op::Lt, Op::Le, Op::Gt, Op::Ge][self.r.below(4)];
                let is = self.b.val(op, 0, &[z, other], is);
                self.b.val(Op::Cast, 0, &[is], t)
            }
        }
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
