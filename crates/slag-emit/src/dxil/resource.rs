//! What the host binds: its records in the metadata, and the handles through which code uses it.

use super::emit::Emitter;
use super::ir::{Cast, Const as LlConst, Function, InstId as LlInst, MdId, Ty, TyId, Value, VarId};
use super::table::op;
use slag_base::{List, Loc, Map, Text, list, text};
use slag_ir::*;

/// The classes of resources, with the numbers that DXIL has for them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum Class {
    /// What shaders only read.
    Read = 0,
    Unordered = 1,
    Constant = 2,
    Sampler = 3,
}

impl Class {
    pub const ALL: [Class; 4] = [
        Class::Read,
        Class::Unordered,
        Class::Constant,
        Class::Sampler,
    ];
}

/// The kinds of resources, with the numbers that DXIL has for them.
pub mod kind {
    pub const TEXTURE_1D: u32 = 1;
    pub const TEXTURE_2D: u32 = 2;
    pub const TEXTURE_2DMS: u32 = 3;
    pub const TEXTURE_3D: u32 = 4;
    pub const CUBE: u32 = 5;
    pub const TEXTURE_1D_ARRAY: u32 = 6;
    pub const TEXTURE_2D_ARRAY: u32 = 7;
    pub const TEXTURE_2DMS_ARRAY: u32 = 8;
    pub const CUBE_ARRAY: u32 = 9;
    pub const TYPED_BUFFER: u32 = 10;
    pub const RAW_BUFFER: u32 = 11;
    pub const STRUCTURED_BUFFER: u32 = 12;
    pub const CONSTANT_BUFFER: u32 = 13;
    pub const SAMPLER: u32 = 14;
    pub const TEXTURE_BUFFER: u32 = 15;
    pub const SCENE: u32 = 16;
}

/// The numbers of the types of components.
pub fn component(s: Scalar) -> u32 {
    match s {
        Scalar::Bool => 1,
        Scalar::I16 | Scalar::I8 => 2,
        Scalar::U16 | Scalar::U8 => 3,
        Scalar::I32 => 4,
        Scalar::U32 => 5,
        Scalar::I64 => 6,
        Scalar::U64 => 7,
        Scalar::F16 => 8,
        Scalar::F32 => 9,
        Scalar::F64 => 10,
        // No type of Direct3D.
        Scalar::E4M3 | Scalar::E5M2 | Scalar::BFloat16 => 0,
    }
}

/// What is special about one kind of resource.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Detail {
    /// The type of a component and how many of them code sees.
    Typed {
        component: u32,
        count: u32,
    },
    /// Bytes from one element to the next, and the alignment of an element.
    Structured {
        stride: u32,
        align: u32,
    },
    Raw,
    /// What rays can hit.
    Scene,
    /// Bytes in the buffer.
    Constant {
        size: u32,
    },
    Sampler {
        compare: bool,
    },
}

#[derive(Clone, Debug)]
pub struct Record {
    pub global: GlobalId,
    /// The host does not bind it, and code takes it from the heap of all descriptors by a number.
    /// The container says nothing about such resources.
    pub in_heap: bool,
    /// Some handle of it is left in the finished code.
    pub is_used: bool,
    pub class: Class,
    /// Its number among the resources of its class.
    pub id: u32,
    pub kind: u32,
    pub space: u32,
    pub first: u32,
    /// How many resources there are, or all ones if only the host knows.
    pub count: u32,
    /// The global is an array. Only there may code choose a resource while it runs, also if there is just one.
    pub is_array: bool,
    pub detail: Detail,
    pub coherent: bool,
    pub counter: bool,
    pub ordered: bool,
    /// Atomic instructions with 64 bits work on it.
    pub wide_atomics: bool,
    /// The type that the metadata names.
    pub ty: TyId,
    /// The variable that stands for it in a library.
    pub var: Option<VarId>,
}

