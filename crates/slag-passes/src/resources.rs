//! Makes every use of a resource name the global that holds it.
//!
//! Most targets have no values that are resources. A resource there is a declaration, and the code mentions it by name.
//! So this pass finds out for each value which declaration it comes from, and removes the value.
//! What is left of a value are its data and the indices into arrays of resources, and those are passed around as numbers.
//!
//! - A function that takes resources is copied for each combination of declarations that it is called with.
//! - A struct that contains resources becomes a struct of its data.
//! - A parameter of the module that was such a struct becomes one global for each resource, and an array of them one array for each.
//! - A texture with a sampler of its own becomes a texture and a sampler where the target does not have such a thing, or where the program puts it together.
//! - Parameters of the module that are plain data move into one constant buffer.
//!
//! Functions that return resources or change a variable that contains some have to be in the place of their calls before.

mod asm;

use crate::asm::Foreign;
use crate::coherence::has_coherent_part;
use crate::facts::{Facts, Shape, Tables, has_resource, split};
use crate::reduce;
use slag_base::{Diag, Diags, List, Loc, Map, Names, Span, Table, Text, text};
use slag_ir::*;

/// Where a resource is.
#[derive(Default)]
pub struct Place {
    pub bindings: List<Binding>,
    /// Inside an argument buffer of Metal, the bytes between the elements of each array around the resource, the outermost array first.
    /// Elsewhere the elements of all arrays follow each other, and this is `None`.
    pub strides: Option<List<u32>>,
}

/// Where layout has put things.
pub trait Bindings {
    /// The place of the resource that is reached from a global through these fields. Arrays and buffers do not count as steps.
    /// The error names a construct for which the target has no place.
    fn place(&self, global: GlobalId, path: &[u32]) -> Result<Place, &'static str>;
    /// The binding of the buffer with the loose data of the module or of an entry point.
    fn scope(&self, entry: Option<EntryId>) -> List<Binding>;
    /// Whether a specialization constant is data that the host sets in that buffer, because the target has no such constants.
    fn is_loose(&self, global: GlobalId) -> bool;
}

/// Which types of the source the new types stand for, so that their layout can be found.
#[derive(Default)]
pub struct Shrunk {
    /// The struct with all fields, and the numbers of those that are left.
    pub structs: Map<StructId, (StructId, List<u32>)>,
    /// The structs that hold the loose data, with the globals that became their fields.
    pub scopes: Map<StructId, List<GlobalId>>,
    /// The old global that a new one comes from, and the fields on the way.
    pub globals: Map<GlobalId, (GlobalId, List<u32>)>,
}

/// Whether calls of the function have to be replaced by its body before the pass runs.
///
/// `has_made` says that some resources are in no global, so that no copy of a function can name them.
pub fn needs_inlining(m: &Module<Mono>, f: FuncId, has_made: bool) -> bool {
    let f = &m.funcs[f];
    let behind = |t: TypeId| match m.types.get(t) {
        Type::Ptr { to, .. } => holds_in(m, to),
        _ => false,
    };
    let mut params = f.body.params().iter().map(|v| f.body.values[v]);
    holds_in(m, f.result) || params.any(|t| behind(t) || has_made && holds_in(m, t))
}

/// Rewrites a module. Gives `None` if some resource cannot be named. The diagnostics then say which.
pub fn split_resources(
    m: &mut Module<Mono>,
    platform: &Platform,
    names: &mut Names,
    diags: &mut Diags,
    bindings: &dyn Bindings,
) -> Option<Shrunk> {
    let before = diags.errors();
    let mut s = Splitter {
        platform,
        names,
        diags,
        globals: Map::new(),
        refused: Map::new(),
        shrunk: Shrunk::default(),
        types: Map::new(),
        scopes: Map::new(),
        copies: Map::new(),
        waiting: List::new(),
        size: 0,
    };
    s.declare(m, bindings);
    let old: Table<FuncId, Func<Mono>> = core::mem::take(&mut m.funcs);
    // Functions are copied when a call asks for them, so those that nobody calls are left out.
    let roots: List<FuncId> = match m.entries.is_empty() {
        true => old.ids().filter(|f| !uses_resources(m, &old[*f])).collect(),
        false => m.roots(),
    };
    for &f in &roots {
        s.copy_of(&old, f, List::new());
    }
    let mut next = 0;
    while next < s.waiting.len() {
        let (f, from) = s.waiting[next].clone();
        next += 1;
        let new = s.function(m, &old, f, &from);
        m.funcs.push(new);
    }
    for (_, e) in m.entries.iter_mut() {
        for f in core::iter::once(&mut e.func).chain(&mut e.setup.patch) {
            *f = s.copies[&(*f, List::new())];
        }
    }
    let shrunk = s.shrunk;
    (diags.errors() == before).then_some(shrunk)
}

/// Whether a function takes or returns resources, so that it exists only for its calls.
fn uses_resources(m: &Module<Mono>, f: &Func<Mono>) -> bool {
    let mut params = f.body.params().iter().map(|v| f.body.values[v]);
    holds_in(m, f.result) || params.any(|t| holds_in(m, t))
}

fn holds_in(m: &Module<Mono>, t: TypeId) -> bool {
    has_resource(&m.types, &m.structs, t)
}

/// One step from a global to something in it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Step<I> {
    Field(u32),
    Index(I),
    /// From a constant buffer to what is in it.
    Contents,
    /// From a texture with a sampler of its own to the texture alone, which is 0, or to the sampler, which is 1.
    Separate(u32),
}

/// Where a value comes from, as far as it is known before the program runs.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Origin {
    /// Nothing has been stored yet.
    Nothing,
    Data,
    /// A resource, or something with resources that is still in its global.
    Place(GlobalId, List<Step<()>>),
    /// An acceleration structure of which the program knows the address, so that no global is needed to name it.
    Address,
    /// This value of the body, which code of the target itself has made. It cannot be named, but passed on.
    Made(ValueId),
    Parts(List<Origin>),
    /// It depends on the run which declaration this is.
    Several,
}

/// What a value has become in the new body.
#[derive(Clone, Debug)]
enum Part {
    Nothing,
    Data(Val),
    Place(GlobalId, List<Step<Val>>),
    Address(Val),
    Made(Val),
    Parts(List<Part>),
}

/// A global for one resource that was a part of another global.
#[derive(Clone)]
struct Separate {
    global: GlobalId,
    /// The lengths of the arrays that have become one, or nothing if they are still arrays of arrays.
    lengths: Option<List<u32>>,
}

struct Splitter<'a> {
    platform: &'a Platform,
    names: &'a mut Names,
    diags: &'a mut Diags,
    /// The new global for each resource in the old ones, by its fields.
    globals: Map<(GlobalId, List<u32>), Separate>,
    shrunk: Shrunk,
    /// What the target cannot express in a parameter. It is reported and taken away when something uses that part.
    refused: Map<GlobalId, Option<Text>>,
    /// The type that is left of each type without its resources.
    types: Map<TypeId, Option<TypeId>>,
    /// The buffer that holds the data of a global, and its field there.
    scopes: Map<GlobalId, (GlobalId, u32)>,
    copies: Map<(FuncId, List<Origin>), FuncId>,
    waiting: List<(FuncId, List<Origin>)>,
    size: usize,
}

/// The instructions that a program may have after functions have been copied for their arguments.
const SIZE: usize = 1 << 22;
/// The resources that one parameter may contain. Structs that contain the same struct twice double the number at each level.
const LEAVES: usize = 1 << 14;

