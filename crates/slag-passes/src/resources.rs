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
//! - Where the program chooses one of several resources while it runs, only a number stays that says which, and each use branches on it.
//!
//! Functions that return resources or change a variable that contains some have to be in the place of their calls before.

mod asm;
mod choice;
mod meeting;
mod moved;
mod peers;
mod told;
mod unset;

pub use self::unset::check_calls;

use self::choice::{choices_in, number_types, renumbered, values_of};
use self::meeting::{ChoiceId, Meetings, Point};
use crate::asm::Foreign;
use crate::called::marked;
use crate::coherence::has_coherent_part;
use crate::facts::{Facts, Shape, Tables, has_resource, split};
use crate::pairs;
use crate::reduce;
use slag_base::{Diag, Diags, List, Loc, Map, Name, Names, Set, Span, Table, Text, text};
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
    room: &mut Room,
    names: &mut Names,
    diags: &mut Diags,
    bindings: &dyn Bindings,
) -> Option<Shrunk> {
    let before = diags.errors();
    // Memory of Metal can hold resources, so there it is no mistake, but something that is missing here.
    if platform.lang != Lang::Metal {
        crate::elements::check(m, names, diags);
    }
    if diags.errors() != before {
        return None;
    }
    let taken = m.taken();
    let mut s = Splitter {
        platform,
        room,
        names,
        diags,
        taken,
        globals: Map::new(),
        refused: Map::new(),
        shrunk: Shrunk::default(),
        types: Map::new(),
        scopes: Map::new(),
        copies: Map::new(),
        waiting: List::new(),
        hollow: Set::new(),
        size: 0,
        needs: peers::Needs::default(),
        warned: Set::new(),
    };
    s.declare(m, bindings);
    let mut roots: List<FuncId> = m.roots();
    let old: Table<FuncId, Func<Mono>> = core::mem::take(&mut m.funcs);
    // Functions are copied when a call asks for them, so those that nobody calls are left out.
    if roots.is_empty() {
        roots = old.ids().filter(|f| !uses_resources(m, &old[*f])).collect();
    }
    for &f in &roots {
        s.copy_of(&old, f, List::new());
    }
    let mut next = 0;
    while next < s.waiting.len() {
        if s.size > s.room.insts(Room::MOST) {
            return None;
        }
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
    /// From a structured buffer to one of its elements.
    Element(I),
    /// From a raw buffer to the number that is so many bytes from its start.
    Bytes(I),
}

impl<I: Copy> Step<I> {
    fn index(&self) -> Option<&I> {
        match self {
            Step::Index(i) | Step::Element(i) | Step::Bytes(i) => Some(i),
            _ => None,
        }
    }
    /// The same step with another index, if it has one.
    fn with<J>(self, mut index: impl FnMut(I) -> J) -> Step<J> {
        match self {
            Step::Field(k) => Step::Field(k),
            Step::Index(i) => Step::Index(index(i)),
            Step::Contents => Step::Contents,
            Step::Separate(k) => Step::Separate(k),
            Step::Element(i) => Step::Element(index(i)),
            Step::Bytes(i) => Step::Bytes(index(i)),
        }
    }
    /// Whether this leads from a buffer to what is in it.
    fn enters(&self) -> bool {
        matches!(self, Step::Contents | Step::Element(_) | Step::Bytes(_))
    }
}

/// Where a value comes from, as far as it is known before the program runs.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Origin {
    /// Nothing has been stored yet.
    Nothing,
    Data,
    /// A resource, or something with resources that is still in its global.
    /// An index says whether threads may have different ones although the program does not mention it at the array.
    Place(GlobalId, List<Step<bool>>),
    /// An acceleration structure of which the program knows the address, or a texture or sampler for which the device has a number.
    /// No global is needed to name it.
    Address,
    /// This value of the body, which code of the target itself has made. It cannot be named, but passed on.
    Made(ValueId),
    Parts(List<Origin>),
    /// One of these. A number in the program says which one, and everything with the same choice depends on the same number.
    Choice(ChoiceId, List<Origin>),
    /// Nobody can say what it is.
    Several,
}

/// What a value has become in the new body.
#[derive(Clone, PartialEq, Debug)]
enum Part {
    Nothing,
    Data(Val),
    Place(GlobalId, List<Step<Val>>),
    Address(Val),
    Made(Val),
    Parts(List<Part>),
    /// The choice, the number that says which of the resources this is, and the resources.
    Choice(ChoiceId, Val, List<Part>),
}

impl Part {
    /// Goes on from a place, whichever it is. Everything else stays as it is.
    fn then(&self, step: Step<Val>) -> Part {
        match self {
            Part::Place(g, s) => Part::Place(*g, extended(s, step)),
            Part::Choice(id, v, of) => {
                Part::Choice(*id, *v, of.iter().map(|p| p.then(step)).collect())
            }
            p => p.clone(),
        }
    }
}

impl Origin {
    /// The same for what is known before the program runs.
    fn then(self, step: Step<bool>) -> Origin {
        match self {
            Origin::Place(g, s) => Origin::Place(g, extended(&s, step)),
            Origin::Choice(id, of) => {
                Origin::Choice(id, of.into_iter().map(|o| o.then(step)).collect())
            }
            o => o,
        }
    }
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
    room: &'a mut Room,
    names: &'a mut Names,
    diags: &'a mut Diags,
    /// The globals that stand for parameters of exported functions. The host gives them no place.
    taken: Set<GlobalId>,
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
    /// The copies for calls that pass an element of an array without elements. Only messages differ for them.
    hollow: Set<FuncId>,
    size: usize,
    needs: peers::Needs,
    /// The places and numbers of the warnings so far.
    warned: Set<(Loc, u32)>,
}

