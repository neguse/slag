//! Where the parts of types lie in memory that has bytes.
//!
//! Nothing here decides a place. [`slag_layout`] does, for the memory that the host shares and for that of the program itself,
//! and what it says is only brought into a form in which a pointer can go from a value to its parts.
//! What a target shares lies as its code expects it, because the code asks the same functions with the same options.

use crate::exposed::Exposed;
use crate::layout::{Kind, Leaf, elements_of};
use crate::memory::{Pointer, Tag};
use crate::regions::belongs_to_program;
use crate::{Fault, MAX_SLOTS};
use slag_base::{Diag, Diags, List, Map, Set, Severity, Span, Table, bytes_in, text};
use slag_ir::*;
use slag_layout::rules::Style;
use slag_layout::{Bound, LayoutId, Layouts, Options, Shape as Laid, Size, Starts, Var};

/// The number of a shape. Pointers have it, and 0 stands for what only the type of the pointer says.
pub(crate) type ShapeId = u32;

/// Where a part lies, counted from the start of the whole.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Place {
    pub bytes: u64,
    /// How many resources without bytes come before it.
    pub bound: u64,
    pub shape: ShapeId,
}

#[derive(Clone, Debug)]
enum Parts {
    /// Nothing that lies in memory.
    Nothing,
    /// One number, and for a buffer the shape of what is in it.
    One(Kind, ShapeId),
    Pointer,
    /// In the order of the source.
    Fields(List<Place>),
    /// The place is that of the second element. An array without a length has no count.
    Elements(Option<u32>, Place),
}

#[derive(Clone, Debug)]
struct Shape {
    parts: Parts,
    ty: Option<TypeId>,
    size: u64,
    /// The bytes from one value to the next in a buffer.
    step: u64,
    count: u64,
    /// The components, if an instruction reads or writes all of them at once.
    leaves: List<Leaf>,
}

/// How a program lies in all memory that has bytes.
#[derive(Clone, Debug)]
pub struct Memory {
    shapes: List<Shape>,
    params: Map<GlobalId, ShapeId>,
    /// What is behind an address, when its type names no rules: in memory of the host, and in that of the program itself.
    addresses: Table<TypeId, Behind>,
    /// The same for the types that name rules, which hold in both.
    named: Map<(TypeId, Rules), ShapeId>,
    /// What is in a buffer that no parameter gave, by the type of the buffer.
    buffers: Map<TypeId, ShapeId>,
    raw: Map<TypeId, ShapeId>,
    raw_bool: Kind,
    pub(crate) exposed: Exposed,
    pub(crate) filler: Filler,
}

/// The shapes behind an address, for memory of the host and for that of the program itself.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Behind {
    host: ShapeId,
    own: ShapeId,
}

/// What is in the buffer of a handle. `usual` is what the type of the buffer says.
#[inline]
pub(crate) fn inside(handle: u64, usual: ShapeId) -> ShapeId {
    match (handle >> 32) as ShapeId {
        0 => usual,
        shape => shape,
    }
}

/// The type whose components an instruction moves between memory and values.
pub(crate) fn moved_type<P: Expanded>(m: &Module<P>, body: &Body<P>, id: InstId) -> Option<TypeId> {
    let i = &body.insts[id];
    let result = || Some(body.values[i.results.at(0)]);
    let type_of = |k: usize| match body.args(id)[k].operand::<ConstId>() {
        Operand::Value(v) => Some(body.values[v]),
        Operand::Const(c) => match m.consts.get(c) {
            Const::Composite(t, _) | Const::Zero(t) | Const::Undef(t) => Some(*t),
            _ => None,
        },
    };
    let pointee = |t: TypeId| match m.types.get(t) {
        Type::Ptr { to, .. } => Some(to),
        _ => None,
    };
    let pointed = || match body.args(id)[0].operand::<ConstId>() {
        Operand::Const(c) if let Const::Global(g) = m.consts.get(c) => Some(m.globals[*g].ty),
        _ => pointee(type_of(0)?),
    };
    match i.op {
        Op::Var => pointee(result()?),
        Op::ByteLoad | Op::BufConsume | Op::BufLoadStatus => result(),
        Op::Load | Op::Store | Op::StoreSwizzle | Op::Atomic | Op::RayQuery | Op::RayQueryGet => {
            pointed()
        }
        Op::ByteStore => type_of(2),
        Op::ElemPtr => pointed().filter(|&t| elements_of(m.types.get(t)).is_some()),
        Op::Elem => elements_of(m.types.get(type_of(0)?)),
        Op::Cast => elements_of(m.types.get(result()?)),
        Op::BufAppend => match m.types.get(type_of(0)?) {
            Type::StructuredBuffer { elem, .. } => Some(elem),
            _ => None,
        },
        _ => None,
    }
}

