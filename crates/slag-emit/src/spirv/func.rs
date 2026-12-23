//! Function bodies: values, pointers and control flow.

use super::emit::{Emitter, Slot};
use super::names::{
    capability, decoration, function_control, loop_control, memory_access, op, selection_control,
    storage_class,
};
use super::types::vector;
use slag_base::*;
use slag_ir::*;

/// Regions inside regions deeper than this are refused, because each level needs a stack frame.
const MAX_DEPTH: u32 = 200;

/// A place in memory, or a part of one that has no pointer yet.
#[derive(Clone, PartialEq, Debug)]
pub struct Place {
    pub base: u32,
    pub class: u32,
    /// What is stored there.
    pub to: TypeId,
    /// The indices from the base to the place.
    pub path: List<u32>,
    /// The host may give a different resource to each thread.
    pub nonuniform: bool,
    /// The components are elements of an array, beginning with this one.
    pub spread: Option<u32>,
}

/// A resource, which has no value of its own: it is the variable that the host fills, or an element of it.
#[derive(Clone, PartialEq, Debug)]
pub struct Handle {
    pub global: GlobalId,
    pub path: List<u32>,
    pub nonuniform: bool,
}

/// What an IR value has become.
#[derive(Clone, PartialEq, Debug)]
pub enum Value {
    /// Not written, because the code that makes it cannot be reached.
    Missing,
    Id(u32),
    Place(Place),
    Handle(Handle),
}

/// A jump to the end or to the next round of a construct: the block it comes from, and the values it brings.
struct Exit {
    from: u32,
    values: List<u32>,
}

/// An instruction with regions that is being written.
struct Frame {
    inst: InstId,
    /// The block after the construct. 0 for a `block`, whose code simply goes on.
    merge: u32,
    exits: List<Exit>,
    /// Where `continue` goes. 0 when it is the end of the body, so that the code goes on.
    step: u32,
    steps: List<Exit>,
    /// Where `next` goes.
    back: u32,
    nexts: List<Exit>,
}

pub struct Body<'e, 'a> {
    pub e: &'e mut Emitter<'a>,
    pub f: FuncId,
    pub b: &'a slag_ir::Body<Target>,
    /// All variables of a function have to stand at its beginning.
    vars: List<u32>,
    code: List<u32>,
    values: Table<ValueId, Value>,
    uses: Table<ValueId, u32>,
    frames: List<Frame>,
    /// The label of the current block. 0 after a jump, when nothing more can run.
    pub block: u32,
    /// The result of the instruction that was written last.
    newest: u32,
    depth: u32,
    /// The results of arithmetic must not be changed by the compiler of the driver.
    pub precise: bool,
    /// Values that may differ between threads although they select a resource.
    pub nonuniform: Set<u32>,
    /// Resources loaded in the current block.
    pub loaded: List<(GlobalId, u32)>,
    /// The file, line and column that the module has told last.
    line: (u32, u32, u32),
    interlock: bool,
}

pub fn function(e: &mut Emitter, f: FuncId) {
    let func = &e.m.funcs[f];
    e.loc = func.span.start;
    let b = &func.body;
    let result = e.type_id(func.result);
    let mut signature = List::from([result]);
    for v in b.params().iter() {
        let t = param_type(e, b.values[v]);
        signature.push(t);
    }
    let ty = e.w.declare(op::TypeFunction, None, &signature);
    let id = e.funcs[f].id;
    e.w.name(id, e.names.get(func.name));
    let control = match func.inline {
        Inline::Free => function_control::None,
        Inline::Never => function_control::DontInline,
        Inline::Always => function_control::Inline,
    };
    let interlock = e.needs_interlock(f);
    let mut values = Table::new();
    values.resize(b.values.len(), Value::Missing);
    let mut body = Body {
        e,
        f,
        b,
        vars: List::new(),
        code: List::new(),
        values,
        uses: b.use_counts(),
        frames: List::new(),
        block: 0,
        newest: 0,
        depth: 0,
        precise: false,
        nonuniform: Set::new(),
        loaded: List::new(),
        line: (0, 0, 0),
        interlock,
    };
    let mut head = List::new();
    body.e
        .w
        .put_in(&mut head, op::Function, &[result, id, control, ty]);
    for (i, v) in b.params().iter().enumerate() {
        let id = body.e.w.id();
        let ty = signature[i + 1];
        body.e.w.put_in(&mut head, op::FunctionParameter, &[ty, id]);
        let name = func.params.get(i).map_or(Name::NONE, |p| p.name);
        body.e.w.name(id, body.e.names.get(name));
        body.values[v] = match body.e.m.ty(b.values[v]) {
            Type::Ptr { to, space } if space != Space::Device => Value::Place(Place {
                base: id,
                class: storage_class::Function,
                to,
                path: List::new(),
                nonuniform: false,
                spread: None,
            }),
            Type::Ptr { .. } => {
                body.e.w.decorate(id, decoration::Aliased, &[]);
                Value::Id(id)
            }
            _ => Value::Id(id),
        };
    }
    let first = body.e.w.id();
    body.e.w.put_in(&mut head, op::Label, &[first]);
    body.block = first;
    if body.interlock {
        body.stmt(op::BeginInvocationInterlockEXT, &[]);
    }
    body.region(b.root);
    if body.block != 0 {
        body.e
            .internal(text!("a function does not end with a jump or a return"));
    }
    let (vars, code) = (body.vars, body.code);
    let out = &mut e.w.sections.functions;
    out.extend_from_slice(&head);
    out.extend_from_slice(&vars);
    out.extend_from_slice(&code);
    e.w.put(|s| &mut s.functions, op::FunctionEnd, &[]);
}

