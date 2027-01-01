//! The layout of types. One calculation serves every target.

use crate::rules::*;
use crate::size::Size;
use crate::{Class, LayoutId, Layouts, Offset, Options, Shape, TypeLayout, Use, Var, VarLayout};
use slag_base::{Code, Diag, Diags, List, Map, Severity, Span, text};
use slag_ir::*;

/// How deep types may contain each other. Deeper ones are reported, so that a request cannot exhaust the stack.
///
/// The values of a program have 128 levels at most, and the buffers around them are some more.
pub const MAX_DEPTH: u32 = 136;
/// The reflection lists each value of an interface, and structs that contain others twice can have any number of them.
const MAX_OBJECTS: u64 = 1 << 16;

/// The source puts a field where it cannot be. Upstream says nothing, and the compilers of the targets refuse the output.
const BAD_PLACE: Code = Code::own(700);

/// What the layout of a type is asked for with.
pub type Key = (TypeId, Origin, RuleSet);

/// A layout, and what an array or struct around it sees.
#[derive(Clone, Copy, Debug)]
pub struct Made {
    pub id: LayoutId,
    pub info: Info,
}

/// How many elements an array has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Length {
    Known(u32),
    /// The host sets it when it makes the pipeline, so the layout does not know it. The elements themselves are in this place.
    Late,
    /// Nothing in the program says it. For a CPU the address of the elements and their number are in this place.
    Open,
}

impl Length {
    fn count(self) -> Size {
        match self {
            Length::Known(n) => n.into(),
            Length::Late | Length::Open => Size::UNBOUNDED,
        }
    }
}

pub fn add_use(uses: &mut List<Use>, class: Class, count: Size) {
    if count.is_zero() {
        return;
    }
    match uses.iter_mut().find(|u| u.class == class) {
        Some(u) => u.count += count,
        None => uses.push(Use { class, count }),
    }
}

pub fn count_of(uses: &[Use], class: Class) -> Size {
    uses.iter()
        .find(|u| u.class == class)
        .map_or(Size::ZERO, |u| u.count)
}

/// The place for a class, added when it is missing.
pub fn offset_mut(offsets: &mut List<Offset>, class: Class) -> &mut Offset {
    let at = match offsets.iter().position(|o| o.class == class) {
        Some(at) => at,
        None => {
            offsets.push(Offset {
                class,
                index: Size::ZERO,
                set: 0,
            });
            offsets.len() - 1
        }
    };
    &mut offsets[at]
}

/// Registers of Direct3D and Metal, whose numbers in an array of structs run over the array first.
fn is_register(class: Class) -> bool {
    use BindClass::*;
    matches!(
        class,
        Class::Bind(
            ConstantRegister
                | ResourceRegister
                | UnorderedRegister
                | SamplerRegister
                | MetalBuffer
                | MetalTexture
                | MetalSampler
        )
    )
}

/// Collects the fields of a struct.
pub struct Fields {
    style: Option<Style>,
    pub size: Size,
    pub align: u32,
    pub uses: List<Use>,
    pub vars: List<VarLayout>,
}