/// A resource in the code.
#[derive(Clone, Copy, Debug)]
pub struct Handle {
    /// The place in `Bound::records`.
    pub record: u32,
    pub value: Value,
}

#[derive(Default)]
pub struct Bound {
    pub records: List<Record>,
    found: Map<GlobalId, u32>,
    /// Handles that the prologue makes, by record and index.
    pub ready: Map<(u32, u32), Value>,
    /// The instructions that give handles, with the places in `records`.
    pub made: Map<LlInst, u32>,
    /// The names of the types that the metadata uses, which have to be different.
    types: Map<Text, TyId>,
}

impl Bound {
    /// The resources that the host binds, which the container describes.
    pub fn declared(&self) -> impl Iterator<Item = &Record> {
        self.records.iter().filter(|r| r.is_used && !r.in_heap)
    }
}

impl Record {
    /// The last register, as metadata has it.
    pub fn last(&self) -> u32 {
        match self.count {
            u32::MAX => u32::MAX,
            n => self.first.saturating_add(n - 1),
        }
    }
    /// The two words that later shader models want next to every handle.
    fn properties(&self) -> [u32; 2] {
        const UNORDERED: u32 = 1 << 12;
        const ORDERED: u32 = 1 << 13;
        const COHERENT: u32 = 1 << 14;
        const COUNTER_OR_COMPARE: u32 = 1 << 15;
        let mut first = self.kind;
        for (is_set, bit) in [
            (self.class == Class::Unordered, UNORDERED),
            (self.ordered, ORDERED),
            (self.coherent, COHERENT),
            (self.counter, COUNTER_OR_COMPARE),
        ] {
            if is_set {
                first |= bit;
            }
        }
        let second = match self.detail {
            Detail::Typed { component, count } => component | count << 8,
            Detail::Structured { stride, align } => {
                first |= align.trailing_zeros() << 8;
                stride
            }
            Detail::Raw | Detail::Scene => 0,
            Detail::Constant { size } => size,
            Detail::Sampler { compare } => {
                if compare {
                    first |= COUNTER_OR_COMPARE;
                }
                0
            }
        };
        [first, second]
    }
}

/// The type of one resource of a global, and how many the global has.
pub fn one_of(m: &Module<Target>, t: TypeId) -> (Type, u32) {
    match m.ty(t) {
        Type::Array { elem, len, .. } => (m.ty(elem), len),
        Type::RuntimeArray { elem, .. } => (m.ty(elem), u32::MAX),
        t => (t, 1),
    }
}

/// Bytes of a type that describes memory.
pub fn size_of(m: &Module<Target>, t: TypeId) -> u32 {
    match m.ty(t) {
        Type::Array { elem, len, stride } => {
            // The last element does not need the space behind it.
            len.saturating_sub(1)
                .saturating_mul(stride)
                .saturating_add(size_of(m, elem))
        }
        Type::Struct(s) => m.structs[s].memory.map_or(0, |m| m.size),
        t => t.scalar().map_or(0, Scalar::bits) / 8 * t.width().unwrap_or(0),
    }
}

/// The size and the alignment of a type that describes memory.
fn size_align(m: &Module<Target>, t: TypeId, rules: Rules) -> (u32, u32) {
    match m.ty(t) {
        Type::Vector(s, n) => {
            let (base, n) = (s.bits() / 8, n as u32);
            // Only the rules of GLSL round the alignment of a vector up to its size.
            let parts = match rules {
                Rules::Std140 | Rules::Std430 if n == 3 => 4,
                Rules::Std140 | Rules::Std430 => n,
                _ => 1,
            };
            (base * n, base * parts)
        }
        Type::Struct(s) => m.structs[s].memory.map_or((0, 1), |m| (m.size, m.align)),
        Type::Array { elem, len, stride } => {
            (stride.saturating_mul(len), size_align(m, elem, rules).1)
        }
        t => t.scalar().map_or((4, 4), |s| (s.bits() / 8, s.bits() / 8)),
    }
}

