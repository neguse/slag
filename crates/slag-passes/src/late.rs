//! Arrays whose length follows from specialization constants: which targets have them, and in which places.
//!
//! Every pass after this can rely on finding them only in variables, in values, as arrays of bindings and at the end of a buffer's struct.

use slag_base::{Code, Diag, Diags, List, Name, Names, Set, Span, Text, text};
use slag_ir::*;

/// The target has no array whose length the host decides, or has it only in another place.
const FIXED: Code = Code::own(506);

/// A type of the kind in question, as an argument for [`contains`].
fn is_late(t: Type) -> bool {
    matches!(t, Type::LateArray { .. })
}

/// Where a type like that stands, and what it belongs to.
struct Use {
    span: Span,
    what: Text,
}

struct Search<'a> {
    m: &'a Module<Mono>,
    names: &'a Names,
    /// Whether a groupshared variable may be such an array itself.
    has_shared: bool,
}

impl Search<'_> {
    fn holds(&self, t: TypeId) -> bool {
        contains(&self.m.types, &self.m.structs, t, is_late)
    }
    /// The same for what an address leads to, which can be such an array when it is in groupshared memory.
    fn is_wrong(&self, t: TypeId) -> bool {
        match self.m.ty(t) {
            Type::Ptr { to, space } => match self.m.ty(to) {
                Type::LateArray { elem, .. } if self.has_shared && space == Space::Shared => {
                    self.holds(elem)
                }
                _ => self.holds(to),
            },
            _ => self.holds(t),
        }
    }
    fn first(&self) -> Option<Use> {
        let mut seen: Set<TypeId> = Set::new();
        for (_, g) in self.m.globals.iter() {
            let is_wrong = match self.m.ty(g.ty) {
                Type::LateArray { elem, .. } if self.has_shared && g.space == Space::Shared => {
                    self.holds(elem)
                }
                t => self.holds(g.ty) || content(t).is_some_and(|t| self.holds(t)),
            };
            if is_wrong {
                let name = self.names.get(g.name);
                return Some(Use {
                    span: g.span,
                    what: text!("'{name}'"),
                });
            }
        }
        for (_, f) in self.m.funcs.iter() {
            let b = &f.body;
            for i in b.walk() {
                let i = &b.insts[i];
                for t in i.results.iter().map(|v| b.values[v]) {
                    if !seen.insert(t) || !self.is_wrong(t) {
                        continue;
                    }
                    let name = match i.op {
                        Op::Var => self.names.get(Name(i.data)),
                        _ => "",
                    };
                    return Some(Use {
                        span: Span::at(i.loc, 1),
                        what: match name {
                            "" => "a value here".into(),
                            _ => text!("'{name}'"),
                        },
                    });
                }
            }
        }
        // Most of them come from a value in the code that calls the function, which is a better place.
        for (_, f) in self.m.funcs.iter() {
            let values = f.body.params().iter().map(|v| f.body.values[v]);
            if values.chain([f.result]).any(|t| self.is_wrong(t)) {
                return Some(Use {
                    span: f.span,
                    what: text!("a parameter or the result of '{}'", self.names.get(f.name)),
                });
            }
        }
        None
    }
}

/// What a buffer holds.
fn content(t: Type) -> Option<TypeId> {
    match t {
        Type::ConstantBuffer { elem, .. }
        | Type::ParameterBlock { elem, .. }
        | Type::StructuredBuffer { elem, .. } => Some(elem),
        _ => None,
    }
}

const ONE_FOR_EACH: &str = "write the length as a number or a 'static const', and compile the shader once for each length that is needed";

