//! What a host can ask about a compiled module.
//!
//! [`Layouts`] has the numbers. The records here add what the source says: names, attributes, formats, defaults.
//! They are a copy, because later passes split structs and remove parameters, and the host wants to see them all.

use crate::entry::varying_type;
use crate::{Class, Layouts, Shape, Size, TypeLayout, Var};
use slag_base::{List, Name, Names, Set, Table};
use slag_ir::*;

#[derive(Clone, Debug)]
pub struct Reflection {
    pub layouts: Layouts,
    /// The parameters of the module, in the order of the source.
    pub params: List<GlobalId>,
    pub entries: Table<EntryId, Entry>,
    /// The types that the layouts refer to.
    pub types: Types,
    pub structs: Table<StructId, Struct>,
    pub globals: Table<GlobalId, Declaration>,
    /// Texts of which the program may know only the hash.
    pub hashed: List<Hashed>,
}

/// A parameter or a member as the source declares it.
#[derive(Clone, Debug)]
pub struct Declaration {
    /// `None` for a member without a name. The part that a struct inherits is called `$base`.
    pub name: Option<Name>,
    pub ty: TypeId,
    pub origin: Origin,
    pub attrs: List<Attr>,
    /// The value that the source gives, when it is a single number.
    pub default: Option<AttrArg>,
    pub shared: bool,
    /// How the texels of images are stored, if the declaration says it or only one format fits.
    pub format: Format,
    /// Which value of the hardware this is.
    pub system: Option<System>,
}

#[derive(Clone, Debug)]
pub struct Struct {
    /// `None` for the unnamed struct of a `cbuffer`.
    pub name: Option<Name>,
    pub fields: List<Declaration>,
    pub attrs: List<Attr>,
    /// The types that can be inside, when this is the struct for values of an interface.
    pub choices: Option<List<Choice>>,
    /// Whether this is an optional: a value, and whether there is one.
    pub is_optional: bool,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: Name,
    pub stage: Stage,
    /// Threads in a group, for the stages that have groups. It is 0 where a specialization constant decides.
    pub threads: Option<[u32; 3]>,
    /// The parameters that are passed between stages. [`EntryLayout::params`](crate::EntryLayout::params) says which.
    pub varyings: List<Declaration>,
    pub attrs: List<Attr>,
    /// What the compiled code uses. `None` until [`Reflection::record_uses`] has seen it.
    pub used: Option<List<Used>>,
}

/// Numbers of one class that an entry point uses.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Used {
    pub class: Class,
    pub set: u32,
    pub index: u32,
    pub count: Size,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Hashed {
    pub text: Name,
    pub hash: u32,
}

