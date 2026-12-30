//! Gives the types of buffers their places in bytes, and converts between them and the types of values.
//!
//! A buffer holds bytes that the host has put where layout says.
//! Afterwards the types of buffers say it too: structs have offsets, arrays have strides,
//! a `bool` is an unsigned integer of the size that layout gives it, and a matrix is an array of its rows or columns.
//! Every load and store moves one scalar, vector or pointer, and a value is put together from them.
//! Only those parts of a value are loaded that something uses.

use crate::facts::{Facts, Shape, Tables, split};
use crate::placement::{contents_in_bytes, layout_at};
use crate::reduce;
use crate::repeat::{Repeat, UNROLLED};
use crate::resources::Shrunk;
use crate::taken;
use slag_base::{Diag, Diags, List, Loc, Map, Names, Set, Span, Table, list, text};
use slag_ir::*;
use slag_layout::{self as layout, LayoutId, Layouts, Size, rules::Style};

/// The scalars and vectors that one load or store may move without a loop.
const PARTS: usize = 1 << 14;

/// Rewrites the types of all buffers and everything that touches them.
///
/// Resources have to be named by globals already. Gives `None` when something has no place in memory.
pub fn legalize_memory(
    m: &mut Module<Mono>,
    platform: &Platform,
    layouts: &Layouts,
    shrunk: &Shrunk,
    room: &mut Room,
    names: &mut Names,
    diags: &mut Diags,
) -> Option<()> {
    let before = diags.errors();
    let mut c = Context {
        lang: platform.lang,
        // Only raw buffers of HLSL move any number of scalars at once.
        moves_long_vectors: platform.lang == Lang::Hlsl && platform.has_coop_vec(),
        layouts: layouts.clone(),
        shrunk,
        names,
        diags,
        stored: Map::new(),
        pointed: Set::new(),
        boxes: Map::new(),
        vectors: Set::new(),
        pointees: Map::new(),
        raw: Map::new(),
        values: Map::new(),
        elements: Map::new(),
        numbered: Map::new(),
        empty: Set::new(),
        starts: Map::new(),
        alignments: Map::new(),
        taken: m.taken(),
    };
    c.without_a_global(m);
    c.note_pointees();
    c.globals(m);
    c.signatures(m);
    if c.diags.errors() > before {
        return None;
    }
    taken::leave_out(m, &c.empty);
    let (mut t, funcs) = split(m);
    let most = room.insts(Room::MOST);
    let mut size = 0;
    for (_, f) in funcs.iter_mut() {
        f.body = c.body(&mut t, &f.body, most - size);
        size += f.body.insts.len();
        if size > most {
            let what = "the program becomes too large when its structs are read and written field by field";
            let why = Diag::error(55204, f.span, what)
                .help("read and write the fields that change instead of whole structs");
            room.refuse(Room::MOST, diags, why);
            return None;
        }
    }
    for (_, g) in m.globals.iter_mut() {
        g.init = g.init.map(|k| constant(&c.values, &mut m.consts, k));
    }
    (diags.errors() == before).then_some(())
}

/// Whether the last field of a struct can be an array whose length only the host knows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    /// Something follows the struct, or it is an element of a list.
    Closed,
    /// A device pointer leads to it.
    Pointed,
    /// It is a block of GLSL, which has the buffer for itself.
    Block,
    /// It is what a constant buffer holds. The host sets a length there, or there has to be one.
    Constant,
}

struct Context<'a> {
    lang: Lang,
    moves_long_vectors: bool,
    layouts: Layouts,
    shrunk: &'a Shrunk,
    names: &'a mut Names,
    diags: &'a mut Diags,
    /// The type in memory of a type with a layout. It is `None` for what takes up no bytes.
    stored: Map<(TypeId, LayoutId), Option<TypeId>>,
    /// What device pointers lead to, and what is in it.
    pointed: Set<LayoutId>,
    /// The structs around what is no struct there, by its type, its rules and its alignment.
    boxes: Map<(TypeId, Rules, u32), TypeId>,
    /// Those around a vector.
    vectors: Set<TypeId>,
    /// The layouts of what device pointers point to.
    pointees: Map<(TypeId, Space), LayoutId>,
    /// The layouts of what is loaded from raw buffers and stored there.
    raw: Map<TypeId, LayoutId>,
    /// Types of values that change because a device pointer is in them.
    values: Map<TypeId, TypeId>,
    /// What is in the buffer that a global names, or in each buffer of an array.
    elements: Map<GlobalId, Content>,
    /// The same for buffers that a number names, by the type of the buffer.
    numbered: Map<TypeId, Content>,
    /// Buffers without any data, which a target cannot declare. Nothing is read or written there, so they vanish.
    empty: Set<GlobalId>,
    /// Where the fields of a struct begin, also those without data.
    starts: Map<(StructId, LayoutId), List<u64>>,
    /// The alignments of types without data and of what is in them.
    alignments: Map<LayoutId, u32>,
    /// The resources that come in through parameters of exported functions.
    taken: Set<GlobalId>,
}