impl Splitter<'_> {
    /// The number of the copy of a function for arguments that come from these places.
    fn copy_of(
        &mut self,
        old: &Table<FuncId, Func<Mono>>,
        f: FuncId,
        from: List<Origin>,
    ) -> FuncId {
        let next = FuncId(self.copies.len() as u32);
        let key = (f, from);
        if let Some(&f) = self.copies.get(&key) {
            return f;
        }
        self.copies.insert(key.clone(), next);
        let size = self.size + old[f].body.insts.len();
        if size > SIZE && self.size <= SIZE {
            self.diags.push(
                Diag::error(
                    55204,
                    old[f].span,
                    "the program becomes too large when its functions are copied for the resources that they are called with",
                )
                .help("call functions with fewer different resources"),
            );
        }
        self.size = size;
        self.waiting.push(key);
        next
    }

    // Declarations.

    /// Makes the globals that replace those with resources, and the buffers for loose data.
    fn declare(&mut self, m: &mut Module<Mono>, bindings: &dyn Bindings) {
        let old: List<GlobalId> = m.globals.ids().collect();
        let mut loose: Map<Option<EntryId>, List<(GlobalId, TypeId)>> = Map::new();
        for &g in &old {
            let loose_constant = match m.globals[g].kind {
                GlobalKind::Param | GlobalKind::Heap => false,
                GlobalKind::Specialization(_) if bindings.is_loose(g) => true,
                _ => continue,
            };
            if loose_constant {
                m.globals[g].kind = GlobalKind::Param;
                m.globals[g].init = None;
            }
            let global = m.globals[g].clone();
            let mut found = List::new();
            let mut walk = Walk {
                path: List::new(),
                lengths: List::new(),
                late: None,
                named: 0,
                format: global.format,
                coherent: global.coherent,
                memory_words: global.memory_words,
            };
            let name: Text = self.names.get(global.name).into();
            self.leaves(m, &mut walk, name, global.ty, &mut found, g);
            for leaf in found {
                let place = match bindings.place(g, &leaf.path) {
                    // Layout knows only what the source declares.
                    Ok(_) if global.kind == GlobalKind::Heap => Place {
                        bindings: global.bindings.clone(),
                        strides: None,
                    },
                    Ok(place) => place,
                    Err(what) => {
                        self.refuse(g, what);
                        continue;
                    }
                };
                let mut ty = leaf.ty;
                let mut name = leaf.name;
                if place.strides.is_none() {
                    name = without_arrays(&name);
                }
                if let Some(strides) = &place.strides {
                    if leaf.lengths.contains(&0) {
                        let what = "an array without a length in a parameter block on Metal";
                        self.refuse(g, what);
                        continue;
                    }
                    for (&len, &stride) in leaf.lengths.iter().zip(strides).rev() {
                        let elem = ty;
                        ty = m.types.add(match len {
                            0 => Type::RuntimeArray { elem, stride },
                            _ => Type::Array { elem, len, stride },
                        });
                    }
                } else if let Some(t) = array_of(m, ty, &leaf.lengths, leaf.late) {
                    ty = t;
                } else {
                    self.refuse(g, "an array of more than 4294967295 resources");
                    continue;
                }
                let new = m.globals.push(Global {
                    format: leaf.format,
                    coherent: leaf.coherent,
                    memory_words: leaf.memory_words,
                    name: self.names.add(&name),
                    ty,
                    space: Space::Handle,
                    bindings: place.bindings,
                    ..global.clone()
                });
                self.shrunk.globals.insert(new, (g, leaf.path.clone()));
                let key = (g, leaf.path);
                let lengths = place.strides.is_none().then_some(leaf.lengths);
                let new = Separate {
                    global: new,
                    lengths,
                };
                self.globals.insert(key, new);
            }
            if let Some(ty) = self.without_resources(m, global.ty) {
                loose
                    .get_or_insert_with(global.entry, List::new)
                    .push((g, ty));
            }
        }
        for (&entry, data) in loose.iter() {
            let (ty, var) = match entry {
                None => ("GlobalParams", "globalParams"),
                Some(_) => ("EntryPointParams", "entryPointParams"),
            };
            let s = m.structs.push(StructDef {
                name: self.names.add(ty),
                fields: data
                    .iter()
                    .map(|(g, ty)| Field::new(m.globals[*g].name, *ty))
                    .collect(),
                memory: None,
                outside: None,
                span: Span::NONE,
                note: None,
            });
            let all = data.iter().map(|(g, _)| *g).collect();
            self.shrunk.scopes.insert(s, all);
            let elem = m.types.add(Type::Struct(s));
            let ty = m.types.add(Type::ConstantBuffer {
                elem,
                rules: Rules::Target,
            });
            let new = m.globals.push(Global {
                format: Format::UNKNOWN,
                coherent: false,
                memory_words: MemoryWords::default(),
                exchange: None,
                name: self.names.add(var),
                ty,
                kind: GlobalKind::Param,
                space: Space::Handle,
                init: None,
                bindings: bindings.scope(entry),
                io: None,
                entry,
                span: Span::NONE,
                note: None,
            });
            for (k, (g, _)) in data.iter().enumerate() {
                self.scopes.insert(*g, (new, k as u32));
            }
        }
    }
    /// Notes why a part of a parameter has no global of its own.
    fn refuse(&mut self, g: GlobalId, what: impl Into<Text>) {
        self.refused.get_or_insert_with(g, || Some(what.into()));
    }
    /// Lists the resources in a type.
    #[allow(clippy::too_many_arguments)]
    fn leaves(
        &mut self,
        m: &mut Module<Mono>,
        w: &mut Walk,
        name: Text,
        ty: TypeId,
        out: &mut List<Leaf>,
        g: GlobalId,
    ) {
        if !holds_in(m, ty) {
            return;
        }
        if out.len() >= LEAVES {
            self.refuse(g, text!("a parameter with more than {LEAVES} resources"));
            return;
        }
        match m.types.get(ty) {
            Type::Array { elem, len, .. } => {
                w.lengths.push(len.max(1));
                self.leaves(m, w, name, elem, out, g);
                w.lengths.pop();
            }
            Type::LateArray { elem, .. } | Type::RuntimeArray { elem, .. } => {
                if !w.lengths.is_empty() {
                    self.refuse(g, "an array without a known length inside another array");
                    return;
                }
                w.late = match m.types.get(ty) {
                    Type::LateArray { len, .. } => Some(len),
                    _ => None,
                };
                w.lengths.push(0);
                self.leaves(m, w, name, elem, out, g);
                w.lengths.pop();
                w.late = None;
            }
            Type::Struct(s) => {
                let named = core::mem::replace(&mut w.named, w.lengths.len());
                let points = 1 + w.lengths.len() - named;
                for k in 0..m.structs[s].fields.len() {
                    let f = &m.structs[s].fields[k];
                    let (own, ty) = (self.names.get(f.name), f.ty);
                    let around = core::mem::replace(&mut w.format, f.format);
                    let around_it = (w.coherent, w.memory_words);
                    w.coherent |= f.coherent;
                    w.memory_words = w.memory_words.and(f.memory_words);
                    w.path.push(k as u32);
                    let name = text!("{name}{:.<points$}{own}", "");
                    self.leaves(m, w, name, ty, out, g);
                    w.path.pop();
                    w.format = around;
                    (w.coherent, w.memory_words) = around_it;
                }
                w.named = named;
            }
            t => {
                let coherent = writes(t) && (w.coherent || elements_are_coherent(m, t));
                let leaf = |ty| Leaf {
                    name: name.clone(),
                    path: w.path.clone(),
                    lengths: w.lengths.clone(),
                    late: w.late,
                    ty,
                    format: w.format,
                    coherent,
                    memory_words: w.memory_words,
                };
                let (elem, rules) = match t {
                    Type::ConstantBuffer { elem, rules } => (elem, rules),
                    Type::ParameterBlock { elem, rules } => (elem, rules),
                    Type::StructuredBuffer { elem, .. } if holds_in(m, elem) => {
                        self.diags.push(
                            Diag::error(
                                38204,
                                m.globals[g].span,
                                text!("the elements of the structured buffer `{name}` contain a resource"),
                            )
                            .here("only data can be in a buffer")
                            .help("move the resource out of the element, for example into an array of resources"),
                        );
                        return;
                    }
                    _ => {
                        out.push(leaf(ty));
                        return;
                    }
                };
                let mut content = m.types.get(elem);
                while let Type::Array { elem, .. }
                | Type::LateArray { elem, .. }
                | Type::RuntimeArray { elem, .. } = content
                {
                    content = m.types.get(elem);
                }
                if content.is_resource() {
                    // Only fields tell a buffer from what is in it.
                    self.refuse(g, "a constant buffer whose content is itself a resource");
                    return;
                }
                if let Some(data) = self.without_resources(m, elem) {
                    out.push(leaf(m.types.add(match t {
                        Type::ParameterBlock { .. } => Type::ParameterBlock { elem: data, rules },
                        _ => Type::ConstantBuffer { elem: data, rules },
                    })));
                }
                self.leaves(m, w, name, elem, out, g);
            }
        }
    }
    /// The type that is left without resources, or nothing.
    fn without_resources(&mut self, m: &mut Module<Mono>, ty: TypeId) -> Option<TypeId> {
        if !holds_in(m, ty) {
            return Some(ty);
        }
        if let Some(&t) = self.types.get(&ty) {
            return t;
        }
        let new = match m.types.get(ty) {
            Type::Array { elem, len, stride } => self
                .without_resources(m, elem)
                .map(|elem| m.types.add(Type::Array { elem, len, stride })),
            Type::LateArray { elem, len, stride } => self
                .without_resources(m, elem)
                .map(|elem| m.types.add(Type::LateArray { elem, len, stride })),
            Type::RuntimeArray { elem, stride } => self
                .without_resources(m, elem)
                .map(|elem| m.types.add(Type::RuntimeArray { elem, stride })),
            Type::Struct(s) => {
                let def = m.structs[s].clone();
                let mut kept = List::new();
                let mut fields = List::new();
                for (k, f) in def.fields.iter().enumerate() {
                    if let Some(ty) = self.without_resources(m, f.ty) {
                        kept.push(k as u32);
                        fields.push(Field { ty, ..f.clone() });
                    }
                }
                (!fields.is_empty()).then(|| {
                    let new = m.structs.push(StructDef {
                        fields,
                        note: None,
                        ..def
                    });
                    self.shrunk.structs.insert(new, (s, kept));
                    m.types.add(Type::Struct(new))
                })
            }
            _ => None,
        };
        self.types.insert(ty, new);
        new
    }

    // Functions.

    fn function(
        &mut self,
        m: &mut Module<Mono>,
        old: &Table<FuncId, Func<Mono>>,
        id: FuncId,
        from: &List<Origin>,
    ) -> Func<Mono> {
        let f = &old[id];
        // The functions are elsewhere, so this splits off an empty table.
        let (mut t, _) = split(m);
        let origins = Analysis::run(&mut t, &f.body, from);
        let uint = Facts::<Mono>::uint_ty(&mut t);
        let mut params: List<Param> = List::new();
        let mut tys: List<TypeId> = List::new();
        for (p, v) in f.params.iter().zip(f.body.params().iter()) {
            let mut list = List::new();
            payload_types(&mut t, &origins[v], f.body.values[v], uint, &mut list);
            for ty in list {
                tys.push(ty);
                params.push(p.clone());
            }
        }
        let mut parts: Table<ValueId, Option<Part>> = Table::new();
        parts.resize(f.body.values.len(), None);
        let mut c = Copier::new(&f.body, Builder::new(&tys));
        let given: List<Val> = (0..tys.len()).map(|k| c.out.param(k)).collect();
        let mut e = Rewrite {
            s: self,
            t: &mut t,
            old,
            origins,
            parts,
            special: Table::new(),
            failed: false,
        };
        e.special.resize(f.body.insts.len(), false);
        let mut given = given.into_iter();
        for (k, v) in f.body.params().iter().enumerate() {
            let part = rebuild(&e.origins[v], &mut given);
            if let Part::Data(v) = part {
                c.out.name(v, f.params[k].name);
            }
            e.set(&mut c, v, part);
        }
        c.region_insts(f.body.root, &mut e);
        Func {
            name: f.name,
            params,
            result: f.result,
            result_io: f.result_io,
            body: c.out.finish(),
            inline: f.inline,
            span: f.span,
        }
    }
}