/// Reports such arrays where the target cannot have them. Gives `None` when there is one.
pub fn check(
    m: &Module<Mono>,
    platform: &Platform,
    names: &Names,
    diags: &mut Diags,
) -> Option<()> {
    if !m.types.iter().any(|(_, t)| is_late(t)) {
        return Some(());
    }
    let lang = platform.lang;
    if matches!(lang, Lang::Spirv | Lang::Glsl | Lang::Interp) {
        return check_places(m, names, diags);
    }
    let has_shared = lang == Lang::Wgsl;
    let search = Search {
        m,
        names,
        has_shared,
    };
    let Some(found) = search.first() else {
        return Some(());
    };
    let what = found.what;
    let (what, help) = match has_shared {
        true => (
            text!(
                "{what} is or has an array whose length the host sets, which WGSL allows only for a groupshared variable that is nothing but the array"
            ),
            "write the length as a number or a 'static const', or move the array to a variable of its own that is 'groupshared'",
        ),
        false => (
            text!(
                "{what} is or has an array whose length the host sets, but {} has no such arrays",
                lang.title()
            ),
            ONE_FOR_EACH,
        ),
    };
    diags.push(Diag::new(slag_base::Severity::Error, FIXED, found.span, what).help(help));
    None
}

/// Reports such arrays where something else is behind them, whose place would depend on their length.
fn check_places(m: &Module<Mono>, names: &Names, diags: &mut Diags) -> Option<()> {
    let holds = |t: TypeId| contains(&m.types, &m.structs, t, is_late);
    let is_pointer = |t: Type| match t {
        Type::Ptr { to, space } => space.is_device() && holds(to),
        _ => false,
    };
    let leads_there = |t: TypeId| contains(&m.types, &m.structs, t, is_pointer);
    const POINTER: &str = "a pointer to memory with an array whose length the host sets";
    let between = |name: Name| {
        let name = names.get(name);
        text!("an array whose length the host sets among what '{name}' exchanges with other stages")
    };
    let mut wrong: List<(Span, Text)> = List::new();
    for (_, g) in m.globals.iter() {
        let mut t = m.ty(g.ty);
        while let Type::Array { elem, .. }
        | Type::LateArray { elem, .. }
        | Type::RuntimeArray { elem, .. } = t
        {
            t = m.ty(elem);
        }
        if leads_there(content(t).unwrap_or(g.ty)) {
            wrong.push((g.span, POINTER.into()));
        } else if let Type::StructuredBuffer { elem, single, .. } = t
            && !single
            && holds(elem)
        {
            let name = names.get(g.name);
            let what = text!("elements of '{name}' that have an array whose length the host sets");
            wrong.push((g.span, what));
        } else if g.exchange.is_some() && holds(g.ty) {
            wrong.push((g.span, between(g.name)));
        }
    }
    for (_, f) in m.funcs.iter() {
        let made = |i: &InstId| {
            f.body.insts[*i]
                .results
                .iter()
                .any(|v| leads_there(f.body.values[v]))
        };
        if let Some(&i) = f.body.walk().iter().find(|i| made(i)) {
            wrong.push((Span::at(f.body.insts[i].loc, 1), POINTER.into()));
        } else if f
            .body
            .params()
            .iter()
            .any(|v| leads_there(f.body.values[v]))
        {
            wrong.push((f.span, POINTER.into()));
        }
    }
    let exchanged = |mut t: TypeId| {
        if let Type::Ptr { to, .. } = m.ty(t) {
            t = to;
        }
        if let Type::Outlet { of, .. } = m.ty(t) {
            t = of;
        }
        holds(t)
    };
    for (_, e) in m.entries.iter() {
        // What runs once for a patch gives the next stage values of its own.
        let patch = e.setup.patch.map(|f| (f, m.funcs[f].name));
        for (f, name) in [Some((e.func, e.name)), patch].into_iter().flatten() {
            let f = &m.funcs[f];
            let mut params = f.body.params().iter().map(|v| f.body.values[v]);
            if params.any(exchanged) || exchanged(f.result) {
                wrong.push((f.span, between(name)));
            }
        }
    }
    for (span, what) in &wrong {
        diags.push(Diag::unsupported(*span, what.clone(), ONE_FOR_EACH));
    }
    wrong.is_empty().then_some(())
}
