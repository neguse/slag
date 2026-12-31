//! Checks what [`crate::target`] promises to emitters.

use crate::body::*;
use crate::module::*;
use crate::op::{Op, Sample};
use crate::setup::Divided;
use crate::target::{Jumps, Lang, Platform};
use crate::types::*;
use slag_base::{List, Name, Names, Set, Table, Text, text};

/// Says what an emitter for the platform could not rely on, or nothing.
pub fn verify_target(m: &Module<Target>, platform: &Platform, names: &Names) -> List<Text> {
    let mut problems = crate::verify(m, names);
    if !problems.is_empty() {
        return problems;
    }
    let mut is_entry: Table<FuncId, bool> = m.funcs.ids().map(|_| false).collect();
    let mut is_of_rays = is_entry.clone();
    for (_, e) in m.entries.iter() {
        for f in [Some(e.func), e.setup.patch].into_iter().flatten() {
            is_entry[f] = true;
            is_of_rays[f] = e.stage.is_of_rays();
        }
    }
    let mut c = Checker {
        // Asking for the type of an operand may add types, so the tables are a copy.
        m: m.clone(),
        platform,
        names,
        is_entry,
        is_of_rays,
        place: Text::new(),
        problems: List::new(),
    };
    for (_, e) in m.entries.iter() {
        c.place = text!("entry point {}", names.get(e.name));
        let has_models = platform.lang.is_d3d() && e.stage == Stage::Compute;
        c.check(e.setup.fours != Divided::ByModel || has_models, || {
            text!("no shader model decides which threads form a quad")
        });
    }
    let taken = m.taken();
    c.types();
    c.globals(&taken);
    c.calls();
    for id in m.funcs.ids() {
        let f = &m.funcs[id];
        c.place = text!("function {}", names.get(f.name));
        c.signature(f, c.is_entry[id]);
        c.held(f, &taken);
        if c.is_of_rays[id] {
            c.exchanged(f);
        } else if c.is_entry[id] {
            c.varyings(f);
        }
        c.body(&f.body);
    }
    problems.append(&mut c.problems);
    problems
}

/// A jump whose form a structured language cannot express.
///
/// What ends the shader is a jump, too.
pub fn unstructured_jump<P: Phase>(b: &Body<P>, jumps: Jumps) -> Option<InstId> {
    /// What is around a region.
    #[derive(Clone, Copy, Default)]
    struct Around {
        owner: Option<InstId>,
        /// The innermost loop or switch.
        breakable: Option<InstId>,
        repeated: Option<InstId>,
        /// The region is in the second region of the innermost loop.
        step: bool,
        /// It is in the second region of some loop.
        within_step: bool,
        /// Nothing leads there, so no emitter writes it.
        is_left_out: bool,
    }
    let repeated = b.repeated();
    let mut open = List::from([(b.root, Around::default())]);
    while let Some((r, around)) = open.pop() {
        for &id in b.insts_of(r) {
            let i = &b.insts[id];
            let to = Some(InstId(i.data));
            let step = around.step;
            let ok = match i.op {
                Op::Break if matches!(b.insts[InstId(i.data)].op, Op::Block | Op::If) => {
                    to == around.owner
                }
                Op::Break => {
                    to == around.breakable && !(step && around.breakable == around.repeated)
                }
                Op::Continue => {
                    let is_near = jumps.skips_switch || around.breakable == around.repeated;
                    to == around.repeated && is_near && !step
                }
                // Nothing reaches it, so an emitter can let it lead anywhere.
                Op::Unreachable => true,
                op if op.is_end() => {
                    jumps.step_can_end || !around.within_step || around.is_left_out
                }
                Op::Return => !around.within_step,
                Op::Fallthrough => false,
                _ => true,
            };
            if !ok {
                return Some(id);
            }
            for (k, r) in i.regions.iter().enumerate() {
                let mut inner = around;
                inner.owner = Some(id);
                if matches!(i.op, Op::Loop | Op::Switch) {
                    inner.breakable = Some(id);
                }
                if i.op == Op::Loop {
                    inner.repeated = Some(id);
                    inner.step = k == 1;
                    inner.within_step |= k == 1;
                    inner.is_left_out |= k == 1 && !repeated.contains(&id);
                }
                open.push((r, inner));
            }
        }
    }
    None
}