impl Context<'_> {
    /// Asks for the layouts that no global has.
    fn without_a_global(&mut self, m: &mut Module<Mono>) {
        let mut pointees = List::new();
        let mut wanted = List::new();
        let mut buffers = List::new();
        for (_, t) in m.types.iter() {
            if let Type::Ptr { to, space } = t
                && space.is_device()
            {
                pointees.push((to, space));
            }
        }
        let platform = self.layouts.options.platform;
        let of_pointers = match platform.lang {
            // A pointer of Metal points to a struct of the language, whose `bool` is one byte.
            Lang::Metal => Rules::C,
            _ => Rules::Scalar,
        };
        for (t, space) in pointees {
            let rules = match space.rules() {
                Rules::Target => of_pointers,
                named => named,
            };
            let id = match self.layouts.pointee(t, space, Origin::Same) {
                Some(id) => id,
                None => self.layouts.of(m, t, rules, self.diags),
            };
            self.pointees.insert((t, space), id);
        }
        // The other rules are only for Khronos, but the one option for raw buffers holds everywhere.
        let of_raw = match platform.storage_rules {
            Some(r) if platform.lang.is_khronos() || r == Rules::Std430 => r,
            _ => Rules::Scalar,
        };
        let (mut t, funcs) = split(m);
        for (_, f) in funcs.iter() {
            let b = &f.body;
            for (id, i) in b.insts.iter() {
                match i.op {
                    Op::ByteLoad => wanted.extend(i.results.iter().map(|v| b.values[v])),
                    Op::ByteStore => wanted.push(type_of(&mut t, b, b.args(id)[2])),
                    // Code of the target can make a buffer from an address too.
                    op if op == Op::ResourceAt || op.is_foreign() => {
                        buffers.extend(i.results.iter().map(|v| (b.values[v], i.loc)));
                    }
                    _ => {}
                }
            }
        }
        for (ty, loc) in buffers {
            let Some(elem) = content_of(m.types.get(ty)) else {
                continue;
            };
            if self.numbered.contains_key(&ty) {
                continue;
            }
            let whole = self.layouts.of(m, ty, Rules::Target, self.diags);
            if let Some(at) = self.inside(whole)
                && let Some(new) = self.buffer(m, ty, elem, at, Span::at(loc, 1))
                && let Some(stored) = content_of(m.types.get(new))
            {
                self.numbered.insert(ty, (elem, at, stored));
                self.values.insert(ty, new);
            }
        }
        for t in wanted {
            if !self.raw.contains_key(&t) {
                let id = self.layouts.of(m, t, of_raw, self.diags);
                self.raw.insert(t, id);
            }
        }
    }
    fn globals(&mut self, m: &mut Module<Mono>) {
        for g in m.globals.ids() {
            if !matches!(m.globals[g].kind, GlobalKind::Param | GlobalKind::Heap) {
                continue;
            }
            let (ty, span) = (m.globals[g].ty, m.globals[g].span);
            // An argument buffer of Metal has an array for each one that is around the buffer.
            let mut arrays: List<Type> = List::new();
            let mut inner = ty;
            while let t @ (Type::Array { elem, .. }
            | Type::LateArray { elem, .. }
            | Type::RuntimeArray { elem, .. }) = m.types.get(inner)
            {
                arrays.push(t);
                inner = elem;
            }
            let Some(elem) = content_of(m.types.get(inner)) else {
                continue;
            };
            // The parameters that were split are still there, but nothing uses them.
            let at = match m.globals[g].kind {
                // No parameter declares it, so layout has not seen it.
                GlobalKind::Heap => {
                    let whole = self.layouts.of(m, inner, Rules::Target, self.diags);
                    self.inside(whole)
                }
                _ if self.taken.contains(&g) => self.taken_content(m, g),
                _ => self.content(m, g, elem),
            };
            // For layout, an untyped resource had no content.
            let at = match at {
                None if self.shrunk.globals.contains_key(&g) => {
                    let whole = self.layouts.of(m, inner, Rules::Target, self.diags);
                    self.inside(whole)
                }
                at => at,
            };
            let Some(at) = at else {
                continue;
            };
            let before = self.diags.errors();
            let Some(new) = self.buffer(m, inner, elem, at, span) else {
                if self.diags.errors() == before {
                    self.empty.insert(g);
                    // Without its place, nobody takes it for the numbers of a struct that has only resources.
                    m.globals[g].bindings = List::new();
                }
                continue;
            };
            if let Some(stored) = content_of(m.types.get(new)) {
                self.elements.insert(g, (elem, at, stored));
            }
            m.globals[g].ty = new;
            while let Some(around) = arrays.pop() {
                let elem = m.globals[g].ty;
                m.globals[g].ty = m.types.add(match around {
                    Type::Array { len, stride, .. } => Type::Array { elem, len, stride },
                    Type::LateArray { len, stride, .. } => Type::LateArray { elem, len, stride },
                    Type::RuntimeArray { stride, .. } => Type::RuntimeArray { elem, stride },
                    t => t,
                });
            }
        }
    }
    /// The type of a buffer whose content is as it lies in memory, unless there is no data in it.
    fn buffer(
        &mut self,
        m: &mut Module<Mono>,
        buffer: TypeId,
        elem: TypeId,
        at: LayoutId,
        span: Span,
    ) -> Option<TypeId> {
        let buffer = m.types.get(buffer);
        // One without elements has room for whatever is at its end.
        let end = match buffer {
            Type::StructuredBuffer { single: true, .. } => End::Block,
            Type::ConstantBuffer { .. } | Type::ParameterBlock { .. } => End::Constant,
            _ => End::Closed,
        };
        let new = match m.types.get(elem) {
            // Such a block is the only content of its buffer, so its last member may go on to the end of it.
            Type::Struct(s) if end != End::Closed => match self.stored.get(&(elem, at)) {
                Some(&t) => t,
                None => self.stored_struct(m, elem, s, at, end),
            },
            _ if self.is_open(at) => self.open(m, elem, span),
            _ => self.stored_element(m, elem, at, span),
        }?;
        // Emitters place a bare vector by the rules of its buffer, so these have to be the ones that layout used.
        let rules = self.layouts.types[at].rules;
        Some(m.types.add(match buffer {
            Type::ConstantBuffer { .. } => Type::ConstantBuffer { elem: new, rules },
            Type::ParameterBlock { .. } => Type::ParameterBlock { elem: new, rules },
            Type::StructuredBuffer { access, single, .. } => Type::StructuredBuffer {
                elem: new,
                access,
                rules,
                single,
            },
            t => t,
        }))
    }
    /// The layout of what is in the buffer of a global.
    fn content(&self, m: &Module<Mono>, g: GlobalId, elem: TypeId) -> Option<LayoutId> {
        if let Type::Struct(s) = m.types.get(elem)
            && self.shrunk.scopes.contains_key(&s)
        {
            let scope = match m.globals[g].entry {
                Some(e) => &self.layouts.entries.get(e)?.scope,
                None => &self.layouts.scope,
            };
            return Some(scope.fields);
        }
        let (from, path) = self.shrunk.globals.get(&g)?;
        self.inside(layout_at(&self.layouts, *from, path)?)
    }
    /// The same for the buffer of a parameter, which layout has not seen.
    fn taken_content(&mut self, m: &Module<Mono>, g: GlobalId) -> Option<LayoutId> {
        let (from, path) = self.shrunk.globals.get(&g)?;
        let ty = m.globals[*from].ty;
        let mut at = self.layouts.of(m, ty, Rules::Target, self.diags);
        for &step in path {
            at = self.layouts.field(at, step)?.layout;
        }
        self.inside(at)
    }
    /// The layout of what is in a buffer, or in each buffer of an array.
    fn inside(&self, buffer: LayoutId) -> Option<LayoutId> {
        let mut at = buffer;
        loop {
            at = match &self.layouts.types[at].shape {
                layout::Shape::Array { elem, .. } => *elem,
                layout::Shape::Container { contents, .. } => {
                    return contents_in_bytes(&self.layouts, contents);
                }
                layout::Shape::Buffer { elem } => return Some(*elem),
                _ => return None,
            };
        }
    }
    /// The bytes from one element of a structured buffer to the next, if a `uint` can say it.
    fn stride(&self, at: LayoutId) -> Option<u32> {
        let t = &self.layouts.types[at];
        let align = t.align.max(Style::of(t.rules).array_align as u32);
        t.size().round_up(align as u64).small()
    }
    /// The layout of a field and its offset. The struct may have lost fields since the layout was made.
    fn field(&self, s: StructId, k: u32, at: LayoutId) -> Option<(LayoutId, u32)> {
        let var = match (self.shrunk.scopes.get(&s), self.shrunk.structs.get(&s)) {
            (Some(globals), _) => &self.layouts.globals[*globals.get(k as usize)?],
            (_, Some((_, kept))) => self.layouts.field(at, *kept.get(k as usize)?)?,
            _ => self.layouts.field(at, k)?,
        };
        Some((var.layout, var.bytes().small()?))
    }
    /// Where a field without data begins, which its layout does not say because no byte is there.
    ///
    /// This is the place that C gives an array without elements at the end of a struct.
    fn start(&mut self, s: StructId, fields: u32, k: u32, at: LayoutId) -> Option<u64> {
        if !self.starts.contains_key(&(s, at)) {
            let mut end = 0;
            let mut all = List::new();
            for k in 0..fields {
                let (inner, offset) = self.field(s, k, at)?;
                let size = match self.layouts.types[inner].size() {
                    // Nothing comes after it.
                    Size::UNBOUNDED => 1,
                    size => size.finite()?,
                };
                let start = match size {
                    0 => u64::next_multiple_of(end, self.alignment(inner).max(1) as u64),
                    _ => offset as u64,
                };
                all.push(start);
                end = end.max(start + size);
            }
            self.starts.insert((s, at), all);
        }
        self.starts[&(s, at)].get(k as usize).copied()
    }
    /// The alignment of a type without data. A layout does not count that of fields without data.
    fn alignment(&mut self, at: LayoutId) -> u32 {
        if let Some(&a) = self.alignments.get(&at) {
            return a;
        }
        let t = &self.layouts.types[at];
        let mut align = t.align;
        let inner: List<LayoutId> = match &t.shape {
            layout::Shape::Array { elem, .. } => list![*elem],
            layout::Shape::Struct(fields) => fields.iter().map(|f| f.layout).collect(),
            _ => List::new(),
        };
        for at in inner.iter() {
            align = align.max(self.alignment(*at));
        }
        self.alignments.insert(at, align);
        align
    }
    /// The layout of the elements of an array.
    fn element(&self, at: LayoutId) -> Option<(LayoutId, u32)> {
        match self.layouts.types[at].shape {
            layout::Shape::Array { elem, stride } => Some((elem, u32::try_from(stride).ok()?)),
            _ => None,
        }
    }
    /// The number that a `bool` is in memory with these rules.
    fn stored_bool(&self, at: LayoutId) -> Scalar {
        match Style::of(self.layouts.types[at].rules).bool_size {
            1 => Scalar::U8,
            _ => Scalar::U32,
        }
    }
    /// The type that describes the bytes of a value.
    fn stored(
        &mut self,
        m: &mut Module<Mono>,
        ty: TypeId,
        at: LayoutId,
        span: Span,
    ) -> Option<TypeId> {
        if let Some(&t) = self.stored.get(&(ty, at)) {
            return t;
        }
        let new = match m.types.get(ty) {
            Type::Scalar(_) => Some(self.plain(m, ty, at)),
            Type::Vector(..) => {
                let data = self.plain(m, ty, at);
                Some(match m.types.get(data) {
                    Type::Vector(s, 3) if self.needs_box(at) => {
                        self.box_vector(m, data, s.bits() / 8 * 3, at)
                    }
                    _ => data,
                })
            }
            Type::Matrix { .. } => {
                let (line, len) = lines(&mut m.types, ty);
                let elem = self.plain(m, line, at);
                let layout::Shape::Matrix { stride, .. } = self.layouts.types[at].shape else {
                    return self.misplaced(span);
                };
                let stride = stride as u32;
                let data = m.types.add(Type::Array { elem, len, stride });
                Some(self.boxed(m, data, len.saturating_mul(stride), at))
            }
            Type::Array { elem, len, .. } => {
                let Some((inner, stride)) = self.element(at) else {
                    return self.misplaced(span);
                };
                let elem = self.stored_element(m, elem, inner, span);
                elem.filter(|_| len > 0).map(|elem| {
                    let data = m.types.add(Type::Array { elem, len, stride });
                    self.boxed(m, data, len.saturating_mul(stride), at)
                })
            }
            Type::CoopVec { scalar, len } => {
                let Some((_, stride)) = self.element(at) else {
                    return self.misplaced(span);
                };
                let elem = m.types.scalar(scalar);
                Some(m.types.add(Type::Array { elem, len, stride }))
            }
            Type::LateArray { elem, .. } | Type::RuntimeArray { elem, .. } => {
                let Some((inner, stride)) = self.element(at) else {
                    return self.misplaced(span);
                };
                let elem = self.stored_element(m, elem, inner, span);
                elem.map(|elem| {
                    m.types.add(match m.types.get(ty) {
                        Type::LateArray { len, .. } => Type::LateArray { elem, len, stride },
                        _ => Type::RuntimeArray { elem, stride },
                    })
                })
            }
            Type::Struct(s) => return self.stored_struct(m, ty, s, at, End::Closed),
            Type::Ptr { to, space } if space.is_device() => {
                let data = self.pointer(m, to, space, span);
                Some(self.boxed(m, data, 8, at))
            }
            _ => Some(ty),
        };
        self.stored.insert((ty, at), new);
        new
    }
    /// The type in memory of a number or a vector, without what an address needs to lead to it.
    fn plain(&self, m: &mut Module<Mono>, ty: TypeId, at: LayoutId) -> TypeId {
        match m.types.get(ty) {
            Type::Scalar(Scalar::Bool) => m.types.scalar(self.stored_bool(at)),
            Type::Vector(Scalar::Bool, n) => m.types.vector(self.stored_bool(at), n as u32),
            _ => ty,
        }
    }
    /// The type in memory of an element of an array or a buffer.
    fn stored_element(
        &mut self,
        m: &mut Module<Mono>,
        ty: TypeId,
        at: LayoutId,
        span: Span,
    ) -> Option<TypeId> {
        let new = self.stored(m, ty, at, span)?;
        // SPIRV-Cross also forgets the distance of addresses in an array, wherever it lies.
        Some(match m.types.get(new) {
            Type::Ptr { .. } if self.lang == Lang::Spirv => self.make_box(m, new, 8, at),
            _ => new,
        })
    }
    fn stored_struct(
        &mut self,
        m: &mut Module<Mono>,
        ty: TypeId,
        s: StructId,
        at: LayoutId,
        end: End,
    ) -> Option<TypeId> {
        let def = m.structs[s].clone();
        let t = &self.layouts.types[at];
        let (rules, align) = (t.rules, t.align);
        let last = def.fields.iter().last().map(|f| m.types.get(f.ty));
        let has_no_length = matches!(last, Some(Type::RuntimeArray { .. }));
        let size = match t.size() {
            // The size that C gives a struct with such an array at its end. No target can say this of what is in a buffer.
            Size::UNBOUNDED if end != End::Closed && !(end == End::Constant && has_no_length) => {
                let last = def.fields.len().checked_sub(1);
                last.and_then(|k| self.start(s, k as u32 + 1, k as u32, at))
                    .and_then(|n| u32::try_from(n).ok())
            }
            Size::UNBOUNDED => {
                let open = |(_, f): &(usize, &Field)| {
                    matches!(
                        m.types.get(f.ty),
                        Type::LateArray { .. } | Type::RuntimeArray { .. }
                    )
                };
                let field = def.fields.iter().enumerate().find(open);
                let span = self.place_of(m, s, field.map_or(0, |f| f.0));
                return self.open(m, ty, span);
            }
            size => size.small(),
        };
        let Some(size) = size else {
            self.diags.push(Diag::unsupported(
                def.span,
                "a struct of more than 4 gigabytes, or of a size that only the host knows",
                "use smaller arrays, or a buffer for each of them",
            ));
            return None;
        };
        // A struct can contain a pointer to itself, so it needs its number before its fields have types.
        let mut memory = Memory {
            rules,
            size,
            align,
            differs: false,
        };
        let new = m.structs.push(StructDef {
            fields: List::new(),
            memory: Some(memory),
            note: None,
            ..def.clone()
        });
        let new_ty = m.types.add(Type::Struct(new));
        self.stored.insert((ty, at), Some(new_ty));
        let mut fields = List::new();
        for (k, f) in def.fields.iter().enumerate() {
            let Some((inner, offset)) = self.field(s, k as u32, at) else {
                self.misplaced(def.span);
                continue;
            };
            // Such rules say that the host puts a pointer and a count there. The elements are somewhere else.
            let counted = matches!(m.types.get(f.ty), Type::RuntimeArray { .. })
                && self.layouts.types[inner]
                    .size()
                    .finite()
                    .is_some_and(|n| n > 0);
            if counted {
                let lang = self.layouts.options.platform.lang.title();
                let what = text!("an array without a length among other data on {lang}");
                let span = self.place_of(m, s, k);
                self.diags.push(Diag::unsupported(
                    span,
                    what,
                    "give the array a length, or a buffer of its own",
                ));
                continue;
            }
            if end == End::Pointed && self.hides_open() && self.is_open(inner) {
                continue;
            }
            // The checker lets nothing stand behind an array without any length, but it does behind this one.
            let is_followed =
                matches!(m.types.get(f.ty), Type::LateArray { .. }) && k + 1 < def.fields.len();
            if is_followed || self.is_open(inner) && matches!(m.types.get(f.ty), Type::Struct(_)) {
                self.open(m, ty, def.span);
                continue;
            }
            if let Some(ty) = self.stored(m, f.ty, inner, def.span) {
                memory.differs |= is_changed(m, f.ty, ty);
                fields.push(Field {
                    offset: Some(offset),
                    coherent: f.coherent,
                    memory_words: f.memory_words,
                    loc: f.loc,
                    ..Field::new(f.name, ty)
                });
            }
        }
        if fields.is_empty() {
            self.stored.insert((ty, at), None);
            return None;
        }
        if self.sorts_fields() {
            fields.sort_by_key(|f| f.offset);
        }
        m.structs[new].fields = fields;
        m.structs[new].memory = Some(memory);
        Some(new_ty)
    }
    /// Whether the fields of a struct in memory follow their offsets.
    ///
    /// The source can put a later field before an earlier one.
    /// Only SPIR-V writes the offset of each field, and there the numbers of the fields stay those of the source.
    fn sorts_fields(&self) -> bool {
        self.layouts.options.platform.lang != Lang::Spirv
    }
    /// Whether an array without a length is left out of what a pointer points to.
    ///
    /// SPIR-V allows such an array only in the block of a buffer, and Metal nowhere.
    /// Its elements follow the address where it begins, so a pointer to one of them stands for a pointer to the array.
    fn hides_open(&self) -> bool {
        matches!(
            self.layouts.options.platform.lang,
            Lang::Spirv | Lang::Metal
        )
    }
    /// Whether the size of something is open, because it ends with an array without a length.
    fn is_open(&self, at: LayoutId) -> bool {
        self.layouts.types[at].size() == Size::UNBOUNDED
    }
    /// Reports a type with an array that would need another place.
    fn open(&mut self, m: &Module<Mono>, ty: TypeId, span: Span) -> Option<TypeId> {
        let is_late = |t| matches!(t, Type::LateArray { .. });
        let what = match contains(&m.types, &m.structs, ty, is_late) {
            true => {
                "an array whose length the host sets among other data, unless it is at the end of a buffer,"
            }
            false => {
                "an array without a length among other data, unless it is at the end of what a pointer points to,"
            }
        };
        self.diags.push(Diag::unsupported(
            span,
            what,
            "give the array a length, or a buffer of its own",
        ));
        None
    }
    /// Where a field is written. The struct of all loose parameters is written nowhere, but each of them is.
    fn place_of(&self, m: &Module<Mono>, s: StructId, k: usize) -> Span {
        let loose = self.shrunk.scopes.get(&s).and_then(|all| all.get(k));
        loose.map_or(m.structs[s].span, |g| m.globals[*g].span)
    }
    fn misplaced(&mut self, span: Span) -> Option<TypeId> {
        self.diags.push(Diag::unsupported(
            span,
            "data that has no place in a buffer",
            "keep numbers there that say what is meant",
        ));
        None
    }
    /// The type of a device pointer.
    ///
    /// The address of something without data can still be converted to one of data that follows it.
    /// A type without data has no form in memory, so such a pointer counts numbers.
    fn pointer(&mut self, m: &mut Module<Mono>, to: TypeId, space: Space, span: Span) -> TypeId {
        let mut to = to;
        let mut at = self.pointees[&(to, space)];
        while let (true, Type::RuntimeArray { elem, .. }) = (self.hides_open(), m.types.get(to)) {
            let Some((inner, _)) = self.element(at) else {
                break;
            };
            (to, at) = (elem, inner);
        }
        let to = match (m.types.get(to), self.stored.get(&(to, at))) {
            (Type::Struct(s), None) => self.stored_struct(m, to, s, at, End::Pointed),
            _ => self.stored(m, to, at, span),
        };
        let to = to.unwrap_or_else(|| m.types.scalar(Scalar::U32));
        m.types.ptr(to, Space::Device)
    }
    /// Notes what device pointers lead to, with everything in it.
    fn note_pointees(&mut self) {
        let mut open: List<LayoutId> = self.pointees.values().copied().collect();
        while let Some(at) = open.pop() {
            if !self.pointed.insert(at) {
                continue;
            }
            match &self.layouts.types[at].shape {
                layout::Shape::Array { elem, .. } => open.push(*elem),
                layout::Shape::Struct(fields) => open.extend(fields.iter().map(|f| f.layout)),
                _ => {}
            }
        }
    }
    /// What device pointers of SPIR-V lead to: a struct around an array, an address or a vector of three numbers.
    ///
    /// Many hosts get their Metal from SPIR-V with SPIRV-Cross, which is only right about addresses of structs, numbers and other vectors.
    /// Without a word, it puts the elements of an array where Metal would put them, and declares some addresses of arrays as several ones.
    /// Metal refuses what it writes for the address of a vector that takes up twelve bytes, and for an address in a buffer that leads to another one.
    fn boxed(&mut self, m: &mut Module<Mono>, data: TypeId, size: u32, at: LayoutId) -> TypeId {
        match self.needs_box(at) {
            true => self.make_box(m, data, size, at),
            false => data,
        }
    }
    fn needs_box(&self, at: LayoutId) -> bool {
        self.lang == Lang::Spirv && self.pointed.contains(&at)
    }
    /// A vector of three numbers that an address leads to.
    ///
    /// Metal's own vector takes up sixteen bytes and has to begin at a multiple of them.
    /// SPIRV-Cross takes the packed one only in a struct that is an element of an array with the smaller distance.
    fn box_vector(
        &mut self,
        m: &mut Module<Mono>,
        data: TypeId,
        size: u32,
        at: LayoutId,
    ) -> TypeId {
        let elem = self.make_box(m, data, size, at);
        self.vectors.insert(elem);
        let (len, stride) = (1, size);
        let data = m.types.add(Type::Array { elem, len, stride });
        self.make_box(m, data, size, at)
    }
    fn make_box(&mut self, m: &mut Module<Mono>, data: TypeId, size: u32, at: LayoutId) -> TypeId {
        let t = &self.layouts.types[at];
        let (rules, align) = (t.rules, t.align);
        if let Some(&known) = self.boxes.get(&(data, rules, align)) {
            return known;
        }
        let name = match m.types.get(data) {
            Type::Ptr { .. } => "Pointer",
            Type::Vector(..) => "Vector",
            _ => "Array",
        };
        let field = Field {
            offset: Some(0),
            ..Field::new(self.names.add("data"), data)
        };
        let s = m.structs.push(StructDef {
            name: self.names.add(name),
            fields: list![field],
            memory: Some(Memory {
                rules,
                size,
                align,
                differs: false,
            }),
            outside: None,
            keeps: false,
            note: None,
            span: Span::NONE,
        });
        let new = m.types.add(Type::Struct(s));
        self.boxes.insert((data, rules, align), new);
        new
    }

    // Values.

    /// Replaces the types of values that contain device pointers.
    fn signatures(&mut self, m: &mut Module<Mono>) {
        // Types that are added on the way describe memory or are results of this.
        let old: List<TypeId> = m.types.iter().map(|(id, _)| id).collect();
        let is_pointer = |t| matches!(t, Type::Ptr { space, .. } if space.is_device());
        if !m.types.iter().any(|(_, t)| is_pointer(t)) {
            return;
        }
        let in_memory = self.stored.values().filter_map(|t| *t);
        let in_boxes = self.boxes.keys().map(|k| k.0);
        let in_memory: Set<TypeId> = in_memory.chain(in_boxes).collect();
        for t in old {
            if !in_memory.contains(&t) {
                self.value(m, t);
            }
        }
        let map = |t: &mut TypeId| *t = self.values.get(t).copied().unwrap_or(*t);
        for (_, f) in m.funcs.iter_mut() {
            map(&mut f.result);
        }
        for (_, g) in m.globals.iter_mut() {
            map(&mut g.ty);
        }
    }
    fn value(&mut self, m: &mut Module<Mono>, ty: TypeId) -> TypeId {
        if let Some(&t) = self.values.get(&ty) {
            return t;
        }
        let new = match m.types.get(ty) {
            Type::Ptr { to, space } if space.is_device() => self.pointer(m, to, space, Span::NONE),
            Type::Ptr {
                to,
                space: space @ (Space::Local | Space::Private | Space::Shared | Space::Payload),
            } => {
                let to = self.value(m, to);
                m.types.ptr(to, space)
            }
            Type::Array { elem, len, stride } => {
                let elem = self.value(m, elem);
                m.types.add(Type::Array { elem, len, stride })
            }
            Type::LateArray { elem, len, stride } => {
                let elem = self.value(m, elem);
                m.types.add(Type::LateArray { elem, len, stride })
            }
            Type::Struct(s) if m.structs[s].memory.is_none() => {
                let mut def = m.structs[s].clone();
                let mut changed = false;
                for f in def.fields.iter_mut() {
                    let ty = self.value(m, f.ty);
                    changed |= ty != f.ty;
                    f.ty = ty;
                }
                match changed {
                    true => {
                        let s = m.structs.push(def);
                        m.types.add(Type::Struct(s))
                    }
                    false => ty,
                }
            }
            _ => ty,
        };
        self.values.insert(ty, new);
        new
    }

    fn body(&mut self, t: &mut Tables, b: &Body<Mono>, most: usize) -> Body<Mono> {
        let needs = Needs::of(t, b);
        let mut places = Table::new();
        places.resize(b.values.len(), None);
        let mut kept = Table::new();
        kept.resize(b.values.len(), None);
        let mut handles = Table::new();
        handles.resize(b.values.len(), None);
        let mut edit = Rewrite {
            c: self,
            t,
            needs,
            places,
            kept,
            handles,
            numbered: Map::new(),
            gone: Set::new(),
        };
        Copier::run_within(b, &mut edit, most)
    }
}

