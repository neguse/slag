//! What code outside of the output calls the functions with `export`, and the structs that go in and out of them.
//!
//! The linkers for HLSL, MSL and GLSL find a function by its name and the types of its parameters, and they know a struct by its name.
//! So both keep the names that they have in the source, where the language allows it.

use crate::limits::BEYOND;
use crate::text::names::is_reserved;
use crate::text::{Kind, Namer, Renamed, is_usable, is_usable_for_function};
use slag_base::{Diag, Diags, List, Map, Name, Names, Set, Span, Text, list, text};
use slag_ir::*;

/// The names, which nothing else in the output may have.
#[derive(Default)]
pub struct Exported {
    pub functions: Map<FuncId, Text>,
    pub structs: Map<StructId, Text>,
    /// Those that could not keep their names.
    pub renamed: List<Renamed>,
}

impl Exported {
    /// Chooses the names, before anything but the entry points has one.
    ///
    /// `suffix` tells the name of a struct in memory from that of its values, where these are different types.
    pub fn new(
        m: &Module<Target>,
        lang: Lang,
        names: &Names,
        namer: &mut Namer,
        suffix: impl Fn(StructId) -> &'static str,
    ) -> Exported {
        let mut out = Exported::default();
        let exported = m.funcs.iter().filter(|(_, f)| f.inline.is_exported());
        let exported: List<FuncId> = exported.map(|(id, _)| id).collect();
        // The functions that keep a name, by this name.
        let mut keepers: Map<Text, List<FuncId>> = Map::new();
        for &id in &exported {
            let f = &m.funcs[id];
            let own: Text = names.get(f.name).into();
            let others = keepers.get_or_insert_with(own.clone(), List::new);
            let keeps = match others[..] {
                [] => is_usable_for_function(lang, &own) && namer.take(&own),
                // The types of the arguments tell which one a call means, where the language looks at them.
                _ => lang != Lang::Wgsl && others.iter().all(|&o| differ(m, lang, o, id)),
            };
            let name = match keeps {
                true => {
                    others.push(id);
                    own
                }
                false => out.rename(Kind::Function, f.span, own, namer),
            };
            out.functions.insert(id, name);
        }
        for id in exported {
            let body = &m.funcs[id].body;
            let params = body.params().iter().map(|v| body.values[v]);
            // Metal gives resources only to entry points, so callers pass on what the function uses.
            let globals = match lang {
                Lang::Metal => m.reached([id]).1,
                _ => Set::new(),
            };
            let resources = globals.iter().map(|&g| &m.globals[g]);
            let resources = resources.filter(|g| g.space == Space::Handle).map(|g| g.ty);
            for t in params.chain([m.funcs[id].result]).chain(resources) {
                out.add_structs(m, lang, names, namer, &suffix, t);
            }
        }
        out
    }
    fn rename(&mut self, kind: Kind, at: Span, own: Text, namer: &mut Namer) -> Text {
        let new = namer.fresh(&own);
        self.renamed.push(Renamed {
            kind,
            at,
            own,
            new: new.clone(),
        });
        new
    }
    /// Adds the structs in a type, in the order in which a reader of the signature meets them.
    fn add_structs(
        &mut self,
        m: &Module<Target>,
        lang: Lang,
        names: &Names,
        namer: &mut Namer,
        suffix: &impl Fn(StructId) -> &'static str,
        t: TypeId,
    ) {
        let mut open = list![t];
        while let Some(t) = open.pop() {
            match m.ty(t) {
                Type::Ptr { to: t, .. }
                | Type::Array { elem: t, .. }
                | Type::LateArray { elem: t, .. }
                | Type::RuntimeArray { elem: t, .. }
                | Type::StructuredBuffer { elem: t, .. }
                | Type::ConstantBuffer { elem: t, .. }
                | Type::ParameterBlock { elem: t, .. } => open.push(t),
                Type::Struct(id) if !self.structs.contains_key(&id) => {
                    let s = &m.structs[id];
                    // The program says itself what such a type is called.
                    if s.outside.as_ref().is_some_and(|o| o.name.is_some()) {
                        continue;
                    }
                    let own = text!("{}{}", names.get(s.name), suffix(id));
                    // The same struct as a value or in another buffer. Its text shows later whether both can be one type.
                    let is_form = |o: &StructId| {
                        let o = &m.structs[*o];
                        let is_stored = o.memory.is_some() || s.memory.is_some();
                        is_stored && (o.name, o.declared) == (s.name, s.declared)
                    };
                    let has_form =
                        (self.structs.iter()).any(|(o, name)| *name == own && is_form(o));
                    let name = match has_form || is_usable(lang, &own) && namer.take(&own) {
                        true => own,
                        false => self.rename(Kind::Struct, s.span, own, namer),
                    };
                    self.structs.insert(id, name);
                    open.extend(s.fields.iter().rev().map(|f| f.ty));
                }
                _ => {}
            }
        }
    }
}

/// Refuses the matrices of which DXC loses numbers on the way between a function and its callers.
///
/// Their type has one bit for each number and their code takes 32, so in a larger type what comes next lies on top of them.
pub fn check_matrices(m: &Module<Target>, lang: Lang, names: &Names, diags: &mut Diags) {
    let is_bits = |t: Type| {
        let Type::Matrix { scalar, .. } = t else {
            return false;
        };
        scalar == Scalar::Bool
    };
    for (_, f) in m.funcs.iter().filter(|(_, f)| f.inline.is_exported()) {
        let params = f.body.params().iter().map(|v| f.body.values[v]);
        let is_lost = params.chain([f.result]).any(|t| {
            let t = match m.ty(t) {
                Type::Ptr { to, .. } => to,
                _ => t,
            };
            matches!(m.ty(t), Type::Array { .. } | Type::Struct(_))
                && contains(&m.types, &m.structs, t, is_bits)
        });
        if is_lost {
            let name = names.get(f.name);
            let what = text!("the exported function '{name}' in {}", lang.title());
            let help = "use a matrix of 'int' there, or pass the matrix by itself";
            let d = Diag::unsupported(f.span, what, help)
                .here("a struct or an array that it takes or gives has a matrix of 'bool'");
            diags.push(d);
        }
    }
}