struct Walk {
    path: List<u32>,
    /// The lengths of the arrays around the place, outermost first. An array without a length has 0.
    lengths: List<u32>,
    /// The length of the outermost array when the host decides it. It has 0 in the list.
    late: Option<ConstId>,
    /// How many of these arrays are around a struct on the way.
    named: usize,
    /// What the innermost member that names a format says.
    format: Format,
    /// Whether this or something around it is coherent.
    coherent: bool,
    memory_words: MemoryWords,
}

/// A resource inside a parameter of the module.
struct Leaf {
    /// The way to it: `material.layers..mask`. Every array around a struct adds a point.
    name: Text,
    path: List<u32>,
    lengths: List<u32>,
    late: Option<ConstId>,
    ty: TypeId,
    format: Format,
    coherent: bool,
    memory_words: MemoryWords,
}

/// Whether a shader can write through the resource. Nobody has to see anything of the others.
fn writes(t: Type) -> bool {
    match t {
        Type::StructuredBuffer { access, .. } | Type::ByteBuffer { access } => access.writes(),
        Type::Texture(t) => t.is_storage(),
        _ => false,
    }
}

/// Whether the elements of a buffer have a coherent member. No language can say this of a part, but all can say it of the buffer.
fn elements_are_coherent(m: &Module<Mono>, t: Type) -> bool {
    matches!(t, Type::StructuredBuffer { elem, .. } if has_coherent_part(m, elem))
}

/// The way to a resource whose arrays are taken apart, so that nobody asks which part of the way is one.
fn without_arrays(way: &str) -> Text {
    let mut out = Text::new();
    for word in way.split('.').filter(|w| !w.is_empty()) {
        if !out.is_empty() {
            out.push('.');
        }
        out.push_str(word);
    }
    out
}

/// The type of an array of bindings, or of one resource if there are no lengths. An array of arrays becomes one long array.
///
/// `late` is the length of the outermost one when the host decides it.
fn array_of(
    m: &mut Module<Mono>,
    elem: TypeId,
    lengths: &[u32],
    late: Option<ConstId>,
) -> Option<TypeId> {
    Some(match lengths {
        [] => elem,
        [_, rest @ ..] if let Some(len) = late => {
            let each = rest.iter().try_fold(1u32, |n, &l| n.checked_mul(l))?;
            let int = m.types.scalar(Scalar::I32);
            let each = m.consts.add(Const::Scalar(Scalar::I32, each as u64));
            let len = match rest {
                [] => len,
                _ => fold::calculation(&mut split(m).0, Op::Mul, 0, &[each, len], int)?,
            };
            m.types.add(Type::LateArray {
                elem,
                len,
                stride: 0,
            })
        }
        [0, ..] => m.types.add(Type::RuntimeArray { elem, stride: 0 }),
        _ => {
            let total = lengths.iter().try_fold(1u32, |n, &l| n.checked_mul(l))?;
            m.types.array(elem, total)
        }
    })
}

/// The types of a texture and of the sampler that it has with it.
pub(crate) fn separated(types: &mut Types, t: Texture) -> [TypeId; 2] {
    let texture = Texture {
        combined: false,
        ..t
    };
    [
        types.add(Type::Texture(texture)),
        types.add(Type::Sampler { compare: t.depth }),
    ]
}

type T<'a, 'b> = &'a mut Tables<'b>;

fn holds(t: T, ty: TypeId) -> bool {
    has_resource(t.types, t.structs, ty)
}

/// Whether a value or address of this type leads to a resource.
fn leads(t: T, ty: TypeId) -> bool {
    match t.types.get(ty) {
        Type::Ptr { to, .. } => holds(t, to),
        _ => holds(t, ty),
    }
}

/// The parts of a value that has resources in it: their types, which are the same in arrays.
fn parts_of(t: T, ty: TypeId) -> List<TypeId> {
    match t.types.get(ty) {
        Type::Struct(s) => t.structs[s].fields.iter().map(|f| f.ty).collect(),
        Type::Array { elem, len, .. } if len as usize <= LEAVES => (0..len).map(|_| elem).collect(),
        Type::Texture(x) if x.combined => List::from(separated(t.types, x)),
        _ => List::new(),
    }
}

/// The step from a value of this type to one of its parts, if the number of the part says which one it is.
fn step_to<I>(t: T, ty: TypeId, k: u32) -> Option<Step<I>> {
    match t.types.get(ty) {
        Type::Struct(_) => Some(Step::Field(k)),
        Type::Texture(_) => Some(Step::Separate(k)),
        _ => None,
    }
}

/// Which part of a texture with its own sampler [`Op::TexPart`] gives.
fn part_number(t: T, ty: TypeId) -> u32 {
    matches!(t.types.get(ty), Type::Sampler { .. }) as u32
}

fn extended<I: Clone>(steps: &List<Step<I>>, step: Step<I>) -> List<Step<I>> {
    let mut s = steps.clone();
    s.push(step);
    s
}