impl Memory {
    /// The memory of a program for the CPU, which lies as a C compiler would have it.
    pub fn own<P: Expanded>(m: &Module<P>) -> Result<Memory, Fault> {
        Memory::new(m, cpu())
    }
    /// The memory of a program whose parameters lie as `layouts` says, which has to be made for this module.
    pub fn new<P: Expanded>(m: &Module<P>, layouts: Layouts) -> Result<Memory, Fault> {
        let platform = layouts.options.platform;
        let mut b = Builder {
            m,
            shapes: List::from([Shape {
                parts: Parts::Nothing,
                ty: None,
                size: 0,
                step: 0,
                count: 0,
                leaves: List::new(),
            }]),
            layouts: [layouts, cpu()],
            known: [Map::new(), Map::new()],
            bound: [Bound::default(), Bound::default()],
            starts: [Starts::default(), Starts::default()],
            diags: Diags::new(),
        };
        let exposed = Exposed::find(m);
        let mut params = Map::new();
        for (id, g) in m.globals.iter() {
            if g.kind == GlobalKind::Param {
                let known = b.layouts[HOST].globals.get(id).map(|v| v.layout);
                let of =
                    |b: &mut Builder<P>| b.layouts[HOST].of(m, g.ty, Rules::Target, &mut b.diags);
                let layout = known.unwrap_or_else(|| of(&mut b));
                params.insert(id, b.shape(HOST, layout));
            }
        }
        let mut addresses: Table<TypeId, Behind> = Table::new();
        addresses.resize(m.types.len(), Behind::default());
        let mut named = Map::new();
        let mut buffers = Map::new();
        for (id, t) in m.types.iter() {
            match t {
                Type::Ptr { to, space } if space.is_device() => {
                    let layout = b.layouts[HOST].of_pointee(m, to, space, &mut b.diags);
                    let shape = b.shape(HOST, layout);
                    if space.rules() == Rules::Target {
                        addresses[to].host = shape;
                    } else {
                        named.insert((to, space.rules()), shape);
                    }
                    addresses[to].own = b.own(to);
                }
                Type::StructuredBuffer { .. }
                | Type::ConstantBuffer { .. }
                | Type::ParameterBlock { .. } => {
                    // Most of these belong to parameters, whose layouts have been judged. An access to one without a shape ends the run.
                    let layout = b.layouts[HOST].of(m, id, Rules::Target, &mut Diags::new());
                    let shape = b.shape(HOST, layout);
                    if let Parts::One(_, inside) = b.shapes[shape as usize].parts {
                        buffers.insert(id, inside);
                    }
                }
                _ => {}
            }
        }
        for (id, g) in m.globals.iter() {
            let is_own = matches!(
                g.kind,
                GlobalKind::Static | GlobalKind::Shared | GlobalKind::Const
            );
            if is_own && exposed.has_global(id) {
                addresses[g.ty].own = b.own(g.ty);
            }
        }
        let mut raw = Map::new();
        // Which types are read and written as a whole, so that their components have to be known.
        let mut moved = Set::new();
        // Whether a pointer to a variable can hold an address, instead of being made from the variable.
        let mut has_addresses = !exposed.is_empty();
        for (f, func) in m.funcs.iter() {
            let body = &func.body;
            for (id, i) in body.insts.iter() {
                let whole = moved_type(m, body, id);
                let is_made = matches!(i.op, Op::Var | Op::FieldPtr | Op::ElemPtr);
                has_addresses |= !is_made
                    && i.results.iter().any(|v| {
                        matches!(m.types.get(body.values[v]), Type::Ptr { space, .. } if !space.is_device())
                    });
                if let Some(ty) = whole {
                    moved.insert(ty);
                }
                let in_raw = match i.op {
                    Op::ByteLoad | Op::BufLoadStatus | Op::ByteStore => whole,
                    Op::BytePtr => match m.types.get(body.values[i.results.at(0)]) {
                        Type::Ptr { to, .. } => Some(to),
                        _ => None,
                    },
                    Op::Var if exposed.has_var(f, id) => {
                        if let Some(ty) = whole {
                            addresses[ty].own = b.own(ty);
                        }
                        None
                    }
                    Op::Cast if let Some(_) = whole => {
                        let ty = body.values[i.results.at(0)];
                        addresses[ty].own = b.own(ty);
                        None
                    }
                    _ => None,
                };
                if let Some(ty) = in_raw.filter(|t| !raw.contains_key(t)) {
                    let layout = b.layouts[HOST].raw(m, ty, &mut b.diags);
                    raw.insert(ty, b.shape(HOST, layout));
                }
            }
        }
        for (id, g) in m.globals.iter() {
            if exposed.has_global(id) {
                moved.insert(g.ty);
            }
        }
        // Such a pointer has only its type to say what is there.
        // This comes last, because it asks for more types than are in memory, and one that has no place there is no mistake here.
        if has_addresses {
            for (_, t) in m.types.iter() {
                if let Type::Ptr { to, space } = t
                    && !space.is_device()
                {
                    let said = core::mem::replace(&mut b.diags, Diags::new());
                    let layout = b.layouts[HOST].of_pointee(m, to, space, &mut b.diags);
                    let host = b.shape(HOST, layout);
                    let own = b.own(to);
                    addresses[to] = Behind { host, own };
                    b.diags = said;
                }
            }
        }
        if b.diags.has_errors() {
            let is_error = |d: &&Diag| d.severity == Severity::Error;
            return Err(Fault::Diag(
                b.diags.iter().filter(is_error).cloned().collect(),
            ));
        }
        let mut memory = Memory {
            shapes: b.shapes,
            params,
            addresses,
            named,
            buffers,
            raw,
            raw_bool: bool_of(b.layouts[HOST].raw_rules()),
            exposed,
            filler: platform.lang.filler(),
        };
        for k in 0..memory.shapes.len() {
            let s = &memory.shapes[k];
            // The rows of matrices and the components of vectors have no type of their own.
            if s.count <= MAX_SLOTS && s.ty.is_none_or(|t| moved.contains(&t)) {
                memory.shapes[k].leaves = memory.flatten(k as ShapeId);
            }
        }
        Ok(memory)
    }
    /// How many bytes of the memory of the compiler it takes.
    pub fn bytes(&self) -> usize {
        let Memory {
            shapes,
            params,
            addresses,
            named,
            buffers,
            raw,
            raw_bool: _,
            exposed,
            filler: _,
        } = self;
        let parts = shapes.iter().map(|s| match &s.parts {
            Parts::Fields(f) => f.bytes(),
            _ => 0,
        });
        shapes.bytes()
            + parts.sum::<usize>()
            + bytes_in(shapes.iter().map(|s| &s.leaves))
            + params.bytes()
            + addresses.bytes()
            + named.bytes()
            + buffers.bytes()
            + raw.bytes()
            + exposed.bytes()
    }