impl Fields {
    pub fn new(values: Values) -> Fields {
        let style = match values {
            Values::Bytes(r) => Some(Style::of(r)),
            _ => None,
        };
        Fields {
            style,
            size: Size::ZERO,
            align: style.map_or(1, |s| s.struct_align as u32),
            uses: List::new(),
            vars: List::new(),
        }
    }
    /// Reserves bytes and says where they start.
    pub fn place(&mut self, info: Info) -> Size {
        if info.size.is_zero() {
            return self.size;
        }
        self.align = self.align.max(info.align);
        let mut at = self.size.round_up(info.align as u64);
        if self.style.is_some_and(|s| s.rows) {
            let last = at + info.size;
            let same_row = match (at.finite(), last.finite()) {
                (Some(a), Some(b)) => a / 16 == (b - 1) / 16,
                _ => false,
            };
            if !same_row {
                at = at.round_up(16);
            }
        }
        self.size = at + info.size;
        at
    }
    /// Adds a field after the others.
    pub fn add(&mut self, layouts: &Layouts, var: Var, made: Made) -> &mut VarLayout {
        let mut t = &layouts.types[made.id];
        // An argument buffer inside another takes up a member there, although its type takes up nothing by itself.
        if let Shape::Container { own, .. } = &t.shape
            && t.uses.is_empty()
        {
            let own = &layouts.types[own.layout];
            if count_of(&own.uses, Class::Set).is_zero() {
                t = own;
            }
        }
        let at = self.place(made.info.data());
        let mut offsets = List::new();
        if t.uses.iter().any(|u| u.class == Class::Bytes) {
            offset_mut(&mut offsets, Class::Bytes).index = at;
        }
        let whole_sets = t.takes_whole_sets();
        for u in t.uses.iter().filter(|u| u.class != Class::Bytes) {
            if u.count == Size::UNBOUNDED {
                // Nothing can come after an array without a length, so it gets a set for itself.
                offset_mut(&mut offsets, u.class);
                let set = count_of(&self.uses, Class::Set);
                add_use(&mut self.uses, Class::Set, Size::ONE);
                offset_mut(&mut offsets, Class::SetBase).index = set;
                continue;
            }
            let at = count_of(&self.uses, u.class);
            offset_mut(&mut offsets, u.class).index = at;
            add_use(&mut self.uses, u.class, u.count);
            if u.class == Class::Set && whole_sets {
                offset_mut(&mut offsets, Class::SetBase).index = at;
            }
        }
        self.push(VarLayout {
            var,
            layout: made.id,
            offsets,
            semantic: None,
            is_placed: false,
        })
    }
    /// Adds a field at a place that the source chose.
    pub fn add_at(&mut self, layouts: &Layouts, var: Var, made: Made, at: u32) -> &mut VarLayout {
        let bytes = count_of(&layouts.types[made.id].uses, Class::Bytes);
        let mut offsets = List::new();
        if !bytes.is_zero() {
            offset_mut(&mut offsets, Class::Bytes).index = Size::from(at);
        }
        self.align = self.align.max(made.info.data().align);
        self.size = self.size.max(Size::from(at) + bytes);
        self.push(VarLayout {
            var,
            layout: made.id,
            offsets,
            semantic: None,
            is_placed: false,
        })
    }
    pub fn push(&mut self, v: VarLayout) -> &mut VarLayout {
        self.vars.push(v);
        let last = self.vars.len() - 1;
        &mut self.vars[last]
    }
    /// The struct, and what it is to a struct around it.
    pub fn finish(
        mut self,
        ty: Option<TypeId>,
        origin: Origin,
        set: RuleSet,
    ) -> (TypeLayout, Info) {
        if self.style.is_some_and(|s| s.pad_structs) {
            self.size = self.size.round_up(self.align as u64);
        }
        add_use(&mut self.uses, Class::Bytes, self.size);
        let layout = TypeLayout {
            ty,
            origin,
            rules: set.rules(),
            uses: self.uses,
            align: self.align,
            shape: Shape::Struct(self.vars),
        };
        (layout, Info::bytes(self.size, self.align))
    }
}

pub struct Builder<'a, P: Expanded> {
    pub module: &'a Module<P>,
    pub options: &'a Options,
    pub out: &'a mut Layouts,
    pub diags: &'a mut Diags,
    /// The declaration that is being laid out, for messages.
    pub span: Span,
    pub depth: u32,
    /// The size of this declaration is lost, and the reason has been reported.
    pub lost: bool,
}

