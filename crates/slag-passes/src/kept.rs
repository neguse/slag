//! Tells what reverse derivatives keep in memory between the way there and the way back.
//!
//! It looks at the functions before any of them stands in the place of a call, because their parts are plain variables from then on.
//! So the numbers are the same for every target, and what is found to be needless later is counted too.

use slag_base::{
    Code, Diag, Diags, List, Loc, Map, Names, OncePerPlace, Severity, Sources, Span, Text, list,
    text,
};
use slag_ir::*;

/// One thing that a function keeps.
#[derive(Clone, Debug)]
struct Item {
    at: Loc,
    bytes: u64,
    ty: Text,
}

impl Item {
    /// Whether the same code of the program keeps both.
    fn is_same(&self, other: &Item) -> bool {
        let is_there = Span::from(self.at).is_same(other.at.into());
        is_there && (self.bytes, &self.ty) == (other.bytes, &other.ty)
    }
}

/// Adds a note for each function that keeps something, or one that says that there is none.
pub fn report<P: Expanded>(
    module: &Module<P>,
    names: &Names,
    sources: &Sources,
    diags: &mut Diags,
) {
    let mut told: List<Diag> = List::new();
    let mut once = OncePerPlace::new();
    let mut sizes = Sizes::default();
    for (_, f) in module.funcs.iter() {
        let items = kept_in(module, names, f, &mut sizes);
        let all = items.iter().fold(0u64, |n, i| n.saturating_add(i.bytes));
        if all == 0 {
            continue;
        }
        // The code has a name of its own for a derivative, which the user has never seen.
        let name = match sources.text(f.span) {
            "" => names.get(f.name),
            name => name,
        };
        let what = text!("checkpointing context of {all} bytes associated with: '{name}'");
        let mut d = Diag::new(Severity::Note, Code::NONE, f.span, what);
        for (n, i) in items.iter().enumerate() {
            if items[..n].iter().any(|other| other.is_same(i)) {
                continue;
            }
            let Item { bytes, ty, .. } = i;
            let more = items[n + 1..].iter().filter(|other| other.is_same(i));
            let what = match 1 + more.count() {
                1 => text!("{bytes} bytes ({ty})"),
                n => text!("{n} instances of {bytes} bytes ({ty})"),
            };
            d = d.label(sources.token(i.at), what);
        }
        // A function can have several copies that differ in nothing that is told here.
        if once.is_first(f.span, d.clone()) {
            told.push(d);
        }
    }
    if told.is_empty() {
        let what = "no checkpoint contexts to report";
        told.push(Diag::new(Severity::Note, Code::NONE, Span::NONE, what));
    }
    told.into_iter().for_each(|d| diags.push(d));
}

/// The parts of contexts that a function writes, in their order.
fn kept_in<P: Expanded>(
    module: &Module<P>,
    names: &Names,
    f: &Func<P>,
    sizes: &mut Sizes,
) -> List<Item> {
    let body = &f.body;
    // The way back gets the context as something that it only reads.
    let is_written = |v: &ValueId| {
        let n = body.params().iter().position(|p| p == *v);
        n.and_then(|n| f.params.get(n))
            .is_none_or(|p| p.mode == Mode::Out)
    };
    let mut contexts: Map<ValueId, StructId> = Map::new();
    for v in body.values.ids().filter(is_written) {
        if let Type::Ptr { to, .. } = module.ty(body.values[v])
            && let Type::Struct(s) = module.ty(to)
            && module.structs[s].keeps
        {
            contexts.insert(v, s);
        }
    }
    let mut first: Map<(ValueId, u32), Item> = Map::new();
    for id in body.walk() {
        let i = &body.insts[id];
        let base = body.args(id).first().and_then(|a| a.as_value());
        let (Op::FieldPtr, Some(base)) = (i.op, base) else {
            continue;
        };
        if let Some(&s) = contexts.get(&base) {
            let ty = module.structs[s].fields[i.data as usize].ty;
            first.get_or_insert_with((base, i.data), || Item {
                at: i.loc,
                bytes: sizes.bytes(module, ty),
                ty: name(module, names, ty),
            });
        }
    }
    first.values().filter(|i| i.bytes != 0).cloned().collect()
}