/// The place that an operand names directly.
fn global_of(t: T, v: Val) -> Option<GlobalId> {
    match t.consts.get(v.as_const()?) {
        Const::Global(g) if matches!(t.globals[*g].kind, GlobalKind::Param | GlobalKind::Heap) => {
            Some(*g)
        }
        _ => None,
    }
}

/// Finds out where the values of a body come from.
struct Analysis<'a, 'b, 'c> {
    t: &'a mut Tables<'b>,
    b: &'c Body<Mono>,
    origins: Table<ValueId, Origin>,
    changed: bool,
}

impl Analysis<'_, '_, '_> {
    fn run(t: T, b: &Body<Mono>, from: &List<Origin>) -> Table<ValueId, Origin> {
        let mut origins = Table::new();
        for (_, &ty) in b.values.iter() {
            origins.push(if leads(t, ty) {
                Origin::Nothing
            } else {
                Origin::Data
            });
        }
        let mut from = from.iter();
        for v in b.params().iter() {
            if origins[v] == Origin::Nothing {
                let o = from.next().cloned().unwrap_or(Origin::Nothing);
                origins[v] = asm::received(o, v);
            }
        }
        let mut a = Analysis {
            t,
            b,
            origins,
            changed: true,
        };
        let order = b.walk();
        while a.changed {
            a.changed = false;
            for &i in &order {
                a.inst(i);
            }
        }
        a.origins
    }
    fn of(&mut self, v: Val) -> Origin {
        if let Some(v) = v.as_value() {
            return self.origins[v].clone();
        }
        origin_of_const(self.t, v)
    }
    fn join(&mut self, v: ValueId, new: Origin) {
        if self.origins[v] == Origin::Data || self.origins[v] == new {
            return;
        }
        let joined = join(self.t, &self.origins[v], &new, self.b.values[v]);
        if self.origins[v] != joined {
            self.origins[v] = joined;
            self.changed = true;
        }
    }
    fn inst(&mut self, id: InstId) {
        let b = self.b;
        let i = &b.insts[id];
        let args = b.args(id);
        let to = match i.op {
            Op::Break => b.insts[InstId(i.data)].results,
            Op::Continue => b.regions[b.insts[InstId(i.data)].regions.at(1)].params,
            Op::Next => b.regions[b.insts[InstId(i.data)].regions.at(0)].params,
            Op::Loop => b.regions[i.regions.at(0)].params,
            _ => {
                let Some(v) = i.results.first() else {
                    return;
                };
                if self.origins[v] != Origin::Data && !i.op.has_regions() {
                    let new = self.result(i, args, b.values[v]);
                    self.join(v, new);
                }
                return;
            }
        };
        for (v, &a) in to.iter().zip(args) {
            if self.origins[v] != Origin::Data {
                let new = self.of(a);
                self.join(v, new);
            }
        }
    }
    fn result(&mut self, i: &Inst, args: &[Val], ty: TypeId) -> Origin {
        match i.op {
            Op::Load => self.of(args[0]),
            Op::Field | Op::FieldPtr => match self.of(args[0]) {
                Origin::Place(g, s) => Origin::Place(g, extended(&s, Step::Field(i.data))),
                Origin::Parts(p) => p[i.data as usize].clone(),
                o => o,
            },
            Op::Elem | Op::ElemPtr => match self.of(args[0]) {
                Origin::Place(g, s) => Origin::Place(g, extended(&s, Step::Index(()))),
                Origin::Parts(p) => match Facts::<Mono>::number(self.t, args[1]) {
                    Some(k) => p.get(k as usize).cloned().unwrap_or(Origin::Nothing),
                    None => p
                        .iter()
                        .fold(Origin::Nothing, |a, b| join(self.t, &a, b, ty)),
                },
                o => o,
            },
            Op::ConstPtr => match self.of(args[0]) {
                Origin::Place(g, s) => Origin::Place(g, extended(&s, Step::Contents)),
                o => o,
            },
            Op::AccelAt => Origin::Address,
            Op::Asm | Op::Native | Op::NativeRead => Origin::Made(i.results.at(0)),
            Op::Make | Op::TexCombine => Origin::Parts(args.iter().map(|a| self.of(*a)).collect()),
            Op::TexPart => {
                let k = part_number(self.t, ty);
                match self.of(args[0]) {
                    Origin::Place(g, s) => Origin::Place(g, extended(&s, Step::Separate(k))),
                    Origin::Parts(p) => p[k as usize].clone(),
                    o => o,
                }
            }
            Op::Splat => {
                let one = self.of(args[0]);
                let n = parts_of(self.t, ty).len();
                match n {
                    0 => Origin::Several,
                    n => Origin::Parts((0..n).map(|_| one.clone()).collect()),
                }
            }
            Op::WithField => {
                let whole = self.of(args[0]);
                let new = self.of(args[1]);
                match spread(self.t, &whole, ty) {
                    Origin::Parts(mut p) => {
                        p[i.data as usize] = new;
                        Origin::Parts(p)
                    }
                    o => o,
                }
            }
            Op::WithElem => {
                let whole = self.of(args[0]);
                let new = self.of(args[2]);
                let at = Facts::<Mono>::number(self.t, args[1]);
                match (spread(self.t, &whole, ty), at) {
                    (Origin::Parts(mut p), Some(k)) => {
                        if let Some(p) = p.get_mut(k as usize) {
                            *p = new;
                        }
                        Origin::Parts(p)
                    }
                    (Origin::Parts(p), None) => {
                        let tys = parts_of(self.t, ty);
                        let each = p.iter().zip(&tys);
                        Origin::Parts(each.map(|(p, ty)| join(self.t, p, &new, *ty)).collect())
                    }
                    (o, _) => o,
                }
            }
            Op::Select => {
                let (a, b) = (self.of(args[1]), self.of(args[2]));
                join(self.t, &a, &b, ty)
            }
            // Variables that hold resources and other sources that nothing is known about.
            _ => Origin::Several,
        }
    }
}

fn origin_of_const(t: T, v: Val) -> Origin {
    if let Some(g) = global_of(t, v) {
        return Origin::Place(g, List::new());
    }
    let ty = Facts::<Mono>::const_ty(t, v);
    match (leads(t, ty), t.types.get(ty)) {
        (false, _) => Origin::Data,
        // A `static` variable may hold anything by the time it is read.
        (true, Type::Ptr { .. }) => Origin::Several,
        (true, _) => {
            if Facts::<Mono>::is_undef(t, v) || data_beside(t, ty) == 0 {
                return Origin::Nothing;
            }
            match parts_of_const(t, v) {
                Some(parts) => {
                    Origin::Parts(parts.iter().map(|p| origin_of_const(t, *p)).collect())
                }
                // Nobody could say what each part of such a value is.
                None => Origin::Several,
            }
        }
    }
}

/// The parts of a constant that has data beside resources, unless they are too many.
fn parts_of_const(t: T, v: Val) -> Option<List<Val>> {
    let c = v.as_const()?;
    let ty = Facts::<Mono>::const_ty(t, v);
    if data_beside(t, ty) > LEAVES {
        return None;
    }
    let n = parts_of(t, ty).len() as u32;
    let parts = (0..n).map(|k| fold::part(t, c, k).map(Val::constant));
    parts.collect()
}

/// How many parts of a type are data beside resources.
fn data_beside(t: T, ty: TypeId) -> usize {
    if !holds(t, ty) {
        return 1;
    }
    match t.types.get(ty) {
        Type::Array { elem, len, .. } => data_beside(t, elem).saturating_mul(len as usize),
        Type::Struct(s) => {
            let mut n = 0usize;
            for k in 0..t.structs[s].fields.len() {
                let ty = t.structs[s].fields[k].ty;
                n = n.saturating_add(data_beside(t, ty));
            }
            n
        }
        _ => 0,
    }
}

/// Describes a value by its parts, if it has some.
fn spread(t: T, o: &Origin, ty: TypeId) -> Origin {
    if matches!(o, Origin::Parts(_) | Origin::Data) {
        return o.clone();
    }
    let tys = parts_of(t, ty);
    if tys.is_empty() {
        return o.clone();
    }
    let whole = ty;
    let part = |(k, &ty): (usize, &TypeId)| {
        if !holds(t, ty) {
            return Origin::Data;
        }
        match o {
            Origin::Place(g, s) => {
                let step = step_to(t, whole, k as u32);
                Origin::Place(*g, extended(s, step.unwrap_or(Step::Index(()))))
            }
            o => o.clone(),
        }
    };
    Origin::Parts(tys.iter().enumerate().map(part).collect())
}