fn param_type(e: &mut Emitter, t: TypeId) -> u32 {
    match e.m.ty(t) {
        Type::Ptr { to, space } if space != Space::Device => {
            if space != Space::Local {
                e.unsupported("pointers to memory outside the function as parameters in SPIR-V");
            }
            let to = e.type_id(to);
            e.pointer(storage_class::Function, to)
        }
        _ => e.type_id(t),
    }
}

impl<'a> Body<'_, 'a> {
    // Writing instructions.

    /// Appends an instruction without a result.
    pub fn stmt(&mut self, op: u16, words: &[u32]) {
        self.e.w.put_in(&mut self.code, op, words);
    }
    /// Appends an instruction whose result has the type with the id `ty`.
    pub fn op_as(&mut self, op: u16, ty: u32, words: &[u32]) -> u32 {
        let id = self.e.w.id();
        let mut all = List::with_capacity(words.len() + 2);
        all.push(ty);
        all.push(id);
        all.extend_from_slice(words);
        self.stmt(op, &all);
        self.newest = id;
        id
    }
    pub fn op(&mut self, op: u16, ty: Type, words: &[u32]) -> u32 {
        let t = self.e.ty(ty);
        let id = self.op_as(op, t, words);
        if self.precise && is_arithmetic(op) {
            self.e.w.decorate(id, decoration::NoContraction, &[]);
        }
        // An index computed from a value that differs between threads differs as well.
        let index = ty.scalar().is_some_and(Scalar::is_int);
        if index && words.iter().any(|w| self.nonuniform.contains(w)) {
            self.mark_nonuniform(id);
        }
        id
    }
    pub fn mark_nonuniform(&mut self, id: u32) {
        self.e.capability(capability::ShaderNonUniform);
        if self.nonuniform.insert(id) {
            self.e.w.decorate(id, decoration::NonUniform, &[]);
        }
    }
    fn label(&mut self, id: u32) {
        self.stmt(op::Label, &[id]);
        self.block = id;
        self.loaded.clear();
    }
    fn jump(&mut self, to: u32) {
        self.stmt(op::Branch, &[to]);
        self.block = 0;
    }
    /// A variable of the function that exists only for one instruction.
    pub fn temporary(&mut self, ty: u32) -> u32 {
        let ptr = self.e.pointer(storage_class::Function, ty);
        let id = self.e.w.id();
        let words = [ptr, id, storage_class::Function];
        self.e.w.put_in(&mut self.vars, op::Variable, &words);
        id
    }

    // Reading operands.

    pub fn type_of(&self, v: Val) -> Type {
        let m = self.e.m;
        match v.as_value() {
            Some(v) => m.ty(self.b.values[v]),
            None => match v.as_const().map(|c| m.consts.get(c)) {
                Some(Const::Scalar(s, _)) => Type::Scalar(*s),
                Some(Const::Composite(t, _) | Const::Zero(t) | Const::Undef(t)) => m.ty(*t),
                Some(Const::Global(g)) => Type::Ptr {
                    to: m.globals[*g].ty,
                    space: m.globals[*g].space,
                },
                _ => Type::String,
            },
        }
    }
    pub fn const_of(&self, v: Val) -> Option<&'a Const> {
        v.as_const().map(|c| self.e.m.consts.get(c))
    }
    /// The number of an integer constant.
    pub fn const_int(&self, v: Val) -> Option<u64> {
        match self.const_of(v)? {
            Const::Scalar(s, bits) if s.is_int() => Some(*bits),
            Const::Zero(t) if self.e.m.ty(*t).width() == Some(1) => Some(0),
            _ => None,
        }
    }
    /// The id of an operand that is a value.
    pub fn id(&mut self, v: Val) -> u32 {
        let Some(v) = v.as_value() else {
            return v.as_const().map_or(0, |c| self.e.constant(c));
        };
        match &self.values[v] {
            Value::Id(id) => *id,
            Value::Missing => {
                let what = text!("%{} is used where it has no value", v.0);
                self.e.internal(what)
            }
            Value::Place(_) | Value::Handle(_) => {
                self.e
                    .unsupported("a choice between variables or resources in SPIR-V");
                0
            }
        }
    }
    pub fn ids(&mut self, vs: &[Val]) -> List<u32> {
        vs.iter().map(|&v| self.id(v)).collect()
    }
    /// The global that an operand is the address of.
    fn global(&self, v: Val) -> Option<GlobalId> {
        match self.const_of(v)? {
            Const::Global(g) => Some(*g),
            _ => None,
        }
    }
    fn slot(&mut self, g: GlobalId) -> Slot {
        let stages = self.e.funcs[self.f].stages;
        let s = self.e.slot(g, stages);
        self.touch_slot(s);
        s
    }
    fn touch_slot(&mut self, s: Slot) {
        match s {
            Slot::Variable { id, class } | Slot::Spread { id, class, .. } => self.touch(id, class),
            Slot::Convert { id, .. } | Slot::LowBits { id, .. } => {
                self.touch(id, storage_class::Input);
            }
            Slot::Difference { id, start, .. } => {
                self.touch(id, storage_class::Input);
                self.touch(start, storage_class::Input);
            }
            Slot::Constant(_) => {}
        }
    }
    /// Notes that the function uses a variable of the module.
    pub fn touch(&mut self, id: u32, class: u32) {
        let vars = &mut self.e.funcs[self.f].variables;
        if !vars.contains(&(id, class)) {
            vars.push((id, class));
        }
    }
    /// The memory that a pointer points to.
    pub fn place(&mut self, v: Val) -> Place {
        let to = match self.type_of(v) {
            Type::Ptr { to, .. } => to,
            _ => TypeId(0),
        };
        let mut place = Place {
            base: 0,
            class: storage_class::PhysicalStorageBuffer,
            to,
            path: List::new(),
            nonuniform: false,
            spread: None,
        };
        if let Some(g) = self.global(v) {
            match self.slot(g) {
                Slot::Variable { id, class } => (place.base, place.class) = (id, class),
                Slot::Spread { id, class, first } => {
                    (place.base, place.class) = (id, class);
                    match self.e.m.ty(to) {
                        Type::Scalar(_) => place.path.push(self.e.int(first as i32)),
                        _ => place.spread = Some(first),
                    }
                }
                Slot::Constant(c) => {
                    // Only memory can be indexed by a value, so the constant gets a place.
                    let ty = self.e.type_id(to);
                    place.base = self.e.constant_variable(c, ty);
                    place.class = storage_class::Private;
                    self.touch(place.base, place.class);
                }
                _ => {
                    self.e
                        .unsupported("indexing this system value without loading it first");
                }
            }
            return place;
        }
        match v.as_value().map(|v| &self.values[v]) {
            Some(Value::Place(p)) => return p.clone(),
            Some(Value::Id(id)) => place.base = *id,
            _ => {
                self.e
                    .internal(text!("an operand that should be a pointer is not one"));
            }
        }
        place
    }
    pub fn handle(&mut self, v: Val) -> Option<Handle> {
        match v.as_value().map(|v| &self.values[v]) {
            Some(Value::Handle(h)) => Some(h.clone()),
            _ => {
                self.e.internal(text!(
                    "a resource is not the result of a load from a global"
                ));
                None
            }
        }
    }
    /// A pointer to the place.
    pub fn pointer(&mut self, p: &Place) -> u32 {
        if p.path.is_empty() {
            return p.base;
        }
        let to = self.e.type_id(p.to);
        self.chain(p.base, p.class, to, &p.path, p.nonuniform)
    }
    pub fn chain(&mut self, base: u32, class: u32, to: u32, path: &[u32], nonuniform: bool) -> u32 {
        if path.is_empty() {
            return base;
        }
        let ty = self.e.pointer(class, to);
        let mut words = List::from([base]);
        words.extend_from_slice(path);
        let id = self.op_as(op::AccessChain, ty, &words);
        if nonuniform {
            self.mark_nonuniform(id);
        }
        id
    }

    // Regions.

    fn region(&mut self, r: RegionId) {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            self.e.unsupported("blocks nested this deeply");
            self.block = 0;
        }
        let b = self.b;
        for &i in b.insts_of(r) {
            // What follows a jump can never run.
            if self.block == 0 {
                break;
            }
            self.inst(i);
        }
        self.depth -= 1;
    }
    fn inst(&mut self, id: InstId) {
        let b = self.b;
        let i = &b.insts[id];
        self.e.loc = i.loc;
        self.precise = i.flags & flags::PRECISE != 0;
        self.tell_line();
        let args = b.args(id);
        match i.op {
            Op::Block => self.plain_block(id),
            Op::If => self.branch(id),
            Op::Switch => self.switch(id),
            Op::Loop => self.repeat(id),
            Op::Break | Op::Continue | Op::Next => self.leave(i, args),
            Op::Fallthrough => {
                self.e
                    .internal(text!("`fallthrough` is not removed for SPIR-V"));
                self.block = 0;
            }
            Op::Return => {
                if self.interlock {
                    self.stmt(op::EndInvocationInterlockEXT, &[]);
                }
                match args.first() {
                    Some(&v) => {
                        let v = self.id(v);
                        self.stmt(op::ReturnValue, &[v]);
                    }
                    None => self.stmt(op::Return, &[]),
                }
                self.block = 0;
            }
            Op::Unreachable => {
                self.stmt(op::Unreachable, &[]);
                self.block = 0;
            }
            Op::Discard => {
                // Only the later instruction lets the pixel go on as a helper of its neighbours.
                if self.e.w.allows((1, 6)) {
                    self.e.capability(capability::DemoteToHelperInvocation);
                    self.stmt(op::DemoteToHelperInvocation, &[]);
                } else {
                    self.stmt(op::Kill, &[]);
                    self.block = 0;
                }
            }
            Op::Var => {
                let Some(v) = i.results.first() else { return };
                let to = match self.e.m.ty(b.values[v]) {
                    Type::Ptr { to, .. } => to,
                    _ => TypeId(0),
                };
                let ty = self.e.type_id(to);
                let base = self.temporary(ty);
                if matches!(self.e.m.ty(to), Type::Ptr { .. }) {
                    self.e.w.decorate(base, decoration::AliasedPointer, &[]);
                }
                self.e.w.name(base, self.e.names.get(Name(i.data)));
                self.values[v] = Value::Place(Place {
                    base,
                    class: storage_class::Function,
                    to,
                    path: List::new(),
                    nonuniform: false,
                    spread: None,
                });
            }
            Op::Load => self.load_value(i, args[0]),
            Op::Store => {
                let p = self.place(args[0]);
                let v = self.id(args[1]);
                self.store(&p, v, i.flags);
            }
            Op::FieldPtr => {
                let mut p = self.place(args[0]);
                p.path.push(self.e.int(i.data as i32));
                self.set_place(i, p);
            }
            Op::ElemPtr => self.elem_ptr(i, args),
            Op::StoreSwizzle => self.store_swizzle(i, args),
            Op::Call => {
                let mut words = List::from([self.e.funcs[FuncId(i.data)].id]);
                for &a in args {
                    let is_place = matches!(
                        self.type_of(a),
                        Type::Ptr { space, .. } if space != Space::Device
                    );
                    if !is_place {
                        words.push(self.id(a));
                        continue;
                    }
                    let p = self.place(a);
                    if !p.path.is_empty() || p.class != storage_class::Function {
                        self.e.internal(text!(
                            "a pointer to a part of a variable is passed to a function"
                        ));
                    }
                    words.push(p.base);
                }
                let ty = match i.results.first() {
                    Some(v) => self.e.type_id(b.values[v]),
                    None => self.e.ty(Type::Void),
                };
                let id = self.op_as(op::FunctionCall, ty, &words);
                self.set(i, 0, id);
            }
            _ => self.compute(id),
        }
        for v in i.results.iter() {
            // An id that is not new belongs to something else, which has its own name.
            if let (Some(&n), &Value::Id(r)) = (b.names.get(&v), &self.values[v])
                && r == self.newest
            {
                self.e.w.name(r, self.e.names.get(n));
            }
        }
    }
    /// Instructions without regions, jumps and pointers.
    fn compute(&mut self, id: InstId) {
        let b = self.b;
        let i = &b.insts[id];
        let args = b.args(id);
        match i.op {
            Op::TexSample
            | Op::TexGather
            | Op::TexLoad
            | Op::TexStore
            | Op::TexSize
            | Op::TexLevels
            | Op::TexSamples
            | Op::TexLod
            | Op::TexAtomic => self.texture(i, args),
            Op::ConstPtr
            | Op::BufPtr
            | Op::BufLen
            | Op::BufCount
            | Op::BufAppend
            | Op::BufConsume
            | Op::ByteLoad
            | Op::ByteStore
            | Op::BytePtr
            | Op::Atomic
            | Op::Barrier
            | Op::Printf => self.buffer(i, args),
            Op::Wave => self.wave(i, args),
            Op::SystemValue => {
                let Some(&s) = System::ALL.get(i.data as usize) else {
                    return;
                };
                let t = i
                    .results
                    .first()
                    .map_or(Type::Void, |v| self.e.m.ty(b.values[v]));
                let r = self.built_in(s, t);
                self.set(i, 0, r);
            }
            _ => self.arithmetic(i, args),
        }
    }
    /// Sets a result.
    pub fn set(&mut self, i: &Inst, n: usize, id: u32) {
        if n < i.results.len() {
            self.values[i.results.at(n)] = Value::Id(id);
        }
    }
    pub fn is_used(&self, i: &Inst) -> bool {
        i.results.iter().any(|v| self.uses[v] != 0)
    }
    /// Sets a result that is a pointer. One that is used several times gets its pointer now, so that the way to it is written once.
    pub fn set_place(&mut self, i: &Inst, mut p: Place) {
        let Some(v) = i.results.first() else { return };
        if let Type::Ptr { to, .. } = self.e.m.ty(self.b.values[v]) {
            p.to = to;
        }
        if self.uses[v] > 1 && p.spread.is_none() && !p.path.is_empty() {
            p.base = self.pointer(&p);
            p.path.clear();
        }
        self.values[v] = Value::Place(p);
    }
    fn tell_line(&mut self) {
        let Some(sources) = self.e.options.debug else {
            return;
        };
        let loc = sources.visible(Span::at(self.e.loc, 1)).start;
        let Some(place) = sources.place(loc) else {
            return;
        };
        let (path, line) = sources.shown(&place);
        let file = self.e.w.string(path);
        if self.line != (file, line, place.column) {
            self.line = (file, line, place.column);
            self.stmt(op::Line, &[file, line, place.column]);
        }
    }

    // Control flow.

    fn frame(&mut self, inst: InstId, merge: u32) {
        self.frames.push(Frame {
            inst,
            merge,
            exits: List::new(),
            step: 0,
            steps: List::new(),
            back: 0,
            nexts: List::new(),
        });
    }
    fn leave(&mut self, i: &Inst, args: &[Val]) {
        let values = self.ids(args);
        let target = InstId(i.data);
        let Some(at) = self.frames.iter().rposition(|f| f.inst == target) else {
            self.e
                .internal(text!("a jump leaves a construct that it is not in"));
            return;
        };
        let from = self.block;
        let f = &mut self.frames[at];
        let (exits, to) = match i.op {
            Op::Break => (&mut f.exits, f.merge),
            Op::Continue => (&mut f.steps, f.step),
            _ => (&mut f.nexts, f.back),
        };
        exits.push(Exit { from, values });
        if to != 0 {
            self.jump(to);
        } else if at + 1 != self.frames.len() {
            self.e.internal(text!(
                "a `break` out of a `block` is not the last instruction of the block"
            ));
        }
    }
    /// Starts the block where several ways meet, and gives the values that depend on the way.
    fn meet(&mut self, label: u32, exits: &[Exit], results: Range<ValueId>) {
        if exits.is_empty() {
            self.stmt(op::Label, &[label]);
            self.stmt(op::Unreachable, &[]);
            self.block = 0;
            return;
        }
        self.label(label);
        for (n, v) in results.iter().enumerate() {
            let first = exits[0].values[n];
            let id = if exits.iter().all(|e| e.values[n] == first) {
                first
            } else {
                let mut words = List::new();
                for e in exits {
                    words.push(e.values[n]);
                    words.push(e.from);
                }
                let ty = self.e.type_id(self.b.values[v]);
                self.op_as(op::Phi, ty, &words)
            };
            self.values[v] = Value::Id(id);
        }
    }
    /// Chooses between two structs or arrays, for which `OpSelect` exists only in later versions. `ids` starts with the condition.
    pub fn choose(&mut self, t: Type, ids: &[u32]) -> u32 {
        let before = self.block;
        let [then, merge] = [0; 2].map(|_| self.e.w.id());
        self.stmt(op::SelectionMerge, &[merge, selection_control::None]);
        self.stmt(op::BranchConditional, &[ids[0], then, merge]);
        self.label(then);
        self.jump(merge);
        self.label(merge);
        self.op(op::Phi, t, &[ids[1], then, ids[2], before])
    }
    fn plain_block(&mut self, id: InstId) {
        let i = &self.b.insts[id];
        self.frame(id, 0);
        self.region(i.regions.at(0));
        let Some(f) = self.frames.pop() else { return };
        if let Some(e) = f.exits.first() {
            for (v, &id) in i.results.iter().zip(&e.values) {
                self.values[v] = Value::Id(id);
            }
        }
    }
    /// The jump that is all a region does.
    fn only_jump(&self, r: RegionId) -> Option<InstId> {
        let first = *self.b.insts_of(r).first()?;
        matches!(self.b.insts[first].op, Op::Break | Op::Continue).then_some(first)
    }
    /// Lets the current block jump to where a region would only jump on, and gives that place, or 0 if there is more to do.
    ///
    /// `taken` is where the other side goes. Both cannot go to one place, because the values that arrive there are told apart by the block they come from.
    fn direct(&mut self, r: RegionId, taken: u32) -> u32 {
        let Some(jump) = self.only_jump(r) else {
            return 0;
        };
        let i = &self.b.insts[jump];
        let target = InstId(i.data);
        let Some(at) = self.frames.iter().rposition(|f| f.inst == target) else {
            return 0;
        };
        let f = &self.frames[at];
        let to = if i.op == Op::Break { f.merge } else { f.step };
        if to == 0 || to == taken {
            return 0;
        }
        let from = self.block;
        let values = self.ids(self.b.args(jump));
        let f = &mut self.frames[at];
        let exits = if i.op == Op::Break {
            &mut f.exits
        } else {
            &mut f.steps
        };
        exits.push(Exit { from, values });
        to
    }
    fn selection_control(i: &Inst) -> u32 {
        match i.flags & (flags::BRANCH | flags::FLATTEN) {
            flags::BRANCH => selection_control::DontFlatten,
            flags::FLATTEN => selection_control::Flatten,
            _ => selection_control::None,
        }
    }
    fn branch(&mut self, id: InstId) {
        let b = self.b;
        let i = &b.insts[id];
        let condition = self.id(b.args(id)[0]);
        let merge = self.e.w.id();
        self.frame(id, merge);
        let regions = [i.regions.at(0), i.regions.at(1)];
        let mut labels = [0; 2];
        for (k, &r) in regions.iter().enumerate().rev() {
            labels[k] = self.direct(r, labels[1]);
        }
        let written = labels.map(|l| l == 0);
        for l in labels.iter_mut().filter(|l| **l == 0) {
            *l = self.e.w.id();
        }
        self.stmt(op::SelectionMerge, &[merge, Self::selection_control(i)]);
        self.stmt(op::BranchConditional, &[condition, labels[0], labels[1]]);
        for (k, &r) in regions.iter().enumerate() {
            if written[k] {
                self.label(labels[k]);
                self.region(r);
            }
        }
        self.end_selection(i);
    }
    fn end_selection(&mut self, i: &Inst) {
        if let Some(f) = self.frames.pop() {
            self.meet(f.merge, &f.exits, i.results);
        }
    }
    /// Whether a region does nothing but leave `id`.
    fn only_break(&self, id: InstId, r: RegionId) -> bool {
        self.only_jump(r).is_some_and(|j| {
            let i = &self.b.insts[j];
            i.op == Op::Break && i.data == id.0
        })
    }
    fn switch(&mut self, id: InstId) {
        let b = self.b;
        let i = &b.insts[id];
        let selector = b.args(id)[0];
        let wide = self
            .type_of(selector)
            .scalar()
            .is_some_and(|s| s.bits() == 64);
        let selector = self.id(selector);
        let merge = self.e.w.id();
        self.frame(id, merge);
        let mut default = merge;
        let mut words = List::new();
        let mut labels = List::new();
        let mut direct = false;
        for (r, c) in i.regions.iter().zip(b.cases_of(id)) {
            let skips = i.results.is_empty() && self.only_break(id, r);
            let label = if skips { merge } else { self.e.w.id() };
            direct |= skips;
            labels.push(label);
            if c.default {
                default = label;
            }
            for &v in b.args.slice(c.values) {
                let Some(bits) = self.const_int(v) else {
                    self.e
                        .internal(text!("a case of a `switch` is not a constant"));
                    continue;
                };
                words.push(bits as u32);
                if wide {
                    words.push((bits >> 32) as u32);
                }
                words.push(label);
            }
        }
        if direct {
            let from = self.block;
            if let Some(f) = self.frames.last_mut() {
                f.exits.push(Exit {
                    from,
                    values: List::new(),
                });
            }
        }
        self.stmt(op::SelectionMerge, &[merge, Self::selection_control(i)]);
        let mut all = List::from([selector, default]);
        all.append(&mut words);
        self.stmt(op::Switch, &all);
        for (r, &label) in i.regions.iter().zip(&labels) {
            if label != merge {
                self.label(label);
                self.region(r);
            }
        }
        self.end_selection(i);
    }
    /// How a loop's second region can be written.
    ///
    /// The code that repeats a loop may neither leave the loop nor end the shader.
    /// If the second region does, it becomes a part of the body, and only a jump back remains.
    fn step_is_simple(&self, r: RegionId) -> bool {
        let mut open = List::from([r]);
        let mut inside: Set<u32> = Set::new();
        while let Some(r) = open.pop() {
            for &id in self.b.insts_of(r) {
                let i = &self.b.insts[id];
                match i.op {
                    Op::Break if !inside.contains(&i.data) => return false,
                    Op::Loop | Op::Return | Op::Unreachable | Op::Discard => return false,
                    _ => {}
                }
                if i.op.has_regions() {
                    inside.insert(id.0);
                    open.extend(i.regions.iter());
                }
            }
        }
        true
    }
    /// Whether the body goes to the next round from anywhere but its end.
    fn continues_early(&self, id: InstId, r: RegionId) -> bool {
        let mut open = List::from([r]);
        while let Some(at) = open.pop() {
            for &k in self.b.insts_of(at) {
                let i = &self.b.insts[k];
                if i.op == Op::Continue && i.data == id.0 && at != r {
                    return true;
                }
                open.extend(i.regions.iter());
            }
        }
        false
    }
    fn repeat(&mut self, id: InstId) {
        let b = self.b;
        let i = &b.insts[id];
        let (body, step) = (i.regions.at(0), i.regions.at(1));
        let before = self.block;
        let start = self.ids(b.args(id));
        let [header, merge, back] = [0; 3].map(|_| self.e.w.id());
        self.jump(header);
        self.label(header);
        // The values of the next round are not known yet, so their places are filled in at the end.
        let params = b.regions[body].params;
        let mut holes = List::new();
        for (v, first) in params.iter().zip(&start) {
            let ty = self.e.type_id(b.values[v]);
            let phi = self.op_as(op::Phi, ty, &[*first, before, 0, 0]);
            holes.push(self.code.len() - 2);
            self.values[v] = Value::Id(phi);
        }
        let control = if i.flags & (flags::UNROLL | flags::FORCE_UNROLL) != 0 {
            loop_control::Unroll
        } else if i.flags & flags::KEEP_LOOP != 0 {
            loop_control::DontUnroll
        } else {
            loop_control::None
        };
        self.stmt(op::LoopMerge, &[merge, back, control]);
        let inner = self.e.w.id();
        self.jump(inner);
        self.label(inner);

        self.frame(id, merge);
        let at = self.frames.len() - 1;
        let simple = self.step_is_simple(step);
        let wrapped = !simple && self.continues_early(id, body);
        self.frames[at].step = if simple {
            back
        } else if wrapped {
            // A `switch` with one case gives the early jumps a place to go to inside the loop.
            let (after, only) = (self.e.w.id(), self.e.w.id());
            let zero = self.e.uint(0);
            self.stmt(op::SelectionMerge, &[after, selection_control::None]);
            self.stmt(op::Switch, &[zero, only]);
            self.label(only);
            after
        } else {
            0
        };
        self.region(body);
        let steps = core::mem::take(&mut self.frames[at].steps);
        let step_label = self.frames[at].step;
        let step_params = b.regions[step].params;
        let reaches_step = !steps.is_empty();
        if step_label == 0 {
            // The body ends where the second region begins.
            if let Some(s) = steps.first() {
                for (v, &id) in step_params.iter().zip(&s.values) {
                    self.values[v] = Value::Id(id);
                }
            }
        } else if reaches_step {
            self.meet(step_label, &steps, step_params);
        } else if wrapped {
            self.meet(step_label, &[], step_params);
        } else {
            self.label(step_label);
        }
        let mut last = back;
        if reaches_step {
            self.frames[at].back = if simple { header } else { back };
            self.region(step);
        }
        let nexts = core::mem::take(&mut self.frames[at].nexts);
        if !simple {
            self.label(back);
            self.jump(header);
        } else if let Some(n) = nexts.first() {
            last = n.from;
        } else {
            // Nothing repeats the loop, but its form asks for a block that would.
            self.jump(header);
        }
        for (n, (&hole, v)) in holes.iter().zip(params.iter()).enumerate() {
            let value = match nexts.first() {
                Some(e) => e.values[n],
                None => {
                    let t = self.e.m.ty(b.values[v]);
                    self.e.undefined(t)
                }
            };
            self.code[hole] = value;
            self.code[hole + 1] = last;
        }
        self.block = 0;
        self.end_selection(i);
    }

    // Memory.

    fn load_value(&mut self, i: &Inst, from: Val) {
        let Some(r) = i.results.first() else { return };
        let t = self.e.m.ty(self.b.values[r]);
        if t.is_resource() {
            let h = match self.global(from) {
                Some(global) => Handle {
                    global,
                    path: List::new(),
                    nonuniform: false,
                },
                None => match self.handle(from) {
                    Some(h) => h,
                    None => return,
                },
            };
            self.values[r] = Value::Handle(h);
            return;
        }
        let id = match self.global(from).map(|g| self.slot(g)) {
            Some(slot) => self.load_slot(slot, t),
            None => {
                let p = self.place(from);
                self.load(&p, i.flags)
            }
        };
        self.values[r] = Value::Id(id);
    }
    /// Loads all of a global.
    /// The value of a system value that has no global.
    pub fn built_in(&mut self, s: System, t: Type) -> u32 {
        let stages = self.e.funcs[self.f].stages;
        let slot = self.e.system(s, t, None, false, Interp::default(), stages);
        self.touch_slot(slot);
        self.load_slot(slot, t)
    }
    fn load_slot(&mut self, slot: Slot, t: Type) -> u32 {
        match slot {
            Slot::Constant(id) => id,
            Slot::Variable { id, .. } => self.op(op::Load, t, &[id]),
            Slot::Spread { id, class, first } => {
                let n = match t {
                    Type::Array { len, .. } => len,
                    t => t.width().unwrap_or(1),
                };
                self.load_spread(id, class, &[], first, t, n)
            }
            Slot::Convert { id, ty } => {
                let v = self.op(op::Load, ty, &[id]);
                self.fit(v, ty, t)
            }
            Slot::Difference { id, start, ty } => {
                let a = self.op(op::Load, ty, &[id]);
                let b = self.op(op::Load, ty, &[start]);
                let v = self.op(op::ISub, ty, &[a, b]);
                self.fit(v, ty, t)
            }
            Slot::LowBits { id, ty } => {
                let a = self.op(op::Load, ty, &[id]);
                let three = self.e.repeat(ty, 3);
                let v = self.op(op::BitwiseAnd, ty, &[a, three]);
                self.fit(v, ty, t)
            }
        }
    }
    /// A number or vector with the components and the scalar of another type.
    fn fit(&mut self, v: u32, from: Type, to: Type) -> u32 {
        let (Some(s), Some(n)) = (from.scalar(), to.width()) else {
            return v;
        };
        let v = self.resize(v, from, n);
        self.convert(v, vector(s, n), to)
    }
    /// Loads `n` elements of an array of scalars as one value of the type `t`.
    fn load_spread(
        &mut self,
        base: u32,
        class: u32,
        path: &[u32],
        first: u32,
        t: Type,
        n: u32,
    ) -> u32 {
        let scalar = match t {
            Type::Array { elem, .. } => self.e.m.ty(elem),
            t => Type::Scalar(t.scalar().unwrap_or(Scalar::F32)),
        };
        let to = self.e.ty(scalar);
        let mut parts = List::new();
        for k in 0..n {
            let mut path = List::from(path);
            path.push(self.e.int((first + k) as i32));
            let p = self.chain(base, class, to, &path, false);
            parts.push(self.op(op::Load, scalar, &[p]));
        }
        if n == 1 && !matches!(t, Type::Array { .. }) {
            return parts[0];
        }
        self.op(op::CompositeConstruct, t, &parts)
    }
    /// What a load or store says about the memory, after its operands.
    fn access(&mut self, p: &Place, flags: u16) -> List<u32> {
        if flags & flags::COHERENT != 0 && p.class != storage_class::Function {
            self.make_coherent(p.base);
        }
        if p.class == storage_class::PhysicalStorageBuffer {
            let align = self.e.scalar_align(p.to);
            return List::from([memory_access::Aligned, align]);
        }
        List::new()
    }
    /// Other threads see what is written through the variable.
    pub fn make_coherent(&mut self, id: u32) {
        // Only variables can be marked, and an id of a function is not one.
        let of_module = self.e.funcs[self.f].variables.iter().any(|v| v.0 == id);
        if of_module && self.e.coherent.insert(id) {
            self.e.w.decorate(id, decoration::Coherent, &[]);
        }
    }
    pub fn load(&mut self, p: &Place, flags: u16) -> u32 {
        let t = self.e.m.ty(p.to);
        if let Some(first) = p.spread {
            let n = match t {
                Type::Array { len, .. } => len,
                t => t.width().unwrap_or(1),
            };
            return self.load_spread(p.base, p.class, &p.path, first, t, n);
        }
        let mut words = List::from([self.pointer(p)]);
        words.append(&mut self.access(p, flags));
        self.op(op::Load, t, &words)
    }
    pub fn store(&mut self, p: &Place, value: u32, flags: u16) {
        let Some(first) = p.spread else {
            let mut words = List::from([self.pointer(p), value]);
            words.append(&mut self.access(p, flags));
            self.stmt(op::Store, &words);
            return;
        };
        let t = self.e.m.ty(p.to);
        let (scalar, n) = match t {
            Type::Array { elem, len, .. } => (self.e.m.ty(elem), len),
            t => (
                Type::Scalar(t.scalar().unwrap_or(Scalar::F32)),
                t.width().unwrap_or(1),
            ),
        };
        let to = self.e.ty(scalar);
        for k in 0..n {
            let part = self.op(op::CompositeExtract, scalar, &[value, k]);
            let mut path = p.path.clone();
            path.push(self.e.int((first + k) as i32));
            let ptr = self.chain(p.base, p.class, to, &path, false);
            self.stmt(op::Store, &[ptr, part]);
        }
    }
    fn elem_ptr(&mut self, i: &Inst, args: &[Val]) {
        let index = self.id(args[1]);
        let nonuniform = self.nonuniform.contains(&index);
        // An element of an array of resources is no memory that can be read, but another place where one is bound.
        let to = match self.type_of(args[0]) {
            Type::Ptr { to, .. } => to,
            _ => TypeId(0),
        };
        let (resource, _) = self.e.resource(to);
        if resource.is_resource() {
            let h = match self.global(args[0]) {
                Some(global) => Some(Handle {
                    global,
                    path: List::new(),
                    nonuniform: false,
                }),
                None => self.handle(args[0]),
            };
            if let (Some(mut h), Some(r)) = (h, i.results.first()) {
                self.index_capability(resource, self.const_int(args[1]).is_some(), nonuniform);
                h.path.push(index);
                h.nonuniform |= nonuniform;
                self.values[r] = Value::Handle(h);
            }
            return;
        }
        let mut p = self.place(args[0]);
        let index = match p.spread.take() {
            Some(0) | None => index,
            Some(first) => match self.const_int(args[1]) {
                Some(n) => self.e.int((first as u64 + n) as i32),
                None => {
                    let t = self.type_of(args[1]);
                    let first = self.e.repeat(t, first as u64);
                    self.op(op::IAdd, t, &[index, first])
                }
            },
        };
        p.path.push(index);
        self.set_place(i, p);
    }
    /// Declares what choosing between resources with a value needs.
    fn index_capability(&mut self, t: Type, constant: bool, nonuniform: bool) {
        use capability::*;
        if constant {
            return;
        }
        let (dynamic, differs) = match t {
            Type::Texture(Texture {
                shape: TexShape::Buffer,
                access,
                ..
            }) => {
                if access.writes() {
                    (
                        StorageTexelBufferArrayDynamicIndexing,
                        StorageTexelBufferArrayNonUniformIndexing,
                    )
                } else {
                    (
                        UniformTexelBufferArrayDynamicIndexing,
                        UniformTexelBufferArrayNonUniformIndexing,
                    )
                }
            }
            Type::Texture(t) if t.is_storage() => (
                StorageImageArrayDynamicIndexing,
                StorageImageArrayNonUniformIndexing,
            ),
            Type::Texture(_) | Type::Sampler { .. } => (
                SampledImageArrayDynamicIndexing,
                SampledImageArrayNonUniformIndexing,
            ),
            Type::StructuredBuffer { .. } | Type::ByteBuffer { .. } => (
                StorageBufferArrayDynamicIndexing,
                StorageBufferArrayNonUniformIndexing,
            ),
            _ => (
                UniformBufferArrayDynamicIndexing,
                UniformBufferArrayNonUniformIndexing,
            ),
        };
        self.e
            .capability(if nonuniform { differs } else { dynamic });
    }
    fn store_swizzle(&mut self, i: &Inst, args: &[Val]) {
        let p = self.place(args[0]);
        let value = self.id(args[1]);
        let part = self.type_of(args[1]);
        let mask = Swizzle(i.data);
        let Some(scalar) = part.scalar().map(Type::Scalar) else {
            return;
        };
        let to = self.e.ty(scalar);
        for (k, c) in mask.iter().enumerate() {
            let v = match mask.len() {
                1 => value,
                _ => self.op(op::CompositeExtract, scalar, &[value, k as u32]),
            };
            let mut path = p.path.clone();
            path.push(self.e.int((p.spread.unwrap_or(0) + c) as i32));
            let ptr = self.chain(p.base, p.class, to, &path, p.nonuniform);
            let mut words = List::from([ptr, v]);
            let whole = Place {
                spread: None,
                ..p.clone()
            };
            words.append(&mut self.access(&whole, i.flags));
            self.stmt(op::Store, &words);
        }
    }
}

/// Whether the compiler of the driver may otherwise join the instruction with its neighbours.
fn is_arithmetic(op: u16) -> bool {
    matches!(
        op,
        op::FNegate
            | op::FAdd
            | op::FSub
            | op::FMul
            | op::FDiv
            | op::FRem
            | op::Dot
            | op::VectorTimesScalar
            | op::VectorTimesMatrix
            | op::MatrixTimesVector
            | op::MatrixTimesMatrix
    )
}