struct Checker<'a> {
    m: Module<Target>,
    platform: &'a Platform,
    names: &'a Names,
    is_entry: Table<FuncId, bool>,
    /// Entry points that a ray runs, or that start rays.
    is_of_rays: Table<FuncId, bool>,
    place: Text,
    problems: List<Text>,
}

/// Whether the host or a buffer decides how the bytes behind such a pointer are placed.
fn is_memory(space: Space) -> bool {
    matches!(
        space,
        Space::Uniform | Space::Storage | Space::Push | Space::Device
    )
}

impl Checker<'_> {
    /// Whether something in a value of the type is bound by the host. A ray query is not, although it cannot be a value either.
    fn is_bound(&self, t: TypeId) -> bool {
        contains(&self.m.types, &self.m.structs, t, Type::is_resource)
    }
    fn check(&mut self, ok: bool, what: impl FnOnce() -> Text) {
        if !ok {
            self.problems.push(text!("{}: {}", self.place, what()));
        }
    }
    fn name(&self, n: Name) -> &str {
        self.names.get(n)
    }
    /// Checks all types of the table, which therefore contains only types that something uses.
    fn types(&mut self) {
        let all: List<Type> = self.m.types.iter().map(|(_, t)| t).collect();
        for t in all {
            self.place = text!("type {t:?}");
            match t {
                Type::Scalar(s) | Type::Vector(s, _) => {
                    let ok = self.platform.has_scalar(s);
                    self.check(ok, || text!("the target has no such scalar"));
                }
                Type::Matrix {
                    scalar, rows, cols, ..
                } => {
                    let ok = self.platform.has_matrix(scalar, rows, cols);
                    self.check(ok, || text!("the target has no such matrix"));
                }
                Type::CoopVec { .. } => {
                    let ok = self.platform.has_coop_vec();
                    self.check(ok, || text!("the target has no cooperative vectors"));
                }
                Type::CoopMat { .. } => {
                    let ok = self.platform.has_coop_mat();
                    self.check(ok, || text!("the target has no cooperative matrices"));
                }
                Type::TensorLayout { .. } | Type::TensorView { .. } => {
                    let ok = self.platform.has_tensors();
                    self.check(ok, || text!("the target has no tensors"));
                }
                Type::StructuredBuffer { elem, rules, .. }
                | Type::ConstantBuffer { elem, rules }
                | Type::ParameterBlock { elem, rules } => {
                    self.check(rules != Rules::Target, || {
                        text!("it does not say which rules place its content")
                    });
                    self.memory(elem);
                }
                Type::Ptr { to, space } if is_memory(space) => self.memory(to),
                _ => {}
            }
        }
        for id in self.m.structs.ids() {
            let s = self.m.structs[id].clone();
            self.place = text!("struct {}", self.name(s.name));
            // The target knows what is in its own types, whatever the program says about them.
            let is_outside = s.outside.as_ref().is_some_and(|o| o.name.is_some());
            let ok = is_outside || !s.fields.is_empty();
            self.check(ok, || text!("it has no fields"));
            for f in &s.fields {
                let ok = !self.m.has_resource(f.ty);
                self.check(ok, || text!("it contains a resource"));
            }
        }
    }
    /// Checks a type that describes bytes.
    fn memory(&mut self, t: TypeId) {
        match self.m.ty(t) {
            Type::Scalar(Scalar::Bool) | Type::Vector(Scalar::Bool, _) => {
                self.check(false, || text!("memory contains a bool"));
            }
            Type::Matrix { .. } => {
                let ok = self.platform.lang == Lang::Wgsl;
                self.check(ok, || text!("memory contains a matrix"));
            }
            Type::CoopVec { .. } => {
                self.check(false, || text!("memory contains a cooperative vector"));
            }
            t if t.is_coop_matrix_or_tensor() => {
                self.check(false, || {
                    text!("memory contains a cooperative matrix or a tensor")
                });
            }
            Type::Array { elem, stride, .. }
            | Type::LateArray { elem, stride, .. }
            | Type::RuntimeArray { elem, stride } => {
                self.check(stride > 0, || text!("an array in memory has no stride"));
                self.memory(elem);
            }
            Type::Struct(s) => {
                let s = self.m.structs[s].clone();
                let ok = s.memory.is_some() && s.fields.iter().all(|f| f.offset.is_some());
                self.check(ok, || text!("a struct in memory has no offsets"));
                for f in &s.fields {
                    self.memory(f.ty);
                }
            }
            _ => {}
        }
    }
    fn globals(&mut self, taken: &Set<GlobalId>) {
        let varyings = self.platform.lang.has_global_varyings();
        for id in self.m.globals.ids() {
            let g = self.m.globals[id].clone();
            self.place = text!("global {}", self.name(g.name));
            match g.kind {
                GlobalKind::Param => {
                    let is_placed = g.bindings.is_empty() == taken.contains(&id);
                    self.check(is_placed, || {
                        text!("it has no binding, or it is a parameter with one")
                    });
                    let way: List<Binding> = g
                        .bindings
                        .iter()
                        .copied()
                        .filter(|b| b.class == BindClass::MetalBuffer)
                        .collect();
                    let in_block = way.len() > 1;
                    let mut ty = self.array_element(g.ty);
                    if in_block {
                        // Emitters look for the steps by their sets.
                        let ok = way.iter().enumerate().all(|(k, b)| b.set == k as u32);
                        self.check(ok, || text!("the way into its argument buffer has a gap"));
                        let mut all = self.m.ty(g.ty);
                        while let Type::Array { elem, stride, .. }
                        | Type::LateArray { elem, stride, .. }
                        | Type::RuntimeArray { elem, stride } = all
                        {
                            self.check(stride > 0, || {
                                text!("an array in an argument buffer has no stride")
                            });
                            all = self.m.ty(elem);
                        }
                        ty = all;
                    }
                    let ok = ty.is_resource() && g.space == Space::Handle;
                    self.check(ok, || {
                        text!("it is neither a resource nor an array of resources")
                    });
                    let is_push = |b: &Binding| b.class == BindClass::PushConstant;
                    if self.platform.lang == Lang::Wgsl
                        && g.bindings.iter().any(is_push)
                        && let Type::ConstantBuffer { elem, .. } = ty
                    {
                        let is_array = |t: Type| matches!(t, Type::Array { .. });
                        let ok = !crate::contains(&self.m.types, &self.m.structs, elem, is_array);
                        self.check(ok, || text!("push constants contain an array"));
                    }
                }
                GlobalKind::Heap => {
                    let elem = match self.m.ty(g.ty) {
                        Type::RuntimeArray { elem, .. } => self.m.ty(elem),
                        t => t,
                    };
                    let ok = elem.is_resource() && g.space == Space::Handle;
                    self.check(ok, || text!("it is not an array of descriptors"));
                    let lang = self.platform.lang;
                    let ok = match g.bindings.is_empty() {
                        true => lang.has_heaps(),
                        false => !lang.is_d3d(),
                    };
                    self.check(ok, || {
                        text!("the language has no such array of descriptors")
                    });
                }
                GlobalKind::Input | GlobalKind::Output => {
                    self.check(varyings, || {
                        text!("varyings of this target are parameters and results")
                    });
                    self.check(g.io.is_some(), || text!("a varying has no semantic"));
                    let mut ty = self.m.ty(g.ty);
                    while let Type::Array { elem, .. } = ty {
                        ty = self.m.ty(elem);
                    }
                    self.check(ty.width().is_some(), || {
                        text!("a varying is not made of scalars and vectors")
                    });
                }
                _ => {
                    let ok = !self.is_bound(g.ty);
                    self.check(ok, || text!("a variable contains a resource"));
                }
            }
        }
    }
    fn array_element(&self, t: TypeId) -> Type {
        match self.m.ty(t) {
            Type::Array { elem, .. }
            | Type::LateArray { elem, .. }
            | Type::RuntimeArray { elem, .. } => self.m.ty(elem),
            t => t,
        }
    }
    /// Checks that each function is reached from an entry point and none from itself.
    fn calls(&mut self) {
        self.place = text!("calls");
        let callees: Table<FuncId, List<FuncId>> = self
            .m
            .funcs
            .iter()
            .map(|(_, f)| {
                let insts = f.body.order.as_slice().iter();
                insts
                    .map(|i| &f.body.insts[*i])
                    .filter(|i| i.op.names_function())
                    .map(|i| FuncId(i.data))
                    .collect()
            })
            .collect();
        // Functions leave in an order in which callers come first. What is left over is in a circle.
        let mut callers: Table<FuncId, usize> = Table::new();
        callers.resize(self.m.funcs.len(), 0);
        for (_, c) in callees.iter() {
            for &f in c {
                callers[f] += 1;
            }
        }
        let mut unused = false;
        let mut called = false;
        let mut open = List::new();
        for f in self.m.funcs.ids() {
            if callers[f] == 0 {
                unused |= !self.is_entry[f] && !self.m.funcs[f].inline.is_exported();
                open.push(f);
            } else {
                called |= self.is_entry[f];
            }
        }
        let mut seen = 0;
        while let Some(f) = open.pop() {
            seen += 1;
            for &g in &callees[f] {
                callers[g] -= 1;
                if callers[g] == 0 {
                    open.push(g);
                }
            }
        }
        let circle = seen < self.m.funcs.len();
        self.check(!unused, || text!("no entry point reaches some function"));
        self.check(!called, || {
            text!("the function of an entry point is called")
        });
        self.check(!circle, || text!("some function calls itself"));
        let ordered = callees.iter().all(|(f, c)| c.iter().all(|g| *g < f));
        self.check(circle || ordered, || {
            text!("a function comes before one that it calls")
        });
    }
    /// Checks that a function names no resource that comes in through a parameter of another one.
    fn held(&mut self, f: &Func<Target>, taken: &Set<GlobalId>) {
        let own: Set<GlobalId> = f.params.iter().filter_map(|p| p.holds).collect();
        let consts = f.body.insts.iter().flat_map(|(id, _)| f.body.args(id));
        let mut named = consts.filter_map(|a| match self.m.consts.get(a.as_const()?) {
            Const::Global(g) => Some(*g),
            _ => None,
        });
        let is_foreign = named.any(|g| taken.contains(&g) && !own.contains(&g));
        self.check(!is_foreign, || {
            text!("it names a resource that only another function takes")
        });
    }
    fn signature(&mut self, f: &Func<Target>, entry: bool) {
        let params: List<TypeId> = f
            .body
            .params()
            .iter()
            .map(|v| f.body.values[v])
            .chain([f.result])
            .collect();
        for (k, &p) in params.iter().enumerate() {
            let ok = match self.m.ty(p) {
                _ if let Some(g) = f.params.get(k).and_then(|p| p.holds) => {
                    f.inline.is_exported() && self.m.globals[g].ty == p
                }
                Type::Ptr { to, .. } => !self.is_bound(to),
                _ => !self.m.has_resource(p),
            };
            self.check(ok, || text!("a resource is passed to it or returned"));
        }
        if entry && self.platform.lang.has_global_varyings() {
            let void = matches!(self.m.ty(f.result), Type::Void);
            self.check(f.params.is_empty() && void, || {
                text!("an entry point has parameters or a result")
            });
        }
    }
    /// What an entry point gets from the stage before and gives to the stage after.
    fn varyings(&mut self, f: &Func<Target>) {
        for (p, v) in f.params.iter().zip(f.body.params().iter()) {
            self.varying(f.body.values[v], p.io);
        }
        if !matches!(self.m.ty(f.result), Type::Void) {
            self.varying(f.result, f.result_io);
        }
    }
    /// What a shader exchanges with those that a ray runs. Direct3D wants structs.
    fn exchanged(&mut self, f: &Func<Target>) {
        let structs = f.body.params().iter().all(|v| {
            let t = match self.m.ty(f.body.values[v]) {
                Type::Ptr { to, .. } => self.m.ty(to),
                t => t,
            };
            matches!(t, Type::Struct(_))
        });
        let void = matches!(self.m.ty(f.result), Type::Void);
        self.check(structs && void, || {
            text!("a payload or the attributes of a hit are not a struct")
        });
    }
    /// Whether a type is a struct of varyings.
    fn is_group(&self, t: TypeId) -> bool {
        let Type::Struct(s) = self.m.ty(t) else {
            return false;
        };
        let fields = &self.m.structs[s].fields;
        fields
            .iter()
            .all(|f| f.io.is_some() && !matches!(self.m.ty(f.ty), Type::Struct(_)))
    }
    /// A parameter or the result of an entry point.
    fn varying(&mut self, t: TypeId, io: Option<Io>) {
        let ok = match self.m.ty(t) {
            Type::Struct(_) => {
                let payload = io.is_some_and(|io| io.system == Some(System::MeshPayload));
                payload || io.is_none() && self.is_group(t)
            }
            Type::Ptr { space, .. } => space == Space::Payload,
            // They say themselves what they are, or their elements do.
            Type::Outlet { .. } | Type::Node { .. } => true,
            Type::Array { elem, .. } if io.is_none() => self.is_group(elem),
            _ => io.is_some(),
        };
        self.check(ok, || {
            text!("a parameter or the result is neither a varying nor a struct of varyings")
        });
    }
    fn body(&mut self, b: &Body<Target>) {
        if let Some(i) = unstructured_jump(b, self.platform.jumps()) {
            self.check(false, || text!("the form of jump ^{} is not allowed", i.0));
        }
        let defs = b.definitions();
        for (id, i) in b.insts.iter() {
            let args: List<TypeId> = b.args(id).iter().map(|&v| self.m.val_type(b, v)).collect();
            let results: List<TypeId> = i.results.iter().map(|v| b.values[v]).collect();
            // Where the address of a resource may come from: a global, or an element of one.
            let bound = |c: &Self, mut v: Val| {
                let element = |v: Val| {
                    let d = v.as_value().and_then(|v| defs[v])?;
                    (b.insts[d].op == Op::ElemPtr).then(|| b.args(d)[0])
                };
                while let Some(array) = element(v) {
                    v = array;
                }
                let c = v.as_const::<ConstId>().map(|k| c.m.consts.get(k));
                matches!(c, Some(Const::Global(_)))
            };
            if matches!(i.op, Op::TexSample | Op::TexGather)
                && let Some(Type::Sampler { compare }) = args.get(1).map(|&t| self.m.ty(t))
            {
                let has_one_type = matches!(self.platform.lang, Lang::Spirv | Lang::Metal);
                let ok = has_one_type || compare == Sample::from_bits(i.data).compare;
                self.check(ok, || text!("^{} has a sampler of the other kind", id.0));
            }
            for v in i.results.iter() {
                let t = b.values[v];
                let ok = match self.m.ty(t) {
                    // A query is a variable of its own kind and never a value.
                    Type::Ptr {
                        space: Space::Local,
                        to,
                    } => !self.is_bound(to),
                    Type::Ptr {
                        space: Space::Handle,
                        ..
                    } => i.op == Op::ElemPtr,
                    // SPIR-V takes textures out of what it has loaded with a sampler.
                    ty if ty.is_resource() && i.op == Op::TexPart => {
                        self.platform.lang == Lang::Spirv && matches!(ty, Type::Texture(_))
                    }
                    ty if ty.is_resource() && i.op == Op::ResourceAt => {
                        self.platform.lang.has_resource_at(ty)
                    }
                    // The program itself says what is there, and the target takes its word.
                    ty if ty.is_resource() && i.op.is_foreign() => true,
                    // Code in the text of the target can name a whole array of resources.
                    Type::Array { elem, .. } | Type::RuntimeArray { elem, .. }
                        if i.op == Op::Load && self.m.ty(elem).is_resource() =>
                    {
                        self.platform.lang.is_text() && bound(self, b.args(id)[0])
                    }
                    ty if ty.is_resource() => i.op == Op::Load && bound(self, b.args(id)[0]),
                    _ => !self.m.has_resource(t),
                };
                self.check(ok, || text!("%{} is a resource in a wrong place", v.0));
            }
            let whole = i.op.takes_whole_matrix() || self.platform.lang.is_d3d();
            let mut types = args.iter().chain(results.iter());
            let matrix = types.any(|&t| matches!(self.m.ty(t), Type::Matrix { .. }));
            self.check(whole || !matrix, || {
                text!("{} works on the elements of a matrix", i.op.name())
            });
            let mut types = args.iter().chain(results.iter());
            let coop = types.any(|&t| matches!(self.m.ty(t), Type::CoopVec { .. }));
            let whole = i.op.takes_whole_matrix() || self.platform.computes_coop_vec(i.op);
            self.check(whole || !coop, || {
                text!(
                    "{} works on the elements of a cooperative vector",
                    i.op.name()
                )
            });
            let mut types = args.iter().chain(results.iter());
            let coop = types.any(|&t| matches!(self.m.ty(t), Type::CoopMat { .. }));
            let first = args.first().map(|&t| self.m.ty(t));
            let whole = self.platform.takes_coop_mat(i.op, first);
            self.check(whole || !coop, || {
                text!("the target has no {} of cooperative matrices", i.op.name())
            });
            match i.op {
                Op::ByteLoad | Op::ByteStore => {
                    let moved = self
                        .m
                        .ty(args.get(2).copied().unwrap_or_else(|| results[0]));
                    let ok = moved.width().is_some() && moved.scalar() != Some(Scalar::Bool)
                        || matches!(moved, Type::Ptr { .. })
                        || matches!(moved, Type::CoopVec { .. })
                            && self.platform.lang == Lang::Hlsl;
                    self.check(ok, || {
                        text!("{} moves more than one number or vector", i.op.name())
                    });
                }
                Op::Select => {
                    let large = matches!(
                        self.m.ty(args[1]),
                        Type::Array { .. }
                            | Type::LateArray { .. }
                            | Type::Struct(_)
                            | Type::Matrix { .. }
                    );
                    self.check(!large, || text!("select chooses between large values"));
                }
                Op::Load | Op::Store => {
                    if let Type::Ptr { to, space } = self.m.ty(args[0])
                        && is_memory(space)
                    {
                        let to = self.m.ty(to);
                        let ok = to.width().is_some() || matches!(to, Type::Ptr { .. });
                        self.check(ok, || {
                            text!("{} moves more than one scalar or vector", i.op.name())
                        });
                    }
                }
                Op::Call => {
                    for (&a, &t) in b.args(id).iter().zip(&args) {
                        let Type::Ptr { space, .. } = self.m.ty(t) else {
                            continue;
                        };
                        let def = a.as_value().map(|v| defs[v]);
                        let whole = def.is_some_and(|d| d.is_none_or(|d| b.insts[d].op == Op::Var));
                        self.check(whole || space == Space::Device, || {
                            text!("a part of a variable is passed to a function")
                        });
                    }
                }
                Op::Elem | Op::WithElem => {
                    let spirv = self.platform.lang == Lang::Spirv;
                    let vector = matches!(self.m.ty(args[0]), Type::Vector(..));
                    let fixed = b.args(id)[1].as_value().is_none();
                    let ok = fixed || vector || !(spirv || self.platform.lang == Lang::Wgsl);
                    self.check(ok, || text!("{} has a variable index", i.op.name()));
                }
                Op::Shown => {
                    let ok = matches!(self.platform.lang, Lang::Spirv | Lang::Dxil);
                    self.check(ok, || text!("the target describes no variables"));
                }
                Op::Tell => {
                    let first = b.args(id)[0].as_value().and_then(|v| defs[v]);
                    let ok = first.is_some_and(|d| b.insts[d].op == Op::Shown);
                    self.check(ok, || text!("tell names no variable"));
                }
                Op::SystemValue => {
                    self.check(false, || text!("a system value is not a varying"));
                }
                Op::BufStride => {
                    self.check(false, || text!("a stride is not a constant"));
                }
                _ => {}
            }
        }
    }
}