    /// The components in the order of the slots of a value.
    fn flatten(&self, whole: ShapeId) -> List<Leaf> {
        let mut out = List::new();
        let mut open = List::from([Place {
            shape: whole,
            ..Place::default()
        }]);
        while let Some(at) = open.pop() {
            let s = &self.shapes[at.shape as usize];
            let leaf = |kind, shape| Leaf {
                kind,
                shape,
                // A parameter with more resources than this is refused before it runs.
                bound: at.bound as u32,
                offset: at.bytes,
            };
            let next = |p: &Place, i: u64| Place {
                bytes: at.bytes.saturating_add(p.bytes.saturating_mul(i)),
                bound: at.bound.saturating_add(p.bound.saturating_mul(i)),
                shape: p.shape,
            };
            match &s.parts {
                _ if s.count == 0 => {}
                Parts::Nothing => {}
                Parts::One(kind, inside) => out.push(leaf(*kind, *inside)),
                Parts::Pointer => {
                    out.push(leaf(Kind::PointerBase, 0));
                    out.push(leaf(Kind::PointerOffset, 0));
                }
                Parts::Fields(f) => open.extend(f.iter().rev().map(|p| next(p, 1))),
                Parts::Elements(Some(n), p) => {
                    open.extend((0..*n as u64).rev().map(|i| next(p, i)));
                }
                Parts::Elements(None, _) => {
                    out.push(leaf(Kind::ArrayBase, at.shape));
                    out.push(leaf(Kind::ArrayOffset, at.shape));
                }
            }
        }
        out
    }