/// The resources that one parameter may contain. Structs that contain the same struct twice double the number at each level.
const LEAVES: usize = 1 << 14;

/// Why a parameter is refused. Inside of a parameter block, Metal is what does not allow it.
pub(crate) const FULL_BUFFER: &str = "a constant buffer that contains resources";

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
        let most = self.room.insts(Room::MOST);
        if size > most && self.size <= most {
            let what = "the program becomes too large when its functions are copied for the resources that they are called with";
            let why = Diag::error(55204, old[f].span, what)
                .help("call functions with fewer different resources");
            self.room.refuse(Room::MOST, self.diags, why);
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
                declared: (global.name, global.span),
            };
            let name: Text = self.names.get(global.name).into();
            self.leaves(m, &mut walk, name, global.ty, &mut found, g);
            let is_taken = self.taken.contains(&g);
            if is_taken && let Some(Some(what)) = self.refused.get(&g) {
                let what = text!("{what} as a parameter of an exported function");
                self.diags.push(Diag::unsupported(
                    global.span,
                    what,
                    "declare it outside of the function, or pass it to one that is not exported",
                ));
            }
            for leaf in found {
                let place = match bindings.place(g, &leaf.path) {
                    _ if is_taken => Place::default(),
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
                    // It stands beside the variables of the module, which can have the same name.
                    name: self.names.add(&match global.entry {
                        Some(_) => text!("entryPointParams.{name}"),
                        None => name,
                    }),
                    ty,
                    space: Space::Handle,
                    bindings: place.bindings,
                    // A part of a parameter has another type than the whole.
                    called: global.called.filter(|_| leaf.path.is_empty()),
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
                keeps: false,
                span: Span::NONE,
                note: None,
                declared: None,
            });
            let mut calls = data.iter().map(|(g, _)| m.globals[*g].called);
            let called = calls.find_map(|c| c);
            let called = called.map(|_| self.names.add(&marked(&text!("cbuffer<{ty}>"))));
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
                is_kept: false,
                called,
                semantic: None,
                name: self.names.add(var),
                ty,
                made: true,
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
            // The layout gives it no place, so a declaration would take the place of the next resource.
            Type::Array { len: 0, .. } => {}
            Type::Array { elem, len, .. } => {
                w.lengths.push(len);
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
                    let around_it = (w.coherent, w.memory_words, w.declared);
                    if f.loc != Loc::NONE {
                        w.declared = (f.name, Span::at(f.loc, own.len()));
                    }
                    w.coherent |= f.coherent;
                    w.memory_words = w.memory_words.and(f.memory_words);
                    w.path.push(k as u32);
                    let name = match own.is_empty() {
                        // The struct around the only thing in a block. The source calls that like the block.
                        true => name.clone(),
                        false => text!("{name}{:.<points$}{own}", ""),
                    };
                    self.leaves(m, w, name, ty, out, g);
                    w.path.pop();
                    w.format = around;
                    (w.coherent, w.memory_words, w.declared) = around_it;
                }
                w.named = named;
            }
            t => {
                let can_be = writes(t) || self.platform.lang.is_khronos() && is_buffer(t);
                let coherent = can_be && (w.coherent || elements_are_coherent(m, t));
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
                        // This has been reported for those that a shader uses.
                        self.refuse(g, "resources in the elements of a structured buffer");
                        return;
                    }
                    _ => {
                        out.push(leaf(ty));
                        return;
                    }
                };
                // Without a field, the resource would have the path of the block around it.
                debug_assert!(!crate::wrapped::is_resource(&m.types, elem));
                let data = self.without_resources(m, elem);
                if let Some(data) = data {
                    out.push(leaf(m.types.add(match t {
                        Type::ParameterBlock { .. } => Type::ParameterBlock { elem: data, rules },
                        _ => Type::ConstantBuffer { elem: data, rules },
                    })));
                }
                let first = out.len();
                self.leaves(m, w, name, elem, out, g);
                if data.is_some() && matches!(t, Type::ConstantBuffer { .. }) {
                    self.warn_moved(m, w, elem, &out[first..]);
                }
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
        let copy = m.funcs.next_id();
        self.describe(m, &f.body);
        // The functions are elsewhere, so this splits off an empty table.
        let (mut t, _) = split(m);
        let (origins, meetings) = Analysis::run(&mut t, &f.body, from);
        let given: List<Origin> = f.body.params().iter().map(|v| origins[v].clone()).collect();
        let old_tys: List<TypeId> = f.body.params().iter().map(|v| f.body.values[v]).collect();
        // The selectors come first, because several parameters can depend on one.
        let selectors = choices_in(&given);
        let mut params: List<Param> = selectors.iter().map(|_| Param::default()).collect();
        let mut numbers = number_types(&mut t, &given, &old_tys).into_iter();
        let mut tys: List<TypeId> = numbers.by_ref().take(params.len()).collect();
        for ((p, o), ty) in f.params.iter().zip(&given).zip(&old_tys) {
            let n = number_types(&mut t, core::slice::from_ref(o), &[*ty]).len();
            let n = n - choices_in(core::slice::from_ref(o)).len();
            params.extend((0..n).map(|_| p.clone()));
            tys.extend(numbers.by_ref().take(n));
            let parts = self.shrunk.globals.iter();
            for (&g, _) in parts.filter(|(_, (whole, _))| p.holds == Some(*whole)) {
                params.push(Param {
                    name: t.globals[g].name,
                    holds: Some(g),
                    ..p.clone()
                });
                tys.push(t.globals[g].ty);
            }
        }
        let mut parts: Table<ValueId, Option<Part>> = Table::new();
        parts.resize(f.body.values.len(), None);
        let mut c = Copier::new(&f.body, Builder::new(&tys));
        // The code names the globals, and never the values of these parameters.
        let numbers = (0..tys.len()).filter(|&k| params[k].holds.is_none());
        let numbers: List<Val> = numbers.map(|k| c.out.param(k)).collect();
        let mut differing = Set::new();
        let values = values_of(&given, numbers.into_iter(), &mut differing);
        let mut e = Rewrite {
            s: self,
            t: &mut t,
            old,
            copy,
            defs: None,
            origins,
            meetings,
            parts,
            chosen: List::new(),
            differing,
            special: Table::new(),
            // The caller has said already that nobody knows what this is.
            failed: from.iter().any(Rewrite::has_several),
        };
        e.special.resize(f.body.insts.len(), false);
        for ((k, v), part) in f.body.params().iter().enumerate().zip(values) {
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
            library: f.library,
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
    /// The name of the innermost member, or of the whole parameter, and where the program declares it.
    declared: (Name, Span),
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

/// A buffer that the shader only reads can share its memory with one that others write to.
/// Only the languages of Khronos have a word for that. HLSL has it for what can be written to.
fn is_buffer(t: Type) -> bool {
    matches!(t, Type::StructuredBuffer { .. } | Type::ByteBuffer { .. })
}

/// Whether a shader can write through the resource.
pub fn writes(t: Type) -> bool {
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
    meetings: Meetings,
    /// The instruction that makes each value. It is empty until somebody asks.
    defs: Table<ValueId, Option<InstId>>,
    /// How many jumps of each kind lead to an instruction. It is empty until somebody asks.
    jumps: Map<(Op, u32), u32>,
    changed: bool,
}

impl Analysis<'_, '_, '_> {
    fn run(t: T, b: &Body<Mono>, from: &List<Origin>) -> (Table<ValueId, Origin>, Meetings) {
        let mut origins = Table::new();
        for (_, &ty) in b.values.iter() {
            origins.push(if leads(t, ty) {
                Origin::Nothing
            } else {
                Origin::Data
            });
        }
        let meetings = Meetings::after(from);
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
            meetings,
            defs: Table::new(),
            jumps: Map::new(),
            changed: true,
        };
        let order = b.walk();
        while a.changed {
            a.changed = false;
            for &i in &order {
                a.inst(i);
            }
        }
        (a.origins, a.meetings)
    }
    fn of(&mut self, v: Val) -> Origin {
        if let Some(v) = v.as_value() {
            return self.origins[v].clone();
        }
        origin_of_const(self.t, v)
    }
    fn set(&mut self, v: ValueId, new: Origin) {
        if self.origins[v] != new {
            self.origins[v] = new;
            self.changed = true;
        }
    }
    /// What is known about a value that is one of these.
    fn one_of(&mut self, at: Point, ty: TypeId, all: &[Origin]) -> Origin {
        let mut out = Origin::Nothing;
        for o in all {
            let from = core::slice::from_ref(o);
            let (mut now, changed) = self.meetings.arrive(self.t, at, &[ty], from, true);
            self.changed |= changed;
            out = now.pop().expect("one value gives one origin");
        }
        out
    }
    /// Whether the program says that threads may have different values.
    fn differs(&mut self, v: Val) -> bool {
        if v.as_value().is_some() && self.defs.is_empty() {
            self.defs = self.b.definitions();
        }
        let def = v.as_value().and_then(|v| self.defs[v]);
        def.is_some_and(|d| self.b.insts[d].op == Op::NonUniform)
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
                let Some(v) = i.results.first().filter(|_| !i.op.has_regions()) else {
                    return;
                };
                if i.op.gives_address() && !leads(self.t, b.values[v]) {
                    let new = self.address(i, args);
                    self.set(v, new);
                } else if self.origins[v] != Origin::Data {
                    let new = self.result(i, args, v);
                    self.set(v, new);
                }
                return;
            }
        };
        if to.iter().all(|v| self.origins[v] == Origin::Data) {
            return;
        }
        let tys: List<TypeId> = to.iter().map(|v| b.values[v]).collect();
        let mut from = List::new();
        for &a in args {
            from.push(self.of(a));
        }
        let differs = self.has_many_ways(id);
        let at = (to.at(0), 0);
        let (now, changed) = self.meetings.arrive(self.t, at, &tys, &from, differs);
        self.changed |= changed;
        for (v, new) in to.iter().zip(now) {
            if self.origins[v] != Origin::Data {
                self.set(v, new);
            }
        }
    }
    /// Whether another jump leads where this one does.
    fn has_many_ways(&mut self, id: InstId) -> bool {
        let i = &self.b.insts[id];
        // A loop starts with what it is given, and `next` brings other values.
        if matches!(i.op, Op::Loop | Op::Next) {
            return true;
        }
        if self.jumps.is_empty() {
            for &j in self.b.order.as_slice() {
                let j = &self.b.insts[j];
                if matches!(j.op, Op::Break | Op::Continue) {
                    *self.jumps.get_or_insert_with((j.op, j.data), || 0) += 1;
                }
            }
        }
        self.jumps[&(i.op, i.data)] > 1
    }
    /// The address of data in a buffer. It is known where it is written, unless the buffer is one of several or none at all.
    fn address(&mut self, i: &Inst, args: &[Val]) -> Origin {
        match self.of(args[0]) {
            Origin::Nothing => Origin::Nothing,
            o @ Origin::Choice(..) => o.then(self.step(i, args)),
            _ => Origin::Data,
        }
    }
    /// The step that an instruction goes from its first operand.
    fn step(&mut self, i: &Inst, args: &[Val]) -> Step<bool> {
        match i.op {
            Op::Field | Op::FieldPtr => Step::Field(i.data),
            Op::BufPtr => Step::Element(false),
            Op::BytePtr => Step::Bytes(false),
            Op::ConstPtr => Step::Contents,
            _ => Step::Index(self.differs(args[1])),
        }
    }
    fn result(&mut self, i: &Inst, args: &[Val], v: ValueId) -> Origin {
        let ty = self.b.values[v];
        match i.op {
            // No global stands for an array without elements, and nobody could tell that later when the length is forgotten here.
            Op::Cast if is_empty_array(self.t, self.b, args[0]) => Origin::Nothing,
            // An array of resources that forgets its length is still the same one.
            Op::Load | Op::Cast => self.of(args[0]),
            Op::Field | Op::FieldPtr => match self.of(args[0]) {
                Origin::Parts(p) => p[i.data as usize].clone(),
                o => o.then(self.step(i, args)),
            },
            Op::Elem | Op::ElemPtr if is_empty_array(self.t, self.b, args[0]) => Origin::Nothing,
            Op::Elem | Op::ElemPtr => match self.of(args[0]) {
                Origin::Parts(p) => match Facts::<Mono>::number(self.t, args[1]) {
                    Some(k) => p.get(k as usize).cloned().unwrap_or(Origin::Nothing),
                    None => self.one_of((v, 0), ty, &p),
                },
                o => o.then(self.step(i, args)),
            },
            Op::ConstPtr => self.of(args[0]).then(Step::Contents),
            Op::ResourceAt => Origin::Address,
            // It has no value, and nothing but `tell` mentions it.
            Op::Shown => Origin::Nothing,
            Op::Asm | Op::Native | Op::NativeRead => Origin::Made(i.results.at(0)),
            Op::Make | Op::TexCombine => Origin::Parts(args.iter().map(|a| self.of(*a)).collect()),
            Op::TexPart => {
                let k = part_number(self.t, ty);
                match self.of(args[0]) {
                    Origin::Parts(p) => p[k as usize].clone(),
                    o => o.then(Step::Separate(k)),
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
                        let mut out = List::new();
                        for (k, (old, ty)) in p.into_iter().zip(tys).enumerate() {
                            out.push(self.one_of((v, k as u32), ty, &[new.clone(), old]));
                        }
                        Origin::Parts(out)
                    }
                    (o, _) => o,
                }
            }
            Op::Select => {
                let both = [self.of(args[1]), self.of(args[2])];
                self.one_of((v, 0), ty, &both)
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
        let step = step_to(t, whole, k as u32);
        o.clone().then(step.unwrap_or(Step::Index(false)))
    };
    Origin::Parts(tys.iter().enumerate().map(part).collect())
}

