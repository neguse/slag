//! Where data and resources go: offsets, bindings, and the reflection that tells the host about them.
//!
//! There is one calculation for each question. Passes, emitters, the interpreter and reflection all use its answer.
//!
//! [`assign`] lays out all parameters of a module. [`Layouts`] is the result, and [`Layouts::of`] adds types to it.
//! [`reflect::Reflection`] is the same result as records for a host, and [`json`] writes them in the form of upstream.
#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod bind;
mod bound;
mod entry;
mod held;
pub mod json;
pub mod reflect;
pub mod rules;
mod size;
mod starts;
mod types;

pub use bound::Bound;
use rules::{Family, RuleSet, Style};
pub use size::Size;
use slag_base::{Diags, List, Map, Name, Names, Set, Span, Table, id};
use slag_ir::*;
pub use starts::Starts;
use types::{Builder, Key, Made};

id!(LayoutId);

/// The kinds of space that something can take up.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Class {
    /// Bytes of a buffer.
    Bytes,
    /// Numbers of one binding class.
    Bind(BindClass),
    /// Whole descriptor sets or register spaces.
    Set,
    /// An offset only: how many sets to add for everything inside.
    SetBase,
    /// Locations between stages.
    Input,
    Output,
    Specialization,
    /// Members of a Metal argument buffer, which counts values and resources alike.
    Slot,
    RayPayload,
    HitAttribute,
    CallablePayload,
    /// Types that the host can choose for the values of an interface. All elements of an array share one.
    ObjectType,
    /// Values of an interface that the host can fill in.
    Object,
}

/// How much of one class something takes up.
///
/// The count is zero only for the class of a register that the source gives to a parameter which does not need it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Use {
    pub class: Class,
    pub count: Size,
}

/// A place inside a parent, for one class.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Offset {
    pub class: Class,
    pub index: Size,
    pub set: u32,
}

/// What a layout belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Var {
    /// The contents of a buffer, or the buffer itself.
    None,
    /// A member of a struct, by its position in the definition.
    Field(StructId, u32),
    Global(GlobalId),
    /// A parameter of the function of an entry point.
    Param(EntryId, u32),
    Result(EntryId),
}

/// The name by which stages and the hardware know a value.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Semantic {
    pub name: Name,
    pub index: u32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct VarLayout {
    pub var: Var,
    pub layout: LayoutId,
    /// Relative to the parent. For a global these are its bindings.
    pub offsets: List<Offset>,
    pub semantic: Option<Semantic>,
    /// The source says which location this has. The set of the offset is its second number.
    pub is_placed: bool,
}