/// Measures values in memory that no host sees.
///
/// Each type is measured once and from a list, because a struct can contain others many times and in a long chain.
#[derive(Default)]
struct Sizes {
    known: Map<TypeId, (u64, u64)>,
}

impl Sizes {
    fn bytes<P: Expanded>(&mut self, module: &Module<P>, ty: TypeId) -> u64 {
        let mut todo = list![ty];
        while let Some(&t) = todo.last() {
            let before = todo.len();
            if !self.known.contains_key(&t) {
                let inner = match module.ty(t) {
                    Type::Array { elem, .. } => list![elem],
                    Type::Struct(s) => module.structs[s].fields.iter().map(|f| f.ty).collect(),
                    _ => List::new(),
                };
                let is_new = |t: &TypeId| !self.known.contains_key(t);
                todo.extend(inner.into_iter().filter(is_new));
            }
            if todo.len() == before {
                let size = self.of(module, t);
                self.known.insert(t, size);
                todo.pop();
            }
        }
        self.of(module, ty).0
    }
    /// The bytes and the alignment, once all types in it are known.
    fn of<P: Expanded>(&self, module: &Module<P>, ty: TypeId) -> (u64, u64) {
        let scalar = |s: Scalar| match s {
            Scalar::Bool => 4,
            _ => s.bits() as u64 / 8,
        };
        let up = |n: u64, align| n.checked_next_multiple_of(align).unwrap_or(n);
        let known = |t: TypeId| self.known.get(&t).copied().unwrap_or((0, 1));
        match module.ty(ty) {
            Type::Scalar(s) => (scalar(s), scalar(s)),
            Type::Vector(s, n) => (scalar(s) * n as u64, scalar(s)),
            Type::Matrix {
                scalar: s,
                rows,
                cols,
                ..
            } => (scalar(s) * rows as u64 * cols as u64, scalar(s)),
            Type::Array { elem, len, .. } => {
                let (bytes, align) = known(elem);
                (bytes.saturating_mul(len as u64), align)
            }
            Type::Struct(s) => {
                let (mut bytes, mut most) = (0u64, 1);
                for f in &module.structs[s].fields {
                    let (own, align) = known(f.ty);
                    bytes = up(bytes, align).saturating_add(own);
                    most = most.max(align);
                }
                (up(bytes, most), most)
            }
            Type::Ptr { .. } => (8, 8),
            _ => (0, 1),
        }
    }
}

/// The type in the words that upstream uses in the same notes.
fn name<P: Expanded>(module: &Module<P>, names: &Names, mut ty: TypeId) -> Text {
    let scalar = |s: Scalar| match s {
        Scalar::I32 => "int32_t",
        Scalar::U32 => "uint32_t",
        s => s.name(),
    };
    let mut lengths = List::new();
    while let Type::Array { elem, len, .. } = module.ty(ty) {
        lengths.push(len);
        ty = elem;
    }
    let inner: Text = match module.ty(ty) {
        Type::Scalar(s) => scalar(s).into(),
        Type::Vector(s, n) => text!("Vector<{}, {n}> ", scalar(s)),
        Type::Matrix {
            scalar: s,
            rows,
            cols,
            ..
        } => text!("Matrix<{}, {rows}, {cols}> ", scalar(s)),
        Type::Struct(s) if module.structs[s].keeps => "context".into(),
        Type::Struct(s) => names.get(module.structs[s].name).into(),
        _ => "pointer".into(),
    };
    let around = |inner, len| text!("FixedArray<{inner}, {len}> ");
    lengths.into_iter().rev().fold(inner, around)
}
