//! Function bodies: values, pointers and control flow.

use super::debug::Scope;
use super::emit::{Emitter, Slot};
use super::late;
use super::memory::Access;
use super::names::{
    capability, decoration, function_control, loop_control, op, selection_control, storage_class,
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
}

/// A resource, which has no value of its own: it is the variable that the host fills, or an element of it.
#[derive(Clone, PartialEq, Debug)]
pub struct Handle {
    pub global: GlobalId,
    pub path: List<u32>,
    pub nonuniform: bool,
    /// Whether it is only the texture of a texture with its own sampler.
    pub without_sampler: bool,
}

/// What an IR value has become.
#[derive(Clone, PartialEq, Debug)]
pub enum Value {
    /// Not written, because the code that makes it cannot be reached.
    Missing,
    Id(u32),
    /// The result of an instruction without an effect. Only others of that kind may use it.
    Idle(u32),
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
    /// Where `continue` goes in a loop: to its second region.
    step: u32,
    steps: List<Exit>,
    /// The second region is being written. It ends with `next` and has no other way out.
    stepping: bool,
    /// The block that repeats the loop, and the values for the next round.
    next: Option<Exit>,
}

pub struct Body<'e, 'a> {
    pub e: &'e mut Emitter<'a>,
    pub f: FuncId,
    pub b: &'a slag_ir::Body<Target>,
    /// All variables of a function have to stand at its beginning.
    vars: List<u32>,
    code: List<u32>,
    pub values: Table<ValueId, Value>,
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
    /// What several threads have computed together since the last branch: the types and ids.
    joint: List<(u32, u32)>,
    /// These results and all that has been computed from them.
    from_joint: Set<u32>,
    /// Addresses in the memory of the device that lead from another address to a part of what is there.
    parts: Set<u32>,
    /// Addresses that were found behind an index.
    ///
    /// SPIRV-Cross adds a step from such an address to that index, although the index says where the address lies and not where it leads.
    nested: Set<u32>,
    /// Addresses that a parameter holds or that were found by way of it, with the type of the parameter.
    handed: Map<u32, u32>,
    /// Values that are used after the memory that they come from may have changed.
    late: Set<ValueId>,
    /// Lists that have been read from a constant of the program.
    from_tables: Set<u32>,
    /// Resources loaded in the current block.
    pub loaded: List<(Handle, u32)>,
    pub scope: Scope,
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
    let name = e.names.get(func.name);
    if e.m.entries.iter().any(|(_, entry)| entry.func == f) {
        e.w.name(id, name);
    } else {
        e.w.name_function(id, name);
    }
    let control = match func.inline {
        Inline::Free | Inline::Small | Inline::Exported(_) => function_control::None,
        Inline::Never => function_control::DontInline,
        Inline::Always => function_control::Inline,
    };
    let late = late::find(e.m, b, |f| e.funcs[f].touch);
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
        joint: List::new(),
        from_joint: Set::new(),
        parts: Set::new(),
        nested: Set::new(),
        handed: Map::new(),
        late,
        from_tables: Set::new(),
        loaded: List::new(),
        scope: Scope::default(),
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
        body.e.w.name_code(id, body.e.names.get(name));
        body.values[v] = match body.e.m.ty(b.values[v]) {
            Type::Ptr { to, space } if space != Space::Device => Value::Place(Place {
                base: id,
                class: storage_class::Function,
                to,
                path: List::new(),
                nonuniform: false,
            }),
            Type::Ptr { .. } => {
                body.e.w.decorate(id, decoration::Aliased, &[]);
                body.handed.insert(id, ty);
                Value::Id(id)
            }
            _ => Value::Id(id),
        };
    }
    let first = body.e.w.id();
    body.e.w.put_in(&mut head, op::Label, &[first]);
    body.block = first;
    body.introduce();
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
        // The first operand is always needed. It decides about the others.
        if matches!(op, op::Select | op::LogicalAnd | op::LogicalOr) {
            self.hold(&words[1..]);
        }
        let id = self.e.w.id();
        let mut all = List::with_capacity(words.len() + 2);
        all.push(ty);
        all.push(id);
        all.extend_from_slice(words);
        self.stmt(op, &all);
        self.newest = id;
        if is_joint(op) {
            self.join(ty, id);
        } else {
            self.follow_joint(words, id);
        }
        id
    }
    /// Notes a result that several threads compute together.
    pub fn join(&mut self, ty: u32, id: u32) {
        self.joint.push((ty, id));
        self.from_joint.insert(id);
    }
    /// Notes a result that may be computed from such a one.
    pub fn follow_joint(&mut self, from: &[u32], id: u32) {
        if !self.joint.is_empty() && from.iter().any(|w| self.from_joint.contains(w)) {
            self.from_joint.insert(id);
        }
    }
    /// Lets the threads compute what they compute together before a choice that needs these values only on one side.
    ///
    /// SPIRV-Cross, with which Apple's devices run shaders for Vulkan, writes a value that is used once at the place of its use.
    /// Fewer threads would take part there, and get another result without a word.
    /// It computes a value that is used twice where the module does, so this is a second use.
    fn hold(&mut self, used: &[u32]) {
        if !used.iter().any(|v| self.from_joint.contains(v)) {
            return;
        }
        for (ty, id) in core::mem::take(&mut self.joint) {
            let copy = self.e.w.id();
            self.stmt(op::CopyObject, &[ty, copy, id]);
        }
        self.from_joint.clear();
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
        self.joint.clear();
        self.from_joint.clear();
        self.loaded.clear();
        self.leave_scope();
    }
    fn jump(&mut self, to: u32) {
        self.stmt(op::Branch, &[to]);
        self.block = 0;
    }
    /// A variable of the function that exists only for one instruction.
    pub fn temporary(&mut self, ty: u32) -> u32 {
        let ptr = self.e.pointer(storage_class::Function, ty);
        let id = self.e.w.id();
        self.declare_local(&[ptr, id, storage_class::Function]);
        id
    }
    /// Appends an `OpVariable` where the variables of the function stand.
    pub fn declare_local(&mut self, words: &[u32]) {
        self.e.w.put_in(&mut self.vars, op::Variable, words);
    }

    // Reading operands.

    pub fn type_of(&self, v: Val) -> Type {
        let m = self.e.m;
        match v.as_value() {
            Some(v) => m.ty(self.b.values[v]),
            None => match v.as_const().map(|c| m.consts.get(c)) {
                Some(Const::Scalar(s, _)) => Type::Scalar(*s),
                Some(
                    Const::Composite(t, _)
                    | Const::Zero(t)
                    | Const::Undef(t)
                    | Const::Calc { ty: t, .. },
                ) => m.ty(*t),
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
    /// The id of a constant. SPIR-V has none for the address 0 in the memory of the device, which is made here from a number.
    fn constant(&mut self, c: ConstId) -> u32 {
        let m = self.e.m;
        match m.consts.get(c) {
            Const::Zero(t) if self.e.has_address(*t) => self.no_address(*t),
            Const::Composite(t, parts) if self.e.has_address(*t) => {
                let parts: List<u32> = parts.iter().map(|&p| self.constant(p)).collect();
                self.make(m.ty(*t), &parts)
            }
            _ => self.e.constant(c),
        }
    }
    fn no_address(&mut self, t: TypeId) -> u32 {
        let m = self.e.m;
        let ty = m.ty(t);
        let parts: List<u32> = match ty {
            Type::Ptr { .. } => {
                let zero = self.e.number(Scalar::U64, 0);
                return self.op(op::ConvertUToPtr, ty, &[zero]);
            }
            Type::Array { elem, len, .. } => {
                let one = self.no_address(elem);
                (0..len).map(|_| one).collect()
            }
            Type::Struct(s) => m.structs[s]
                .fields
                .iter()
                .map(|f| match self.e.has_address(f.ty) {
                    true => self.no_address(f.ty),
                    false => self.e.zero(m.ty(f.ty)),
                })
                .collect(),
            _ => return self.e.zero(ty),
        };
        self.make(ty, &parts)
    }
    /// The id of an operand that is a value.
    pub fn id(&mut self, v: Val) -> u32 {
        let id = self.id_of(v);
        // SPIRV-Cross takes what is stored there when such an address becomes a part of a value, a result or an argument.
        match self.parts.contains(&id) {
            true => self.chosen(id, self.type_of(v)),
            false => id,
        }
    }
    /// The same for an instruction that finds another address from this one.
    pub fn id_of(&mut self, v: Val) -> u32 {
        let Some(v) = v.as_value() else {
            return v.as_const().map_or(0, |c| self.constant(c));
        };
        match &self.values[v] {
            Value::Id(id) => *id,
            &Value::Idle(id) => {
                self.refuse_idle();
                id
            }
            Value::Missing => {
                let what = text!("%{} is used where it has no value", v.0);
                self.e.internal(what)
            }
            // An address in the memory of the device is a value like any other.
            Value::Place(p) if p.class == storage_class::PhysicalStorageBuffer => {
                let p = p.clone();
                self.pointer(&p)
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
    pub fn slot(&mut self, g: GlobalId) -> Slot {
        let stages = self.e.funcs[self.f].stages;
        let s = self.e.slot(g, stages);
        self.touch_slot(s);
        s
    }
    fn touch_slot(&mut self, s: Slot) {
        match s {
            Slot::Variable { id, class } | Slot::First { id, class } => self.touch(id, class),
            Slot::Convert { id, .. } | Slot::LowBits { id, .. } => {
                self.touch(id, storage_class::Input);
            }
            Slot::Difference { id, start, .. } => {
                self.touch(id, storage_class::Input);
                self.touch(start, storage_class::Input);
            }
            Slot::Heap { id, .. } => self.touch(id, storage_class::UniformConstant),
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
        };
        if let Some(g) = self.global(v) {
            match self.slot(g) {
                Slot::Variable { id, class } => (place.base, place.class) = (id, class),
                Slot::First { id, class } => {
                    (place.base, place.class) = (id, class);
                    place.path.push(self.e.int(0));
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
            Some(&Value::Idle(id)) => {
                self.refuse_idle();
                place.base = id;
            }
            // A pointer that leads nowhere is a constant, and a program can still write what would happen behind it.
            None if matches!(self.type_of(v), Type::Ptr { .. }) => place.base = self.id(v),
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
            Some(Value::Idle(_)) => {
                self.refuse_idle();
                None
            }
            _ => {
                self.e.internal(text!(
                    "a resource is not the result of a load from a global"
                ));
                None
            }
        }
    }
    /// The index of an element in an address.
    ///
    /// Addresses read it as a signed number, so an unsigned one with fewer bits would point in front of the first element when its highest bit is set.
    pub fn index(&mut self, v: Val) -> u32 {
        let id = self.id(v);
        let from = self.type_of(v);
        let Type::Scalar(s) = from else { return id };
        if !s.is_int() || s.bits() >= 32 {
            return id;
        }
        let to = match s.is_signed() {
            true => Scalar::I32,
            false => Scalar::U32,
        };
        if let Some(n) = self.const_int(v) {
            return self.e.int(n as i32);
        }
        let wide = self.convert(id, from, Type::Scalar(to));
        if self.nonuniform.contains(&id) {
            self.mark_nonuniform(wide);
        }
        wide
    }
    /// A pointer to the place.
    pub fn pointer(&mut self, p: &Place) -> u32 {
        if p.path.is_empty() {
            return p.base;
        }
        if p.class == storage_class::PhysicalStorageBuffer {
            let ty = self.e.device_pointer(p.to);
            let mut words = List::from([p.base]);
            words.extend_from_slice(&p.path);
            let id = self.op_as(op::AccessChain, ty, &words);
            self.lead(p.base, id);
            self.nested.insert(id);
            return id;
        }
        let to = self.e.type_id(p.to);
        self.chain(p.base, p.class, to, &p.path, p.nonuniform)
    }
    /// Moves an address in the memory of the device by some elements.
    pub fn step(&mut self, t: Type, base: u32, index: u32) -> u32 {
        let from = match self.nested.contains(&base) {
            true => self.chosen(base, t),
            // SPIRV-Cross may count the bytes itself, and for that it makes a number of the address.
            false => self.whole_address(base, t),
        };
        let id = self.op(op::PtrAccessChain, t, &[from, index]);
        self.lead(base, id);
        id
    }
    /// Notes that an address leads to a part of what is at another one.
    fn lead(&mut self, base: u32, id: u32) {
        self.parts.insert(id);
        if let Some(&own) = self.handed.get(&base) {
            self.handed.insert(id, own);
        }
    }
    /// An address that can become a number or an address of something else.
    ///
    /// SPIRV-Cross converts what is stored there when the address leads to a part of something. It takes the address itself when that has been chosen like a value.
    pub fn whole_address(&mut self, id: u32, t: Type) -> u32 {
        if self.parts.contains(&id) {
            self.chosen(id, t)
        } else {
            id
        }
    }
    /// An address that was read from a place.
    ///
    /// SPIRV-Cross forgets that it is one when a parameter of the same type led there, as it does to the next node of a list.
    /// It takes what the address leads to for shared memory when it was read from there.
    fn found_address(&mut self, p: &Place, id: u32, t: Type) -> u32 {
        let own = self.handed.get(&p.base).copied();
        if own == Some(self.e.ty(t)) || p.class == storage_class::Workgroup {
            return self.chosen(id, t);
        }
        if let Some(own) = own {
            self.handed.insert(id, own);
        }
        // The first index into a block of constants is the number of a field.
        let is_block = matches!(
            p.class,
            storage_class::Uniform | storage_class::PushConstant
        );
        if p.path.len() > usize::from(is_block) {
            self.nested.insert(id);
        }
        id
    }
    /// Notes that an address was taken out of a value, which may come from behind an index.
    pub fn taken_out(&mut self, id: u32, t: Type) -> u32 {
        if matches!(t, Type::Ptr { .. }) {
            self.nested.insert(id);
        }
        id
    }
    /// The same address as the result of a choice, about which a converter assumes nothing.
    fn chosen(&mut self, id: u32, t: Type) -> u32 {
        let yes = self.e.number(Scalar::Bool, 1);
        self.op(op::Select, t, &[yes, id, id])
    }
    pub fn chain(&mut self, base: u32, class: u32, to: u32, path: &[u32], nonuniform: bool) -> u32 {
        if path.is_empty() {
            return base;
        }
        let ty = self.e.pointer(class, to);
        self.chain_as(ty, base, path, nonuniform)
    }
    /// The same with the type of the pointer.
    pub fn chain_as(&mut self, ty: u32, base: u32, path: &[u32], nonuniform: bool) -> u32 {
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
            if self.block == 0 || self.e.w.is_full() {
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
        self.precise = i.is_precise();
        // It has the place of a declaration, where nothing happens now.
        if i.op != Op::Shown {
            self.tell_line();
        }
        let args = b.args(id);
        match i.op {
            Op::Block => self.plain_block(id),
            Op::If => self.branch(id),
            Op::Switch => self.switch(id),
            Op::Loop => self.repeat(id),
            Op::Break | Op::Continue | Op::Next => self.leave(i, args),
            Op::Fallthrough => {
                self.e
                    .internal(text!("'fallthrough' is not removed for SPIR-V"));
                self.block = 0;
            }
            Op::Return if self.frames.iter().any(|f| f.stepping) => {
                self.e
                    .internal(text!("the second region of a loop has a 'return'"));
            }
            Op::Return => {
                match args.first() {
                    Some(&v) => {
                        let v = self.id(v);
                        self.stmt(op::ReturnValue, &[v]);
                    }
                    None => self.stmt(op::Return, &[]),
                }
                self.block = 0;
            }
            Op::Unreachable => self.never(),
            Op::Discard => {
                // Only the later instruction lets the pixel go on as a helper of its neighbours.
                // The older one must not stand in the code that repeats a loop.
                if self.e.w.prefers((1, 6))
                    || self.e.demotes
                    || self.frames.iter().any(|f| f.stepping)
                {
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
                self.e.note_address(base, to);
                self.e.w.name_code(base, self.e.names.get(Name(i.data)));
                let place = Place {
                    base,
                    class: storage_class::Function,
                    to,
                    path: List::new(),
                    nonuniform: false,
                };
                self.scope.whole.insert(v);
                if i.flags & flags::SHOWN != 0 {
                    self.declare_variable(i, to, base);
                }
                self.values[v] = Value::Place(place);
            }
            Op::Shown => {
                let Some(v) = i.results.first() else { return };
                self.values[v] = Value::Id(self.described_variable(i, b.values[v]));
            }
            Op::Tell => self.tell(args),
            Op::Load => self.load_value(i, args[0]),
            Op::Store => {
                let p = self.place(args[0]);
                let v = self.given(args[1]);
                self.store(&p, v, Access::of(i));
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
                let mut id = self.op_as(op::FunctionCall, ty, &words);
                if self.e.funcs[FuncId(i.data)].is_joint && !i.results.is_empty() {
                    self.join(ty, id);
                }
                if let Some(t) = i.results.first().map(|v| self.e.m.ty(b.values[v]))
                    && is_list(t)
                {
                    // SPIRV-Cross thinks that a result lies where the last argument was read.
                    // If that was a buffer, it copies the array with a function that takes one in the memory of the device, and Metal's compiler refuses the call.
                    id = self.op(op::CopyObject, t, &[id]);
                }
                self.set(i, 0, id);
            }
            _ => self.compute(id),
        }
        for v in i.results.iter() {
            if self.late.contains(&v) {
                self.keep(v);
            }
            // An id that is not new belongs to something else, which has its own name.
            if let (Some(&n), &Value::Id(r)) = (b.names.get(&v), &self.values[v])
                && r == self.newest
            {
                self.e.w.name_code(r, self.e.names.get(n));
            }
        }
    }
    /// Whether a value is a list of constants, which needs a copy before a variable gets it, or the place where several ways meet.
    ///
    /// That avoids two mistakes that nobody reports.
    /// SPIRV-Cross takes an array that is written once, and with a constant, for a table and leaves the instruction out.
    /// It does so for a parameter as well, and then the caller never gets the value.
    /// Otherwise it writes an assignment, and with that Apple's compiler can take the list of another branch or read a wrong element.
    fn needs_copy(&self, v: Val) -> bool {
        let (Type::Array { elem, .. } | Type::LateArray { elem, .. }) = self.type_of(v) else {
            return false;
        };
        if let Some(v) = v.as_value() {
            return matches!(self.values[v], Value::Id(id) if self.from_tables.contains(&id));
        }
        let is_known = v.as_const::<ConstId>().is_some_and(|c| {
            let c = self.e.m.consts.get(c);
            matches!(c, Const::Composite(..) | Const::Zero(_))
        });
        // A constant with addresses is made in the function.
        is_known && !self.e.has_address(elem)
    }
    /// The id of a value that a variable gets, or that the place where several ways meet gets.
    fn given(&mut self, v: Val) -> u32 {
        let id = self.id(v);
        match self.needs_copy(v) {
            true => self.op(op::CopyObject, self.type_of(v), &[id]),
            false => id,
        }
    }
    /// Lets a value stay what it is here, whatever happens to the memory that it comes from.
    fn keep(&mut self, v: ValueId) {
        let Value::Id(id) = self.values[v] else {
            return;
        };
        let to = self.b.values[v];
        let t = self.e.m.ty(to);
        let copy = if matches!(t, Type::Ptr { .. } | Type::CoopMat { .. }) {
            // SPIRV-Cross takes a copy of an address for the same expression and has none of a matrix, but it keeps what a variable holds.
            let ty = self.e.type_id(to);
            let variable = self.temporary(ty);
            self.e.note_address(variable, to);
            self.stmt(op::Store, &[variable, id]);
            self.op(op::Load, t, &[variable])
        } else {
            self.op(op::CopyObject, t, &[id])
        };
        self.values[v] = Value::Id(copy);
    }
    /// Instructions without regions, jumps and pointers.
    fn compute(&mut self, id: InstId) {
        let b = self.b;
        let i = &b.insts[id];
        let args = b.args(id);
        self.ray_flags(id);
        match i.op {
            Op::TexSample
            | Op::TexGather
            | Op::TexLoad
            | Op::TexStore
            | Op::TexSize
            | Op::TexLevels
            | Op::TexSamples
            | Op::TexSamplePosition
            | Op::SubpassLoad
            | Op::Resident
            | Op::TexFootprint
            | Op::TexLod
            | Op::TexAtomic => self.texture(i, args),
            Op::TexPart if self.made(args[0]).is_some() => {
                let image = self.image(args[0]).map_or(0, |(id, _)| id);
                self.set(i, 0, image);
            }
            Op::TexPart => {
                if let (Some(h), Some(r)) = (self.handle(args[0]), i.results.first()) {
                    let without_sampler = true;
                    self.values[r] = Value::Handle(Handle {
                        without_sampler,
                        ..h
                    });
                }
            }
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
            Op::CoopLoad | Op::CoopStore | Op::CoopMul | Op::CoopOuter | Op::CoopSum => {
                self.cooperative(i, args);
            }
            Op::CoopMatLoad
            | Op::CoopMatStore
            | Op::CoopMatMulAdd
            | Op::CoopMatLength
            | Op::CoopMatTranspose
            | Op::CoopMatReduce
            | Op::CoopMatMap
            | Op::CoopMatElem
            | Op::CoopMatPlace
            | Op::TensorNew
            | Op::TensorSet
            | Op::TensorLoad
            | Op::TensorDecode
            | Op::TensorStore
            | Op::TensorPlace => self.matrix(i, args),
            Op::Wave => self.wave(i, args),
            Op::Attribute | Op::Clock => {
                let Some(v) = i.results.first() else { return };
                let t = self.e.m.ty(b.values[v]);
                let id = match i.op {
                    Op::Clock => self.clock(i, t),
                    _ => self.attribute(i, args, t),
                };
                self.set(i, 0, id);
            }
            Op::Interlock => {
                let ops = [
                    op::BeginInvocationInterlockEXT,
                    op::EndInvocationInterlockEXT,
                ];
                self.stmt(ops[(i.data != 0) as usize], &[]);
            }
            Op::EmitVertex => self.stmt(op::EmitVertex, &[]),
            Op::EndStrip => self.stmt(op::EndPrimitive, &[]),
            Op::MeshCounts => {
                let counts = [self.id(args[0]), self.id(args[1])];
                self.stmt(op::SetMeshOutputsEXT, &counts);
            }
            Op::DispatchMesh => {
                let mut words: List<u32> = args[..3].iter().map(|a| self.id(*a)).collect();
                let payload = self.place(args[3]);
                words.push(self.pointer(&payload));
                self.stmt(op::EmitMeshTasksEXT, &words);
                // It ends the block like a jump.
                self.block = 0;
            }
            Op::ResourceAt => {
                let id = self.resource_at(i, args[0]);
                self.set(i, 0, id);
            }
            Op::TraceRay => self.trace_ray(args),
            Op::CallShader => self.call_shader(args),
            Op::ReportHit => self.report_hit(i, args),
            Op::EndHit => self.end_hit(i),
            Op::RayGet => self.ray_get(i),
            Op::HitObject => self.hit_object(i, args),
            Op::HitObjectGet => self.hit_object_get(i, args),
            Op::ReorderThread => self.reorder_thread(args),
            Op::RayQuery => self.ray_query(i, args),
            Op::RayQueryGet => self.ray_query_get(i, args),
            Op::DebugBreak => self.debug_break(),
            Op::Abort => self.abort(args),
            Op::IsHelper => {
                self.e.is_helper();
                let id = self.op(op::IsHelperInvocationEXT, Type::Scalar(Scalar::Bool), &[]);
                self.set(i, 0, id);
            }
            Op::UniformLoad | Op::TargetSamples | Op::SamplePosition => {
                let what = text!("the instruction {}", i.op.name());
                self.e.unsupported(&what);
            }
            Op::Asm => self.asm(i, args),
            Op::SystemValue | Op::BufStride => {
                self.e
                    .internal(text!("'{}' is not replaced for SPIR-V", i.op.name()));
            }
            _ => self.arithmetic(i, args),
        }
    }
    /// Whether the code repeats a loop, which every way through it has to do.
    pub fn is_step(&self) -> bool {
        self.frames.iter().any(|f| f.stepping)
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
    /// Whether a place is used several times and is not a pointer yet.
    pub fn is_kept(&self, i: &Inst, p: &Place) -> bool {
        let uses = i.results.first().map_or(0, |v| self.uses[v]);
        uses > 1 && !p.path.is_empty()
    }
    /// Sets a result that is a pointer. One that is used several times gets its pointer now, so that the way to it is written once.
    pub fn set_place(&mut self, i: &Inst, mut p: Place) {
        let Some(v) = i.results.first() else { return };
        if let Type::Ptr { to, .. } = self.e.m.ty(self.b.values[v]) {
            p.to = to;
        }
        if self.is_kept(i, &p) {
            p.base = self.pointer(&p);
            p.path.clear();
        }
        self.values[v] = Value::Place(p);
    }

    // Control flow.

    fn frame(&mut self, inst: InstId, merge: u32) {
        self.frames.push(Frame {
            inst,
            merge,
            exits: List::new(),
            step: 0,
            steps: List::new(),
            stepping: false,
            next: None,
        });
    }
    /// The construct that a jump goes to, if SPIR-V can express the jump.
    ///
    /// From inside other constructs, only the innermost loop can be left, and the innermost `switch` if no loop is in between.
    fn aim(&self, i: &Inst) -> Option<usize> {
        let target = InstId(i.data);
        let op = |f: &Frame| self.b.insts[f.inst].op;
        let at = match self.b.insts[target].op {
            Op::Loop => self.frames.iter().rposition(|f| op(f) == Op::Loop),
            Op::Switch => self
                .frames
                .iter()
                .rposition(|f| matches!(op(f), Op::Loop | Op::Switch)),
            _ => self.frames.len().checked_sub(1),
        }?;
        let f = &self.frames[at];
        (f.inst == target && f.stepping == (i.op == Op::Next)).then_some(at)
    }
    fn leave(&mut self, i: &Inst, args: &[Val]) {
        let Some(at) = self.aim(i) else {
            self.e.internal(text!(
                "the form of a '{}' is not possible in SPIR-V",
                i.op.name()
            ));
            return;
        };
        let values = args.iter().map(|&v| self.given(v)).collect();
        self.go(at, i.op, values);
    }
    /// Jumps to where `op` leads from inside the construct that frame `at` is about.
    fn go(&mut self, at: usize, op: Op, values: List<u32>) {
        let exit = Exit {
            from: self.block,
            values,
        };
        let f = &mut self.frames[at];
        let to = match op {
            Op::Break => {
                f.exits.push(exit);
                f.merge
            }
            Op::Continue => {
                f.steps.push(exit);
                f.step
            }
            _ => {
                f.next = Some(exit);
                0
            }
        };
        if to != 0 {
            self.jump(to);
        }
    }
    /// Ends the current block, which nothing ever reaches.
    fn never(&mut self) {
        if !self.is_step() {
            self.stmt(op::Unreachable, &[]);
            self.block = 0;
            return;
        }
        // Every block of the code that repeats a loop has to lead to the next round, and no rule makes an exception for this one.
        let at = self.frames.len() - 1;
        let f = &self.frames[at];
        let i = &self.b.insts[f.inst];
        let (op, wanted) = if f.stepping {
            (Op::Next, self.b.regions[i.regions.at(0)].params)
        } else {
            (Op::Break, i.results)
        };
        let types = wanted.iter().map(|v| self.e.m.ty(self.b.values[v]));
        let types: List<Type> = types.collect();
        let values = types.into_iter().map(|t| self.e.undefined(t)).collect();
        self.go(at, op, values);
    }
    /// Starts the block where several ways meet, and gives the values that depend on the way.
    fn meet(&mut self, label: u32, exits: &[Exit], results: Range<ValueId>) {
        self.label(label);
        if exits.is_empty() {
            self.never();
            return;
        }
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
    /// Chooses between two addresses or other values that `OpSelect` does not take. `ids` starts with the condition.
    pub fn choose(&mut self, t: Type, ids: &[u32]) -> u32 {
        self.hold(&ids[1..]);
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
        let Some(at) = self.aim(i) else { return 0 };
        let f = &self.frames[at];
        let to = if i.op == Op::Break { f.merge } else { f.step };
        if to == 0 || to == taken {
            return 0;
        }
        let args = self.b.args(jump);
        if args.iter().any(|&v| self.needs_copy(v)) {
            return 0;
        }
        let from = self.block;
        let values = self.ids(args);
        self.hold(&values);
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
        let scalar = self.type_of(selector).scalar();
        let wide = scalar.is_some_and(|s| s.bits() == 64);
        let mut selector = self.id(selector);
        // SPIRV-Cross writes the lowest number as a minus before a literal that is too large, which Metal refuses.
        let lowest = Some(1 << 63);
        let mut values = b.cases_of(id).iter().flat_map(|c| b.args.slice(c.values));
        if scalar == Some(Scalar::I64) && values.any(|&v| self.const_int(v) == lowest) {
            let unsigned = Type::Scalar(Scalar::U64);
            selector = self.op(op::Bitcast, unsigned, &[selector]);
        }
        let merge = self.e.w.id();
        self.frame(id, merge);
        let mut default = merge;
        let mut words = List::new();
        let mut labels = List::new();
        // Without a default case, other values go on behind the construct.
        let mut direct = b.cases_of(id).iter().all(|c| !c.default);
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
                        .internal(text!("a case of a 'switch' is not a constant"));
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
    fn repeat(&mut self, id: InstId) {
        let b = self.b;
        let i = &b.insts[id];
        let (body, step) = (i.regions.at(0), i.regions.at(1));
        let before = self.block;
        let start: List<u32> = b.args(id).iter().map(|&v| self.given(v)).collect();
        let [header, merge, next] = [0; 3].map(|_| self.e.w.id());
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
        self.stmt(op::LoopMerge, &[merge, next, control]);
        let inner = self.e.w.id();
        self.jump(inner);
        self.label(inner);

        self.frame(id, merge);
        let at = self.frames.len() - 1;
        self.frames[at].step = next;
        self.region(body);
        let steps = core::mem::take(&mut self.frames[at].steps);
        let end = if steps.is_empty() {
            // Nothing repeats the loop, but its form asks for a block that would.
            self.label(next);
            None
        } else {
            self.meet(next, &steps, b.regions[step].params);
            self.frames[at].stepping = true;
            self.region(step);
            self.frames[at].next.take()
        };
        let last = self.block;
        if last == 0 {
            self.e
                .internal(text!("the second region of a loop has no 'next'"));
            return;
        }
        self.jump(header);
        for (n, (&hole, v)) in holes.iter().zip(params.iter()).enumerate() {
            let value = match &end {
                Some(e) => e.values[n],
                None => {
                    let t = self.e.m.ty(b.values[v]);
                    self.e.undefined(t)
                }
            };
            self.code[hole] = value;
            self.code[hole + 1] = last;
        }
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
                    without_sampler: false,
                },
                None => match self.handle(from) {
                    Some(h) => h,
                    None => return,
                },
            };
            self.values[r] = Value::Handle(h);
            return;
        }
        // Shared memory is a place like any other, about which a load can say more.
        let slot = self
            .global(from)
            .filter(|&g| self.e.m.globals[g].space != Space::Shared)
            .map(|g| self.slot(g));
        let mut from_table = matches!(slot, Some(Slot::Constant(_)));
        let id = match slot {
            Some(slot) => self.load_slot(slot, t),
            None => {
                let p = self.place(from);
                from_table = self.e.is_table(p.base);
                let id = self.load(&p, Access::of(i));
                match t {
                    Type::Ptr { .. } => self.found_address(&p, id, t),
                    _ => id,
                }
            }
        };
        if from_table && is_list(t) {
            self.from_tables.insert(id);
        }
        self.values[r] = Value::Id(id);
    }
    /// The value of a system value that has no global.
    pub fn built_in(&mut self, s: System, t: Type) -> u32 {
        let stages = self.e.funcs[self.f].stages;
        let slot = self.e.system(s, t, false, Io::default(), stages);
        self.touch_slot(slot);
        self.load_slot(slot, t)
    }
    /// Loads all of a global.
    fn load_slot(&mut self, slot: Slot, t: Type) -> u32 {
        match slot {
            Slot::Constant(id) => id,
            Slot::Heap { .. } => self.e.internal(text!("a whole heap was loaded")),
            Slot::Variable { id, .. } => {
                let words = self.e.volatile_load(id);
                self.op(op::Load, t, &words)
            }
            Slot::First { id, class } => {
                let (to, first) = (self.e.ty(t), self.e.int(0));
                let p = self.chain(id, class, to, &[first], false);
                self.op(op::Load, t, &[p])
            }
            Slot::Convert { id, ty } => {
                let words = self.e.volatile_load(id);
                let v = self.op(op::Load, ty, &words);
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
    pub fn load(&mut self, p: &Place, a: Access) -> u32 {
        let t = self.e.m.ty(p.to);
        let mut words = List::from([self.pointer(p)]);
        words.append(&mut self.access(p, a, true));
        self.op(op::Load, t, &words)
    }
    pub fn store(&mut self, p: &Place, value: u32, a: Access) {
        let mut words = List::from([self.pointer(p), value]);
        words.append(&mut self.access(p, a, false));
        self.stmt(op::Store, &words);
    }
    fn elem_ptr(&mut self, i: &Inst, args: &[Val]) {
        let index = self.index(args[1]);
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
                    without_sampler: false,
                }),
                None => self.handle(args[0]),
            };
            if let (Some(mut h), Some(r)) = (h, i.results.first()) {
                h.path.push(index);
                // Every thread may take another descriptor from a heap.
                if !self.e.is_native_heap(h.global) {
                    self.index_capability(resource, self.const_int(args[1]).is_some(), nonuniform);
                    h.nonuniform |= nonuniform;
                }
                self.values[r] = Value::Handle(h);
            }
            return;
        }
        let mut p = self.place(args[0]);
        p.path.extend(self.way_to(self.e.m.ty(to), index));
        self.set_place(i, p);
    }
    /// The indexes that lead from an array to one of its elements.
    pub fn way_to(&mut self, of: Type, index: u32) -> List<u32> {
        let mut way = List::from([index]);
        if self.e.has_cells(of) {
            way.push(self.e.int(0));
        }
        way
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
            Type::Texture(Texture {
                shape: TexShape::Subpass,
                ..
            }) => (
                InputAttachmentArrayDynamicIndexing,
                InputAttachmentArrayNonUniformIndexing,
            ),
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
            path.push(self.e.int(c as i32));
            let ptr = self.chain(p.base, p.class, to, &path, p.nonuniform);
            let mut words = List::from([ptr, v]);
            words.append(&mut self.access(&p, Access::flags(i.flags), false));
            self.stmt(op::Store, &words);
        }
    }
}

/// Whether several threads compute the result together, so that it matters which of them get there.
pub fn is_joint(op: u16) -> bool {
    matches!(
        op,
        op::DPdx..=op::FwidthCoarse
            | op::ImageSampleImplicitLod
            | op::ImageSampleDrefImplicitLod
            | op::ImageSampleProjImplicitLod
            | op::ImageSampleProjDrefImplicitLod
            | op::ImageSparseSampleImplicitLod
            | op::ImageSparseSampleDrefImplicitLod
            | op::ImageSparseSampleProjImplicitLod
            | op::ImageSparseSampleProjDrefImplicitLod
            | op::ImageQueryLod
            | op::GroupNonUniformElect..=op::GroupNonUniformQuadSwap
            | op::GroupNonUniformRotateKHR
            | op::GroupNonUniformQuadAllKHR
            | op::GroupNonUniformQuadAnyKHR
            | op::GroupNonUniformPartitionEXT
            | op::SubgroupBallotKHR
            | op::SubgroupFirstInvocationKHR
            | op::SubgroupAllKHR..=op::SubgroupAllEqualKHR
            | op::SubgroupReadInvocationKHR
    )
}

fn is_list(t: Type) -> bool {
    matches!(t, Type::Array { .. } | Type::LateArray { .. })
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