fn join(t: T, a: &Origin, b: &Origin, ty: TypeId) -> Origin {
    match (a, b) {
        (a, b) if a == b => return a.clone(),
        (Origin::Nothing, b) => return b.clone(),
        (a, Origin::Nothing) => return a.clone(),
        _ => {}
    }
    let (Origin::Parts(a), Origin::Parts(b)) = (spread(t, a, ty), spread(t, b, ty)) else {
        return Origin::Several;
    };
    let tys = parts_of(t, ty);
    let each = a.iter().zip(&b).zip(&tys);
    Origin::Parts(each.map(|((a, b), ty)| join(t, a, b, *ty)).collect())
}

/// The types of the numbers that a value needs at run time: its data, and the indices into arrays of resources.
fn payload_types(t: T, o: &Origin, ty: TypeId, uint: TypeId, out: &mut List<TypeId>) {
    match o {
        Origin::Nothing | Origin::Several => {}
        Origin::Data => out.push(ty),
        Origin::Place(_, s) => {
            let indices = s.iter().filter(|s| matches!(s, Step::Index(_)));
            out.extend(indices.map(|_| uint));
        }
        Origin::Address => out.push(t.types.vector(Scalar::U32, 2)),
        Origin::Made(_) => out.push(ty),
        Origin::Parts(p) => {
            let tys = parts_of(t, ty);
            for (o, ty) in p.iter().zip(tys) {
                payload_types(t, o, ty, uint, out);
            }
        }
    }
}

/// Puts a value together from its numbers.
fn rebuild(o: &Origin, given: &mut impl Iterator<Item = Val>) -> Part {
    let mut next = || given.next().expect("there is a number for each part");
    match o {
        Origin::Nothing | Origin::Several => Part::Nothing,
        Origin::Data => Part::Data(next()),
        Origin::Place(g, s) => {
            let step = |s: &Step<()>| match s {
                Step::Field(k) => Step::Field(*k),
                Step::Index(()) => Step::Index(next()),
                Step::Contents => Step::Contents,
                Step::Separate(k) => Step::Separate(*k),
            };
            Part::Place(*g, s.iter().map(step).collect())
        }
        Origin::Address => Part::Address(next()),
        Origin::Made(_) => Part::Made(next()),
        Origin::Parts(p) => {
            let mut parts = List::new();
            for o in p {
                parts.push(rebuild(o, given));
            }
            Part::Parts(parts)
        }
    }
}

type C<'a, 'b> = &'a mut Copier<'b, Mono, Mono>;

/// Writes the new body of a function.
struct Rewrite<'a, 'b, 'c> {
    s: &'a mut Splitter<'b>,
    t: &'a mut Tables<'c>,
    old: &'a Table<FuncId, Func<Mono>>,
    origins: Table<ValueId, Origin>,
    parts: Table<ValueId, Option<Part>>,
    /// Constructs whose results or parameters have changed, so that jumps to them have to change too.
    special: Table<InstId, bool>,
    /// Something has been reported. What depends on it is not reported again.
    failed: bool,
}