impl<P: Expanded> Builder<'_, P> {
    pub fn family(&self) -> Family {
        Family::of(self.options.platform.lang)
    }
    /// The layout of a type, and of all that its pointers lead to.
    pub fn layout(&mut self, ty: TypeId, origin: Origin, set: RuleSet) -> Made {
        self.lost = false;
        let made = self.make(ty, origin, set);
        // Types that point to themselves would never end if a pointer had to know its target first.
        while let Some((ty, origin, set)) = self.out.later.pop() {
            self.make(ty, origin, set);
        }
        made
    }
    fn make(&mut self, ty: TypeId, origin: Origin, set: RuleSet) -> Made {
        self.out.has_handles |= origin == Origin::Handle;
        let origin = origin.in_memory();
        let key = (ty, origin, set);
        if let Some(made) = self.out.cache.get(&key) {
            return *made;
        }
        if self.depth >= MAX_DEPTH {
            self.diags.push(
                Diag::new(
                    Severity::Error,
                    Code::upstream(39997),
                    self.span,
                    "the type contains other types too deeply to be laid out",
                )
                .help(slag_base::text!(
                    "types may be nested {MAX_DEPTH} levels deep"
                )),
            );
            self.lost = true;
            return self.leaf(ty, origin, set, Info::bytes(Size::UNKNOWN, 1), None);
        }
        if set.values == Values::Slots(Class::Slot) {
            // Hosts may write argument buffers themselves, so they need the bytes too.
            self.later((ty, origin, RuleSet::ARGUMENT_BYTES));
        }
        self.depth += 1;
        let made = self.compute(ty, origin, set);
        self.depth -= 1;
        if made.info.size == Size::UNKNOWN && !self.lost {
            self.lost = true;
            self.diags.push(
                Diag::new(
                    Severity::Error,
                    Code::UNSUPPORTED,
                    self.span,
                    "the type has more than 2^64 bytes",
                )
                .help("make its arrays shorter"),
            );
        }
        self.out.cache.insert(key, made);
        made
    }
    /// Asks for a layout that nothing here depends on.
    fn later(&mut self, key: Key) {
        if !self.out.cache.contains_key(&key) {
            self.out.later.push(key);
        }
    }
    fn unsupported(&mut self, what: &str, help: &str) -> Made {
        self.diags.push(Diag::unsupported(self.span, what, help));
        let t = TypeLayout {
            ty: None,
            origin: Origin::Same,
            rules: Rules::Scalar,
            uses: List::new(),
            align: 1,
            shape: Shape::Leaf,
        };
        Made {
            id: self.out.types.push(t),
            info: Info::NONE,
        }
    }
    fn add(&mut self, t: TypeLayout, info: Info) -> Made {
        Made {
            id: self.out.types.push(t),
            info,
        }
    }
    fn leaf(
        &mut self,
        ty: TypeId,
        origin: Origin,
        set: RuleSet,
        first: Info,
        second: Option<Info>,
    ) -> Made {
        let mut uses = List::new();
        for i in [Some(first), second].into_iter().flatten() {
            add_use(&mut uses, i.class, i.size);
        }
        let t = TypeLayout {
            ty: Some(ty),
            origin,
            rules: set.rules(),
            uses,
            align: first.align,
            shape: Shape::Leaf,
        };
        self.add(t, first)
    }
    fn scalar(&self, s: Scalar, set: RuleSet) -> Info {
        match set.values {
            Values::Bytes(r) => {
                let n = Style::of(r).scalar(s);
                Info::bytes(n, n)
            }
            Values::Slots(c) | Values::Components(c) => Info::new(c, 1),
        }
    }
    fn vector(&self, s: Scalar, n: u32, set: RuleSet) -> Info {
        let one = self.scalar(s, set);
        match set.values {
            Values::Slots(c) => Info::new(c, 1),
            Values::Components(c) => Info::new(c, n),
            Values::Bytes(r) => {
                let size = n * one.align;
                match Style::of(r).vectors {
                    Vectors::Packed => Info::bytes(size, one.align),
                    Vectors::Aligned => Info::bytes(size, size.next_power_of_two()),
                    Vectors::Padded => {
                        let size = size.next_power_of_two();
                        Info::bytes(size, size)
                    }
                }
            }
        }
    }
    fn pointer(&self, set: RuleSet) -> Info {
        match set.values {
            // Direct3D has no pointers, and upstream gives them no room there. Vulkan has them, whatever the rules are.
            Values::Bytes(Rules::D3dConstant) if self.options.platform.lang.is_d3d() => Info::NONE,
            Values::Slots(c) if c != Class::Slot => Info::new(c, 1),
            Values::Components(c) => Info::new(c, 1),
            _ => Info::bytes(8u32, 8),
        }
    }
    /// An array of data, and how far apart its elements are.
    fn array(&self, elem: Info, len: Length, set: RuleSet) -> (Info, u64) {
        let style = Style::of(set.rules());
        let mut align = elem.align;
        if elem.class == Class::Bytes && matches!(set.values, Values::Bytes(_)) {
            align = align.max(style.array_align as u32);
        }
        let stride = elem.size.round_up(align as u64);
        // What the code of Metal and the interpreter find in memory are the elements themselves, whatever a C++ compiler makes of such a field.
        let fat = style.fat_arrays
            && matches!(set.values, Values::Bytes(_))
            && !matches!(set.resources, Resources::MetalBytes | Resources::Cpu);
        let size = match len {
            Length::Known(0) => Size::ZERO,
            Length::Known(n) => stride * Size::from(n - 1) + elem.size,
            Length::Open if fat => {
                align = 8;
                Size::new(16)
            }
            // Any number of elements that hold nothing holds nothing.
            Length::Late | Length::Open => stride * Size::UNBOUNDED,
        };
        let pad = style.pad_arrays && matches!(set.values, Values::Bytes(_));
        let info = Info {
            class: elem.class,
            size: if pad {
                size.round_up(align as u64)
            } else {
                size
            },
            align,
        };
        (info, stride.finite().unwrap_or(0))
    }
    fn compute(&mut self, ty: TypeId, origin: Origin, set: RuleSet) -> Made {
        let resource = |b: &mut Self, r: Resource| {
            let (first, second) = set.resources.uses(r, b.options);
            b.leaf(ty, origin, set, first, second)
        };
        match self.module.types.get(ty) {
            // The note is about the elements of an array and about what a pointer leads to.
            Type::Struct(_) if origin == Origin::Void => {
                self.leaf(ty, origin, set, Info::NONE, None)
            }
            // The value of a text is its address, which a program for a CPU can keep like any other.
            Type::String if set.resources == Resources::Cpu => {
                let info = self.pointer(set);
                self.leaf(ty, origin, set, info, None)
            }
            // Elsewhere nobody can read it, but the fields behind it start after its address.
            Type::String if matches!(set.values, Values::Bytes(_)) => {
                self.leaf(ty, origin, set, Info::bytes(8u32, 8), None)
            }
            Type::Void
            | Type::String
            | Type::RayQuery { .. }
            | Type::HitObject
            | Type::Outlet { .. }
            | Type::Node { .. } => self.leaf(ty, origin, set, Info::NONE, None),
            Type::Scalar(s) => {
                let info = self.scalar(s, set);
                let mut made = self.leaf(ty, origin, set, info, None);
                if origin == Origin::Vector1 {
                    // A scalar and a vector of one component differ only in what reflection says about them.
                    made.info = self.vector(s, 1, set);
                    let t = &mut self.out.types[made.id];
                    t.align = made.info.align;
                    t.shape = Shape::Vector {
                        stride: info.data().size.finite().unwrap_or(0),
                    };
                }
                made
            }
            Type::Vector(s, n) => {
                let info = self.vector(s, n as u32, set);
                let made = self.leaf(ty, origin, set, info, None);
                let stride = self.scalar(s, set).data().size.finite().unwrap_or(0);
                self.out.types[made.id].shape = Shape::Vector { stride };
                made
            }
            Type::Matrix {
                scalar,
                rows,
                cols,
                major,
            } => {
                let (outer, inner) = match major {
                    Major::Row => (rows, cols),
                    Major::Column => (cols, rows),
                };
                let line = self.vector(scalar, inner as u32, set);
                let (info, stride) = self.array(line, Length::Known(outer as u32), set);
                let made = self.leaf(ty, origin, set, info, None);
                self.out.types[made.id].shape = Shape::Matrix {
                    stride,
                    lines: outer as u32,
                };
                made
            }
            Type::Array { elem, len, .. } => {
                self.array_type(ty, elem, Length::Known(len), origin, set)
            }
            Type::CoopVec { scalar, len } => match self.module.types.find(&Type::Scalar(scalar)) {
                Some(elem) => self.array_type(ty, elem, Length::Known(len), origin, set),
                None => self.unsupported(
                    "a cooperative vector without the type of its elements",
                    "use the type of the elements in the program as well",
                ),
            },
            Type::CoopMat { .. } | Type::TensorLayout { .. } | Type::TensorView { .. } => {
                let help = "keep its numbers in an array or a buffer, and use its functions 'Load' and 'Store'";
                self.unsupported("memory with a cooperative matrix or a tensor in it", help)
            }
            Type::LateArray { elem, .. } => self.array_type(ty, elem, Length::Late, origin, set),
            Type::RuntimeArray { elem, .. } => self.array_type(ty, elem, Length::Open, origin, set),
            Type::Struct(s) => self.structure(ty, s, set),
            Type::Ptr { to, space } => {
                let info = self.pointer(set);
                let made = self.leaf(ty, origin, set, info, None);
                self.out.types[made.id].shape = Shape::Pointer(to, space);
                self.later((to, origin, self.family().pointee(space, self.options)));
                made
            }
            Type::Texture(t) => {
                let read = t.access == Access::Read;
                if t.shape == TexShape::Subpass {
                    let (first, _) = set.resources.uses(Resource::Texture, self.options);
                    let (second, _) = set.resources.uses(Resource::Subpass, self.options);
                    return self.leaf(ty, origin, set, first, Some(second));
                }
                resource(
                    self,
                    match (t.combined, read) {
                        (false, true) => Resource::Texture,
                        (false, false) => Resource::RwTexture,
                        (true, true) => Resource::Combined,
                        (true, false) => Resource::RwCombined,
                    },
                )
            }
            Type::Sampler { .. } => resource(self, Resource::Sampler),
            Type::ByteBuffer { access } => resource(
                self,
                match access {
                    Access::Read => Resource::ByteBuffer,
                    _ => Resource::RwByteBuffer,
                },
            ),
            Type::AccelerationStructure => resource(self, Resource::AccelerationStructure),
            Type::Untyped { .. } => resource(self, Resource::Untyped),
            Type::StructuredBuffer {
                elem,
                access,
                rules,
                ..
            } => {
                let kind = match access {
                    // Whatever a block of GLSL allows, it is bound as memory that a shader can change.
                    _ if origin == Origin::StorageBlock => Resource::RwStructuredBuffer,
                    Access::Read => Resource::StructuredBuffer,
                    Access::Append | Access::Consume => Resource::CountedBuffer,
                    _ => Resource::RwStructuredBuffer,
                };
                let inner = set.family.structured(rules, self.options);
                let elem = self.make(elem, origin, inner);
                let made = resource(self, kind);
                self.out.types[made.id].shape = Shape::Buffer { elem: elem.id };
                let objects = self.objects_in(elem.id);
                self.out.types[made.id].uses.extend(objects);
                if kind == Resource::CountedBuffer && set.family.has_counter_buffer() {
                    let counter = Resource::RwStructuredBuffer;
                    let (counter, _) = set.resources.uses(counter, self.options);
                    add_use(
                        &mut self.out.types[made.id].uses,
                        counter.class,
                        counter.size,
                    );
                }
                made
            }
            Type::ConstantBuffer { elem, rules } => {
                // Upstream's reflection gives the contents of a texture buffer the places of a storage buffer on Vulkan, but its code reads those of a constant buffer.
                let kind = match origin {
                    Origin::TextureBuffer => Resource::TextureBuffer,
                    _ => Resource::ConstantBuffer,
                };
                let push = set.resources == Resources::Push && rules == Rules::Target;
                let written = match self.options.platform.constant_rules {
                    None if push => Rules::Std430,
                    _ => rules,
                };
                let inner = set.family.constant(written, self.options);
                self.group(ty, elem, origin, set, inner, kind)
            }
            Type::ParameterBlock { elem, .. } => {
                let inner = set.family.block(self.options);
                self.group(ty, elem, origin, set, inner, Resource::Block)
            }
        }
    }
    fn structure(&mut self, ty: TypeId, id: StructId, set: RuleSet) -> Made {
        let def = &self.module.structs[id];
        let origin = def
            .note
            .map_or(Origin::Same, |n| self.module.notes[n].origin);
        if origin.is_silent_address() {
            let info = match set.values {
                Values::Bytes(_) => Info::bytes(8u32, 8),
                _ => Info::NONE,
            };
            return self.leaf(ty, origin, set, info, None);
        }
        let choices = def.note.and_then(|n| self.module.notes[n].choices.as_ref());
        for c in choices.into_iter().flatten() {
            self.later((c.ty, Origin::Same, RuleSet::INSIDE));
        }
        let mut fields = Fields::new(set.values);
        let place = |f: &Field, pick: fn(At) -> Option<u32>| {
            f.note.and_then(|n| self.module.notes[n].place(pick))
        };
        // Fields with a place of their own come first, and the others follow the last of them.
        let chosen: List<Option<u32>> = def
            .fields
            .iter()
            .map(|f| {
                let of = |at| match at {
                    At::Offset(n) => Some(n),
                    _ => None,
                };
                place(f, of).map(|(at, _)| at)
            })
            .collect();
        // Metal gives a `float3` the room of a fourth component, and HLSL lets another field have that room.
        // Both fit when the vector has no padding.
        let mut starts: List<u32> = chosen.iter().flatten().copied().collect();
        starts.sort_unstable();
        let is_tight = |(f, at): (&Field, &Option<u32>)| {
            let (Some(at), Type::Vector(s, n)) = (*at, self.module.types.get(f.ty)) else {
                return false;
            };
            let info = self.vector(s, n as u32, set).data();
            let next = starts.get(starts.partition_point(|&s| s <= at));
            next.is_some_and(|&n| Size::from(n) < Size::from(at) + info.size)
        };
        let tight: List<bool> = match set.values {
            Values::Bytes(Rules::Metal) => def.fields.iter().zip(&chosen).map(is_tight).collect(),
            _ => List::new(),
        };
        // The other targets have no word for such a place, and upstream leaves it out there too.
        let can_jump = self.options.platform.lang.is_khronos();
        let mut whole = Size::ZERO;
        for wanted in [true, false] {
            for (i, f) in def.fields.iter().enumerate() {
                if chosen[i].is_some() != wanted {
                    continue;
                }
                let origin = f.note.map_or(Origin::Same, |n| self.module.notes[n].origin);
                let set = match tight.get(i) {
                    Some(true) => RuleSet {
                        values: Values::Bytes(Rules::C),
                        ..set
                    },
                    _ => set,
                };
                let made = self.make(f.ty, origin, set);
                let var = Var::Field(id, i as u32);
                let of = |at| match at {
                    At::Byte(n) => Some(n),
                    _ => None,
                };
                if let Some((at, span)) = place(f, of).filter(|_| can_jump) {
                    let align = made.info.data().align.max(1);
                    if !at.is_multiple_of(align) {
                        self.diags.push(
                            Diag::new(
                                Severity::Error,
                                BAD_PLACE,
                                span,
                                text!("this field cannot start at {at}, because its type needs a multiple of {align}"),
                            )
                            .help("choose another number for '[[vk::offset(...)]]'"),
                        );
                    }
                    whole = whole.max(fields.size);
                    fields.size = Size::from(at);
                }
                match chosen[i] {
                    Some(at) => fields.add_at(self.out, var, made, at),
                    None => {
                        // The checker refuses a field after an array that has no length at all.
                        if fields.size == Size::UNBOUNDED && !made.info.data().size.is_zero() {
                            let at = f.loc.or(self.span);
                            let what = "a field after an array whose length the host sets";
                            let help = "move the array behind all other fields, or give it a length that is known";
                            self.diags.push(Diag::unsupported(at, what, help));
                        }
                        fields.add(self.out, var, made)
                    }
                };
            }
        }
        fields.size = fields.size.max(whole);
        self.check_overlaps(id, &fields.vars);
        let (mut t, info) = fields.finish(Some(ty), Origin::Same, set);
        let objects = count_of(&t.uses, Class::ObjectType);
        if objects.finite().is_none_or(|n| n > MAX_OBJECTS) {
            return self.unsupported(
                "a struct with so many values of interfaces",
                "use fewer of them, or a buffer with one value in each element",
            );
        }
        if choices.is_some() {
            t.align = 1;
            add_use(&mut t.uses, Class::ObjectType, Size::ONE);
            add_use(&mut t.uses, Class::Object, Size::ONE);
        }
        self.add(t, info)
    }
    /// Reports fields that the source puts at the same place.
    fn check_overlaps(&mut self, id: StructId, vars: &[VarLayout]) {
        let fields = &self.module.structs[id].fields;
        let chosen = |v: &VarLayout| {
            let Var::Field(_, i) = v.var else {
                return None;
            };
            let note = &self.module.notes[fields[i as usize].note?];
            let found = note.place(|at| matches!(at, At::Offset(_) | At::Byte(_)).then_some(()));
            found.map(|(_, span)| span)
        };
        if !vars.iter().any(|v| chosen(v).is_some()) {
            return;
        }
        let mut all: List<(Size, Size, &VarLayout)> = vars
            .iter()
            .filter_map(|v| {
                let at = v.offset(Class::Bytes)?.index;
                let size = self.out.types[v.layout].size();
                (!size.is_zero()).then_some((at, at + size, v))
            })
            .collect();
        all.sort_by_key(|&(at, _, _)| at);
        for two in all.windows(2) {
            let [(_, end, a), (at, _, b)] = two else {
                continue;
            };
            let Some(span) = chosen(b).or(chosen(a)).filter(|_| at < end) else {
                continue;
            };
            self.diags.push(
                Diag::new(
                    Severity::Error,
                    BAD_PLACE,
                    span,
                    text!("a field cannot start at {at}, because the one before it ends at {end}"),
                )
                .help("choose other places, so that no two fields share a byte"),
            );
        }
    }
    /// What the host can fill in through a buffer for values of interfaces.
    fn objects_in(&self, elem: LayoutId) -> List<Use> {
        let of = |u: &&Use| matches!(u.class, Class::ObjectType | Class::Object);
        self.out.types[elem]
            .uses
            .iter()
            .filter(of)
            .copied()
            .collect()
    }
    fn array_type(
        &mut self,
        ty: TypeId,
        elem: TypeId,
        len: Length,
        origin: Origin,
        set: RuleSet,
    ) -> Made {
        let count = len.count();
        let is_endless = count == Size::UNBOUNDED;
        let e = self.make(elem, origin, set);
        // The rules of the C language give such an element no size at all.
        let is_open = e.info.class == Class::Bytes
            && matches!(
                self.module.types.get(elem),
                Type::LateArray { .. } | Type::RuntimeArray { .. }
            );
        if e.info.size == Size::UNBOUNDED || is_open {
            return self.unsupported(
                "an array whose elements have no length",
                "give the inner array a length",
            );
        }
        // It would take every descriptor set there is, and nothing after it could be bound.
        if is_endless && !count_of(&self.out.types[e.id].uses, Class::Set).is_zero() {
            return self.unsupported(
                "an array without a length whose elements need descriptor sets of their own",
                "give the array a length, or make its elements 'DescriptorHandle's",
            );
        }
        let (info, stride) = self.array(e.info, len, set);
        let info = info.data();
        let stride = match e.info.class {
            Class::Bytes => stride,
            _ => 0,
        };
        let mut uses = List::new();
        add_use(&mut uses, Class::Bytes, info.size);
        let Some((shifted, sets)) = self.spread(e.id, count, &mut Map::new()) else {
            return self.unsupported(
                "an array of constant buffers that contain resources",
                "take the resources out of the struct, and declare them on their own",
            );
        };
        let elem_uses = self.out.types[e.id].uses.clone();
        for u in elem_uses.iter().filter(|u| u.class != Class::Bytes) {
            let is_descriptor = match u.class {
                Class::Bind(BindClass::Descriptor) => true,
                Class::Bind(c) => self.options.has_shift(c),
                _ => false,
            };
            // A descriptor is an array by itself, and an array without a length has moved to its own set.
            let n = if is_descriptor || u.class == Class::ObjectType {
                u.count
            } else if is_endless && shifted != e.id && is_register(u.class) {
                Size::ZERO
            } else {
                u.count * count
            };
            add_use(&mut uses, u.class, n);
        }
        if shifted != e.id {
            add_use(&mut uses, Class::Set, sets);
        }
        let t = TypeLayout {
            ty: Some(ty),
            origin,
            rules: set.rules(),
            uses,
            align: info.align,
            shape: Shape::Array {
                elem: shifted,
                stride,
            },
        };
        self.add(t, info)
    }
    /// The layout of an array element whose registers run over the array.
    ///
    /// Direct3D has no arrays of structs with resources, so each member becomes an array.
    /// In `struct S { Texture2D a, b; } s[3]`, `a` has the registers 0 to 2 and `b` starts at 3.
    /// Also returns how many register spaces this adds. `None` when the element cannot be laid out this way.
    /// `done` keeps structs that contain others twice at every level from taking exponential time.
    fn spread(
        &mut self,
        id: LayoutId,
        count: Size,
        done: &mut Map<LayoutId, Option<(LayoutId, Size)>>,
    ) -> Option<(LayoutId, Size)> {
        if !self.out.types[id].uses.iter().any(|u| is_register(u.class)) {
            return Some((id, Size::ZERO));
        }
        if let Some(known) = done.get(&id) {
            return *known;
        }
        let made = self.spread_new(id, count, done);
        done.insert(id, made);
        made
    }
    fn spread_new(
        &mut self,
        id: LayoutId,
        count: Size,
        done: &mut Map<LayoutId, Option<(LayoutId, Size)>>,
    ) -> Option<(LayoutId, Size)> {
        let mut t = self.out.types[id].clone();
        let mut sets = Size::ZERO;
        match &mut t.shape {
            Shape::Array { elem, .. } => {
                let old = *elem;
                (*elem, sets) = self.spread(old, count, done)?;
                if *elem == old {
                    return Some((id, sets));
                }
            }
            Shape::Container { contents, .. } => {
                let old = contents.layout;
                return (self.spread(old, count, done)?.0 == old).then_some((id, sets));
            }
            Shape::Struct(fields) => {
                if fields.is_empty() {
                    return Some((id, sets));
                }
                let mut next = Size::ZERO;
                for f in fields.iter_mut() {
                    let old = count_of(&self.out.types[f.layout].uses, Class::Set);
                    let more;
                    (f.layout, more) = self.spread(f.layout, count, done)?;
                    let base = next;
                    next += old + more;
                    sets += more;
                    let mut moved = false;
                    for o in f.offsets.iter_mut().filter(|o| is_register(o.class)) {
                        if count == Size::UNBOUNDED {
                            moved = true;
                            o.index = Size::ZERO;
                            o.set = 0;
                        } else {
                            o.index = o.index * count;
                        }
                    }
                    if moved {
                        offset_mut(&mut f.offsets, Class::SetBase).index = base;
                    }
                }
            }
            _ => {
                if count == Size::UNBOUNDED {
                    sets = Size::ONE;
                }
                return Some((id, sets));
            }
        }
        Some((self.out.types.push(t), sets))
    }
    fn group(
        &mut self,
        ty: TypeId,
        elem: TypeId,
        origin: Origin,
        set: RuleSet,
        inner: RuleSet,
        kind: Resource,
    ) -> Made {
        let origin_inside = match origin {
            Origin::TextureBuffer => Origin::Same,
            o => o,
        };
        let e = self.make(elem, origin_inside, inner);
        let (mut info, _) = set.resources.uses(kind, self.options);
        if info.class == Class::Set {
            info.size = Size::ZERO;
        }
        let mut t = self.wrap(Some(ty), e.id, set, kind);
        t.origin = origin;
        t.align = info.align;
        self.add(t, info)
    }
    /// Puts a constant buffer or a block around contents that have been laid out.
    pub fn wrap(
        &mut self,
        ty: Option<TypeId>,
        contents: LayoutId,
        set: RuleSet,
        kind: Resource,
    ) -> TypeLayout {
        let inside = self.out.types[contents].uses.clone();
        let is_block = kind == Resource::Block;
        let has_data = !count_of(&inside, Class::Bytes).is_zero();
        let mut own_uses = List::new();
        let mut own = List::new();
        if has_data || matches!(self.options.platform.lang, Lang::Metal | Lang::Interp) {
            let buffer = match kind {
                Resource::TextureBuffer => Resource::TextureBuffer,
                _ => Resource::ConstantBuffer,
            };
            let (a, b) = set.resources.uses(buffer, self.options);
            for i in [Some(a), b].into_iter().flatten() {
                add_use(&mut own_uses, i.class, i.size);
            }
        }
        let has_set =
            is_block && self.options.has_sets() && inside.iter().any(|u| u.class != Class::Set);
        if has_set {
            add_use(&mut own_uses, Class::Set, Size::ONE);
            offset_mut(&mut own, Class::SetBase);
        }
        let mut offsets = List::new();
        for u in &inside {
            if !matches!(u.class, Class::Bytes | Class::Slot) {
                offset_mut(&mut offsets, u.class).index += count_of(&own_uses, u.class);
            }
        }
        let mut uses = List::new();
        for (from, is_inside) in [(&own_uses, false), (&inside, true)] {
            for u in from {
                let visible = match u.class {
                    Class::Bytes => !is_inside,
                    Class::Slot => false,
                    Class::Set | Class::ObjectType => true,
                    _ => !has_set,
                };
                if visible {
                    add_use(&mut uses, u.class, u.count);
                }
            }
        }
        for u in &own_uses {
            offset_mut(&mut own, u.class);
        }
        let own_layout = self.out.types.push(TypeLayout {
            ty: None,
            origin: Origin::Same,
            rules: set.rules(),
            uses: own_uses,
            align: 1,
            shape: Shape::Leaf,
        });
        let shifted = self.shift(contents, &offsets);
        TypeLayout {
            ty,
            origin: Origin::Same,
            rules: set.rules(),
            uses,
            align: 1,
            shape: Shape::Container {
                block: is_block,
                own: VarLayout::anonymous(own_layout, own),
                contents: VarLayout::anonymous(contents, offsets),
                shifted,
            },
        }
    }
    /// The same struct with its fields counted from the start of the buffer that contains it.
    fn shift(&mut self, id: LayoutId, by: &[Offset]) -> LayoutId {
        if !self.out.types[id]
            .uses
            .iter()
            .any(|u| by.iter().any(|o| o.class == u.class))
        {
            return id;
        }
        let mut t = self.out.types[id].clone();
        let Shape::Struct(fields) = &mut t.shape else {
            return id;
        };
        for o in fields.iter_mut().flat_map(|f| f.offsets.iter_mut()) {
            if let Some(b) = by.iter().find(|b| b.class == o.class) {
                o.index += b.index;
            }
        }
        self.out.types.push(t)
    }
}