impl Reflection {
    /// Describes a module whose parameters have been laid out. The module must not have changed since then.
    pub fn new<P: Expanded>(module: &Module<P>, layouts: Layouts, names: &Names) -> Reflection {
        let describe = |name, ty, note: Option<NoteId>, io: Option<&Io>, format| {
            let note = note.map(|n| &module.notes[n]);
            let name = note.and_then(|n| n.name).unwrap_or(name);
            Declaration {
                name: (!names.get(name).is_empty()).then_some(name),
                ty,
                origin: note.map_or(Origin::Same, |n| n.origin),
                attrs: note.map(|n| n.attrs.clone()).unwrap_or_default(),
                default: note
                    .and_then(|n| n.default)
                    .map(|c| default_value(&module.consts, c)),
                shared: note.is_some_and(|n| n.shared),
                format,
                system: io.and_then(|io| io.system),
            }
        };
        let is_param = |g: &Global| {
            let is_shared = matches!(g.kind, GlobalKind::Param | GlobalKind::Specialization(_));
            is_shared && g.entry.is_none() || g.exchange.is_some()
        };
        let attrs = |note: Option<NoteId>| {
            note.map(|n| module.notes[n].attrs.clone())
                .unwrap_or_default()
        };
        let mut out = Reflection {
            layouts,
            params: module
                .globals
                .iter()
                .filter(|(_, g)| is_param(g))
                .map(|(id, _)| id)
                .collect(),
            entries: Table::new(),
            types: module.types.clone(),
            structs: Table::new(),
            globals: Table::new(),
            hashed: List::new(),
        };
        for s in module.structs.as_slice() {
            let name = s.note.and_then(|n| module.notes[n].name).unwrap_or(s.name);
            out.structs.push(Struct {
                name: (!names.get(name).is_empty()).then_some(name),
                fields: s
                    .fields
                    .iter()
                    .map(|f| describe(f.name, f.ty, f.note, f.io.as_ref(), f.format))
                    .collect(),
                attrs: attrs(s.note),
                choices: s.note.and_then(|n| module.notes[n].choices.clone()),
                is_optional: s
                    .note
                    .is_some_and(|n| module.notes[n].origin == Origin::Optional),
            });
        }
        for g in module.globals.as_slice() {
            out.globals
                .push(describe(g.name, g.ty, g.note, g.io.as_ref(), g.format));
        }
        for e in module.entries.as_slice() {
            let func = &module.funcs[e.func];
            out.entries.push(Entry {
                name: e.name,
                stage: e.stage,
                threads: (e.stage.has_groups()).then(|| e.threads.map(|t| t.known().unwrap_or(0))),
                varyings: func
                    .params
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let ty = varying_type(module, func, i);
                        describe(p.name, ty, p.note, p.io.as_ref(), Format::UNKNOWN)
                    })
                    .collect(),
                attrs: attrs(e.note),
                used: None,
            });
        }
        let mut seen = Set::new();
        for &text in &module.hashed {
            if seen.insert(text) {
                out.hashed.push(Hashed {
                    text,
                    hash: string_hash(names.get(text)),
                });
            }
        }
        out
    }
    /// Forgets structs that the source does not have. Each stands with the type of its only field, which takes its place.
    pub fn unwrap(&mut self, around: &[(TypeId, TypeId)]) {
        let new: List<(TypeId, Type)> = around
            .iter()
            .map(|&(s, content)| (s, self.types.get(content)))
            .collect();
        self.types.replace(&new);
        for id in self.layouts.types.ids() {
            let whole = &self.layouts.types[id];
            if let Some(&(_, content)) = around.iter().find(|(s, _)| whole.ty == Some(*s))
                && let Shape::Struct(fields) = &whole.shape
                && let [field] = &fields[..]
            {
                let inside = self.layouts.types[field.layout].clone();
                self.layouts.types[id] = TypeLayout {
                    ty: Some(content),
                    ..inside
                };
            }
        }
    }
    /// What the source says about something that has a layout. Results and buffers have no declaration of their own.
    pub fn declaration(&self, var: Var) -> Option<&Declaration> {
        match var {
            Var::None | Var::Result(_) => None,
            Var::Field(s, i) => self.structs.get(s)?.fields.get(i as usize),
            Var::Global(g) => self.globals.get(g),
            Var::Param(entry, i) => self.entries.get(entry)?.varyings.get(i as usize),
        }
    }
    /// Notes which bindings the final code of an entry point uses.
    ///
    /// A parameter that stays in the code although nobody uses it counts too, because the host has to provide it.
    /// `code` may have other globals than the module that was described, but they have to keep their bindings.
    /// `entry` is the number of the entry point here, and `func` its function in `code`.
    /// A hull shader has a second one, whose uses are added to those of the first.
    pub fn record_uses<P: Expanded>(&mut self, entry: EntryId, code: &Module<P>, func: FuncId) {
        let mut used = self.entries[entry].used.take().unwrap_or_default();
        let found = reachable_globals(code, func);
        for (id, g) in code.globals.iter() {
            let is_kept = g.is_kept && g.entry.is_none_or(|e| e == entry);
            if !is_kept && !found.contains(&id) {
                continue;
            }
            if let GlobalKind::Specialization(index) = g.kind {
                used.push(Used {
                    class: Class::Specialization,
                    set: 0,
                    index,
                    count: Size::ONE,
                });
            }
            let mut count = Size::ONE;
            let mut ty = code.types.get(g.ty);
            loop {
                let (elem, len) = match ty {
                    Type::Array { elem, len, .. } => (elem, Size::from(len)),
                    Type::LateArray { elem, .. } | Type::RuntimeArray { elem, .. } => {
                        (elem, Size::UNBOUNDED)
                    }
                    _ => break,
                };
                count = count * len;
                ty = code.types.get(elem);
            }
            let class = match g.kind {
                GlobalKind::Input => Some(Class::Input),
                GlobalKind::Output => Some(Class::Output),
                _ => None,
            };
            if let Some(class) = class {
                note_locations(&mut used, code, class, g.ty, g.io.as_ref());
            }
            // The way to something in an argument buffer of Metal has a step for each block.
            // The host binds only the first. The others are places in the buffers.
            let is_step = |b: &&Binding| b.class == BindClass::MetalBuffer;
            let is_inside = g.bindings.iter().filter(is_step).count() > 1;
            for b in g.bindings.iter().filter(|b| !is_inside || b.set == 0) {
                used.push(Used {
                    class: Class::Bind(b.class),
                    set: b.set,
                    index: b.index,
                    // A descriptor is an array by itself.
                    count: match b.class {
                        BindClass::Descriptor => Size::ONE,
                        BindClass::MetalBuffer if is_inside => Size::ONE,
                        _ => count,
                    },
                });
            }
        }
        note_parameters(&mut used, code, &code.funcs[func]);
        used.sort_by_key(|u| (u.class, u.set, u.index));
        self.entries[entry].used = Some(used);
    }
    /// Whether the code of an entry point uses the binding with this number, or anything in a whole set. `None` when nobody looked.
    pub fn uses(&self, entry: EntryId, class: Class, set: u32, index: u32) -> Option<bool> {
        let used = self.entries[entry].used.as_ref()?;
        // The code only knows the descriptor that a shifted register has become.
        let class = match class {
            Class::Bind(b) => Class::Bind(self.layouts.bound(b)),
            c => c,
        };
        Some(used.iter().any(|u| match class {
            Class::Set => matches!(u.class, Class::Bind(_)) && u.set == index,
            _ => {
                let end = Size::from(u.index) + u.count;
                u.class == class && u.set == set && u.index <= index && Size::from(index) < end
            }
        }))
    }
}