/// A constant in the types that values have after this pass, of which `values` lists those that change.
fn constant(values: &Map<TypeId, TypeId>, consts: &mut Consts, k: ConstId) -> ConstId {
    let ty = |t: TypeId| values.get(&t).copied().unwrap_or(t);
    let new = match consts.get(k).clone() {
        Const::Undef(t) => Const::Undef(ty(t)),
        Const::Zero(t) => Const::Zero(ty(t)),
        // A pointer can be inside of a struct, whose type changes with it.
        Const::Composite(t, parts) if ty(t) != t => {
            let new = parts.iter().map(|&p| constant(values, consts, p)).collect();
            Const::Composite(ty(t), new)
        }
        _ => return k,
    };
    consts.add(new)
}

/// What a buffer holds: the old type, its layout and the type in memory.
type Content = (TypeId, LayoutId, TypeId);

/// What a buffer holds, if that has a type.
fn content_of(buffer: Type) -> Option<TypeId> {
    match buffer {
        Type::ConstantBuffer { elem, .. }
        | Type::ParameterBlock { elem, .. }
        | Type::StructuredBuffer { elem, .. } => Some(elem),
        _ => None,
    }
}

fn type_of(t: &mut Tables, b: &Body<Mono>, v: Val) -> TypeId {
    match v.as_value() {
        Some(v) => b.values[v],
        None => Facts::<Mono>::const_ty(t, v),
    }
}