type C<'a, 'b> = &'a mut Copier<'b, Mono, Mono>;

/// Writes the new body of a function.
struct Rewrite<'a, 'b, 'c> {
    s: &'a mut Splitter<'b>,
    t: &'a mut Tables<'c>,
    old: &'a Table<FuncId, Func<Mono>>,
    /// The copy that is made.
    copy: FuncId,
    /// Where each value of the old body is made, once a message needs it.
    defs: Option<Table<ValueId, Option<InstId>>>,
    origins: Table<ValueId, Origin>,
    meetings: Meetings,
    parts: Table<ValueId, Option<Part>>,
    /// The choices on which the program has branched around the instruction that is written, with their possibility there.
    chosen: List<(ChoiceId, usize)>,
    /// Indices of which threads may have different ones, although the program could not say so at the array.
    differing: Set<Val>,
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
                Some(p) => self.narrowed(p.clone()),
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
            p @ Part::Choice(..) => self.chosen_data(c, &p, ty),
            _ => Facts::<Mono>::undef(self.t, ty),
        }
    }
    /// A part of a part.
    fn field(&mut self, p: &Part, k: u32) -> Part {
        match p {
            Part::Place(..) | Part::Choice(..) => p.then(Step::Field(k)),
            Part::Parts(p) => p[k as usize].clone(),
            _ => Part::Nothing,
        }
    }
    /// An index as the number that arrays of resources take.
    fn unsigned(&mut self, c: C, k: Val) -> Val {
        let uint = self.uint_ty();
        match Facts::<Mono>::ty_of(self.t, &c.out, k) == uint {
            true => k,
            false => reduce::val(self.t, &mut c.out, Op::Cast, 0, &[k], uint),
        }
    }
    /// An element of a value whose parts are known only if the index is known.
    fn elem(&mut self, c: C, p: &Part, k: Val) -> Part {
        match p {
            Part::Place(..) | Part::Choice(..) => {
                let k = self.unsigned(c, k);
                p.then(Step::Index(k))
            }
            Part::Parts(p) => {
                let k = Facts::<Mono>::number(self.t, k);
                let part = k.and_then(|k| p.get(k as usize)).cloned();
                part.unwrap_or(Part::Nothing)
            }
            _ => Part::Nothing,
        }
    }
    /// Lists a part as the parts of the type, if it has some.
    fn spread(&mut self, c: C, p: &Part, ty: TypeId) -> Part {
        if !matches!(p, Part::Place(..) | Part::Choice(..) | Part::Nothing) {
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
                (p, Some(step)) => p.then(step),
                (_, None) => {
                    let k = self.uint(k as u32);
                    self.elem(c, p, k)
                }
            };
            parts.push(match holds(self.t, ty) {
                true => part,
                false => Part::Data(self.data(c, part, ty)),
            });
        }
        Part::Parts(parts)
    }

    // Addresses.

    /// A part of a texture with its own sampler, which the target has only as a whole.
    fn separate(&mut self, c: C, g: GlobalId, whole: Val, k: u32) -> Option<Val> {
        // Nothing gives the sampler back, and GLSL does not give the texture either.
        if k == 1 || self.s.platform.lang != Lang::Spirv {
            if !self.failed {
                let part = if k == 1 { "sampler" } else { "texture" };
                let lang = self.s.platform.lang.title();
                let global = &self.t.globals[g];
                let name = self.s.names.get(global.name);
                let what = text!("{lang} cannot take the {part} of '{name}' apart from the whole");
                self.s.diags.push(
                    Diag::error(56004, Span::at(c.out.loc, 1), what)
                        .here(text!("this needs the {part} alone"))
                        .label(global.span, "this is a texture with its own sampler")
                        .help("declare the texture and the sampler as two parameters"),
                );
            }
            self.failed = true;
            return None;
        }
        let ty = Facts::<Mono>::ty_of(self.t, &c.out, whole);
        let ty = parts_of(self.t, ty)[k as usize];
        Some(c.out.val(Op::TexPart, 0, &[whole], ty))
    }
    /// Where the program declares the member that is a constant buffer inside of a parameter block of type `ty`.
    fn nested_buffer(&self, mut ty: TypeId, steps: &[Step<Val>]) -> Option<Span> {
        for step in steps {
            while let Type::ParameterBlock { elem, .. } | Type::Array { elem, .. } =
                self.t.types.get(ty)
            {
                ty = elem;
            }
            let (&Step::Field(k), Type::Struct(s)) = (step, self.t.types.get(ty)) else {
                continue;
            };
            let field = &self.t.structs[s].fields[k as usize];
            if matches!(self.t.types.get(field.ty), Type::ConstantBuffer { .. }) {
                return (!field.loc.is_unknown()).then(|| Span::at(field.loc, 1));
            }
            ty = field.ty;
        }
        None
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
                let (span, ty) = (self.t.globals[g].span, self.t.globals[g].ty);
                let is_block = matches!(self.t.types.get(ty), Type::ParameterBlock { .. });
                let is_nested = is_block && &*what == FULL_BUFFER;
                self.s.diags.push(match self.s.platform.lang {
                    Lang::Metal if is_nested => {
                        let what = "a parameter block on Metal cannot have a constant buffer that contains resources";
                        let help = "write 'ParameterBlock' instead of 'ConstantBuffer'";
                        match self.nested_buffer(ty, steps) {
                            Some(at) => Diag::error(56101, at, what).label(span, "this block has it"),
                            None => Diag::error(56101, span, what),
                        }
                        .help(help)
                    }
                    _ => Diag::unsupported(span, what, "declare it outside of the type"),
                });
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
            let differs = |v: &Val| made(c, *v) || self.differing.contains(v);
            let differs = indices.iter().any(differs);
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
        let buffer = steps.iter().rposition(Step::enters);
        if let Some(k) = buffer
            && steps[k] != Step::Contents
        {
            return self.element(c, g, steps, k, ty);
        }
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
        let (elem, space) = match self.t.types.get(ht) {
            Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } => {
                (elem, Space::Uniform)
            }
            Type::StructuredBuffer { elem, .. } => (elem, Space::Storage),
            t => unreachable!("{t:?} has no content"),
        };
        let ptr = self.t.types.ptr(elem, space);
        let v = c.out.val(Op::ConstPtr, 0, &[handle], ptr);
        self.inside(c, v, field.map(Step::Field), rest)
    }
    /// The address of an element of a buffer, or of something in it.
    fn element(&mut self, c: C, g: GlobalId, steps: &[Step<Val>], k: usize, ty: TypeId) -> Val {
        let Some(handle) = self.handle(c, g, &steps[..k]) else {
            self.failed = true;
            let ptr = self.t.types.ptr(ty, Space::Storage);
            return Facts::<Mono>::undef(self.t, ptr);
        };
        let ht = Facts::<Mono>::ty_of(self.t, &c.out, handle);
        let (op, elem, index) = match (steps[k], self.t.types.get(ht)) {
            (Step::Element(i), Type::StructuredBuffer { elem, .. }) => (Op::BufPtr, elem, i),
            (Step::Bytes(i), _) => (Op::BytePtr, ty, i),
            (_, t) => unreachable!("{t:?} has no elements"),
        };
        let ptr = self.t.types.ptr(elem, Space::Storage);
        let v = c.out.val(op, 0, &[handle, index], ptr);
        self.inside(c, v, None, &steps[k + 1..])
    }
    /// Goes on from the address of the content of a buffer. `field` is a step to the data of a global in the buffer that holds all loose data.
    fn inside(&mut self, c: C, mut v: Val, field: Option<Step<Val>>, rest: &[Step<Val>]) -> Val {
        let ptr = Facts::<Mono>::ty_of(self.t, &c.out, v);
        let Type::Ptr { to: mut at, space } = self.t.types.get(ptr) else {
            unreachable!("this is an address");
        };
        for (n, s) in field.iter().chain(rest).enumerate() {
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
                        (_, Shape::Array(e, _) | Shape::Vector(e, _)) => e,
                        (_, Shape::Matrix(e, _) | Shape::Coop(e, _)) => e,
                        (t, _) => unreachable!("{t:?} has no elements"),
                    };
                    (Op::ElemPtr, 0, Some(i))
                }
                Step::Contents | Step::Separate(_) | Step::Element(_) | Step::Bytes(_) => {
                    unreachable!("the last buffer on the way is the first here")
                }
            };
            let ptr = self.t.types.ptr(at, space);
            let mut args = List::from([v]);
            args.extend(index);
            v = c.out.val(op, data, &args, ptr);
        }
        v
    }

    // Instructions.

    fn report(&mut self, loc: Loc) {
        if self.meetings.is_full {
            return self.report_copies(loc);
        }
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
    /// The origins and old types of values that belong to a construct.
    fn known(&self, b: &Body<Mono>, vs: slag_base::Range<ValueId>) -> (List<Origin>, List<TypeId>) {
        let origins = vs.iter().map(|v| self.origins[v].clone());
        (origins.collect(), vs.iter().map(|v| b.values[v]).collect())
    }
    /// The new types of values that belong to a construct, with those that carry resources replaced by their numbers.
    fn types(&mut self, b: &Body<Mono>, vs: slag_base::Range<ValueId>) -> List<TypeId> {
        let (origins, tys) = self.known(b, vs);
        number_types(self.t, &origins, &tys)
    }
    fn assign(&mut self, c: C, old: slag_base::Range<ValueId>, new: slag_base::Range<ValueId>) {
        let (origins, _) = self.known(c.src, old);
        let given = new.iter().map(Val::value);
        let parts = values_of(&origins, given, &mut self.differing);
        for (v, part) in old.iter().zip(parts) {
            self.set(c, v, part);
        }
    }
    fn arguments(&mut self, c: C, vs: &[Val], to: slag_base::Range<ValueId>) -> List<Val> {
        let Some(first) = to.first() else {
            return List::new();
        };
        let (origins, tys) = self.known(c.src, to);
        let mut given = List::new();
        for (&v, o) in vs.iter().zip(&origins) {
            let part = self.part(c, v);
            // Such an address could be carried on only as a choice between addresses.
            match part {
                Part::Choice(..) if *o == Origin::Data => self.report(c.out.loc),
                Part::Nothing if *o == Origin::Data => self.report_unset(c.out.loc, 1),
                _ => {}
            }
            given.push((part, self.origin(v)));
        }
        self.numbers_at(c, (first, 0), &given, &origins, &tys)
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
        let mut given = List::new();
        let mut from = List::new();
        let mut tys = List::new();
        let mut lacks_one = false;
        let lacks = |p: &Part| match p {
            Part::Parts(all) => all.contains(&Part::Nothing),
            p => *p == Part::Nothing,
        };
        for (&a, p) in src.args(id).iter().zip(params.iter()) {
            let ty = self.old[callee].body.values[p];
            let part = self.part(c, a);
            let mut origin = Origin::Data;
            if holds(self.t, ty) {
                origin = self.origin(a);
                if Self::has_several(&origin) {
                    self.report(i.loc);
                }
                // Where such a call may stay, the instructions in the function that use the resource go away.
                if part == Part::Nothing && self.needs_all() {
                    self.report_none(i.loc, a);
                }
                lacks_one |= lacks(&part);
                from.push(asm::passed(origin.clone()));
            }
            given.push((part, origin));
            tys.push(ty);
        }
        let args = self.numbers_for_call(c, &given, &tys);
        let new = self.s.copy_of(self.old, callee, renumbered(&from));
        if lacks_one && self.uses_empty_array(src, id) {
            self.s.hollow.insert(new);
        }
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
            Some(v) => self.narrowed_origin(self.origins[v].clone()),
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

/// Whether it is the type of textures that have a sampler of their own.
fn is_combined(t: T, ty: TypeId) -> bool {
    matches!(t.types.get(ty), Type::Texture(t) if t.combined)
}

fn whole_type(t: T, b: &Body<Mono>, v: Val) -> TypeId {
    match v.as_value() {
        Some(v) => b.values[v],
        None => Facts::<Mono>::const_ty(t, v),
    }
}

/// Whether a value is an array without elements, or the address of one.
fn is_empty_array(t: T, b: &Body<Mono>, v: Val) -> bool {
    let ty = whole_type(t, b, v);
    let ty = match t.types.get(ty) {
        Type::Ptr { to, .. } => t.types.get(to),
        ty => ty,
    };
    matches!(ty, Type::Array { len: 0, .. })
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
        if i.op == Op::Tell {
            self.tell_data(c, id);
            return true;
        }
        let special = result.is_some() || args.iter().any(|a| self.is_special(*a));
        if !special {
            return false;
        }
        if i.op == Op::Shown {
            self.show_data(c, id);
            return true;
        }
        if result.is_none() && self.dispatch(c, id) {
            return true;
        }
        if i.op == Op::Call {
            self.call(c, id);
            return true;
        }
        if let Some(code) = Foreign::of(self.s.names, &i) {
            self.foreign(c, id, &code);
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
            // How a buffer is read belongs to the instruction, and data that is nowhere cannot be read at all.
            Op::Load
                if self.is_stored(src, *first) || whole == Part::Nothing && result.is_none() =>
            {
                self.resource_op(c, id);
                return true;
            }
            Op::ResourceAt => Part::Address(c.val(*first, self)),
            Op::Load => {
                if self.of_static(*first) {
                    self.report(i.loc);
                }
                whole
            }
            Op::Cast if result.is_some() => match is_empty_array(self.t, src, *first) {
                true => Part::Nothing,
                false => whole,
            },
            Op::Field | Op::FieldPtr => self.field(&whole, i.data),
            Op::Elem | Op::ElemPtr if is_empty_array(self.t, src, *first) => Part::Nothing,
            Op::Elem | Op::ElemPtr => {
                let k = c.val(args[1], self);
                match &whole {
                    Part::Parts(p) if Facts::<Mono>::number(self.t, k).is_none() => {
                        let v = old.expect("an element is a result");
                        let Origin::Parts(from) = self.origin(*first) else {
                            unreachable!("the analysis knows the parts as well");
                        };
                        let conditions = self.questions(c, k, p.len().saturating_sub(1));
                        let options = p.iter().cloned().zip(from).collect();
                        self.decide(c, (v, 0), &conditions, options, src.values[v])
                    }
                    p => self.elem(c, p, k),
                }
            }
            // The address in a storage block is data like that of an element of a list.
            Op::ConstPtr if result.is_some() => whole.then(Step::Contents),
            Op::BufPtr | Op::BytePtr | Op::ConstPtr if whole == Part::Nothing => whole,
            Op::BufPtr | Op::BytePtr if matches!(whole, Part::Choice(..)) => {
                let k = c.val(args[1], self);
                let k = self.unsigned(c, k);
                whole.then(match i.op {
                    Op::BufPtr => Step::Element(k),
                    _ => Step::Bytes(k),
                })
            }
            Op::TexPart => {
                let k = part_number(self.t, ty.expect("a part has a type"));
                let from = whole_type(self.t, src, *first);
                let is_there = parts_of(self.t, from);
                if whole != Part::Nothing && is_there.get(k as usize).copied() != ty {
                    let what = "the ordinary sampler of a texture that compares";
                    self.s.diags.push(Diag::unsupported(
                        Span::at(i.loc, 1),
                        what,
                        "declare the texture and the sampler as two variables",
                    ));
                    self.failed = true;
                }
                match &whole {
                    Part::Address(v) if k == 0 => {
                        let whole = c.out.val(Op::ResourceAt, 0, &[*v], from);
                        let ty = ty.expect("a part has a type");
                        Part::Made(c.out.val(Op::TexPart, 0, &[whole], ty))
                    }
                    Part::Address(_) => {
                        let what = "the sampler of a texture that a number names";
                        self.s.diags.push(Diag::unsupported(
                            Span::at(i.loc, 1),
                            what,
                            "declare the texture and the sampler as two variables",
                        ));
                        self.failed = true;
                        Part::Nothing
                    }
                    Part::Made(_) => {
                        let what = "a part of a texture that 'spirv_asm' has made";
                        self.s.diags.push(Diag::unsupported(
                            Span::at(i.loc, 1),
                            what,
                            "write the whole access in 'spirv_asm'",
                        ));
                        self.failed = true;
                        Part::Nothing
                    }
                    Part::Place(..) | Part::Choice(..) => whole.then(Step::Separate(k)),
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
                // Upstream keeps such an array in SPIR-V, where nothing can stand for the missing element.
                let is_array = matches!(self.t.types.get(ty), Type::Array { .. });
                if is_array && self.s.platform.lang == Lang::Spirv && parts.contains(&Part::Nothing)
                {
                    self.report_unset(i.loc, 1);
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
                        let v = old.expect("the new array is a result");
                        let k = c.val(args[1], self);
                        let conditions = self.questions(c, k, p.len());
                        let tys = parts_of(self.t, ty);
                        let old = self.origin(*first);
                        let Origin::Parts(from) = spread(self.t, &old, ty) else {
                            unreachable!("the analysis knows the parts as well");
                        };
                        let new = (new, self.origin(args[2]));
                        let mut out = List::new();
                        for (n, ((p, from), ty)) in p.into_iter().zip(from).zip(tys).enumerate() {
                            let options = List::from([new.clone(), (p, from)]);
                            let at = (v, n as u32);
                            out.push(self.decide(c, at, &conditions[n..=n], options, ty));
                        }
                        Part::Parts(out)
                    }
                    (p, _) => p,
                }
            }
            Op::Select if result.is_some() => {
                let v = old.expect("a choice is a result");
                let mut options = List::new();
                for &a in &args[1..] {
                    options.push((self.part(c, a), self.origin(a)));
                }
                let condition = c.val(args[0], self);
                self.decide(c, (v, 0), &[condition], options, src.values[v])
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
            (Type::Ptr { to, space }, Part::Place(g, s)) if !space.is_device() => {
                self.address(c, g, &s, to)
            }
            (_, part) => self.data(c, part, ty),
        };
        self.set(c, v, Part::Data(new));
        true
    }
}

/// Whether one type stands for samplers that compare and for those that do not.
fn has_one_sampler(lang: Lang) -> bool {
    matches!(lang, Lang::Spirv | Lang::Metal)
}

impl Rewrite<'_, '_, '_> {
    fn of_static(&mut self, v: Val) -> bool {
        v.is_const() && origin_of_const(self.t, v) == Origin::Several
    }
    /// Copies an instruction that uses resources, or leaves it out if one of them has never been set.
    fn resource_op(&mut self, c: C, id: InstId) {
        let src = c.src;
        let i = src.insts[id];
        let mut args = List::new();
        let mut parts: List<(Val, Part)> = List::new();
        for &a in src.args(id) {
            let ty = whole_type(self.t, src, a);
            match self.operand(c, &i, a) {
                // The instruction gets the texture and the sampler as if the source had them apart.
                both if is_combined(self.t, ty) && !matches!(both[..], [Part::Place(..)]) => {
                    let is_other = matches!(i.op, Op::TexSample | Op::TexGather)
                        && !Sample::from_bits(i.data).compare
                        && matches!(self.t.types.get(ty), Type::Texture(t) if t.depth);
                    let lang = self.s.platform.lang;
                    if is_other && !has_one_sampler(lang) && !self.failed {
                        self.failed = true;
                        let what = "way to read a texture without a comparison when its own sampler compares";
                        let d = Diag::absent(Span::at(i.loc, 1), lang.title(), what);
                        self.s.diags.push(d.help(pairs::TWO_SAMPLERS));
                    }
                    parts.extend(both.into_iter().map(|p| (a, p)));
                }
                all => parts.extend(all.into_iter().map(|p| (a, p))),
            }
        }
        let is_unset = |(_, p): &(Val, Part)| *p == Part::Nothing;
        if let Some(&(a, _)) = parts.iter().find(|p| is_unset(p))
            && !self.failed
            && !self.of_static(a)
        {
            match self.has_counter_beside(src, a) {
                true => self.report_unset(i.loc, 1),
                false => self.report_none(i.loc, a),
            }
            return self.leave_out(c, id);
        }
        for (a, part) in parts {
            let v = match part {
                Part::Data(v) | Part::Made(v) => Some(v),
                Part::Address(v) => {
                    let ty = whole_type(self.t, src, a);
                    Some(c.out.val(Op::ResourceAt, 0, &[v], ty))
                }
                Part::Place(g, s) if !self.is_address(src, a) => {
                    let v = self.handle(c, g, &s);
                    if let Some(v) = v {
                        self.check_sampler(c, &i, v);
                    }
                    v
                }
                Part::Place(g, s) if self.is_stored(src, a) => {
                    let ty = whole_type(self.t, src, a);
                    let to = Facts::<Mono>::pointee(self.t, ty);
                    Some(self.address(c, g, &s, to))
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
    /// Reports a sampler that the program made a part of a texture, when an instruction then uses it for what the other kind is made for.
    fn check_sampler(&mut self, c: C, i: &Inst, v: Val) {
        let lang = self.s.platform.lang;
        if !matches!(i.op, Op::TexSample | Op::TexGather) || has_one_sampler(lang) || self.failed {
            return;
        }
        let ty = Facts::<Mono>::ty_of(self.t, &c.out, v);
        let what = match (self.t.types.get(ty), Sample::from_bits(i.data).compare) {
            (Type::Sampler { compare: false }, true) => "way to compare with an ordinary sampler",
            (Type::Sampler { compare: true }, false) => {
                "way to read without a comparison when the sampler compares"
            }
            _ => return,
        };
        self.failed = true;
        let d = Diag::absent(Span::at(i.loc, 1), lang.title(), what);
        self.s.diags.push(d.help(pairs::TWO_SAMPLERS));
    }
    /// What an instruction needs from an operand. Of a texture with its own sampler that can be only the texture.
    fn operand(&mut self, c: C, i: &Inst, a: Val) -> List<Part> {
        let part = self.part(c, a);
        let ty = whole_type(self.t, c.src, a);
        if !is_combined(self.t, ty) || matches!(part, Part::Place(..)) || i.op == Op::Call {
            return List::from([part]);
        }
        let Part::Parts(mut both) = self.spread(c, &part, ty) else {
            return List::from([part]);
        };
        // They may have been apart only because of a choice between this texture and another one.
        if let [Part::Place(g, a), Part::Place(h, b)] = &both[..]
            && g == h
            && let ([a @ .., Step::Separate(0)], [b @ .., Step::Separate(1)]) = (&a[..], &b[..])
            && a == b
        {
            return List::from([Part::Place(*g, List::from(a))]);
        }
        let takes_sampler = matches!(
            i.op,
            Op::TexSample | Op::TexGather | Op::TexLod | Op::TexFootprint
        );
        both.truncate(if takes_sampler { 2 } else { 1 });
        both
    }
    /// Whether a value is the address of something in a buffer that the shader may write to.
    fn is_stored(&mut self, b: &Body<Mono>, v: Val) -> bool {
        let ty = whole_type(self.t, b, v);
        match self.t.types.get(ty) {
            Type::Ptr {
                to,
                space: Space::Storage,
            } => !holds(self.t, to),
            _ => false,
        }
    }
    fn is_address(&mut self, b: &Body<Mono>, v: Val) -> bool {
        let ty = whole_type(self.t, b, v);
        matches!(self.t.types.get(ty), Type::Ptr { .. })
    }
}