    pub(crate) fn param(&self, g: GlobalId) -> ShapeId {
        self.params.get(&g).copied().unwrap_or(0)
    }
    #[inline]
    pub(crate) fn behind(&self, pointer: Type) -> Behind {
        match pointer {
            Type::Ptr { to, space } => match space.rules() {
                Rules::Target => self.addresses[to],
                rules => {
                    let shape = self.named.get(&(to, rules)).copied().unwrap_or(0);
                    Behind {
                        host: shape,
                        own: shape,
                    }
                }
            },
            _ => Behind::default(),
        }
    }
    /// What a type looks like in the memory of the program itself.
    pub(crate) fn of_own(&self, ty: TypeId) -> ShapeId {
        self.addresses[ty].own
    }
    /// What is in a buffer whose handle does not say it.
    pub(crate) fn of_buffer(&self, types: &Types, buffer: Type) -> ShapeId {
        let id = types.find(&buffer);
        id.and_then(|t| self.buffers.get(&t)).copied().unwrap_or(0)
    }
    /// How a type lies in a raw buffer.
    pub(crate) fn of_raw(&self, ty: TypeId) -> ShapeId {
        self.raw.get(&ty).copied().unwrap_or(0)
    }
    /// The component of a number in a raw buffer whose type has no number of its own.
    pub(crate) fn raw_number(&self, s: Scalar) -> Leaf {
        Leaf::new(
            match s {
                Scalar::Bool => self.raw_bool,
                s => Kind::Scalar(s),
            },
            0,
        )
    }
    /// The shape of what a pointer points to. `behind` is what its type says.
    #[inline]
    pub(crate) fn at(&self, p: Pointer, behind: Behind) -> ShapeId {
        match p.shape {
            0 if p.tag == Tag::Device && belongs_to_program(p) => behind.own,
            0 => behind.host,
            n => n,
        }
    }
    #[inline]
    pub(crate) fn leaves(&self, shape: ShapeId) -> &[Leaf] {
        &self.shapes[shape as usize].leaves
    }
    pub(crate) fn size(&self, shape: ShapeId) -> u64 {
        self.shapes[shape as usize].size
    }
    #[inline]
    pub(crate) fn step(&self, shape: ShapeId) -> u64 {
        self.shapes[shape as usize].step
    }
    pub(crate) fn field(&self, shape: ShapeId, k: usize) -> Option<Place> {
        match &self.shapes[shape as usize].parts {
            Parts::Fields(f) => f.get(k).copied(),
            _ => None,
        }
    }
    /// How far apart the elements of an array are, and what each of them looks like.
    pub(crate) fn elements(&self, shape: ShapeId) -> Option<Place> {
        match self.shapes[shape as usize].parts {
            Parts::Elements(_, p) => Some(p),
            _ => None,
        }
    }
    /// Whether the components follow each other without gaps, as those of a vector do. They do not in a row of a matrix that is stored by columns.
    pub(crate) fn is_dense(&self, shape: ShapeId) -> bool {
        self.elements(shape)
            .is_none_or(|p| p.bytes == self.size(p.shape))
    }
}

fn cpu() -> Layouts {
    Layouts::new(Options::new(Platform::new(Lang::Interp)))
}

fn bool_of(rules: Rules) -> Kind {
    match Style::of(rules).bool_size {
        4 => Kind::WideBool,
        _ => Kind::Scalar(Scalar::Bool),
    }
}