/// The lines of a matrix that are stored whole: their type and number.
fn lines(types: &mut Types, matrix: TypeId) -> (TypeId, u32) {
    match types.get(matrix) {
        Type::Matrix {
            scalar,
            rows,
            cols,
            major,
        } => match major {
            Major::Row => (types.vector(scalar, cols as u32), rows as u32),
            Major::Column => (types.vector(scalar, rows as u32), cols as u32),
        },
        t => unreachable!("{t:?} is not a matrix"),
    }
}

/// The parts of a value that something uses.
#[derive(Clone, Debug, Default)]
struct Need {
    whole: bool,
    parts: Map<u32, Need>,
}

impl Need {
    const WHOLE: Need = Need {
        whole: true,
        parts: Map::new(),
    };
    fn is_none(&self) -> bool {
        !self.whole && self.parts.is_empty()
    }
    fn add(&mut self, other: Need) {
        if self.whole || other.whole {
            *self = Need::WHOLE;
            return;
        }
        for (k, n) in other.parts.iter() {
            self.parts
                .get_or_insert_with(*k, Need::default)
                .add(n.clone());
        }
    }
    fn part(&self, k: u32) -> Need {
        match self.whole {
            true => Need::WHOLE,
            false => self.parts.get(&k).cloned().unwrap_or_default(),
        }
    }
}

struct Needs {
    /// What is used of each value that was loaded.
    of: Table<ValueId, Need>,
    /// Loaded from memory that never changes, or a part of such a value. A part of it can be loaded later.
    fixed: Table<ValueId, bool>,
}

impl Needs {
    fn of(t: &mut Tables, b: &Body<Mono>) -> Needs {
        let order = b.walk();
        let mut fixed: Table<ValueId, bool> = Table::new();
        fixed.resize(b.values.len(), false);
        for &id in &order {
            let i = &b.insts[id];
            let Some(v) = i.results.first() else {
                continue;
            };
            let args = b.args(id);
            let inherited = |fixed: &Table<ValueId, bool>| {
                args.first()
                    .and_then(|a| a.as_value())
                    .is_some_and(|a| fixed[a])
            };
            fixed[v] = match i.op {
                Op::ConstPtr | Op::BufPtr => {
                    let ty = type_of(t, b, args[0]);
                    matches!(
                        t.types.get(ty),
                        Type::ConstantBuffer { .. }
                            | Type::ParameterBlock { .. }
                            | Type::StructuredBuffer {
                                access: Access::Read,
                                ..
                            }
                    )
                }
                Op::Field | Op::Elem => inherited(&fixed),
                // An address that comes from such memory can lead to memory that does change.
                Op::Load | Op::FieldPtr | Op::ElemPtr => {
                    let ty = type_of(t, b, args[0]);
                    let is_far =
                        matches!(t.types.get(ty), Type::Ptr { space, .. } if space.is_device());
                    inherited(&fixed) && !is_far
                }
                _ => false,
            };
        }
        let mut of: Table<ValueId, Need> = Table::new();
        of.resize(b.values.len(), Need::default());
        // Where a value lies has to be known when a part of it is loaded later, although nothing of it is loaded now.
        let mut placed: Table<ValueId, bool> = Table::new();
        placed.resize(b.values.len(), false);
        for &id in order.iter().rev() {
            let i = &b.insts[id];
            let args = b.args(id);
            let part = match i.op {
                Op::Field => Some(i.data),
                Op::Elem => Facts::<Mono>::number(t, args[1]).map(|k| k as u32),
                _ => None,
            };
            let first = args.first().and_then(|a| a.as_value());
            // What nobody uses needs nothing, unless it has an effect.
            let used = i.results.iter().any(|v| !of[v].is_none() || placed[v]);
            let rest = match (part, first) {
                (Some(k), Some(v)) => {
                    let result = i.results.first().expect("a part is a result");
                    // A part that is a scalar or a vector is loaded whole or not at all.
                    let need = of[result].clone();
                    if !need.is_none() {
                        let mut all = Need::default();
                        all.parts.insert(k, need);
                        of[v].add(all);
                    }
                    placed[v] |= placed[result];
                    1
                }
                // The element is loaded when its index is known.
                (None, Some(v)) if i.op == Op::Elem && fixed[v] => {
                    placed[v] |= used;
                    1
                }
                _ => 0,
            };
            if used || !matches!(i.op.effect(), Effect::Pure | Effect::Reads) {
                for a in &args[rest..] {
                    if let Some(v) = a.as_value() {
                        of[v] = Need::WHOLE;
                    }
                }
            }
        }
        Needs { of, fixed }
    }
}

/// Something in memory.
#[derive(Clone, Copy, Debug)]
struct Place {
    ptr: Val,
    space: Space,
    /// The type of the value and that of its bytes.
    ty: TypeId,
    stored: TypeId,
    /// Has a meaning only for structs, arrays and matrices.
    layout: LayoutId,
    /// The value is this row of a matrix that is stored by columns, and `ptr` points to the matrix.
    row: Option<Val>,
    /// What the load or store says that this place belongs to.
    told: MemoryUse,
}

struct Rewrite<'a, 'b, 'c> {
    c: &'a mut Context<'b>,
    t: &'a mut Tables<'c>,
    needs: Needs,
    /// What the addresses of the source name.
    places: Table<ValueId, Option<Place>>,
    /// Where values are that were loaded from memory which never changes.
    kept: Table<ValueId, Option<Place>>,
    /// The global that a resource or its address comes from.
    handles: Table<ValueId, Option<GlobalId>>,
    /// What is in the buffers that a number names.
    numbered: Map<ValueId, Content>,
    /// The addresses of fields without data in a buffer, and of what would be in them.
    gone: Set<ValueId>,
}

type C<'a, 'b> = &'a mut Copier<'b, Mono, Mono>;