impl Rewrite<'_, '_, '_> {
    fn set(&mut self, c: C, v: ValueId, part: Part) {
        if let Part::Data(new) = part {
            c.map(v, new);
        }
        self.parts[v] = Some(part);
    }
    fn part(&mut self, c: C, v: Val) -> Part {
        match v.as_value() {
            Some(old) => match &self.parts[old] {
                Some(p) => p.clone(),
                None => Part::Data(c.val(v, self)),
            },
            None => match origin_of_const(self.t, v) {
                Origin::Place(g, _) => Part::Place(g, List::new()),
                Origin::Data => Part::Data(v),
                Origin::Parts(_) => {
                    let parts = parts_of_const(self.t, v).unwrap_or_default();
                    Part::Parts(parts.iter().map(|p| self.part(c, *p)).collect())
                }
                _ => Part::Nothing,
            },
        }
    }
    fn uint(&mut self, n: u32) -> Val {
        Facts::<Mono>::uint(self.t, n)
    }
    fn uint_ty(&mut self) -> TypeId {
        Facts::<Mono>::uint_ty(self.t)
    }
    /// The value of a part that has no resources.
    fn data(&mut self, c: C, p: Part, ty: TypeId) -> Val {
        match p {
            Part::Data(v) => v,
            Part::Place(g, s) => {
                let ptr = self.address(c, g, &s, ty);
                c.out.val(Op::Load, 0, &[ptr], ty)
            }
            _ => Facts::<Mono>::undef(self.t, ty),
        }
    }
    /// A part of a part.
    fn field(&mut self, p: &Part, k: u32) -> Part {
        match p {
            Part::Place(g, s) => Part::Place(*g, extended(s, Step::Field(k))),
            Part::Parts(p) => p[k as usize].clone(),
            _ => Part::Nothing,
        }
    }
    fn elem(&mut self, c: C, p: &Part, k: Val, ty: TypeId) -> Part {
        match p {
            Part::Place(g, s) => {
                let uint = self.uint_ty();
                let k = match Facts::<Mono>::ty_of(self.t, &c.out, k) == uint {
                    true => k,
                    false => reduce::val(self.t, &mut c.out, Op::Cast, 0, &[k], uint),
                };
                Part::Place(*g, extended(s, Step::Index(k)))
            }
            Part::Parts(p) => match Facts::<Mono>::number(self.t, k) {
                Some(k) => p.get(k as usize).cloned().unwrap_or(Part::Nothing),
                None => {
                    // The index is compared with each number but the last.
                    let mut all = p.iter().enumerate().rev();
                    let mut out = all.next().map_or(Part::Nothing, |p| p.1.clone());
                    let kt = Facts::<Mono>::ty_of(self.t, &c.out, k);
                    let bool_ = Facts::<Mono>::bool_ty(self.t);
                    for (n, p) in all {
                        let n = self.uint(n as u32);
                        let n = reduce::val(self.t, &mut c.out, Op::Cast, 0, &[n], kt);
                        let is = c.out.val(Op::Eq, 0, &[k, n], bool_);
                        out = self.choose(c, is, p, &out, ty);
                    }
                    out
                }
            },
            _ => Part::Nothing,
        }
    }
    /// Lists a part as the parts of the type, if it has some.
    fn spread(&mut self, c: C, p: &Part, ty: TypeId) -> Part {
        if !matches!(p, Part::Place(..) | Part::Nothing) {
            return p.clone();
        }
        let tys = parts_of(self.t, ty);
        if tys.is_empty() {
            return p.clone();
        }
        let whole = ty;
        let mut parts = List::new();
        for (k, ty) in tys.into_iter().enumerate() {
            let part = match (p, step_to(self.t, whole, k as u32)) {
                (Part::Place(g, s), Some(step)) => Part::Place(*g, extended(s, step)),
                (_, Some(_)) => Part::Nothing,
                (_, None) => {
                    let k = self.uint(k as u32);
                    self.elem(c, p, k, ty)
                }
            };
            parts.push(match holds(self.t, ty) {
                true => part,
                false => Part::Data(self.data(c, part, ty)),
            });
        }
        Part::Parts(parts)
    }
    /// `select` for parts. The analysis has already found that both come from the same places.
    fn choose(&mut self, c: C, cond: Val, a: &Part, b: &Part, ty: TypeId) -> Part {
        let one = |s: &mut Self, c: C, a: Val, b: Val| {
            let ty = Facts::<Mono>::ty_of(s.t, &c.out, a);
            reduce::val(s.t, &mut c.out, Op::Select, 0, &[cond, a, b], ty)
        };
        match (a, b) {
            (Part::Nothing, p) | (p, Part::Nothing) => p.clone(),
            (Part::Data(a), Part::Data(b)) => Part::Data(one(self, c, *a, *b)),
            (Part::Address(a), Part::Address(b)) => Part::Address(one(self, c, *a, *b)),
            (Part::Place(g, a), Part::Place(h, b)) if g == h && same_steps(a, b) => {
                let mut steps = List::new();
                for (a, b) in a.iter().zip(b) {
                    steps.push(match (a, b) {
                        (Step::Index(a), Step::Index(b)) => Step::Index(one(self, c, *a, *b)),
                        (a, _) => *a,
                    });
                }
                Part::Place(*g, steps)
            }
            _ => {
                let (Part::Parts(a), Part::Parts(b)) =
                    (self.spread(c, a, ty), self.spread(c, b, ty))
                else {
                    return Part::Nothing;
                };
                let tys = parts_of(self.t, ty);
                let mut out = List::new();
                for ((a, b), ty) in a.iter().zip(&b).zip(tys) {
                    out.push(self.choose(c, cond, a, b, ty));
                }
                Part::Parts(out)
            }
        }
    }
    /// The numbers of a value, as [`rebuild`] wants them for this origin.
    fn payload(&mut self, c: C, p: Part, o: &Origin, ty: TypeId, out: &mut List<Val>) {
        match (o, p) {
            (Origin::Nothing | Origin::Several, _) => {}
            (Origin::Data, p) => out.push(self.data(c, p, ty)),
            (Origin::Address, Part::Address(v)) | (Origin::Made(_), Part::Made(v)) => out.push(v),
            (Origin::Made(_), _) => out.push(Facts::<Mono>::undef(self.t, ty)),
            (Origin::Address, _) => {
                let ty = self.t.types.vector(Scalar::U32, 2);
                out.push(Facts::<Mono>::undef(self.t, ty));
            }
            (Origin::Place(..), Part::Place(_, s)) => {
                out.extend(s.iter().filter_map(|s| match s {
                    Step::Index(k) => Some(*k),
                    _ => None,
                }));
            }
            (Origin::Place(_, s), _) => {
                let ty = self.uint_ty();
                for s in s {
                    if let Step::Index(()) = s {
                        out.push(Facts::<Mono>::undef(self.t, ty));
                    }
                }
            }
            (Origin::Parts(o), p) => {
                let p = self.spread(c, &p, ty);
                let tys = parts_of(self.t, ty);
                for (k, (o, ty)) in o.iter().zip(tys).enumerate() {
                    let part = match &p {
                        Part::Parts(p) => p[k].clone(),
                        _ => Part::Nothing,
                    };
                    self.payload(c, part, o, ty, out);
                }
            }
        }
    }

    // Addresses.

    /// A part of a texture with its own sampler, which the target has only as a whole.
    fn separate(&mut self, c: C, g: GlobalId, whole: Val, k: u32) -> Option<Val> {
        // Nothing gives the sampler back, and GLSL does not give the texture either.
        if k == 1 || self.s.platform.lang != Lang::Spirv {
            if !self.failed {
                let part = if k == 1 { "sampler" } else { "texture" };
                let lang = self.s.platform.lang.name();
                self.s.diags.push(Diag::unsupported(
                    self.t.globals[g].span,
                    text!("the {part} of a texture with its own sampler apart from it in {lang}"),
                ));
            }
            self.failed = true;
            return None;
        }
        let ty = Facts::<Mono>::ty_of(self.t, &c.out, whole);
        let ty = parts_of(self.t, ty)[k as usize];
        Some(c.out.val(Op::TexPart, 0, &[whole], ty))
    }
    /// The global of a resource and the index in it.
    fn handle(&mut self, c: C, g: GlobalId, steps: &[Step<Val>]) -> Option<Val> {
        if let [before @ .., Step::Separate(k)] = steps {
            let whole = self.handle(c, g, before)?;
            return self.separate(c, g, whole, *k);
        }
        let fields: List<u32> = steps
            .iter()
            .filter_map(|s| match s {
                Step::Field(k) => Some(*k),
                _ => None,
            })
            .collect();
        let Some(new) = self.s.globals.get(&(g, fields)).cloned() else {
            if let Some(what) = self.s.refused.get_mut(&g).and_then(Option::take) {
                let span = self.t.globals[g].span;
                self.s.diags.push(Diag::unsupported(span, what));
            }
            self.failed = true;
            return None;
        };
        let indices: List<Val> = steps
            .iter()
            .filter_map(|s| match s {
                Step::Index(k) => Some(*k),
                _ => None,
            })
            .collect();
        let mut at = Val::constant(self.t.consts.add(Const::Global(new.global)));
        let mut ty = self.t.globals[new.global].ty;
        let element = |t: &Tables, ty| match t.types.get(ty) {
            Type::Array { elem, .. }
            | Type::LateArray { elem, .. }
            | Type::RuntimeArray { elem, .. } => Some(elem),
            _ => None,
        };
        let Some(lengths) = new.lengths else {
            for i in indices {
                ty = element(self.t, ty)?;
                let ptr = self.t.types.ptr(ty, Space::Handle);
                at = c.out.val(Op::ElemPtr, 0, &[at, i], ptr);
            }
            return Some(c.out.val(Op::Load, 0, &[at], ty));
        };
        if let [first, rest @ ..] = &indices[..] {
            let uint = self.uint_ty();
            let made = |c: &Copier<'_, Mono, Mono>, v: Val| {
                let d = c.out.def(v);
                d.is_some_and(|d| c.out.body().insts[d].op == Op::NonUniform)
            };
            let differs = indices.iter().any(|v| made(c, *v));
            let mut index = *first;
            for (k, n) in rest.iter().zip(&lengths[1..]) {
                let n = self.uint(*n);
                let whole = reduce::val(self.t, &mut c.out, Op::Mul, 0, &[index, n], uint);
                index = reduce::val(self.t, &mut c.out, Op::Add, 0, &[whole, *k], uint);
            }
            // The promise is about the index that reaches the array.
            if differs && !made(c, index) {
                index = c.out.val(Op::NonUniform, 0, &[index], uint);
            }
            ty = element(self.t, ty)?;
            let ptr = self.t.types.ptr(ty, Space::Handle);
            at = c.out.val(Op::ElemPtr, 0, &[at, index], ptr);
        }
        Some(c.out.val(Op::Load, 0, &[at], ty))
    }
    /// The address of data in a parameter of the module.
    fn address(&mut self, c: C, g: GlobalId, steps: &[Step<Val>], ty: TypeId) -> Val {
        let buffer = steps.iter().rposition(|s| *s == Step::Contents);
        let found = match buffer {
            Some(k) => self
                .handle(c, g, &steps[..k])
                .map(|h| (h, None, &steps[k + 1..])),
            None => self.s.scopes.get(&g).copied().map(|(buffer, field)| {
                let from = Val::constant(self.t.consts.add(Const::Global(buffer)));
                let ty = self.t.globals[buffer].ty;
                let h = c.out.val(Op::Load, 0, &[from], ty);
                (h, Some(field), steps)
            }),
        };
        let Some((handle, field, rest)) = found else {
            self.failed = true;
            let ptr = self.t.types.ptr(ty, Space::Uniform);
            return Facts::<Mono>::undef(self.t, ptr);
        };
        let ht = Facts::<Mono>::ty_of(self.t, &c.out, handle);
        let (Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. }) =
            self.t.types.get(ht)
        else {
            unreachable!("data of parameters is in constant buffers");
        };
        let mut at = elem;
        let ptr = self.t.types.ptr(at, Space::Uniform);
        let mut v = c.out.val(Op::ConstPtr, 0, &[handle], ptr);
        let first = field.map(Step::Field);
        for (n, s) in first.iter().chain(rest).enumerate() {
            let (op, data, index) = match *s {
                Step::Field(k) => {
                    let Type::Struct(d) = self.t.types.get(at) else {
                        unreachable!("only structs have fields");
                    };
                    // The struct may have lost fields before this one.
                    let shrunk = self.s.shrunk.structs.get(&d);
                    let k = match shrunk {
                        Some((_, kept)) if n > 0 || field.is_none() => {
                            let new = kept.iter().position(|x| *x == k);
                            new.expect("data stays in its struct") as u32
                        }
                        _ => k,
                    };
                    at = self.t.structs[d].fields[k as usize].ty;
                    (Op::FieldPtr, k, None)
                }
                Step::Index(i) => {
                    at = match (self.t.types.get(at), Facts::<Mono>::shape(self.t, at)) {
                        (Type::LateArray { elem, .. } | Type::RuntimeArray { elem, .. }, _) => elem,
                        (_, Shape::Array(e, _) | Shape::Vector(e, _) | Shape::Matrix(e, _)) => e,
                        (t, _) => unreachable!("{t:?} has no elements"),
                    };
                    (Op::ElemPtr, 0, Some(i))
                }
                Step::Contents | Step::Separate(_) => {
                    unreachable!("the last buffer on the way is the first here")
                }
            };
            let ptr = self.t.types.ptr(at, Space::Uniform);
            let mut args = List::from([v]);
            args.extend(index);
            v = c.out.val(op, data, &args, ptr);
        }
        v
    }

    // Instructions.

    fn report(&mut self, loc: Loc) {
        if self.failed {
            return;
        }
        self.failed = true;
        let lang = self.s.platform.lang;
        let code = match lang.is_khronos() || lang == Lang::Wgsl {
            true => 56004,
            false => 56019,
        };
        self.s.diags.push(
            Diag::error(
                code,
                Span::at(loc, 1),
                "which resource this is depends on values that are known only when the shader runs",
            )
            .here("resources are chosen or stored here")
            .help("put the resources into an array and choose an index, or use each resource in its own branch"),
        );
    }
    /// The new types of values that belong to a construct, with those that carry resources replaced by their numbers.
    fn types(&mut self, b: &Body<Mono>, vs: slag_base::Range<ValueId>) -> List<TypeId> {
        let uint = self.uint_ty();
        let mut out = List::new();
        for v in vs.iter() {
            payload_types(self.t, &self.origins[v], b.values[v], uint, &mut out);
        }
        out
    }
    fn assign(&mut self, c: C, old: slag_base::Range<ValueId>, new: slag_base::Range<ValueId>) {
        let mut given = new.iter().map(Val::value);
        for v in old.iter() {
            let part = rebuild(&self.origins[v], &mut given);
            self.set(c, v, part);
        }
    }
    fn arguments(&mut self, c: C, vs: &[Val], to: slag_base::Range<ValueId>) -> List<Val> {
        let mut out = List::new();
        for (&v, to) in vs.iter().zip(to.iter()) {
            let part = self.part(c, v);
            let origin = self.origins[to].clone();
            self.payload(c, part, &origin, c.src.values[to], &mut out);
        }
        out
    }
    fn has_several(o: &Origin) -> bool {
        match o {
            Origin::Several => true,
            Origin::Parts(p) => p.iter().any(Self::has_several),
            _ => false,
        }
    }
    fn construct(&mut self, c: C, id: InstId) {
        let src = c.src;
        let i = src.insts[id];
        self.special[id] = true;
        let mut own: List<ValueId> = i.results.iter().collect();
        for r in i.regions.iter() {
            own.extend(src.regions[r].params.iter());
        }
        let is_unknown = |o: &Origin| Self::has_several(o) || asm::is_made(o);
        if own.iter().any(|v| is_unknown(&self.origins[*v])) {
            self.report(i.loc);
        }
        let results = self.types(src, i.results);
        let new = match i.op {
            Op::Loop => {
                let to = src.regions[i.regions.at(0)].params;
                let args = self.arguments(c, src.args(id), to);
                c.out.begin(Op::Loop, i.data, &args, 2, &results)
            }
            Op::Switch => {
                let cases: List<(&[Val], bool)> = src
                    .cases_of(id)
                    .iter()
                    .map(|c| (src.args.slice(c.values), c.default))
                    .collect();
                let on = c.val(src.args(id)[0], self);
                c.out.begin_switch(on, &cases, &results)
            }
            op => {
                let args = c.vals(src.args(id), self);
                c.out.begin(op, i.data, &args, i.regions.len(), &results)
            }
        };
        c.out.set_flags(new, i.flags);
        c.map_target(id, new);
        for (k, r) in i.regions.iter().enumerate() {
            let params = src.regions[r].params;
            let tys = self.types(src, params);
            let opened = c.out.open(new, k, &tys);
            self.assign(c, params, opened);
            c.region_insts(r, self);
            c.out.close();
        }
        let made = c.out.results(new);
        self.assign(c, i.results, made);
    }
    fn call(&mut self, c: C, id: InstId) {
        let src = c.src;
        let i = src.insts[id];
        let callee = FuncId(i.data);
        let params = self.old[callee].body.params();
        let mut args = List::new();
        let mut from = List::new();
        for (&a, p) in src.args(id).iter().zip(params.iter()) {
            let ty = self.old[callee].body.values[p];
            let part = self.part(c, a);
            let origin = self.origin(a);
            if !holds(self.t, ty) {
                args.push(self.data(c, part, ty));
                continue;
            }
            if Self::has_several(&origin) {
                self.report(i.loc);
            }
            self.payload(c, part, &origin, ty, &mut args);
            from.push(asm::passed(origin));
        }
        let new = self.s.copy_of(self.old, callee, from);
        let results: List<TypeId> = i.results.iter().map(|v| src.values[v]).collect();
        let call = c.out.emit(Op::Call, new.0, &args, &results);
        c.out.set_flags(call, i.flags);
        if let Some(v) = i.results.first() {
            let new = c.out.result(call, 0);
            c.map(v, new);
        }
    }
    fn origin(&mut self, v: Val) -> Origin {
        match v.as_value() {
            Some(v) => self.origins[v].clone(),
            None => origin_of_const(self.t, v),
        }
    }
    /// Whether an operand is or leads to something in a parameter of the module.
    fn is_special(&mut self, v: Val) -> bool {
        match v.as_value() {
            Some(v) => !matches!(self.parts[v], None | Some(Part::Data(_))),
            None => origin_of_const(self.t, v) != Origin::Data,
        }
    }
}