/// The memory that the program shares with the host, and that which it has for itself.
const HOST: usize = 0;
const OWN: usize = 1;

struct Builder<'a, P: Expanded> {
    m: &'a Module<P>,
    shapes: List<Shape>,
    layouts: [Layouts; 2],
    known: [Map<LayoutId, ShapeId>; 2],
    bound: [Bound; 2],
    starts: [Starts; 2],
    diags: Diags,
}

impl<P: Expanded> Builder<'_, P> {
    fn own(&mut self, ty: TypeId) -> ShapeId {
        let layout = self.layouts[OWN].of(self.m, ty, Rules::C, &mut self.diags);
        self.shape(OWN, layout)
    }
    fn add(&mut self, parts: Parts, ty: Option<TypeId>, size: u64, step: u64) -> ShapeId {
        let count_of = |s: ShapeId| self.shapes[s as usize].count;
        let count = match &parts {
            Parts::Nothing => 0,
            Parts::One(..) => 1,
            Parts::Pointer | Parts::Elements(None, _) => 2,
            Parts::Fields(f) => f
                .iter()
                .fold(0, |n: u64, p| n.saturating_add(count_of(p.shape))),
            Parts::Elements(Some(n), p) => count_of(p.shape).saturating_mul(*n as u64),
        };
        self.shapes.push(Shape {
            parts,
            ty,
            size,
            step,
            count,
            leaves: List::new(),
        });
        self.shapes.len() as ShapeId - 1
    }
    /// Several numbers of one type, `apart` bytes from each other.
    fn numbers(&mut self, kind: Kind, size: u64, n: u8, apart: u64) -> ShapeId {
        let one = self.add(Parts::One(kind, 0), None, size, size);
        let place = Place {
            bytes: apart,
            bound: 0,
            shape: one,
        };
        let parts = Parts::Elements(Some(n as u32), place);
        self.add(parts, None, size * n as u64, size * n as u64)
    }
    fn shape(&mut self, side: usize, layout: LayoutId) -> ShapeId {
        let layout = self.layouts[side].in_bytes(layout);
        if let Some(&known) = self.known[side].get(&layout) {
            return known;
        }
        let t = self.layouts[side].types[layout].clone();
        let ty = t.ty.map(|t| self.m.types.get(t));
        let size = t.size().finite().unwrap_or(0);
        let step = t.step().finite().unwrap_or(0);
        let (mut size, mut step) = (size, step);
        let kind_of = |s| match s {
            Scalar::Bool => bool_of(t.rules),
            s => Kind::Scalar(s),
        };
        let bytes_of = |s| Style::of(t.rules).scalar(s) as u64;
        let handle = match Bound::is_one(&self.layouts[side], layout) {
            true => Kind::Bound,
            false => Kind::Handle,
        };
        let parts = match (&t.shape, ty) {
            (_, None | Some(Type::Void)) => Parts::Nothing,
            (_, Some(Type::Scalar(s))) => Parts::One(kind_of(s), 0),
            (_, Some(Type::Ptr { .. })) => Parts::Pointer,
            (Laid::Vector { stride }, Some(Type::Vector(s, n))) => {
                let of = self.numbers(kind_of(s), bytes_of(s), n, *stride);
                self.shapes[of as usize].parts.clone()
            }
            (
                &Laid::Matrix { stride, .. },
                Some(Type::Matrix {
                    scalar,
                    rows,
                    cols,
                    major,
                }),
            ) => {
                let one = bytes_of(scalar);
                let (by_rows, by_columns) = match major {
                    Major::Row => (stride, one),
                    Major::Column => (one, stride),
                };
                let row = self.numbers(kind_of(scalar), one, cols, by_columns);
                let place = Place {
                    bytes: by_rows,
                    bound: 0,
                    shape: row,
                };
                Parts::Elements(Some(rows as u32), place)
            }
            (Laid::Struct(fields), Some(Type::Struct(s))) => {
                let mut places: List<Place> = List::new();
                places.resize(self.m.structs[s].fields.len(), Place::default());
                let mut laid: List<Option<(LayoutId, Size)>> = List::new();
                laid.resize(places.len(), None);
                let mut bound = 0u64;
                for v in fields {
                    if let Var::Field(_, i) = v.var {
                        laid[i as usize] = Some((v.layout, v.bytes()));
                        places[i as usize] = Place {
                            bytes: v.bytes().finite().unwrap_or(0),
                            bound,
                            shape: self.shape(side, v.layout),
                        };
                    }
                    bound = bound.saturating_add(self.bound_in(side, v.layout));
                }
                let laid: Option<List<_>> = laid.iter().copied().collect();
                let starts = laid.and_then(|l| self.starts[side].of(&self.layouts[side], &l));
                if let Some(all) = starts {
                    places
                        .iter_mut()
                        .zip(&all)
                        .for_each(|(p, &at)| p.bytes = at);
                }
                // Code for a target states the places that its passes have chosen.
                let def = &self.m.structs[s];
                for (f, p) in def.fields.iter().zip(&mut places) {
                    if let Some(at) = f.offset {
                        p.bytes = at as u64;
                        size = size.max(p.bytes.saturating_add(self.shapes[p.shape as usize].size));
                        step = step.max(size);
                    }
                }
                if let Some(m) = def.memory {
                    size = m.size as u64;
                    step = size.next_multiple_of(m.align.max(1) as u64);
                }
                Parts::Fields(places)
            }
            (&Laid::Array { elem, stride }, Some(whole)) => {
                let bound = self.bound_in(side, elem);
                let shape = self.shape(side, elem);
                let mut place = Place {
                    bytes: stride,
                    bound,
                    shape,
                };
                let (len, stated) = match whole {
                    Type::Array { len, stride, .. } => (Some(len), stride),
                    Type::RuntimeArray { stride, .. } | Type::LateArray { stride, .. } => {
                        (None, stride)
                    }
                    Type::CoopVec { len, .. } => (Some(len), 0),
                    _ => (Some(0), 0),
                };
                // The stride of an array of resources counts the handles of the target, which have another size than those here.
                if stated > 0 && !self.is_handle(shape) {
                    place.bytes = stated as u64;
                    size = place.bytes.saturating_mul(len.unwrap_or(0) as u64);
                    step = size;
                }
                Parts::Elements(len, place)
            }
            (Laid::Buffer { elem: inside }, _) => self.buffer(side, handle, *inside),
            (Laid::Container { contents, .. }, _) => self.buffer(side, handle, contents.layout),
            (_, Some(t)) if t.is_resource() || t == Type::String => Parts::One(handle, 0),
            (_, Some(t)) => {
                if side == OWN {
                    self.diags.push(Diag::unsupported(
                        Span::NONE,
                        text!("the address of a variable with {}", what_is(t)),
                        "pass the variable itself to functions, as 'inout'",
                    ));
                }
                Parts::Nothing
            }
        };
        if self.bound_in(side, layout) > u32::MAX as u64 {
            self.diags.push(
                crate::limit(Span::NONE, "a parameter with more than 2^32 resources")
                    .help("make its arrays shorter"),
            );
        }
        let shape = self.add(parts, t.ty, size, step);
        self.known[side].insert(layout, shape);
        shape
    }
    /// A handle, with what is in the buffer that it names. In the memory of the program itself, it stays what the host gave.
    fn buffer(&mut self, side: usize, kind: Kind, inside: LayoutId) -> Parts {
        match side {
            OWN => Parts::One(kind, 0),
            _ => Parts::One(kind, self.shape(side, inside)),
        }
    }
    fn bound_in(&mut self, side: usize, id: LayoutId) -> u64 {
        self.bound[side].count(&self.layouts[side], &self.m.types, id)
    }
    /// Whether it is a resource or an array of resources.
    fn is_handle(&self, mut shape: ShapeId) -> bool {
        loop {
            match self.shapes[shape as usize].parts {
                Parts::One(Kind::Handle | Kind::Bound, _) => return true,
                Parts::Elements(_, p) => shape = p.shape,
                _ => return false,
            }
        }
    }
}

fn what_is(t: Type) -> &'static str {
    match t {
        Type::RayQuery { .. } => "a ray query",
        Type::HitObject => "a hit object",
        Type::CoopMat { .. } => "a cooperative matrix",
        _ => "a value of this type",
    }
}