impl Rewrite<'_, '_, '_> {
    fn emit(&mut self, c: C, op: Op, data: u32, args: &[Val], ty: TypeId) -> Val {
        reduce::val(self.t, &mut c.out, op, data, args, ty)
    }
    fn uint(&mut self, n: u32) -> Val {
        Facts::<Mono>::uint(self.t, n)
    }
    fn undef(&mut self, ty: TypeId) -> Val {
        let ty = self.ty(ty);
        Facts::<Mono>::undef(self.t, ty)
    }
    /// How a type is built in memory, where a cooperative vector is an array of its elements.
    fn shape(&mut self, ty: TypeId) -> Shape<TypeId> {
        match Facts::<Mono>::shape(self.t, ty) {
            Shape::Coop(elem, n) => Shape::Array(elem, n),
            shape => shape,
        }
    }
    /// A type in memory. All were made before the first body.
    fn stored(&self, ty: TypeId, at: LayoutId) -> Option<TypeId> {
        self.c.stored.get(&(ty, at)).copied().flatten()
    }

    // Places.

    fn field(&mut self, c: C, p: Place, k: u32) -> Option<Place> {
        let Type::Struct(s) = self.t.types.get(p.ty) else {
            unreachable!("only structs have fields");
        };
        let Type::Struct(new) = self.t.types.get(p.stored) else {
            unreachable!("a struct is a struct in memory");
        };
        let (layout, offset) = self.c.field(s, k, p.layout)?;
        let f = &self.t.structs[s].fields[k as usize];
        let (name, ty) = (f.name, f.ty);
        // Fields without data are missing in memory.
        let at = self.t.structs[new]
            .fields
            .iter()
            .position(|f| f.name == name && f.offset == Some(offset))?;
        let stored = self.t.structs[new].fields[at].ty;
        let to = self.t.types.ptr(stored, p.space);
        Some(Place {
            ptr: c.out.val(Op::FieldPtr, at as u32, &[p.ptr], to),
            ty,
            stored,
            layout,
            told: p.told.at(offset),
            ..p
        })
    }
    /// Goes into the struct that is only there because an address leads to it.
    fn unboxed(&mut self, c: C, p: Place) -> Place {
        let (Type::Struct(s), false) = (
            self.t.types.get(p.stored),
            matches!(self.t.types.get(p.ty), Type::Struct(_)),
        ) else {
            return p;
        };
        let stored = self.t.structs[s].fields[0].ty;
        let to = self.t.types.ptr(stored, p.space);
        let ptr = c.out.val(Op::FieldPtr, 0, &[p.ptr], to);
        let p = Place { ptr, stored, ..p };
        // The struct with a vector is the only element of an array.
        match self.t.types.get(stored) {
            Type::Array { elem, .. } if self.c.vectors.contains(&elem) => {
                let (to, first) = (self.t.types.ptr(elem, p.space), self.uint(0));
                let ptr = c.out.val(Op::ElemPtr, 0, &[p.ptr, first], to);
                let stored = elem;
                self.unboxed(c, Place { ptr, stored, ..p })
            }
            _ => p,
        }
    }
    fn step(&mut self, c: C, p: Place, index: Val) -> Place {
        let p = self.unboxed(c, p);
        let (inner, stride) = match self.t.types.get(p.stored) {
            Type::Array { elem, stride, .. }
            | Type::LateArray { elem, stride, .. }
            | Type::RuntimeArray { elem, stride, .. } => (elem, stride.max(1)),
            Type::Vector(s, _) => (self.t.types.scalar(s), s.bits() / 8),
            t => unreachable!("{t:?} has no elements"),
        };
        let offset = match Facts::<Mono>::number(self.t, index) {
            Some(k) => stride.wrapping_mul(k as u32),
            None => stride,
        };
        let to = self.t.types.ptr(inner, p.space);
        Place {
            ptr: c.out.val(Op::ElemPtr, 0, &[p.ptr, index], to),
            stored: inner,
            row: None,
            told: p.told.at(offset),
            ..p
        }
    }
    /// One number of a matrix that is stored by columns. A column of a single number is the number itself.
    fn cell(&mut self, c: C, p: Place, ty: TypeId, column: Val, row: Val) -> Place {
        let column = self.step(c, p, column);
        let number = match self.shape(column.stored) {
            Shape::Vector(..) => self.step(c, column, row),
            _ => column,
        };
        Place { ty, ..number }
    }
    fn elem(&mut self, c: C, p: Place, index: Val) -> Place {
        if let Some(row) = p.row {
            let Shape::Vector(scalar, _) = self.shape(p.ty) else {
                unreachable!("a row that is a scalar has no elements");
            };
            return self.cell(c, p, scalar, index, row);
        }
        match (self.t.types.get(p.ty), self.shape(p.ty)) {
            (Type::Matrix { major, .. }, Shape::Matrix(ty, _)) => match major {
                Major::Row => Place {
                    ty,
                    ..self.step(c, p, index)
                },
                // A row of a single number has an address like every number.
                Major::Column if !matches!(self.shape(ty), Shape::Vector(..)) => {
                    let zero = self.uint(0);
                    self.cell(c, p, ty, zero, index)
                }
                Major::Column => Place {
                    ty,
                    row: Some(index),
                    ..p
                },
            },
            (
                Type::Array { elem, .. }
                | Type::LateArray { elem, .. }
                | Type::RuntimeArray { elem, .. },
                _,
            ) => {
                let layout = self.c.element(p.layout).map_or(p.layout, |e| e.0);
                Place {
                    ty: elem,
                    layout,
                    ..self.step(c, p, index)
                }
            }
            // The elements of a cooperative vector are those of an array.
            (_, Shape::Array(ty, _)) => {
                let layout = self.c.element(p.layout).map_or(p.layout, |e| e.0);
                Place {
                    ty,
                    layout,
                    ..self.step(c, p, index)
                }
            }
            (_, Shape::Vector(ty, _)) => Place {
                ty,
                ..self.step(c, p, index)
            },
            (t, _) => unreachable!("{t:?} has no elements"),
        }
    }

    // Values.

    /// Converts the bits of a scalar or vector from memory.
    fn load_value(&mut self, c: C, v: Val, ty: TypeId) -> Val {
        match self.t.types.get(ty) {
            Type::Scalar(Scalar::Bool) | Type::Vector(Scalar::Bool, _) => {
                self.emit(c, Op::Cast, 0, &[v], ty)
            }
            _ => v,
        }
    }
    fn store_value(&mut self, c: C, v: Val, ty: TypeId, stored: TypeId) -> Val {
        match self.t.types.get(ty).scalar() {
            Some(Scalar::Bool) => self.emit(c, Op::Cast, 0, &[v], stored),
            _ => v,
        }
    }
    /// The type of a matrix with rows and columns exchanged.
    fn turned(&mut self, ty: TypeId) -> TypeId {
        match self.t.types.get(ty) {
            Type::Matrix {
                scalar, rows, cols, ..
            } => self.t.types.add(Type::Matrix {
                scalar,
                rows: cols,
                cols: rows,
                major: Major::Row,
            }),
            t => unreachable!("{t:?} is not a matrix"),
        }
    }
    /// Puts a matrix together from the lines that are stored whole.
    fn matrix(&mut self, c: C, lines: &[Val], ty: TypeId) -> Val {
        match self.t.types.get(ty) {
            Type::Matrix {
                major: Major::Column,
                ..
            } => {
                let turned = self.turned(ty);
                let v = self.emit(c, Op::Make, 0, lines, turned);
                self.emit(c, Op::Transpose, 0, &[v], ty)
            }
            _ => self.emit(c, Op::Make, 0, lines, ty),
        }
    }
    /// A matrix whose rows are the lines that are stored whole.
    fn as_lines(&mut self, c: C, v: Val, ty: TypeId) -> Val {
        match self.t.types.get(ty) {
            Type::Matrix {
                major: Major::Column,
                ..
            } => {
                let turned = self.turned(ty);
                self.emit(c, Op::Transpose, 0, &[v], turned)
            }
            _ => v,
        }
    }
    /// The number of scalars and vectors that a value consists of. With `loops`, a long array counts as one element, because it gets a loop.
    fn size(&mut self, ty: TypeId, loops: bool) -> usize {
        match self.shape(ty) {
            Shape::Struct(fields) => fields
                .iter()
                .fold(0usize, |n, f| n.saturating_add(self.size(*f, loops))),
            Shape::Array(e, n) if loops && n > UNROLLED => self.size(e, loops),
            Shape::Array(e, n) => self.size(e, loops).saturating_mul(n as usize),
            Shape::Matrix(_, n) => n as usize,
            _ => 1,
        }
    }
    /// Whether this is or ends with an array that nobody can copy, which is reported.
    fn has_no_length(&mut self, c: C, ty: TypeId) -> bool {
        let mut found = false;
        let mut seen: Set<TypeId> = Set::new();
        let mut open: List<TypeId> = list![ty];
        while let Some(t) = open.pop().filter(|_| !found) {
            match self.t.types.get(t) {
                Type::RuntimeArray { .. } => found = true,
                Type::Struct(s) if seen.insert(t) => {
                    open.extend(self.t.structs[s].fields.iter().map(|f| f.ty));
                }
                _ => {}
            }
        }
        if found {
            let what = "an array without a length as a value";
            let span = Span::at(c.out.loc, 1);
            self.c.diags.push(Diag::unsupported(
                span,
                what,
                "read the elements one by one",
            ));
        }
        found
    }
    fn is_small(&mut self, ty: TypeId, loops: bool, loc: Loc) -> bool {
        let ok = self.size(ty, loops) <= PARTS;
        if !ok {
            self.c.diags.push(
                Diag::error(
                    55204,
                    Span::at(loc, 1),
                    text!("this copies a value of more than {PARTS} numbers and vectors at once"),
                )
                .help("copy the parts that you need, or use a loop"),
            );
        }
        ok
    }

    fn load(&mut self, c: C, p: Place, need: &Need) -> Val {
        if need.is_none() {
            return self.undef(p.ty);
        }
        let p = self.unboxed(c, p);
        if p.row.is_some()
            && let Shape::Vector(scalar, n) = self.shape(p.ty)
        {
            let mut parts = List::new();
            for k in 0..n {
                let k = self.uint(k);
                let part = self.elem(c, p, k);
                parts.push(self.load(c, Place { ty: scalar, ..part }, need));
            }
            return self.emit(c, Op::Make, 0, &parts, p.ty);
        }
        match self.shape(p.ty) {
            Shape::Struct(fields) => {
                let mut parts = List::new();
                for (k, f) in fields.into_iter().enumerate() {
                    let need = need.part(k as u32);
                    let place = match need.is_none() {
                        true => None,
                        false => self.field(c, p, k as u32),
                    };
                    parts.push(match place {
                        Some(p) => self.load(c, p, &need),
                        None => {
                            // What a pointer points to lacks an array without a length as well as fields without data.
                            if !need.is_none() {
                                self.has_no_length(c, f);
                            }
                            self.undef(f)
                        }
                    });
                }
                let ty = self.ty(p.ty);
                self.emit(c, Op::Make, 0, &parts, ty)
            }
            Shape::Matrix(_, rows) => {
                let (line, n) = lines(self.t.types, p.ty);
                let by_rows = n == rows && matches!(self.major(p.ty), Major::Row);
                let mut parts = List::new();
                for k in 0..n {
                    if by_rows && need.part(k).is_none() {
                        parts.push(self.undef(line));
                        continue;
                    }
                    let k = self.uint(k);
                    let at = self.step(c, p, k);
                    parts.push(self.load(c, Place { ty: line, ..at }, &Need::WHOLE));
                }
                self.matrix(c, &parts, p.ty)
            }
            Shape::Array(elem, n) => {
                let ty = self.ty(p.ty);
                let single = !need.whole && need.parts.len() <= UNROLLED as usize;
                if n > UNROLLED && !single {
                    let n = self.uint(n);
                    return self.load_long(c, p, elem, n);
                }
                let mut parts = List::new();
                if n > UNROLLED {
                    // Only a few elements of a long array are used, so the others must not become operands.
                    let mut v = self.undef(p.ty);
                    for (&k, need) in need.parts.iter() {
                        let index = self.uint(k);
                        let at = self.elem(c, p, index);
                        let x = self.load(c, at, need);
                        v = c.out.val(Op::WithElem, 0, &[v, index, x], ty);
                    }
                    return v;
                }
                for k in 0..n {
                    let need = need.part(k);
                    if need.is_none() {
                        parts.push(self.undef(elem));
                        continue;
                    }
                    let k = self.uint(k);
                    let at = self.elem(c, p, k);
                    parts.push(self.load(c, at, &need));
                }
                self.emit(c, Op::Make, 0, &parts, ty)
            }
            _ if let Type::LateArray { elem, len, .. } = self.t.types.get(p.ty) => {
                let n = self.late_length(c, len);
                self.load_long(c, p, elem, n)
            }
            _ if self.has_no_length(c, p.ty) => self.undef(p.ty),
            _ => {
                let v = c.out.val(Op::Load, p.told.to_bits(), &[p.ptr], p.stored);
                self.load_value(c, v, p.ty)
            }
        }
    }
    /// The length of an array that the host decides, as an index.
    fn late_length(&mut self, c: C, len: ConstId) -> Val {
        let uint = Facts::<Mono>::uint_ty(self.t);
        self.emit(c, Op::Cast, 0, &[Val::constant(len)], uint)
    }
    /// Moves the counter of a buffer, and gives the number that belongs to the thread with the element of this number.
    ///
    /// Only Direct3D has instructions for buffers with a counter. Elsewhere the counter is a buffer of its own, and the elements are like others.
    fn counted(
        &mut self,
        c: C,
        buffer: Val,
        (ty, layout, stored): Content,
        by: i32,
    ) -> (Val, Place) {
        let uint = Facts::<Mono>::uint_ty(self.t);
        let n = c.out.val(Op::BufCount, by as u32, &[buffer], uint);
        let to = self.t.types.ptr(stored, Space::Storage);
        let place = Place {
            ptr: c.out.val(Op::BufPtr, 0, &[buffer, n], to),
            space: Space::Storage,
            ty,
            stored,
            layout,
            row: None,
            told: MemoryUse::default(),
        };
        (n, place)
    }
    /// Takes the last element, or gives zeros when there is none.
    fn consume(&mut self, c: C, buffer: Val, element: (TypeId, LayoutId, TypeId)) -> Val {
        let to = self.ty(element.0);
        let bool_ = Facts::<Mono>::bool_ty(self.t);
        let (n, place) = self.counted(c, buffer, element, -1);
        // The counter of an empty buffer goes below zero.
        let last = self.uint(i32::MAX as u32);
        let has_one = c.out.val(Op::Le, 0, &[n, last], bool_);
        let choice = c.out.begin(Op::If, 0, &[has_one], 2, &[to]);
        c.out.open(choice, 0, &[]);
        let v = self.load(c, place, &Need::WHOLE);
        c.out.jump(Op::Break, choice, &[v]);
        c.out.close();
        c.out.open(choice, 1, &[]);
        let none = Val::constant(self.t.consts.add(Const::Zero(to)));
        c.out.jump(Op::Break, choice, &[none]);
        c.out.close();
        c.out.result(choice, 0)
    }
    fn variable(&mut self, c: C, ty: TypeId) -> Val {
        let ptr = Facts::<Mono>::local(self.t, ty);
        c.out.val(Op::Var, 0, &[], ptr)
    }
    fn load_long(&mut self, c: C, p: Place, elem: TypeId, n: Val) -> Val {
        let ty = self.ty(p.ty);
        let var = self.variable(c, ty);
        let to = self.ty(elem);
        let to = Facts::<Mono>::local(self.t, to);
        let l = Repeat::open(self.t, &mut c.out, n);
        let at = self.elem(c, p, l.round);
        let v = self.load(c, at, &Need::WHOLE);
        let into = c.out.val(Op::ElemPtr, 0, &[var, l.round], to);
        c.out.emit(Op::Store, 0, &[into, v], &[]);
        l.close(self.t, &mut c.out);
        c.out.val(Op::Load, 0, &[var], ty)
    }

    fn store_long(&mut self, c: C, p: Place, v: Val, elem: TypeId, n: Val) {
        let ty = self.ty(p.ty);
        let var = self.variable(c, ty);
        c.out.emit(Op::Store, 0, &[var, v], &[]);
        let elem = self.ty(elem);
        let from = Facts::<Mono>::local(self.t, elem);
        let l = Repeat::open(self.t, &mut c.out, n);
        let part = c.out.val(Op::ElemPtr, 0, &[var, l.round], from);
        let x = c.out.val(Op::Load, 0, &[part], elem);
        let at = self.elem(c, p, l.round);
        self.store(c, at, x);
        l.close(self.t, &mut c.out);
    }
    fn store(&mut self, c: C, p: Place, v: Val) {
        let p = self.unboxed(c, p);
        if p.row.is_some()
            && let Shape::Vector(scalar, n) = self.shape(p.ty)
        {
            for k in 0..n {
                let k = self.uint(k);
                let x = self.emit(c, Op::Elem, 0, &[v, k], scalar);
                let at = self.elem(c, p, k);
                self.store(c, at, x);
            }
            return;
        }
        match self.shape(p.ty) {
            Shape::Struct(fields) => {
                for (k, f) in fields.into_iter().enumerate() {
                    if let Some(at) = self.field(c, p, k as u32) {
                        let f = self.ty(f);
                        let x = self.emit(c, Op::Field, k as u32, &[v], f);
                        self.store(c, at, x);
                    } else {
                        self.has_no_length(c, f);
                    }
                }
            }
            Shape::Matrix(..) => {
                let (line, n) = lines(self.t.types, p.ty);
                let v = self.as_lines(c, v, p.ty);
                for k in 0..n {
                    let k = self.uint(k);
                    let x = self.emit(c, Op::Elem, 0, &[v, k], line);
                    let at = self.step(c, p, k);
                    self.store(c, Place { ty: line, ..at }, x);
                }
            }
            Shape::Array(elem, n) if n > UNROLLED => {
                let n = self.uint(n);
                self.store_long(c, p, v, elem, n);
            }
            Shape::Array(elem, n) => {
                let elem = self.ty(elem);
                for k in 0..n {
                    let k = self.uint(k);
                    let x = self.emit(c, Op::Elem, 0, &[v, k], elem);
                    let at = self.elem(c, p, k);
                    self.store(c, at, x);
                }
            }
            _ if let Type::LateArray { elem, len, .. } = self.t.types.get(p.ty) => {
                let n = self.late_length(c, len);
                self.store_long(c, p, v, elem, n);
            }
            _ if self.has_no_length(c, p.ty) => {}
            _ => {
                let v = self.store_value(c, v, p.ty, p.stored);
                c.out.emit(Op::Store, p.told.to_bits(), &[p.ptr, v], &[]);
            }
        }
    }

    /// A value in the type that its bytes have, for the instructions that move whole elements.
    fn pack(&mut self, c: C, v: Val, ty: TypeId, at: LayoutId) -> Val {
        let Some(stored) = self.stored(ty, at) else {
            return self.undef(ty);
        };
        match self.shape(ty) {
            Shape::Struct(fields) => {
                let Type::Struct(s) = self.t.types.get(ty) else {
                    unreachable!("the shape is that of a struct");
                };
                let mut parts = List::new();
                for (k, f) in fields.into_iter().enumerate() {
                    let Some((inner, offset)) = self.c.field(s, k as u32, at) else {
                        continue;
                    };
                    if self.stored(f, inner).is_some() {
                        let to = self.ty(f);
                        let x = self.emit(c, Op::Field, k as u32, &[v], to);
                        parts.push((offset, self.pack(c, x, f, inner)));
                    }
                }
                if self.c.sorts_fields() {
                    parts.sort_by_key(|p| p.0);
                }
                let parts: List<Val> = parts.iter().map(|p| p.1).collect();
                c.out.val(Op::Make, 0, &parts, stored)
            }
            Shape::Matrix(..) => {
                let (line, n) = lines(self.t.types, ty);
                let Type::Array { elem, .. } = self.t.types.get(stored) else {
                    unreachable!("a matrix is an array in memory");
                };
                let v = self.as_lines(c, v, ty);
                let mut parts = List::new();
                for k in 0..n {
                    let k = self.uint(k);
                    let x = self.emit(c, Op::Elem, 0, &[v, k], line);
                    parts.push(self.store_value(c, x, line, elem));
                }
                c.out.val(Op::Make, 0, &parts, stored)
            }
            Shape::Array(elem, n) => {
                let inner = self.c.element(at).map_or(at, |e| e.0);
                let to = self.ty(elem);
                let mut parts = List::new();
                for k in 0..n {
                    let k = self.uint(k);
                    let x = self.emit(c, Op::Elem, 0, &[v, k], to);
                    parts.push(self.pack(c, x, elem, inner));
                }
                c.out.val(Op::Make, 0, &parts, stored)
            }
            _ => self.store_value(c, v, ty, stored),
        }
    }
    fn unpack(&mut self, c: C, v: Val, ty: TypeId, at: LayoutId) -> Val {
        let Some(stored) = self.stored(ty, at) else {
            return self.undef(ty);
        };
        match self.shape(ty) {
            Shape::Struct(fields) => {
                let Type::Struct(s) = self.t.types.get(ty) else {
                    unreachable!("the shape is that of a struct");
                };
                let mut kept = List::new();
                for (k, &f) in fields.iter().enumerate() {
                    if let Some((inner, offset)) = self.c.field(s, k as u32, at)
                        && self.stored(f, inner).is_some()
                    {
                        kept.push((offset, k));
                    }
                }
                if self.c.sorts_fields() {
                    kept.sort_by_key(|p| p.0);
                }
                let mut parts = List::new();
                for (k, f) in fields.into_iter().enumerate() {
                    let inner = self.c.field(s, k as u32, at).map(|f| f.0);
                    let found = inner.and_then(|at| Some((at, self.stored(f, at)?)));
                    let place = kept.iter().position(|p| p.1 == k);
                    parts.push(match found.zip(place) {
                        Some(((inner, t), place)) => {
                            let x = c.out.val(Op::Field, place as u32, &[v], t);
                            self.unpack(c, x, f, inner)
                        }
                        None => self.undef(f),
                    });
                }
                let ty = self.ty(ty);
                c.out.val(Op::Make, 0, &parts, ty)
            }
            Shape::Matrix(..) => {
                let (line, n) = lines(self.t.types, ty);
                let Type::Array { elem, .. } = self.t.types.get(stored) else {
                    unreachable!("a matrix is an array in memory");
                };
                let mut parts = List::new();
                for k in 0..n {
                    let k = self.uint(k);
                    let x = c.out.val(Op::Elem, 0, &[v, k], elem);
                    parts.push(self.load_value(c, x, line));
                }
                self.matrix(c, &parts, ty)
            }
            Shape::Array(elem, n) => {
                let inner = self.c.element(at).map_or(at, |e| e.0);
                let from = self.stored(elem, inner).unwrap_or(elem);
                let mut parts = List::new();
                for k in 0..n {
                    let k = self.uint(k);
                    let x = c.out.val(Op::Elem, 0, &[v, k], from);
                    parts.push(self.unpack(c, x, elem, inner));
                }
                let ty = self.ty(ty);
                c.out.val(Op::Make, 0, &parts, ty)
            }
            _ => self.load_value(c, v, ty),
        }
    }

    // Raw buffers.

    /// Moves a value from or to the bytes of a raw buffer. `value` is there for a store.
    #[allow(clippy::too_many_arguments)]
    fn bytes(
        &mut self,
        c: C,
        raw: Raw,
        offset: u32,
        ty: TypeId,
        at: LayoutId,
        value: Option<Val>,
        need: &Need,
    ) -> Val {
        let load = value.is_none();
        if load && need.is_none() {
            return self.undef(ty);
        }
        let mut parts = List::new();
        let part = |s: &mut Self, c: C, op, k: u32, ty| {
            let ty = s.ty(ty);
            value.map(|v| match op {
                Op::Field => s.emit(c, op, k, &[v], ty),
                _ => {
                    let k = s.uint(k);
                    s.emit(c, op, 0, &[v, k], ty)
                }
            })
        };
        match self.shape(ty) {
            Shape::Struct(fields) => {
                let Type::Struct(s) = self.t.types.get(ty) else {
                    unreachable!("the shape is that of a struct");
                };
                for (k, f) in fields.into_iter().enumerate() {
                    let k = k as u32;
                    let need = need.part(k);
                    let Some((inner, more)) = self.c.field(s, k, at) else {
                        parts.push(self.undef(f));
                        continue;
                    };
                    let v = part(self, c, Op::Field, k, f);
                    parts.push(self.bytes(c, raw, offset + more, f, inner, v, &need));
                }
            }
            _ if self.c.moves_long_vectors
                && matches!(self.t.types.get(ty), Type::CoopVec { .. }) =>
            {
                return self.bytes_of_one(c, raw, offset, ty, value);
            }
            // Elements without data do not count in the size, so there can be too many of them to go through.
            Shape::Array(elem, _) if self.size(elem, false) == 0 => return self.undef(ty),
            Shape::Array(elem, n) => {
                let (inner, stride) = self.c.element(at).unwrap_or((at, 0));
                for k in 0..n {
                    let need = need.part(k);
                    let v = part(self, c, Op::Elem, k, elem);
                    parts.push(self.bytes(c, raw, offset + k * stride, elem, inner, v, &need));
                }
            }
            Shape::Matrix(..) => {
                let (line, n) = lines(self.t.types, ty);
                let layout::Shape::Matrix { stride, .. } = self.c.layouts.types[at].shape else {
                    return self.undef(ty);
                };
                let value = value.map(|v| self.as_lines(c, v, ty));
                for k in 0..n {
                    let v = value.map(|v| {
                        let k = self.uint(k);
                        self.emit(c, Op::Elem, 0, &[v, k], line)
                    });
                    let to = offset + k * stride as u32;
                    parts.push(self.bytes(c, raw, to, line, at, v, &Need::WHOLE));
                }
                return match load {
                    true => self.matrix(c, &parts, ty),
                    false => parts[0],
                };
            }
            _ if matches!(self.t.types.get(ty), Type::LateArray { .. }) => {
                let what = "an array whose length the host sets as a value of a raw buffer";
                let span = Span::at(c.out.loc, 1);
                self.c.diags.push(Diag::unsupported(
                    span,
                    what,
                    "read the elements one by one",
                ));
                return self.undef(ty);
            }
            _ if self.has_no_length(c, ty) => return self.undef(ty),
            _ => return self.bytes_of_one(c, raw, offset, ty, value),
        }
        match load {
            true => {
                let ty = self.ty(ty);
                self.emit(c, Op::Make, 0, &parts, ty)
            }
            false => self.uint(0),
        }
    }
    fn bytes_of_one(&mut self, c: C, raw: Raw, offset: u32, ty: TypeId, value: Option<Val>) -> Val {
        let uint = Facts::<Mono>::uint_ty(self.t);
        let more = self.uint(offset);
        let at = self.emit(c, Op::Add, 0, &[raw.at, more], uint);
        // A promise about the whole says less about a part that is not at a multiple of it.
        let align = match offset {
            0 => raw.align,
            n => raw.align.min(1 << n.trailing_zeros()),
        };
        let stored = match self.t.types.get(ty) {
            Type::Scalar(Scalar::Bool) => uint,
            Type::Vector(Scalar::Bool, n) => self.t.types.vector(Scalar::U32, n as u32),
            // The bytes of a pointer are the number of its address.
            Type::Ptr { .. } => {
                let number = self.t.types.scalar(Scalar::U64);
                return match value {
                    Some(v) => {
                        let v = self.emit(c, Op::PtrToInt, 0, &[v], number);
                        self.bytes_of_one(c, raw, offset, number, Some(v))
                    }
                    None => {
                        let v = self.bytes_of_one(c, raw, offset, number, None);
                        let ty = self.ty(ty);
                        self.emit(c, Op::IntToPtr, 0, &[v], ty)
                    }
                };
            }
            _ => self.ty(ty),
        };
        match value {
            Some(v) => {
                let v = self.store_value(c, v, ty, stored);
                let v = self.as_words(v, stored).unwrap_or(v);
                c.out.emit(Op::ByteStore, align, &[raw.buffer, at, v], &[]);
                self.uint(0)
            }
            None => {
                let v = c.out.val(Op::ByteLoad, align, &[raw.buffer, at], stored);
                self.load_value(c, v, ty)
            }
        }
    }
    /// A constant of 64 bits as two words, where the target has no such type.
    ///
    /// Nothing else can have the type there, and the target does not need it to write the constant.
    fn as_words(&mut self, v: Val, ty: TypeId) -> Option<Val> {
        let Type::Scalar(s) = self.t.types.get(ty) else {
            return None;
        };
        if s.bits() != 64 || self.c.layouts.options.platform.has_scalar(s) {
            return None;
        }
        let bits = match self.t.consts.get(v.as_const()?) {
            Const::Scalar(_, bits) => *bits,
            Const::Zero(_) => 0,
            _ => return None,
        };
        let words = [bits as u32, (bits >> 32) as u32].map(|word| {
            let word = Const::Scalar(Scalar::U32, word as u64);
            self.t.consts.add(word)
        });
        let ty = self.t.types.vector(Scalar::U32, 2);
        Some(Val::constant(
            self.t.consts.add(Const::Composite(ty, List::from(words))),
        ))
    }

    // Instructions.

    fn major(&self, ty: TypeId) -> Major {
        match self.t.types.get(ty) {
            Type::Matrix { major, .. } => major,
            _ => Major::Row,
        }
    }
    /// The place that an address of the source names, if it is in a buffer.
    fn place(&mut self, c: C, v: Val) -> Option<Place> {
        if let Some(p) = v.as_value().and_then(|old| self.places[old]) {
            return Some(p);
        }
        // A device pointer is a value that can come from anywhere. A constant one leads nowhere, and is still used like others.
        let ty = type_of(self.t, c.src, v);
        let (to, layout) = self.pointee(ty)?;
        Some(Place {
            ptr: c.val(v, self),
            space: Space::Device,
            ty: to,
            stored: self.stored(to, layout)?,
            layout,
            row: None,
            told: MemoryUse::default(),
        })
    }
    /// Whether an operand is a device pointer to something that has no type in memory.
    ///
    /// That is something without data, or an array without a length that the target cannot describe there.
    fn is_empty(&mut self, c: C, v: Val) -> bool {
        let ty = type_of(self.t, c.src, v);
        let pointee = self.pointee(ty);
        pointee.is_some_and(|(to, layout)| self.stored(to, layout).is_none())
    }
    /// What a device pointer of the source points to, with its layout.
    fn pointee(&self, pointer: TypeId) -> Option<(TypeId, LayoutId)> {
        match self.t.types.get(pointer) {
            Type::Ptr { to, space } if space.is_device() => {
                Some((to, self.c.pointees[&(to, space)]))
            }
            _ => None,
        }
    }
    /// The distance of numbers or vectors behind such a pointer, if its rules put gaps between them. The type in memory does not know those.
    fn far(&self, pointer: TypeId) -> Option<u32> {
        let (to, layout) = self.pointee(pointer)?;
        let own = match self.t.types.get(self.stored(to, layout)?) {
            Type::Scalar(s) => s.bits().max(8) / 8,
            Type::Vector(s, n) => s.bits().max(8) / 8 * n as u32,
            Type::Ptr { .. } => 8,
            // It is only there because the address leads to it.
            Type::Struct(s) if !matches!(self.t.types.get(to), Type::Struct(_)) => {
                self.t.structs[s].memory.map(|m| m.size)?
            }
            _ => return None,
        };
        let names_rules =
            |t| matches!(t, Type::Ptr { space, .. } if space.rules() != Rules::Target);
        let is_named = names_rules(self.t.types.get(pointer));
        self.c.stride(layout).filter(|&s| is_named && s != own)
    }
    /// Moves a pointer by some elements. `ty` is its type in the source.
    fn step_over(&mut self, c: C, at: Val, by: Val, ty: TypeId) -> Val {
        let to = self.ty(ty);
        let Some(stride) = self.far(ty) else {
            return self.emit(c, Op::PtrOffset, 0, &[at, by], to);
        };
        let long = self.t.types.scalar(Scalar::U64);
        let start = self.emit(c, Op::PtrToInt, 0, &[at], long);
        let by = self.emit(c, Op::Cast, 0, &[by], long);
        let stride = Val::constant(self.t.consts.add(Const::Scalar(Scalar::U64, stride as u64)));
        let far = self.emit(c, Op::Mul, 0, &[by, stride], long);
        let at = self.emit(c, Op::Add, 0, &[start, far], long);
        self.emit(c, Op::IntToPtr, 0, &[at], to)
    }
    /// Rewrites an instruction on such a pointer. Everything in it is at its address, because nothing before it has a size.
    fn nothing(&mut self, c: C, i: &Inst, args: &[Val]) -> bool {
        let result = i.results.first();
        let new = match (i.op, result) {
            (Op::Store | Op::StoreSwizzle, _) => return true,
            (Op::Load, Some(v)) => {
                self.has_no_length(c, c.src.values[v]);
                let ty = self.ty(c.src.values[v]);
                self.undef(ty)
            }
            (Op::PtrOffset, _) => c.val(args[0], self),
            (Op::FieldPtr | Op::ElemPtr, Some(v)) => {
                let base = c.val(args[0], self);
                let at = self.converted(c, base, c.src.values[v]);
                match i.op {
                    // What follows such an array can be reached through it.
                    Op::ElemPtr if !self.is_empty(c, Val::value(v)) => {
                        let k = c.val(args[1], self);
                        self.step_over(c, at, k, c.src.values[v])
                    }
                    _ => at,
                }
            }
            _ => return false,
        };
        c.map(result.expect("only a store has no result"), new);
        true
    }
    /// Rewrites an instruction on the address of a field that has no data in a buffer. Nothing is there to be read or written.
    ///
    /// Each step has to be left out, because an index that only the shader knows would need the array around it in memory.
    fn without_place(&mut self, c: C, i: &Inst) -> bool {
        let Some(v) = i.results.first() else {
            return matches!(i.op, Op::Store | Op::StoreSwizzle);
        };
        match i.op {
            Op::Load => {}
            Op::FieldPtr | Op::ElemPtr => _ = self.gone.insert(v),
            _ => return false,
        }
        let none = self.undef(c.src.values[v]);
        c.map(v, none);
        true
    }
    /// A device pointer with another type. `ty` is the type in the source.
    fn converted(&mut self, c: C, v: Val, ty: TypeId) -> Val {
        let to = self.ty(ty);
        match Facts::<Mono>::ty_of(self.t, &c.out, v) == to {
            true => v,
            false => self.emit(c, Op::PtrCast, 0, &[v], to),
        }
    }
    /// The address of a field without data in memory of the device.
    fn empty_field(&mut self, c: C, p: Place, k: u32, ty: TypeId, loc: Loc) -> Option<Val> {
        let Type::Struct(s) = self.t.types.get(p.ty) else {
            return None;
        };
        let fields = self.t.structs[s].fields.len() as u32;
        let offset = self.c.start(s, fields, k, p.layout)?;
        if offset == 0 {
            return Some(self.converted(c, p.ptr, ty));
        }
        let words = u32::try_from(offset / 4).ok()?;
        if offset % 4 != 0 {
            if self.c.layouts.options.platform.lang != Lang::Spirv {
                let what =
                    "the address of a field without data that is not at a multiple of 4 bytes";
                let span = Span::at(loc, 1);
                self.c
                    .diags
                    .push(Diag::unsupported(span, what, "leave the field out"));
                return None;
            }
            let long = self.t.types.scalar(Scalar::U64);
            let start = self.emit(c, Op::PtrToInt, 0, &[p.ptr], long);
            let by = Val::constant(self.t.consts.add(Const::Scalar(Scalar::U64, offset)));
            let at = self.emit(c, Op::Add, 0, &[start, by], long);
            let to = self.ty(ty);
            return Some(self.emit(c, Op::IntToPtr, 0, &[at], to));
        }
        let uint = self.t.types.scalar(Scalar::U32);
        let uints = self.t.types.ptr(uint, Space::Device);
        let start = self.emit(c, Op::PtrCast, 0, &[p.ptr], uints);
        let k = self.uint(words);
        let at = self.emit(c, Op::PtrOffset, 0, &[start, k], uints);
        Some(self.converted(c, at, ty))
    }
    fn set(&mut self, c: C, v: ValueId, p: Place) {
        self.places[v] = Some(p);
        let ty = c.src.values[v];
        let ptr = match p.row {
            // An address of a row of a matrix leads to a vector like others.
            None if p.space == Space::Device => self.converted(c, p.ptr, ty),
            None => p.ptr,
            Some(_) => self.undef(ty),
        };
        c.map(v, ptr);
    }
    fn content(&mut self, buffer: Val, loc: Loc) -> Option<Content> {
        if self
            .handle(buffer)
            .is_some_and(|g| self.c.empty.contains(&g))
        {
            return None;
        }
        let found = match self.handle(buffer) {
            Some(g) => self.c.elements.get(&g).copied(),
            None => buffer
                .as_value()
                .and_then(|v| self.numbered.get(&v).copied()),
        };
        if found.is_none() {
            // Layout has reported a parameter that has no place.
            let what = "the data of a parameter without a layout";
            self.c.diags.push(Diag::unsupported(
                Span::at(loc, 1),
                what,
                "give the parameter a type with a layout, such as 'ConstantBuffer'",
            ));
        }
        found
    }
    /// The global behind a resource or the address of one.
    fn handle(&self, v: Val) -> Option<GlobalId> {
        match v.as_value() {
            Some(v) => self.handles[v],
            None => match self.t.consts.get(v.as_const()?) {
                Const::Global(g) => Some(*g),
                _ => None,
            },
        }
    }
}