/// Notes the locations of what the function of an entry point receives and gives, for targets that have parameters for it.
fn note_parameters<P: Expanded>(used: &mut List<Used>, code: &Module<P>, f: &Func<P>) {
    // Each parameter and result, with the only member that is meant or all of them.
    let mut found: List<(Class, TypeId, Option<&Io>, Option<u32>)> = List::new();
    for (v, p) in f.body.params().iter().zip(&f.params) {
        let ty = f.body.values[v];
        for &i in f.body.order.as_slice() {
            if f.body.args(i).contains(&Val::value(v)) {
                let inst = &f.body.insts[i];
                let field = (inst.op == Op::Field).then_some(inst.data);
                found.push((Class::Input, ty, p.io.as_ref(), field));
            }
        }
    }
    found.push((Class::Output, f.result, f.result_io.as_ref(), None));
    for (class, ty, io, field) in found {
        match code.types.get(ty) {
            Type::Struct(s) if io.is_none() => {
                for (k, f) in code.structs[s].fields.iter().enumerate() {
                    if field.is_none_or(|only| only == k as u32) {
                        note_locations(used, code, class, f.ty, f.io.as_ref());
                    }
                }
            }
            _ => note_locations(used, code, class, ty, io),
        }
    }
}
fn note_locations<P: Expanded>(
    used: &mut List<Used>,
    code: &Module<P>,
    class: Class,
    ty: TypeId,
    io: Option<&Io>,
) {
    let Some(index) = io.and_then(|io| io.location) else {
        return;
    };
    used.push(Used {
        class,
        set: 0,
        index,
        count: Size::from(code.types.locations(ty)),
    });
}

/// The globals that a function and all that it calls mention.
fn reachable_globals<P: Expanded>(code: &Module<P>, func: FuncId) -> Set<GlobalId> {
    let mut funcs: Set<FuncId> = Set::new();
    let mut found: Set<GlobalId> = Set::new();
    let mut consts: Set<ConstId> = Set::new();
    funcs.insert(func);
    let mut next = 0;
    while next < funcs.len() {
        let body = &code.funcs[*funcs.at(next)].body;
        next += 1;
        for &i in body.order.as_slice() {
            let inst = &body.insts[i];
            if inst.op.names_function() {
                funcs.insert(FuncId(inst.data));
            }
            for c in body.args(i).iter().filter_map(|a| a.as_const()) {
                consts.insert(c);
            }
        }
    }
    let mut next = 0;
    while next < consts.len() {
        match code.consts.get(*consts.at(next)) {
            Const::Global(g) => {
                found.insert(*g);
            }
            Const::Composite(_, parts) | Const::Calc { args: parts, .. } => {
                for &p in parts {
                    consts.insert(p);
                }
            }
            _ => {}
        }
        next += 1;
    }
    found
}

fn default_value(consts: &Consts, id: ConstId) -> AttrArg {
    match *consts.get(id) {
        Const::Scalar(s, bits) => match s {
            s if s.is_float() => AttrArg::Float(s.float_value(bits)),
            _ => AttrArg::Int(bits as i64),
        },
        Const::String(text) => AttrArg::String(text),
        _ => AttrArg::Other,
    }
}