fn whole_type(t: T, b: &Body<Mono>, v: Val) -> TypeId {
    match v.as_value() {
        Some(v) => b.values[v],
        None => Facts::<Mono>::const_ty(t, v),
    }
}

fn same_steps(a: &[Step<Val>], b: &[Step<Val>]) -> bool {
    let same = |(a, b): (&Step<Val>, &Step<Val>)| match (a, b) {
        (Step::Index(_), Step::Index(_)) => true,
        (a, b) => a == b,
    };
    a.len() == b.len() && a.iter().zip(b).all(same)
}

impl Edit<Mono, Mono> for Rewrite<'_, '_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        match self.t.types.get(ty) {
            // Data that was next to resources is in a buffer now.
            Type::Ptr {
                to,
                space: Space::Handle,
            } if !holds(self.t, to) => self.t.types.ptr(to, Space::Uniform),
            _ => ty,
        }
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        self.s.copy_of(self.old, f, List::new())
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let src = c.src;
        let i = src.insts[id];
        let args = src.args(id);
        // What the instruction gives, when it is a resource or leads to one.
        let result = i
            .results
            .first()
            .filter(|v| self.origins[*v] != Origin::Data);
        if i.op.has_regions() {
            let mut own: List<ValueId> = i.results.iter().collect();
            for r in i.regions.iter() {
                own.extend(src.regions[r].params.iter());
            }
            if own.iter().all(|v| self.origins[*v] == Origin::Data) {
                return false;
            }
            self.construct(c, id);
            return true;
        }
        if let Op::Break | Op::Continue | Op::Next = i.op {
            let t = InstId(i.data);
            if !self.special[t] {
                return false;
            }
            let to = match i.op {
                Op::Break => src.insts[t].results,
                Op::Continue => src.regions[src.insts[t].regions.at(1)].params,
                _ => src.regions[src.insts[t].regions.at(0)].params,
            };
            let args = self.arguments(c, args, to);
            let t = c.target(t);
            c.out.jump(i.op, t, &args);
            return true;
        }
        let special = result.is_some() || args.iter().any(|a| self.is_special(*a));
        if !special {
            return false;
        }
        if i.op == Op::Call {
            self.call(c, id);
            return true;
        }
        if let Some(code) = Foreign::of(self.s.names, &i) {
            self.foreign(c, id, &code);
            return true;
        }
        if i.op == Op::CoopMatMap {
            self.s.diags.push(
                Diag::error(
                    51701,
                    Span::at(i.loc, 1),
                    "the function that `MapElement` calls for each number cannot take a resource along",
                )
                .here("something among the values of this function is or holds a resource")
                .help("read what the function needs from the resource before the call, and use that value in the function"),
            );
            self.failed = true;
            if let Some(v) = i.results.first() {
                let ty = self.ty(src.values[v]);
                c.map(v, Facts::<Mono>::undef(self.t, ty));
            }
            return true;
        }
        let Some(first) = args.first() else {
            // A variable with resources in it.
            if !self.variable_for_text(src, id) {
                self.report(i.loc);
            }
            if let Some(v) = result {
                self.set(c, v, Part::Nothing);
            }
            return true;
        };
        let old = i.results.first();
        let ty = old.map(|v| src.values[v]);
        let whole = self.part(c, *first);
        let part = match i.op {
            Op::Load if matches!(whole, Part::Data(_)) => return false,
            Op::AccelAt => Part::Address(c.val(*first, self)),
            Op::Load => {
                if self.of_static(*first) {
                    self.report(i.loc);
                }
                whole
            }
            Op::Field | Op::FieldPtr => self.field(&whole, i.data),
            Op::Elem | Op::ElemPtr => {
                let k = c.val(args[1], self);
                let ty = ty.expect("an element has a type");
                self.elem(c, &whole, k, ty)
            }
            // The address in a storage block is data like that of an element of a list.
            Op::ConstPtr if result.is_some() => match whole {
                Part::Place(g, s) => Part::Place(g, extended(&s, Step::Contents)),
                p => p,
            },
            Op::TexPart => {
                let k = part_number(self.t, ty.expect("a part has a type"));
                let from = whole_type(self.t, src, *first);
                let is_there = parts_of(self.t, from);
                if is_there.get(k as usize).copied() != ty {
                    let what = "the ordinary sampler of a texture that compares";
                    self.s
                        .diags
                        .push(Diag::unsupported(Span::at(i.loc, 1), what));
                    self.failed = true;
                }
                match &whole {
                    Part::Made(_) => {
                        let what = "a part of a texture that 'spirv_asm' has made";
                        self.s
                            .diags
                            .push(Diag::unsupported(Span::at(i.loc, 1), what));
                        self.failed = true;
                        Part::Nothing
                    }
                    Part::Place(g, s) => Part::Place(*g, extended(s, Step::Separate(k))),
                    p => self.field(p, k),
                }
            }
            Op::Make | Op::TexCombine | Op::Splat if result.is_some() => {
                let ty = ty.expect("a struct has a type");
                let n = match i.op {
                    Op::Make | Op::TexCombine => args.len(),
                    _ => parts_of(self.t, ty).len(),
                };
                if n == 0 && i.op == Op::Splat {
                    self.report(i.loc);
                }
                let mut parts = List::new();
                for k in 0..n {
                    parts.push(self.part(c, args[k.min(args.len() - 1)]));
                }
                Part::Parts(parts)
            }
            Op::WithField | Op::WithElem if result.is_some() => {
                let ty = ty.expect("a struct has a type");
                let new = self.part(c, args[args.len() - 1]);
                let at = match i.op {
                    Op::WithField => Some(i.data as u64),
                    _ => Facts::<Mono>::number(self.t, args[1]),
                };
                match (self.spread(c, &whole, ty), at) {
                    (Part::Parts(mut p), Some(k)) => {
                        if let Some(p) = p.get_mut(k as usize) {
                            *p = new;
                        }
                        Part::Parts(p)
                    }
                    (Part::Parts(p), None) => {
                        let k = c.val(args[1], self);
                        let kt = Facts::<Mono>::ty_of(self.t, &c.out, k);
                        let bool_ = Facts::<Mono>::bool_ty(self.t);
                        let tys = parts_of(self.t, ty);
                        let mut out = List::new();
                        for (n, (p, ty)) in p.iter().zip(tys).enumerate() {
                            let n = self.uint(n as u32);
                            let n = reduce::val(self.t, &mut c.out, Op::Cast, 0, &[n], kt);
                            let is = c.out.val(Op::Eq, 0, &[k, n], bool_);
                            out.push(self.choose(c, is, &new, p, ty));
                        }
                        Part::Parts(out)
                    }
                    (p, _) => p,
                }
            }
            Op::Select if result.is_some() => {
                let (a, b) = (self.part(c, args[1]), self.part(c, args[2]));
                let cond = c.val(args[0], self);
                self.choose(c, cond, &a, &b, ty.expect("a choice has a type"))
            }
            _ => {
                self.resource_op(c, id);
                return true;
            }
        };
        let (Some(v), Some(ty)) = (old, ty) else {
            return true;
        };
        if result.is_some() {
            if Self::has_several(&self.origins[v]) {
                self.report(i.loc);
            }
            self.set(c, v, part);
            return true;
        }
        // The way from the resources to data ends here.
        let new = match (self.t.types.get(ty), part) {
            // A pointer to the memory of the device is data like a number, and not a way into the parameters.
            (Type::Ptr { to, space }, Part::Place(g, s)) if space != Space::Device => {
                self.address(c, g, &s, to)
            }
            (_, part) => self.data(c, part, ty),
        };
        self.set(c, v, Part::Data(new));
        true
    }
}