#[derive(Clone, Copy)]
struct Raw {
    buffer: Val,
    at: Val,
    align: u32,
}

impl Edit<Mono, Mono> for Rewrite<'_, '_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        self.c.values.get(&ty).copied().unwrap_or(ty)
    }
    fn constant(&mut self, k: ConstId) -> Val {
        Val::constant(constant(&self.c.values, self.t.consts, k))
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let src = c.src;
        let i = src.insts[id];
        let args = src.args(id);
        let result = i.results.first();
        if args.first().is_some_and(|p| self.is_empty(c, *p)) && self.nothing(c, &i, args) {
            return true;
        }
        let from = args.first().and_then(|p| p.as_value());
        if from.is_some_and(|p| self.gone.contains(&p)) && self.without_place(c, &i) {
            return true;
        }
        match i.op {
            Op::PtrOffset => {
                let v = result.expect("an address is a result");
                let ty = c.src.values[v];
                if self.far(ty).is_none() {
                    return false;
                }
                let (at, by) = (c.val(args[0], self), c.val(args[1], self));
                let new = self.step_over(c, at, by, ty);
                c.map(v, new);
            }
            Op::Load | Op::ElemPtr if self.handle(args[0]).is_some_and(|g| self.is_handle(g)) => {
                let g = self.handle(args[0]).expect("the guard has found it");
                let v = result.expect("a load has a result");
                self.handles[v] = Some(g);
                // The new type is that of the global or of its elements.
                let args = c.vals(args, self);
                let from = Facts::<Mono>::ty_of(self.t, &c.out, args[0]);
                let mut ty = Facts::<Mono>::pointee(self.t, from);
                if i.op == Op::ElemPtr {
                    let (Type::Array { elem, .. }
                    | Type::LateArray { elem, .. }
                    | Type::RuntimeArray { elem, .. }) = self.t.types.get(ty)
                    else {
                        unreachable!("only arrays of resources have elements");
                    };
                    ty = self.t.types.ptr(elem, Space::Handle);
                }
                let new = c.out.val(i.op, i.data, &args, ty);
                c.map(v, new);
            }
            op if op == Op::ResourceAt || op.is_foreign() => {
                for v in i.results.iter() {
                    if let Some(&content) = self.c.numbered.get(&src.values[v]) {
                        self.numbered.insert(v, content);
                    }
                }
                return false;
            }
            Op::ConstPtr | Op::BufPtr => {
                let v = result.expect("an address is a result");
                let Some((ty, layout, stored)) = self.content(args[0], i.loc) else {
                    let none = self.undef(src.values[v]);
                    c.map(v, none);
                    return true;
                };
                // A block of GLSL is addressed like constants and changed like a list.
                let space = match self.t.types.get(src.values[v]) {
                    Type::Ptr { space, .. } => space,
                    _ => Space::Storage,
                };
                let args = c.vals(args, self);
                let to = self.t.types.ptr(stored, space);
                let ptr = c.out.val(i.op, i.data, &args, to);
                let place = Place {
                    ptr,
                    space,
                    ty,
                    stored,
                    layout,
                    row: None,
                    told: MemoryUse::default(),
                };
                self.set(c, v, place);
            }
            Op::FieldPtr | Op::ElemPtr => {
                let Some(p) = self.place(c, args[0]) else {
                    return false;
                };
                let v = result.expect("an address is a result");
                let new = match i.op {
                    Op::FieldPtr => self.field(c, p, i.data),
                    _ => {
                        let k = c.val(args[1], self);
                        Some(self.elem(c, p, k))
                    }
                };
                match new {
                    Some(p) => self.set(c, v, p),
                    None => {
                        let ty = src.values[v];
                        let new = match p.space {
                            Space::Device => self.empty_field(c, p, i.data, ty, i.loc),
                            _ => {
                                self.gone.insert(v);
                                None
                            }
                        };
                        let ty = self.ty(ty);
                        let new = new.unwrap_or_else(|| self.undef(ty));
                        c.map(v, new);
                    }
                }
            }
            Op::Load => {
                let Some(mut p) = self.place(c, args[0]) else {
                    return false;
                };
                p.told = MemoryUse::from_bits(i.data);
                let v = result.expect("a load has a result");
                if self.needs.fixed[v] {
                    self.kept[v] = Some(p);
                }
                let need = self.needs.of[v].clone();
                if !self.is_small(p.ty, true, i.loc) {
                    let none = self.undef(p.ty);
                    c.map(v, none);
                    return true;
                }
                let new = self.load(c, p, &need);
                c.map(v, new);
            }
            // The way to a part of a kept value is kept too, so that an index can be used when it is known.
            Op::Field | Op::Elem => {
                let v = result.expect("a part is a result");
                let kept = args[0].as_value().and_then(|a| self.kept[a]);
                let Some(p) = kept else {
                    return false;
                };
                let (known, at) = match i.op {
                    Op::Field => (true, self.field(c, p, i.data)),
                    _ => {
                        let k = c.val(args[1], self);
                        let known = Facts::<Mono>::number(self.t, args[1]).is_some();
                        (known, Some(self.elem(c, p, k)))
                    }
                };
                self.kept[v] = at;
                let (false, Some(at)) = (known, at) else {
                    return false;
                };
                let need = self.needs.of[v].clone();
                let new = self.load(c, at, &need);
                c.map(v, new);
            }
            Op::Store => {
                let Some(mut p) = self.place(c, args[0]) else {
                    return false;
                };
                p.told = MemoryUse::from_bits(i.data);
                if self.is_small(p.ty, true, i.loc) {
                    let v = c.val(args[1], self);
                    self.store(c, p, v);
                }
            }
            Op::StoreSwizzle => {
                let Some(p) = self.place(c, args[0]) else {
                    return false;
                };
                let p = self.unboxed(c, p);
                let v = c.val(args[1], self);
                let mask = Swizzle(i.data);
                let Shape::Vector(scalar, _) = self.shape(p.ty) else {
                    self.store(c, p, v);
                    return true;
                };
                if p.row.is_some() {
                    for (k, to) in mask.iter().enumerate() {
                        let x = match mask.len() {
                            1 => v,
                            _ => {
                                let k = self.uint(k as u32);
                                self.emit(c, Op::Elem, 0, &[v, k], scalar)
                            }
                        };
                        let to = self.uint(to);
                        let at = self.elem(c, p, to);
                        self.store(c, at, x);
                    }
                    return true;
                }
                let n = mask.len() as u32;
                let part = Facts::<Mono>::vector(self.t, scalar, n);
                let Type::Vector(s, _) = self.t.types.get(p.stored) else {
                    unreachable!("a vector is a vector in memory");
                };
                let stored = self.t.types.vector(s, n);
                let v = self.store_value(c, v, part, stored);
                c.out.emit(Op::StoreSwizzle, i.data, &[p.ptr, v], &[]);
            }
            Op::BufLen | Op::BufCount | Op::BufAppend | Op::BufConsume
                if self
                    .handle(args[0])
                    .is_some_and(|g| self.c.empty.contains(&g)) =>
            {
                let what = "the length or the counter of a buffer without any data";
                let span = Span::at(i.loc, 1);
                self.c.diags.push(Diag::unsupported(
                    span,
                    what,
                    "give the elements at least one number",
                ));
                if let Some(v) = result {
                    let ty = self.ty(src.values[v]);
                    let none = self.undef(ty);
                    c.map(v, none);
                }
            }
            Op::BufStride => {
                let content = self.content(args[0], i.loc);
                let stride = content.map(|(_, at, _)| self.c.stride(at));
                if stride == Some(None) {
                    let what = "elements of more than 4 gigabytes";
                    let span = Span::at(i.loc, 1);
                    self.c
                        .diags
                        .push(Diag::unsupported(span, what, "use smaller elements"));
                }
                let stride = self.uint(stride.flatten().unwrap_or(0));
                c.map(result.expect("a stride is a result"), stride);
            }
            Op::BufAppend | Op::BufConsume => {
                let Some((ty, at, stored)) = self.content(args[0], i.loc) else {
                    if let Some(v) = result {
                        let none = self.undef(src.values[v]);
                        c.map(v, none);
                    }
                    return true;
                };
                if !self.c.lang.is_d3d() {
                    let buffer = c.val(args[0], self);
                    let element = (ty, at, stored);
                    match (i.op, result) {
                        (Op::BufConsume, Some(v)) => {
                            let new = self.consume(c, buffer, element);
                            c.map(v, new);
                        }
                        _ => {
                            let v = c.val(args[1], self);
                            let place = self.counted(c, buffer, element, 1).1;
                            self.store(c, place, v);
                        }
                    }
                    return true;
                }
                // The whole element is one value here, so no loop can go over a part of it.
                if !self.is_small(ty, false, i.loc) {
                    if let Some(v) = result {
                        let none = self.undef(ty);
                        c.map(v, none);
                    }
                    return true;
                }
                let buffer = c.val(args[0], self);
                match (i.op, result) {
                    (Op::BufConsume, Some(v)) => {
                        let x = c.out.val(Op::BufConsume, i.data, &[buffer], stored);
                        let new = self.unpack(c, x, ty, at);
                        c.map(v, new);
                    }
                    _ => {
                        let v = c.val(args[1], self);
                        let v = self.pack(c, v, ty, at);
                        c.out.emit(Op::BufAppend, i.data, &[buffer, v], &[]);
                    }
                }
            }
            Op::ByteLoad | Op::ByteStore => {
                let ty = match result {
                    Some(v) => src.values[v],
                    None => type_of(self.t, src, args[2]),
                };
                let layout = self.c.raw[&ty];
                // There is no loop here, because the address of a part is a number and not a place.
                if !self.is_small(ty, false, i.loc) {
                    if let Some(v) = result {
                        let none = self.undef(ty);
                        c.map(v, none);
                    }
                    return true;
                }
                let raw = Raw {
                    buffer: c.val(args[0], self),
                    at: c.val(args[1], self),
                    align: i.data,
                };
                match result {
                    Some(v) => {
                        let need = self.needs.of[v].clone();
                        let new = self.bytes(c, raw, 0, ty, layout, None, &need);
                        c.map(v, new);
                    }
                    None => {
                        let v = c.val(args[2], self);
                        self.bytes(c, raw, 0, ty, layout, Some(v), &Need::WHOLE);
                    }
                }
            }
            _ => {
                let mut places = args.iter().filter_map(|a| self.places[a.as_value()?]);
                if places.any(|p| p.row.is_some()) {
                    let what = "the address of a row of a matrix that is stored by columns";
                    self.c.diags.push(Diag::unsupported(
                        Span::at(i.loc, 1),
                        what,
                        "copy the row to a variable, and point to that",
                    ));
                }
                return false;
            }
        }
        true
    }
}

impl Rewrite<'_, '_, '_> {
    fn is_handle(&self, g: GlobalId) -> bool {
        self.t.globals[g].space == Space::Handle
    }
}

/// Whether a type in memory describes something else than values of the type `old`, and not only where its parts lie.
fn is_changed(m: &Module<Mono>, old: TypeId, new: TypeId) -> bool {
    match (m.types.get(old), m.types.get(new)) {
        _ if old == new => false,
        (Type::Struct(_), Type::Struct(new)) => m.structs[new].memory.is_some_and(|m| m.differs),
        (Type::Array { elem: old, .. }, Type::Array { elem: new, .. })
        | (Type::LateArray { elem: old, .. }, Type::LateArray { elem: new, .. })
        | (Type::RuntimeArray { elem: old, .. }, Type::RuntimeArray { elem: new, .. }) => {
            is_changed(m, old, new)
        }
        // The values of addresses get the type that they have in memory.
        (Type::Ptr { .. }, Type::Ptr { .. }) => false,
        _ => true,
    }
}
