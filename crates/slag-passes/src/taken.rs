//! Resources that exported functions take as parameters.
//!
//! No target has values that are resources, so the code of a program names the declaration that the host binds.
//! What another shader passes in has no declaration.
//! So each of these parameters gets a global that only its function names, and the emitters write it where the parameter stands.

use crate::facts::{Same, Tables, has_resource, split};
use slag_base::{Diag, Diags, List, Map, Names, Set, Span, Table, Text, list, text};
use slag_ir::*;

/// Gives the parameters with resources their globals. A struct with resources becomes one parameter for each of its members.
///
/// Gives `None` when the target has no such parameters.
pub fn take(
    m: &mut Module<Mono>,
    platform: &Platform,
    names: &mut Names,
    diags: &mut Diags,
) -> Option<()> {
    let before = diags.errors();
    let takes = |f: &Func<Mono>| {
        let mut params = f.body.params().iter().map(|v| f.body.values[v]);
        f.inline.is_exported() && params.any(|t| has_resource(&m.types, &m.structs, t))
    };
    let found = m.funcs.iter().filter(|(_, f)| takes(f)).map(|(id, _)| id);
    for f in found.collect::<List<_>>() {
        leave_to_callers(m, f);
        let (mut t, funcs) = split(m);
        let old = &funcs[f];
        let mut taker = Taker {
            t: &mut t,
            platform,
            names,
            diags,
            params: List::new(),
            tys: List::new(),
            globals: List::new(),
        };
        let mut pieces = List::new();
        for (p, v) in old.params.iter().zip(old.body.params().iter()) {
            let name = Text::from(taker.names.get(p.name));
            pieces.push(taker.piece(p, name, old.body.values[v]));
        }
        let mut c = Copier::new(&old.body, Builder::new(&taker.tys));
        c.out.loc = old.span.start;
        for (k, p) in taker.params.iter().enumerate() {
            let v = c.out.param(k);
            c.out.name(v, p.name);
        }
        for (piece, v) in pieces.iter().zip(old.body.params().iter()) {
            let new = taker.value(&mut c.out, piece);
            c.map(v, new);
        }
        c.region_insts(old.body.root, &mut Same);
        let (body, params, globals) = (c.out.finish(), taker.params, taker.globals);
        funcs[f] = Func {
            params,
            body,
            ..old.clone()
        };
        for g in globals {
            m.globals.push(g);
        }
    }
    (diags.errors() == before).then_some(())
}

/// Drops the parameters for these resources, which no code names.
pub fn leave_out(m: &mut Module<Mono>, gone: &Set<GlobalId>) {
    for (_, f) in m.funcs.iter_mut() {
        drop_params(f, |g| gone.contains(&g));
    }
}

/// Drops the parameters of a function for some resources.
pub fn drop_params(f: &mut Func<Mono>, is_gone: impl Fn(GlobalId) -> bool) {
    let is_gone = |p: &Param| p.holds.is_some_and(&is_gone);
    if f.params.iter().any(is_gone) {
        change_params(f, |p, ty| match is_gone(p) {
            true => List::new(),
            false => list![(p.clone(), ty)],
        });
    }
}

/// Gives a function one more parameter behind each that holds one of these globals, for the global next to it.
pub fn add_params(
    f: &mut Func<Mono>,
    added: &Map<GlobalId, GlobalId>,
    globals: &Table<GlobalId, Global>,
) {
    let more = |p: &Param| p.holds.and_then(|g| added.get(&g).copied());
    if f.params.iter().any(|p| more(p).is_some()) {
        change_params(f, |p, ty| {
            let new = more(p).map(|g| {
                let new = Param {
                    name: globals[g].name,
                    holds: Some(g),
                    ..p.clone()
                };
                (new, globals[g].ty)
            });
            [(p.clone(), ty)].into_iter().chain(new).collect()
        });
    }
}

/// Puts other parameters in the place of each one. The first of them has its value, and one without any had none.
fn change_params(f: &mut Func<Mono>, new: impl Fn(&Param, TypeId) -> List<(Param, TypeId)>) {
    let (mut params, mut tys, mut old) = (List::new(), List::new(), List::new());
    for (p, v) in f.params.iter().zip(f.body.params().iter()) {
        let new = new(p, f.body.values[v]);
        if !new.is_empty() {
            old.push((v, params.len()));
        }
        for (p, ty) in new {
            params.push(p);
            tys.push(ty);
        }
    }
    let mut c = Copier::new(&f.body, Builder::new(&tys));
    for (v, k) in old {
        let new = c.out.param(k);
        c.map(v, new);
    }
    c.region_insts(f.body.root, &mut Same);
    (f.body, f.params) = (c.out.finish(), params);
}

/// Gives the parameters the types that their resources have at the end, because passes change these only where they are declared.
pub fn settle_types(m: &mut Module<Mono>) {
    for (_, f) in m.funcs.iter_mut() {
        for (p, v) in f.params.iter().zip(f.body.params().iter()) {
            if let Some(g) = p.holds {
                f.body.values[v] = m.globals[g].ty;
            }
        }
    }
}

/// Lets the code of the program call a copy, which gets its resources like every other function.
fn leave_to_callers(m: &mut Module<Mono>, f: FuncId) {
    let calls = |i: &Inst| i.op.names_function() && i.data == f.0;
    if !m
        .funcs
        .iter()
        .any(|(_, g)| g.body.insts.iter().any(|(_, i)| calls(i)))
    {
        return;
    }
    let copy = Func {
        inline: Inline::Free,
        ..m.funcs[f].clone()
    };
    let copy = m.funcs.push(copy);
    for (_, g) in m.funcs.iter_mut() {
        for (_, i) in g.body.insts.iter_mut().filter(|(_, i)| calls(i)) {
            i.data = copy.0;
        }
    }
}