impl Emitter<'_> {
    /// Finds the resources that the code names and gives them their numbers.
    pub fn find_resources(&mut self) {
        let mut used = slag_base::Set::new();
        for &i in self.b.order.as_slice() {
            for &v in self.b.args(i) {
                if let Some(g) = self.global_of(v) {
                    used.insert(g);
                }
            }
        }
        for (g, global) in self.m.globals.iter() {
            let is_new = !self.bound.found.contains_key(&g);
            if is_new && used.contains(&g) && one_of(self.m, global.ty).0.is_resource() {
                self.loc = global.span.start;
                self.add_record(g);
            }
        }
        self.loc = Loc::NONE;
    }
    fn add_record(&mut self, id: GlobalId) {
        let m = self.m;
        let g = &m.globals[id];
        let (t, count) = one_of(m, g.ty);
        let mut r = Record {
            global: id,
            in_heap: g.kind == GlobalKind::Heap,
            is_used: true,
            class: Class::Read,
            id: 0,
            kind: 0,
            space: 0,
            first: 0,
            count,
            is_array: matches!(m.ty(g.ty), Type::Array { .. } | Type::RuntimeArray { .. }),
            detail: Detail::Raw,
            coherent: g.coherent,
            counter: false,
            ordered: false,
            wide_atomics: false,
            ty: self.t.int,
            var: None,
        };
        let access = match t {
            Type::Texture(t) => t.access,
            Type::StructuredBuffer { access, .. } | Type::ByteBuffer { access } => access,
            _ => Access::Read,
        };
        if access.writes() {
            r.class = Class::Unordered;
        }
        r.ordered = access == Access::Ordered;
        let prefix = match access {
            Access::Read => "",
            Access::Ordered => "RasterizerOrdered",
            Access::Append => "Append",
            Access::Consume => "Consume",
            Access::MinMip | Access::MipRegion => "Feedback",
            Access::ReadWrite | Access::Write => "RW",
        };
        match t {
            Type::Texture(t) => self.describe_texture(&mut r, &t, prefix),
            Type::StructuredBuffer { elem, rules, .. } => {
                let (size, align) = size_align(self.m, elem, rules);
                let step = if rules == Rules::Std140 {
                    align.max(16)
                } else {
                    align.max(1)
                };
                let stride = size.max(1).div_ceil(step).saturating_mul(step);
                r.kind = kind::STRUCTURED_BUFFER;
                r.detail = Detail::Structured { stride, align };
                let (name, inner) = self.element(elem);
                r.ty = self.bound_type(&text!("class.{prefix}StructuredBuffer<{name}>"), inner);
            }
            Type::ByteBuffer { .. } => {
                r.kind = kind::RAW_BUFFER;
                r.ty = self.bound_type(&text!("struct.{prefix}ByteAddressBuffer"), self.t.int);
            }
            Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } => {
                let size = size_of(self.m, elem);
                r.detail = Detail::Constant { size };
                // Only the numbers of the binding tell the two kinds of buffer apart.
                let is_texture = |b: &Binding| b.class == BindClass::ResourceRegister;
                (r.class, r.kind) = match g.bindings.iter().any(is_texture) {
                    true => (Class::Read, kind::TEXTURE_BUFFER),
                    false => (Class::Constant, kind::CONSTANT_BUFFER),
                };
                let words = Ty::Array(size.div_ceil(4) as u64, self.t.int);
                let words = self.out.add_type(words);
                let name = self.name_of(g.name);
                r.ty = self.bound_type(&name, words);
            }
            Type::Sampler { compare } => {
                r.class = Class::Sampler;
                r.kind = kind::SAMPLER;
                r.detail = Detail::Sampler { compare };
                let name = if compare {
                    "struct.SamplerComparisonState"
                } else {
                    "struct.SamplerState"
                };
                r.ty = self.bound_type(name, self.t.int);
            }
            _ => {
                r.kind = kind::SCENE;
                r.detail = Detail::Scene;
                r.ty = self.bound_type("struct.RaytracingAccelerationStructure", self.t.int);
            }
        }
        let class = match r.class {
            Class::Read => BindClass::ResourceRegister,
            Class::Unordered => BindClass::UnorderedRegister,
            Class::Constant => BindClass::ConstantRegister,
            Class::Sampler => BindClass::SamplerRegister,
        };
        match g.bindings.iter().find(|b| b.class == class) {
            _ if r.in_heap => self.need(6, "resources that a number names"),
            Some(b) => (r.space, r.first) = (b.set, b.index),
            None => self.internal(text!(
                "the resource `{}` has no register",
                self.name_of(g.name)
            )),
        }
        let same = self.bound.declared().filter(|o| o.class == r.class);
        r.id = same.count() as u32;
        self.bound.found.insert(id, self.bound.records.len() as u32);
        self.bound.records.push(r);
    }
    fn describe_texture(&mut self, r: &mut Record, t: &Texture, prefix: &str) {
        let (name, number) = match (t.shape, t.array, t.multisample) {
            (TexShape::D1, false, _) => ("Texture1D", kind::TEXTURE_1D),
            (TexShape::D1, true, _) => ("Texture1DArray", kind::TEXTURE_1D_ARRAY),
            (TexShape::D2, false, false) => ("Texture2D", kind::TEXTURE_2D),
            (TexShape::D2, true, false) => ("Texture2DArray", kind::TEXTURE_2D_ARRAY),
            (TexShape::D2, false, true) => ("Texture2DMS", kind::TEXTURE_2DMS),
            (TexShape::D2, true, true) => ("Texture2DMSArray", kind::TEXTURE_2DMS_ARRAY),
            (TexShape::D3, ..) => ("Texture3D", kind::TEXTURE_3D),
            (TexShape::Cube, false, _) => ("TextureCube", kind::CUBE),
            (TexShape::Cube, true, _) => ("TextureCubeArray", kind::CUBE_ARRAY),
            (TexShape::Buffer, ..) => ("Buffer", kind::TYPED_BUFFER),
            (TexShape::Subpass, ..) => {
                self.unsupported("the attachments of a subpass in DXIL");
                return;
            }
        };
        if t.is_storage() && t.shape == TexShape::Cube {
            self.unsupported("cube textures that a shader writes to in DXIL");
        }
        if t.is_storage() && t.multisample {
            self.need(7, "a multisampled texture that a shader writes to");
        }
        if matches!(
            t.access,
            Access::Append | Access::Consume | Access::MinMip | Access::MipRegion
        ) {
            self.unsupported("textures of this access in DXIL");
        }
        r.kind = number;
        let elem = self.m.ty(t.elem);
        let (Some(s), Some(count)) = (elem.scalar(), elem.width()) else {
            self.unsupported("textures of anything but numbers in DXIL");
            return;
        };
        if s.bits() == 64 && count > 1 || s == Scalar::F64 {
            self.unsupported("textures of numbers with 64 bits in DXIL");
        }
        let component = match (s, t.norm) {
            (Scalar::F32, Some(Norm::Snorm)) => SNORM_F32,
            (Scalar::F32, Some(Norm::Unorm)) => UNORM_F32,
            (Scalar::F16, Some(Norm::Snorm)) => SNORM_F16,
            (Scalar::F16, Some(Norm::Unorm)) => UNORM_F16,
            _ => component(s),
        };
        r.detail = Detail::Typed { component, count };
        let (name_of_elem, inner) = self.element(t.elem);
        r.ty = self.bound_type(&text!("class.{prefix}{name}<{name_of_elem}>"), inner);
    }
    /// The name of an element as metadata spells it, and a type of the same shape.
    fn element(&mut self, t: TypeId) -> (Text, TyId) {
        match self.m.ty(t) {
            Type::Scalar(s) => (spelling(s).into(), self.t.scalar(s)),
            Type::Vector(s, n) => {
                let elem = self.t.scalar(s);
                (
                    text!("vector<{}, {n}> ", spelling(s)),
                    self.out.add_type(Ty::Vector(n as u32, elem)),
                )
            }
            Type::Struct(s) => {
                let name = self.name_of(self.m.structs[s].name);
                let words = Ty::Array(size_of(self.m, t).div_ceil(4) as u64, self.t.int);
                let words = self.out.add_type(words);
                let inner = self.bound_type(&text!("struct.{name}"), words);
                (name, inner)
            }
            _ => {
                let words = Ty::Array(size_of(self.m, t).div_ceil(4) as u64, self.t.int);
                (text!("array"), self.out.add_type(words))
            }
        }
    }
    /// A named type around `inner`. Another one of the same name gets a number behind it, as LLVM would do.
    fn bound_type(&mut self, name: &str, inner: TyId) -> TyId {
        let mut full: Text = name.into();
        let mut n = 0;
        loop {
            let ty = self.known_struct(&full, list![inner]);
            match self.bound.types.get(&full) {
                Some(&old) if old != ty => {
                    n += 1;
                    full = text!("{name}.{n}");
                }
                Some(_) => return ty,
                None => {
                    self.bound.types.insert(full, ty);
                    return ty;
                }
            }
        }
    }
    /// The handle of a resource, made here or at the start of the function.
    pub fn handle(&mut self, g: GlobalId, index: Value, nonuniform: bool) -> Option<Handle> {
        let Some(&record) = self.bound.found.get(&g) else {
            self.internal(text!("a resource was not found before its use"));
            return None;
        };
        let known = self.out.as_int(index);
        if let Some(n) = known
            && let Some(&value) = self.bound.ready.get(&(record, n as u32))
        {
            return Some(Handle { record, value });
        }
        let value = match known {
            Some(n) => {
                // The code that needs it next may be anywhere.
                let v = self.in_prologue(|e| e.make_handle(record, index, false));
                self.bound.ready.insert((record, n as u32), v);
                v
            }
            None => self.make_handle(record, index, nonuniform),
        };
        Some(Handle { record, value })
    }
    fn make_handle(&mut self, record: u32, index: Value, nonuniform: bool) -> Value {
        let r = &self.bound.records[record as usize];
        if r.in_heap {
            let is_sampler = self.bit(r.class == Class::Sampler);
            let nonuniform = self.bit(nonuniform);
            let args = [index, is_sampler, nonuniform];
            let handle = self.dx_call(op::CREATE_HANDLE_FROM_HEAP, self.t.void, &args);
            return self.annotate(record, handle);
        }
        if self.options.library {
            return self.make_library_handle(record, index, nonuniform);
        }
        let (class, id, first, last, space) = (r.class, r.id, r.first, r.last(), r.space);
        let first_value = self.int(first);
        let index = self.bin(super::ir::Binary::Add, index, first_value);
        let class = self.byte(class as u32);
        let nonuniform = self.bit(nonuniform);
        let void = self.t.void;
        if self.minor < 6 {
            let id = self.int(id);
            let v = self.dx_call(op::CREATE_HANDLE, void, &[class, id, index, nonuniform]);
            if let Value::Inst(i) = v {
                self.bound.made.insert(i, record);
            }
            return v;
        }
        let ty = self.binding_type();
        let parts = list![self.int(first), self.int(last), self.int(space), class];
        let binding = self.out.add_const(LlConst::Aggregate(ty, parts));
        let args = [binding, index, nonuniform];
        let handle = self.dx_call(op::CREATE_HANDLE_FROM_BINDING, void, &args);
        self.annotate(record, handle)
    }
    /// Tells what the resource behind a handle is.
    pub fn annotate(&mut self, record: u32, handle: Value) -> Value {
        let properties = self.properties(record);
        let args = [handle, properties];
        let v = self.dx_call(op::ANNOTATE_HANDLE, self.t.void, &args);
        if let Value::Inst(i) = v {
            self.bound.made.insert(i, record);
        }
        v
    }
    fn properties(&mut self, record: u32) -> Value {
        let words = self.bound.records[record as usize].properties();
        let ty = self.properties_type();
        let words = words.iter().map(|&w| self.int(w)).collect();
        self.out.add_const(LlConst::Aggregate(ty, words))
    }
    /// Writes the properties next to the handles again. Some are known only after the whole code.
    pub fn finish_properties(&mut self, f: &mut Function) {
        if self.minor < 6 {
            return;
        }
        let made: List<(LlInst, u32)> = self.bound.made.iter().map(|(&i, &r)| (i, r)).collect();
        for (i, record) in made {
            let p = self.properties(record);
            let args = f.insts[i].args;
            if let Some(a) = f.args.get_mut(args.0 as usize + 2) {
                *a = p;
            }
        }
    }
    /// Forgets the resources that no code uses any more, so that the host need not bind them.
    /// Finds the resources that the shader still uses.
    pub fn drop_resources(&mut self, f: &Function) {
        let mut used = match &self.before {
            Some(before) => before.used.clone(),
            None => slag_base::Set::new(),
        };
        for i in f.blocks.iter().flat_map(|b| b.1) {
            if let Some(&r) = self.bound.made.get(i) {
                used.insert(r);
            }
        }
        for (k, r) in self.bound.records.iter_mut().enumerate() {
            r.is_used = used.contains(&(k as u32));
        }
        self.count_resources();
    }
    /// Writes the numbers of resources into their handles, which have them before shader model 6.6.
    pub fn number_handles(&mut self, f: &mut Function) {
        if self.minor >= 6 || self.options.library {
            return;
        }
        let used: List<LlInst> = f.blocks.iter().flat_map(|b| b.1).copied().collect();
        for i in used {
            if let Some(&r) = self.bound.made.get(&i)
                && let r = &self.bound.records[r as usize]
                && !r.in_heap
            {
                let id = r.id;
                f.args[f.insts[i].args.0 as usize + 2] = self.int(id);
            }
        }
    }
    /// Numbers the resources of each class that are in use.
    pub fn count_resources(&mut self) {
        let mut next: Map<Class, u32> = Map::new();
        let bound = self.bound.records.iter_mut();
        for r in bound.filter(|r| r.is_used && !r.in_heap) {
            let n = next.get_or_insert_with(r.class, || 0);
            r.id = *n;
            *n += 1;
        }
    }
    pub fn record(&self, h: &Handle) -> &Record {
        &self.bound.records[h.record as usize]
    }
    pub fn record_mut(&mut self, h: &Handle) -> &mut Record {
        &mut self.bound.records[h.record as usize]
    }

    /// The node with all resources, or none if there are none.
    pub fn resource_metadata(&mut self) -> Option<MdId> {
        self.bound.declared().next()?;
        let mut lists = List::new();
        for class in Class::ALL {
            let of_class: List<Record> = self
                .bound
                .declared()
                .filter(|r| r.class == class)
                .cloned()
                .collect();
            if of_class.is_empty() {
                lists.push(None);
                continue;
            }
            let nodes = of_class.iter().map(|r| Some(self.record_node(r))).collect();
            lists.push(Some(self.out.md_node(nodes)));
        }
        Some(self.out.md_node(lists))
    }
    /// The type of all that a global has, if this is the type of one of them.
    pub fn all_of(&mut self, is_array: bool, count: u32, one: TyId) -> TyId {
        match count {
            _ if !is_array => one,
            u32::MAX => self.out.add_type(Ty::Array(0, one)),
            n => self.out.add_type(Ty::Array(n as u64, one)),
        }
    }
    fn record_node(&mut self, r: &Record) -> MdId {
        let ty = self.all_of(r.is_array, r.count, r.ty);
        let ptr = self.out.ptr(ty, 0);
        let symbol = match r.var {
            Some(v) if self.out.vars[v].ptr == ptr => Value::Var(v),
            Some(v) => {
                let cast = LlConst::Cast(ptr, Cast::Bitcast, Value::Var(v));
                self.out.add_const(cast)
            }
            None => self.undef(ptr),
        };
        let name = self.name_of(self.m.globals[r.global].name);
        let mut items = list![
            Some(self.out.md_int(32, r.id)),
            Some(self.out.md_value(ptr, symbol)),
            Some(self.out.md_text(&name)),
            Some(self.out.md_int(32, r.space)),
            Some(self.out.md_int(32, r.first)),
            Some(self.out.md_int(32, r.count)),
        ];
        match r.class {
            Class::Read => {
                items.push(Some(self.out.md_int(32, r.kind)));
                items.push(Some(self.out.md_int(32, 0)));
            }
            Class::Unordered => {
                items.push(Some(self.out.md_int(32, r.kind)));
                for b in [r.coherent, r.counter, r.ordered] {
                    items.push(Some(self.out.md_int(1, b as u32)));
                }
            }
            Class::Constant | Class::Sampler => {
                let n = match r.detail {
                    Detail::Constant { size } => size,
                    Detail::Sampler { compare } => compare as u32,
                    _ => 0,
                };
                items.push(Some(self.out.md_int(32, n)));
            }
        }
        // Pairs of a tag and a value.
        const ELEMENT_TYPE: u32 = 0;
        const STRIDE: u32 = 1;
        const WIDE_ATOMICS: u32 = 3;
        let mut more = List::new();
        let mut add = |e: &mut Self, tag: u32, value: MdId| {
            more.push(Some(e.out.md_int(32, tag)));
            more.push(Some(value));
        };
        match r.detail {
            Detail::Typed { component, .. } => {
                let v = self.out.md_int(32, component);
                add(self, ELEMENT_TYPE, v);
            }
            Detail::Structured { stride, .. } => {
                let v = self.out.md_int(32, stride);
                add(self, STRIDE, v);
            }
            Detail::Constant { .. } if r.class == Class::Read => {
                let v = self.out.md_int(32, component(Scalar::U32));
                add(self, ELEMENT_TYPE, v);
            }
            Detail::Scene => {
                let v = self.out.md_int(32, component(Scalar::I32));
                add(self, ELEMENT_TYPE, v);
            }
            _ => {}
        }
        if r.wide_atomics {
            let v = self.out.md_int(1, 1);
            add(self, WIDE_ATOMICS, v);
        }
        items.push(if more.is_empty() {
            None
        } else {
            Some(self.out.md_node(more))
        });
        self.out.md_node(items)
    }
}

const SNORM_F16: u32 = 11;
const UNORM_F16: u32 = 12;
const SNORM_F32: u32 = 13;
const UNORM_F32: u32 = 14;

/// The name of a scalar in the types that metadata names.
fn spelling(s: Scalar) -> &'static str {
    match s {
        Scalar::Bool => "bool",
        Scalar::I8 => "int8_t",
        Scalar::U8 => "uint8_t",
        Scalar::I16 => "short",
        Scalar::U16 => "unsigned short",
        Scalar::I32 => "int",
        Scalar::U32 => "unsigned int",
        Scalar::I64 => "long long",
        Scalar::U64 => "unsigned long long",
        Scalar::F16 => "half",
        Scalar::F32 => "float",
        Scalar::F64 => "double",
        Scalar::E4M3 | Scalar::E5M2 | Scalar::BFloat16 => s.name(),
    }
}