impl Rewrite<'_, '_, '_> {
    fn of_static(&mut self, v: Val) -> bool {
        v.is_const() && origin_of_const(self.t, v) == Origin::Several
    }
    /// Copies an instruction that uses resources.
    fn resource_op(&mut self, c: C, id: InstId) {
        let src = c.src;
        let i = src.insts[id];
        let mut args = List::new();
        let mut parts: List<(Val, Part)> = List::new();
        for &a in src.args(id) {
            let part = self.part(c, a);
            let ty = whole_type(self.t, src, a);
            let is_whole = matches!(self.t.types.get(ty), Type::Texture(t) if t.combined);
            if !is_whole || matches!(part, Part::Place(..)) {
                parts.push((a, part));
                continue;
            }
            // The instruction gets the texture and the sampler as if the source had them apart.
            match self.spread(c, &part, ty) {
                Part::Parts(both) => {
                    let takes_sampler = matches!(
                        i.op,
                        Op::TexSample | Op::TexGather | Op::TexLod | Op::TexFootprint
                    );
                    let n = if takes_sampler { 2 } else { 1 };
                    let is_other = matches!(i.op, Op::TexSample | Op::TexGather)
                        && !Sample::from_bits(i.data).compare
                        && matches!(self.t.types.get(ty), Type::Texture(t) if t.depth);
                    // Only SPIR-V has one type for all samplers.
                    let lang = self.s.platform.lang;
                    if is_other && lang != Lang::Spirv && !self.failed {
                        self.failed = true;
                        let what = text!(
                            "reading a depth texture with its own sampler without a comparison in {}",
                            lang.name()
                        );
                        self.s
                            .diags
                            .push(Diag::unsupported(Span::at(i.loc, 1), what));
                    }
                    parts.extend(both.into_iter().take(n).map(|p| (a, p)));
                }
                p => parts.push((a, p)),
            }
        }
        for (a, part) in parts {
            let v = match part {
                Part::Data(v) | Part::Made(v) => Some(v),
                Part::Address(v) => {
                    let ty = whole_type(self.t, src, a);
                    Some(c.out.val(Op::AccelAt, 0, &[v], ty))
                }
                Part::Place(g, s) if !self.is_address(src, a) => self.handle(c, g, &s),
                Part::Nothing if !self.failed && !self.of_static(a) => {
                    self.report_unset(i.loc, 1);
                    None
                }
                _ => {
                    self.report(i.loc);
                    None
                }
            };
            args.push(v.unwrap_or_else(|| self.uint(0)));
        }
        let results: List<TypeId> = i.results.iter().map(|v| self.ty(src.values[v])).collect();
        // The functions get other numbers here.
        let data = match i.op.names_function() {
            true => self.callee(FuncId(i.data)).0,
            false => i.data,
        };
        let new = c.out.emit(i.op, data, &args, &results);
        c.out.set_flags(new, i.flags);
        for (o, n) in i.results.iter().zip(c.out.results(new).iter()) {
            c.map(o, Val::value(n));
        }
    }
    fn report_unset(&mut self, loc: Loc, width: usize) {
        if self.failed {
            return;
        }
        self.failed = true;
        let what = "a resource is used here that has never been set";
        self.s.diags.push(
            Diag::error(56003, Span::at(loc, width), what)
                .help("give the variable a value on every way that leads here"),
        );
    }
    fn is_address(&mut self, b: &Body<Mono>, v: Val) -> bool {
        let ty = whole_type(self.t, b, v);
        matches!(self.t.types.get(ty), Type::Ptr { .. })
    }
}
