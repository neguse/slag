//! What code outside of the output calls the functions with `export`, and the structs that go in and out of them.
//!
//! The linkers for HLSL, MSL and GLSL find a function by its name and the types of its parameters, and they know a struct by its name.
//! So both keep the names that they have in the source, where the language allows it.

use crate::text::{Namer, is_usable};
use slag_base::{Diag, Diags, List, Map, Names, Span, Text, list, text};
use slag_ir::*;

/// The names, which nothing else in the output may have.
#[derive(Default)]
pub struct Exported {
    pub functions: Map<FuncId, Text>,
    pub structs: Map<StructId, Text>,
    /// Those that could not keep their names.
    pub renamed: List<Renamed>,
}

/// Something that others find only by a name that it does not have in the source.
pub struct Renamed {
    /// Whether it is a struct in the signature of a function, and not the function itself.
    pub is_struct: bool,
    pub at: Span,
    pub own: Text,
    pub new: Text,
}

impl Renamed {
    pub fn warning(&self, lang: Lang) -> Diag {
        let Renamed { own, new, .. } = self;
        let what = match self.is_struct {
            true => text!("the struct '{own}' of an exported function"),
            false => text!("the exported function '{own}'"),
        };
        let what = text!(
            "{what} cannot keep its name in {}, and is called '{new}'",
            lang.name()
        );
        Diag::warning(40100, self.at, what).help(text!(
            "choose another name, or write '{new}' in the code that is linked with it"
        ))
    }
}

impl Exported {
    /// Chooses the names, before anything but the entry points has one.
    pub fn new(m: &Module<Target>, lang: Lang, names: &Names, namer: &mut Namer) -> Exported {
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
                [] => is_usable(lang, &own) && namer.take(&own),
                // The types of the arguments tell which one a call means, where the language looks at them.
                _ => lang != Lang::Wgsl && others.iter().all(|&o| differ(m, o, id)),
            };
            let name = match keeps {
                true => {
                    others.push(id);
                    own
                }
                false => out.rename(false, f.span, own, namer),
            };
            out.functions.insert(id, name);
        }
        for id in exported {
            let body = &m.funcs[id].body;
            let params = body.params().iter().map(|v| body.values[v]);
            for t in params.chain([m.funcs[id].result]) {
                out.add_structs(m, lang, names, namer, t);
            }
        }
        out
    }
    fn rename(&mut self, is_struct: bool, at: Span, own: Text, namer: &mut Namer) -> Text {
        let new = namer.fresh(&own);
        self.renamed.push(Renamed {
            is_struct,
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
        t: TypeId,
    ) {
        let mut open = list![t];
        while let Some(t) = open.pop() {
            match m.ty(t) {
                Type::Ptr { to: t, .. }
                | Type::Array { elem: t, .. }
                | Type::LateArray { elem: t, .. }
                | Type::RuntimeArray { elem: t, .. } => open.push(t),
                Type::Struct(id) if !self.structs.contains_key(&id) => {
                    let s = &m.structs[id];
                    // The program says itself what such a type is called.
                    if s.outside.as_ref().is_some_and(|o| o.name.is_some()) {
                        continue;
                    }
                    let own: Text = names.get(s.name).into();
                    let name = match is_usable(lang, &own) && namer.take(&own) {
                        true => own,
                        false => self.rename(true, s.span, own, namer),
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
            let what = text!("the exported function '{name}' in {}", lang.name());
            let d = Diag::unsupported(f.span, what)
                .here("a struct or an array that it takes or gives has a matrix of 'bool'")
                .help("use a matrix of 'int' there, or pass the matrix by itself");
            diags.push(d);
        }
    }
}

/// Whether the types of the arguments tell which of two functions a call means.
fn differ(m: &Module<Target>, a: FuncId, b: FuncId) -> bool {
    let params = |f: FuncId| {
        let body = &m.funcs[f].body;
        body.params().iter().map(|v| body.values[v])
    };
    params(a).count() != params(b).count()
        || params(a).zip(params(b)).any(|(a, b)| !is_same(m, a, b))
}

/// Whether two parameters take the same arguments.
/// Whether they give something back does not count, and neither does the order in which the numbers of a matrix lie in memory.
fn is_same(m: &Module<Target>, a: TypeId, b: TypeId) -> bool {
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
        ) => n == k && is_same(m, a, b),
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
        (a, b) => a == b,
    }
}