/// Refuses a second entry point with a name by which a pipeline already finds another one in the same code.
///
/// `entry_name` is the name that all of them get, if the host wants one.
/// Only a pipeline for SPIR-V says the stage together with the name.
pub fn check_entries(
    m: &Module<Target>,
    lang: Lang,
    entries: &[EntryId],
    entry_name: Option<Name>,
    names: &Names,
    diags: &mut Diags,
) {
    let mut found: Map<(&str, Option<Stage>), Span> = Map::new();
    for &e in entries {
        let e = &m.entries[e];
        let name = names.get(entry_name.unwrap_or(e.name));
        // A text cannot use such a name, and gives each of them another one.
        if matches!(lang, Lang::Metal | Lang::Wgsl | Lang::Hlsl) && is_reserved(lang, name) {
            continue;
        }
        let stage = (lang == Lang::Spirv).then_some(e.stage);
        let span = m.funcs[e.func].span;
        let Some(first) = found.insert((name, stage), span) else {
            continue;
        };
        let what = text!("the code would have two entry points with the name '{name}'");
        let help = "rename one of them, or ask for a code of its own for each entry point";
        let mut d = Diag::error(BEYOND, span, what).help(help);
        // Two forms of one generic function are at the same place.
        if let Some(first) = first.apart_from(span) {
            d = d.note(first, "the other one is here");
        }
        diags.push(d);
    }
}

/// Whether the types of the arguments tell which of two functions a call means.
fn differ(m: &Module<Target>, lang: Lang, a: FuncId, b: FuncId) -> bool {
    let params = |f: FuncId| {
        let body = &m.funcs[f].body;
        body.params().iter().map(|v| body.values[v])
    };
    params(a).count() != params(b).count()
        || params(a)
            .zip(params(b))
            .any(|(a, b)| !is_same(m, lang, a, b))
}

/// Whether two parameters take the same arguments.
/// Whether they give something back does not count, and neither does the order in which the numbers of a matrix lie in memory.
fn is_same(m: &Module<Target>, lang: Lang, a: TypeId, b: TypeId) -> bool {
    let target = |t: TypeId| match m.ty(t) {
        Type::Ptr { to, space } if space != Space::Device => m.ty(to),
        ty => ty,
    };
    match (target(a), target(b)) {
        (
            Type::Array {
                elem: a, len: n, ..
            },
            Type::Array {
                elem: b, len: k, ..
            },
        ) => n == k && is_same(m, lang, a, b),
        (
            Type::Matrix {
                scalar: a,
                rows: r,
                cols: c,
                ..
            },
            Type::Matrix {
                scalar: b,
                rows: s,
                cols: d,
                ..
            },
        ) => (a, r, c) == (b, s, d),
        // Two types of the source can look the same in memory, and then they are one type.
        (Type::Struct(a), Type::Struct(b)) => {
            let place = |s: StructId| {
                m.structs[s]
                    .memory
                    .map(|_| (m.structs[s].name, m.structs[s].declared))
            };
            a == b || place(a).is_some() && place(a) == place(b)
        }
        // Only HLSL has a type for each kind of resource. Where it is not certain that the others tell two of them apart, they count as the same.
        (a, b) if a.is_resource() && b.is_resource() => match (content(a), content(b)) {
            (Some((a, x)), Some((b, y))) => {
                let is_constant = |t: Type| matches!(t, Type::ConstantBuffer { .. });
                (a == b || lang != Lang::Hlsl && is_constant(a) == is_constant(b))
                    && match (x, y) {
                        (Some(x), Some(y)) => is_same(m, lang, x, y),
                        _ => true,
                    }
            }
            _ if lang == Lang::Hlsl => a == b,
            _ => match (a, b) {
                (Type::Texture(a), Type::Texture(b)) => {
                    let kind = |t: Texture| m.ty(t.elem).scalar().map(kind_of);
                    let form = |t: Texture| (t.shape, t.array, t.multisample, t.is_storage());
                    form(a) == form(b) && kind(a) == kind(b)
                }
                (Type::Sampler { .. }, Type::Sampler { .. }) => true,
                (a, b) => a == b,
            },
        },
        (a, b) => a == b,
    }
}

/// What kind of buffer a type is, as if all held the same, and the type of what is in it unless it only has bytes.
fn content(t: Type) -> Option<(Type, Option<TypeId>)> {
    let (nothing, rules) = (TypeId(0), Rules::Target);
    match t {
        Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } => {
            let kind = Type::ConstantBuffer {
                elem: nothing,
                rules,
            };
            Some((kind, Some(elem)))
        }
        Type::StructuredBuffer {
            elem,
            access,
            single,
            ..
        } => {
            let kind = Type::StructuredBuffer {
                elem: nothing,
                access,
                rules,
                single,
            };
            Some((kind, Some(elem)))
        }
        Type::ByteBuffer { .. } => Some((t, None)),
        _ => None,
    }
}

/// Whether numbers are floats, signed or unsigned, which is all that some languages say about those of a texture.
fn kind_of(s: Scalar) -> (bool, bool) {
    (s.is_float(), s.is_signed())
}