/// What a parameter of the source becomes.
enum Piece {
    /// The parameter with this number, which has no resources.
    Plain(usize),
    /// The resource in a global, and its type.
    Held(GlobalId, TypeId),
    /// A struct of these members.
    Whole(TypeId, List<Piece>),
}

struct Taker<'a, 'b> {
    t: &'a mut Tables<'b>,
    platform: &'a Platform,
    names: &'a mut Names,
    diags: &'a mut Diags,
    /// The new parameters and their types.
    params: List<Param>,
    tys: List<TypeId>,
    /// The new globals, which join the others when the function is finished.
    globals: List<Global>,
}

impl Taker<'_, '_> {
    fn piece(&mut self, p: &Param, name: Text, ty: TypeId) -> Piece {
        let is_held = has_resource(self.t.types, self.t.structs, ty);
        if let (true, Type::Struct(s)) = (is_held, self.t.types.get(ty)) {
            let mut parts = List::new();
            for k in 0..self.t.structs[s].fields.len() {
                let f = &self.t.structs[s].fields[k];
                let (own, ty) = (text!("{name}.{}", self.names.get(f.name)), f.ty);
                parts.push(self.piece(p, own, ty));
            }
            return Piece::Whole(ty, parts);
        }
        let holds = is_held.then(|| self.global(p, &name, ty));
        self.params.push(Param {
            name: self.names.add(&name),
            holds,
            ..p.clone()
        });
        self.tys.push(ty);
        match holds {
            Some(g) => Piece::Held(g, ty),
            None => Piece::Plain(self.tys.len() - 1),
        }
    }
    fn global(&mut self, p: &Param, name: &str, ty: TypeId) -> GlobalId {
        let span = Span::at(p.loc, self.names.get(p.name).len());
        if let Some(d) = self.refusal(name, ty, span) {
            self.diags.push(d);
        }
        self.globals.push(Global {
            name: self.names.add(name),
            ty,
            kind: GlobalKind::Param,
            space: Space::Handle,
            span,
            init: None,
            bindings: List::new(),
            io: None,
            entry: None,
            format: Format::UNKNOWN,
            coherent: false,
            memory_words: MemoryWords::default(),
            exchange: None,
            is_kept: false,
            called: None,
            semantic: None,
            made: false,
            note: None,
        });
        GlobalId((self.t.globals.len() + self.globals.len() - 1) as u32)
    }
    /// Why the target has no such parameter.
    fn refusal(&self, name: &str, ty: TypeId, at: Span) -> Option<Diag> {
        let outside = text!("declare '{name}' outside of the function");
        let lang = self.platform.lang;
        if lang == Lang::Dxil {
            let what = "Direct3D takes no resource as a parameter of an exported function";
            let help =
                text!("{outside}, or write HLSL and link the libraries with the profile 'lib_6_x'");
            return Some(Diag::error(55204, at, what).help(help));
        }
        let one = match self.t.types.get(ty) {
            Type::Array { .. } if lang == Lang::Wgsl => {
                let what = "array of resource types not supported in WGSL";
                return Some(Diag::error(56105, at, what).help("pass each of them by itself"));
            }
            Type::Array { elem, .. } if self.t.types.get(elem).is_resource() => elem,
            Type::RuntimeArray { .. } => {
                let what = text!("'{name}' has no length, and functions take only arrays with one");
                let help = text!("write a length between the brackets, or {outside}");
                return Some(Diag::error(55204, at, what).help(help));
            }
            Type::Array { .. } | Type::LateArray { .. } => {
                let what = "such an array of resources as a parameter of an exported function";
                return Some(Diag::unsupported(at, what, outside));
            }
            _ => ty,
        };
        let is_buffer = match self.t.types.get(one) {
            Type::StructuredBuffer { .. } | Type::ByteBuffer { .. } => true,
            Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } => {
                self.has_data(elem)
            }
            _ => false,
        };
        if lang == Lang::Glsl && is_buffer {
            let what = text!("'{name}' is a buffer, and functions in GLSL take no buffers");
            return Some(Diag::error(55200, at, what).help(outside));
        }
        None
    }
    /// Whether anything in a type is no resource.
    fn has_data(&self, ty: TypeId) -> bool {
        match self.t.types.get(ty) {
            Type::Struct(s) => self.t.structs[s].fields.iter().any(|f| self.has_data(f.ty)),
            Type::Array { elem, .. }
            | Type::LateArray { elem, .. }
            | Type::RuntimeArray { elem, .. } => self.has_data(elem),
            t => !t.is_resource(),
        }
    }
    fn value(&mut self, out: &mut Builder<Mono>, piece: &Piece) -> Val {
        match piece {
            Piece::Plain(k) => out.param(*k),
            Piece::Held(g, ty) => {
                let from = Val::constant(self.t.consts.add(Const::Global(*g)));
                out.val(Op::Load, 0, &[from], *ty)
            }
            Piece::Whole(ty, parts) => {
                let parts: List<Val> = parts.iter().map(|p| self.value(out, p)).collect();
                out.val(Op::Make, 0, &parts, *ty)
            }
        }
    }
}