impl VarLayout {
    pub(crate) fn anonymous(layout: LayoutId, offsets: List<Offset>) -> VarLayout {
        VarLayout {
            var: Var::None,
            layout,
            offsets,
            semantic: None,
            is_placed: false,
        }
    }
    pub fn offset(&self, class: Class) -> Option<Offset> {
        self.offsets.iter().copied().find(|o| o.class == class)
    }
    /// Where the bytes start.
    pub fn bytes(&self) -> Size {
        self.offset(Class::Bytes).map_or(Size::ZERO, |o| o.index)
    }
    pub fn location(&self) -> Option<u32> {
        self.offset(Class::Input)
            .or(self.offset(Class::Output))
            .and_then(|o| o.index.small())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Shape {
    /// A scalar, or a resource without contents that have a layout.
    Leaf,
    /// `stride` is the distance between the components in bytes.
    Vector { stride: u64 },
    /// `stride` is the distance in bytes between rows or columns, whichever are stored whole, and `lines` how many of them there are.
    Matrix { stride: u64, lines: u32 },
    /// The fields in the order in which they were placed. [`Layouts::field`] finds one by its position in the source.
    Struct(List<VarLayout>),
    /// `stride` counts bytes. For registers of Direct3D and Metal the element has the places of the first element,
    /// and the members of the others follow member by member.
    Array { elem: LayoutId, stride: u64 },
    /// A constant buffer or parameter block: what it binds for itself, and its contents.
    Container {
        block: bool,
        own: VarLayout,
        contents: VarLayout,
        /// The contents counted from the start of the container, which is what `contents` says for each member at once.
        shifted: LayoutId,
    },
    /// A structured buffer.
    /// The counter of an append or consume buffer has the number after the one of the buffer, except on Direct3D, which has none.
    Buffer { elem: LayoutId },
    /// [`Layouts::pointee`] gives the layout behind it.
    Pointer(TypeId, Space),
    /// The vertices that a geometry shader writes. The type is that of one vertex.
    Stream { vertex: LayoutId },
}

/// The layout of a type under one set of rules.
#[derive(Clone, PartialEq, Debug)]
pub struct TypeLayout {
    /// `None` for what has no type in the module, such as the struct of all parameters.
    pub ty: Option<TypeId>,
    pub origin: Origin,
    /// The rules for the bytes. Never [`Rules::Target`].
    pub rules: Rules,
    pub uses: List<Use>,
    /// Alignment in bytes, for what is stored in buffers.
    pub align: u32,
    pub shape: Shape,
}

impl TypeLayout {
    pub fn count(&self, class: Class) -> Size {
        types::count_of(&self.uses, class)
    }
    pub fn size(&self) -> Size {
        self.count(Class::Bytes)
    }
    /// The bytes from one value of the type to the next in a buffer. The size may end before that.
    pub fn step(&self) -> Size {
        let align = self.align.max(Style::of(self.rules).array_align as u32);
        self.size().round_up(align as u64)
    }
    /// Whether the sets that it takes up hold nothing else.
    fn takes_whole_sets(&self) -> bool {
        match self.shape {
            Shape::Container { block, .. } => block,
            Shape::Array { .. } => self.uses.iter().any(|u| u.count == Size::UNBOUNDED),
            _ => false,
        }
    }
}

/// Moves the numbers of a register class of Direct3D to make room, as `-fvk-t-shift` does.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Shift {
    /// One of the four register classes.
    pub class: BindClass,
    /// The descriptor set or register space for which it holds. `None` for all without a shift of their own.
    pub set: Option<u32>,
    pub by: i32,
}

/// What the host decides about layouts.
///
/// Rules for whole classes of buffers are in the [`Platform`]. The order of matrices is a part of their types.
/// A Direct3D platform of version 0.0 is one for which nobody chose a shader model. It has no register spaces.
#[derive(Clone, PartialEq, Debug)]
pub struct Options {
    pub platform: Platform,
    /// These hold for every target that numbers its bindings.
    pub shifts: List<Shift>,
    /// The index and set of the buffer with the loose uniforms. The set is the register space on Direct3D.
    pub globals: Option<(u32, u32)>,
    /// The first descriptor set in which to look for a place for bindless descriptors.
    pub bindless_set: Option<u32>,
    /// HLSL says where a parameter is bound only if the source does. The compiler of HLSL chooses the other places.
    pub only_named: bool,
}

impl Options {
    pub fn new(platform: Platform) -> Options {
        Options {
            platform,
            shifts: List::new(),
            globals: None,
            bindless_set: None,
            only_named: false,
        }
    }
    fn has_descriptors(&self) -> bool {
        self.platform.lang.is_khronos() || self.platform.lang == Lang::Wgsl
    }
    /// Whether what a parameter takes up has a number. The interpreter finds everything by its offset in bytes.
    fn has_numbers(&self) -> bool {
        self.platform.lang != Lang::Interp
    }
    fn has_shifts(&self) -> bool {
        self.has_numbers() && !self.shifts.is_empty()
    }
    /// Whether the descriptors of a class are counted as registers, because the host moves them apart from the others.
    fn has_shift(&self, class: BindClass) -> bool {
        self.has_descriptors() && self.shifts.iter().any(|s| s.class == class)
    }
    /// How far the numbers of a class move.
    /// All buffers in Metal share one kind of number, which moves with the registers of constant buffers.
    fn shift(&self, class: BindClass, set: u32) -> Option<i32> {
        let class = match class {
            BindClass::MetalBuffer => BindClass::ConstantRegister,
            BindClass::MetalTexture => BindClass::ResourceRegister,
            BindClass::MetalSampler => BindClass::SamplerRegister,
            c => c,
        };
        let find = |set| {
            // The last word of the host counts.
            let mut all = self.shifts.iter().rev();
            all.find(|s| s.class == class && s.set == set).map(|s| s.by)
        };
        match self.has_numbers() {
            true => find(Some(set)).or(find(None)),
            false => None,
        }
    }
    /// Whether a parameter block can have a set for itself.
    fn has_sets(&self) -> bool {
        self.has_descriptors() || self.platform.lang.is_d3d() && self.platform.version >= (5, 1)
    }
}

/// The parameters that belong to the whole module or to one entry point.
#[derive(Clone, PartialEq, Debug)]
pub struct Scope {
    /// A struct with all of them as fields, in the order of the source.
    pub fields: LayoutId,
    /// The buffer around the loose data among them, when there is any. Its contents are `fields`.
    pub buffer: Option<LayoutId>,
    /// Where the buffer is bound. For an entry point, also where its other parameters start.
    pub offsets: List<Offset>,
}

/// What an entry point takes and returns.
#[derive(Clone, PartialEq, Debug)]
pub struct EntryLayout {
    pub scope: Scope,
    /// In the order of the source. Uniform parameters are counted from the start of the scope.
    pub params: List<VarLayout>,
    /// The variables of the program that parameters stand for, with the numbers of these parameters.
    /// The host finds them among the variables, or not at all when they are built into the language.
    pub variables: List<(u32, GlobalId)>,
    pub result: Option<VarLayout>,
    /// Whether an input makes the fragment shader run once for each sample.
    pub sample_rate: bool,
}

/// All layouts of a module for one platform.
#[derive(Clone, Debug)]
pub struct Layouts {
    pub options: Options,
    pub types: Table<LayoutId, TypeLayout>,
    /// Data has only [`Class::Bytes`], which count from the start of the buffer in `scope` or in that of the entry point.
    pub globals: Table<GlobalId, VarLayout>,
    /// The parameters that every entry point can use.
    pub scope: Scope,
    pub entries: Table<EntryId, EntryLayout>,
    /// For Direct3D, the places that variables between stages have in the source. The stages know each other's values by them.
    pub named: Map<GlobalId, VarLayout>,
    /// The descriptor set that is left for bindless descriptors.
    pub bindless_set: Option<u32>,
    /// Whether a handle is in something that the host or another stage fills.
    has_handles: bool,
    /// The parameters whose places the output does not name.
    open: Set<GlobalId>,
    cache: Map<Key, Made>,
    /// Layouts that were asked for on the way and are still missing.
    later: List<Key>,
}

/// Decides every offset and binding, writes the bindings into the globals, and reports conflicts between explicit ones.
///
/// Every parameter keeps its number whether it is used or not, so this has to run before unused ones are removed.
pub fn assign<P: Expanded>(
    module: &mut Module<P>,
    platform: &Platform,
    names: &Names,
    diags: &mut Diags,
) -> Layouts {
    assign_with(module, &Options::new(*platform), names, diags)
}

/// [`assign`] with all that a host can choose.
pub fn assign_with<P: Expanded>(
    module: &mut Module<P>,
    options: &Options,
    names: &Names,
    diags: &mut Diags,
) -> Layouts {
    let mut layouts = Layouts::new(options.clone());
    bind::assign(module, options, names, diags, &mut layouts);
    if options.only_named {
        let has_name = |g: &Global| {
            let places = g.note.map(|n| &module.notes[n].places);
            let mut places = places.into_iter().flatten();
            places.any(|p| matches!(p.at, At::Register { .. }))
        };
        let all = module.globals.iter();
        layouts.open = all
            .filter(|(_, g)| !has_name(g))
            .map(|(id, _)| id)
            .collect();
    }
    for id in module.globals.ids() {
        match &mut module.globals[id].kind {
            GlobalKind::Param => module.globals[id].bindings = layouts.binding(id, &[]),
            GlobalKind::Specialization(number) => {
                if let Some(o) = layouts.globals[id].offset(Class::Specialization) {
                    *number = o.index.small().unwrap_or(GlobalKind::UNNUMBERED);
                }
            }
            _ => {}
        }
    }
    layouts
}

impl Layouts {
    /// No layouts yet. [`Layouts::of`] adds those of single types.
    pub fn new(options: Options) -> Layouts {
        let mut types = Table::new();
        let nothing = types.push(TypeLayout {
            ty: None,
            origin: Origin::Same,
            rules: Rules::Scalar,
            uses: List::new(),
            align: 1,
            shape: Shape::Struct(List::new()),
        });
        Layouts {
            options,
            types,
            globals: Table::new(),
            scope: Scope {
                fields: nothing,
                buffer: None,
                offsets: List::new(),
            },
            entries: Table::new(),
            named: Map::new(),
            bindless_set: None,
            has_handles: false,
            open: Set::new(),
            cache: Map::new(),
            later: List::new(),
        }
    }
    /// How many types the host can choose for the values of interfaces in something.
    /// It cannot choose one for the elements of a structured buffer.
    pub fn choosable(&self, id: LayoutId) -> u64 {
        let all = self.types[id].count(Class::ObjectType);
        if all.is_zero() {
            return 0;
        }
        match &self.types[id].shape {
            Shape::Struct(fields) => {
                let inside: u64 = fields.iter().map(|f| self.choosable(f.layout)).sum();
                // The struct for a value of an interface has no field with one.
                let own = fields
                    .iter()
                    .all(|f| self.types[f.layout].count(Class::ObjectType).is_zero());
                inside + own as u64
            }
            Shape::Array { elem, .. } => self.choosable(*elem),
            Shape::Container { contents, .. } => self.choosable(contents.layout),
            _ => 0,
        }
    }
    /// The layout of a type in a buffer with these rules. [`Rules::Target`] stands for a constant buffer of the target.
    ///
    /// The module may have gained types since the layouts were made.
    pub fn of<P: Expanded>(
        &mut self,
        module: &Module<P>,
        ty: TypeId,
        rules: Rules,
        diags: &mut Diags,
    ) -> LayoutId {
        let mut set = Family::of(self.options.platform.lang).constant(Rules::Target, &self.options);
        if rules != Rules::Target {
            set.values = rules::Values::Bytes(rules);
        }
        self.with_rules(module, ty, set, diags)
    }
    /// The layout of what a pointer points to, which is the same wherever the pointer is.
    ///
    /// The module may have gained this pointer since the layouts were made.
    pub fn of_pointee<P: Expanded>(
        &mut self,
        module: &Module<P>,
        to: TypeId,
        space: Space,
        diags: &mut Diags,
    ) -> LayoutId {
        let set = Family::of(self.options.platform.lang).pointee(space, &self.options);
        self.with_rules(module, to, set, diags)
    }
    fn with_rules<P: Expanded>(
        &mut self,
        module: &Module<P>,
        ty: TypeId,
        set: RuleSet,
        diags: &mut Diags,
    ) -> LayoutId {
        let options = self.options.clone();
        let mut builder = Builder {
            module,
            options: &options,
            out: self,
            diags,
            span: Span::NONE,
            depth: 0,
            lost: false,
        };
        builder.layout(ty, Origin::Same, set).id
    }
    /// The same, if something has asked for it before.
    pub fn pointee(&self, to: TypeId, space: Space, origin: Origin) -> Option<LayoutId> {
        let set = Family::of(self.options.platform.lang).pointee(space, &self.options);
        self.cache.get(&(to, origin.in_memory(), set)).map(|m| m.id)
    }
    /// The rules for what is loaded from a raw buffer or stored there.
    pub fn raw_rules(&self) -> Rules {
        let platform = &self.options.platform;
        // The other rules are only for Khronos, but the one option for raw buffers holds everywhere.
        match platform.storage_rules {
            Some(r) if platform.lang.is_khronos() || r == Rules::Std430 => r,
            _ => Rules::Scalar,
        }
    }
    /// The layout of a type by [`Layouts::raw_rules`].
    pub fn raw<P: Expanded>(
        &mut self,
        module: &Module<P>,
        ty: TypeId,
        diags: &mut Diags,
    ) -> LayoutId {
        let set = Family::of(self.options.platform.lang).raw(self.raw_rules(), &self.options);
        self.with_rules(module, ty, set, diags)
    }
    /// The layout that counts bytes. In a Metal argument buffer, that of the parameter itself counts members.
    pub fn in_bytes(&self, id: LayoutId) -> LayoutId {
        let t = &self.types[id];
        let members = t.ty.filter(|_| !t.count(Class::Slot).is_zero());
        members
            .and_then(|ty| self.argument_bytes(ty, t.origin))
            .unwrap_or(id)
    }
    /// The bytes of something inside a Metal argument buffer, for hosts that write such buffers without an encoder.
    pub fn argument_bytes(&self, ty: TypeId, origin: Origin) -> Option<LayoutId> {
        self.cache
            .get(&(ty, origin, RuleSet::ARGUMENT_BYTES))
            .map(|m| m.id)
    }
    /// The layout of a type inside of a value of an interface, counted from the end of the header.
    pub fn inside(&self, ty: TypeId) -> Option<LayoutId> {
        let key = (ty, Origin::Same, RuleSet::INSIDE);
        self.cache.get(&key).map(|m| m.id)
    }
    /// A field of a struct by its position in the definition. Arrays and buffers around the struct are looked through.
    pub fn field(&self, layout: LayoutId, field: u32) -> Option<&VarLayout> {
        match &self.types[layout].shape {
            Shape::Struct(fields) => fields.iter().find(|f| match f.var {
                Var::Field(_, i) => i == field,
                _ => false,
            }),
            Shape::Array { elem, .. } | Shape::Buffer { elem } => self.field(*elem, field),
            Shape::Container { contents, .. } => self.field(contents.layout, field),
            _ => None,
        }
    }
    /// What a register is for the target. Shifted registers are descriptors as soon as they have their final numbers.
    pub fn bound(&self, class: BindClass) -> BindClass {
        match class {
            BindClass::ConstantRegister
            | BindClass::ResourceRegister
            | BindClass::UnorderedRegister
            | BindClass::SamplerRegister
                if self.options.has_descriptors() =>
            {
                BindClass::Descriptor
            }
            c => c,
        }
    }
    /// The binding of the resource that is reached from a global through these fields. Arrays and buffers do not count as steps.
    ///
    /// Data has none, and neither does a path that leads nowhere.
    /// A texture with a sampler has two where the target separates them, the texture first.
    pub fn binding(&self, global: GlobalId, path: &[u32]) -> List<Binding> {
        let Some(var) = self.globals.get(global) else {
            return List::new();
        };
        let mut at = Place::default();
        at.enter(var);
        let mut layout = var.layout;
        for &step in path {
            loop {
                match &self.types[layout].shape {
                    Shape::Array { elem, .. } => layout = *elem,
                    // The content of a block can be a buffer with the struct.
                    shape @ Shape::Container { contents, .. } => {
                        at.enter_container(shape);
                        layout = contents.layout;
                    }
                    Shape::Struct(_) => break,
                    _ => return List::new(),
                }
            }
            let Some(field) = self.field(layout, step) else {
                return List::new();
            };
            at.enter(field);
            layout = field.layout;
        }
        let mut out = List::new();
        let mut inner = layout;
        let is_bound = |u: &&Use| matches!(u.class, Class::Bind(_)) && !u.count.is_zero();
        let uses = loop {
            while let Shape::Array { elem, .. } = self.types[inner].shape {
                inner = elem;
            }
            let shape = &self.types[inner].shape;
            match shape {
                Shape::Struct(_) => return out,
                // The whole content of a block can be a resource, and then the block needs no buffer.
                Shape::Container { own, contents, .. }
                    if !self.types[own.layout].uses.iter().any(|u| is_bound(&u)) =>
                {
                    at.enter_container(shape);
                    inner = contents.layout;
                }
                Shape::Container { own, .. } => {
                    at.enter_own(shape);
                    break &self.types[own.layout].uses;
                }
                _ => break &self.types[inner].uses,
            }
        };
        for u in uses.iter().filter(is_bound) {
            let Class::Bind(class) = u.class else {
                continue;
            };
            let (index, set) = at.of(u.class);
            let class = self.bound(class);
            let index = index.small().unwrap_or(u32::MAX);
            let is_open = self.open.contains(&global);
            out.push(Binding {
                class,
                set,
                index,
                is_open,
            });
            let split = self.types[inner].uses.len() == 1
                && u.count == Size::new(2)
                && matches!(self.types[inner].shape, Shape::Leaf);
            if split {
                out.push(Binding {
                    class,
                    set,
                    index: index.saturating_add(1),
                    is_open,
                });
            }
        }
        out
    }
}

/// Where a walk through fields has arrived, counted from the start of everything.
#[derive(Clone, Default)]
pub(crate) struct Place {
    offsets: List<Offset>,
    /// The set of the ordinary resources here.
    set: u32,
}

impl Place {
    pub(crate) fn of(&self, class: Class) -> (Size, u32) {
        let o = self.offsets.iter().find(|o| o.class == class);
        o.map_or((Size::ZERO, self.set), |o| (o.index, o.set + self.set))
    }
    pub(crate) fn enter(&mut self, var: &VarLayout) {
        let sets = self.of(Class::Set).0;
        let mut next = List::new();
        for o in &var.offsets {
            let old = self.offsets.iter().find(|p| p.class == o.class);
            next.push(Offset {
                class: o.class,
                index: o.index + old.map_or(Size::ZERO, |p| p.index),
                set: o.set + old.map_or(0, |p| p.set),
            });
        }
        if let Some(base) = var.offset(Class::SetBase) {
            self.set = (sets + base.index).small().unwrap_or(u32::MAX);
        }
        self.offsets = next;
    }
    /// Moves to the buffer that a container binds for itself.
    pub(crate) fn enter_own(&mut self, shape: &Shape) {
        let Shape::Container { own, .. } = shape else {
            return;
        };
        self.enter_set(own);
    }
    pub(crate) fn enter_container(&mut self, shape: &Shape) {
        let Shape::Container { own, contents, .. } = shape else {
            return;
        };
        self.enter_set(own);
        self.enter(contents);
    }
    fn enter_set(&mut self, own: &VarLayout) {
        if own.offset(Class::SetBase).is_some() {
            self.set = self.of(Class::Set).0.small().unwrap_or(u32::MAX);
            // Numbers start again in the set of the block. Only the count of sets goes on.
            self.offsets.retain(|o| o.class == Class::Set);
        }
    }
}
