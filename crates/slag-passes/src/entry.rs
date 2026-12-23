//! Gives entry points the form of a target.
//!
//! A new function takes the place of the entry point. It collects the values that the stage receives,
//! runs the body of the old function, and hands on what it leaves.
//! The new function has the parameters, the result and the globals of the target, and each of their types is one that the target gives.

use crate::calls::expand;
use crate::facts::{Facts, Shape, Tables, split};
use crate::reduce;
use crate::systems::{Source, has_system, source_of, system_type};
use slag_base::{Code, Diag, Diags, List, Map, Name, Names, Severity, Span, Table, Text, text};
use slag_ir::*;

/// More values than any device passes between stages.
/// Structs that contain the same struct twice double the number at each level, so a short program can have too many.
const MAX_VALUES: usize = 1 << 12;

/// The semantic of values that have only a location, with the location as its index.
/// Upstream uses the same name for Metal, so stages from both compilers fit together.
const NAMELESS: &str = "_SLANG_ATTR";

const NO_POSITION: Code = Code::own(500);

/// Where values between stages go, as layout decided it.
pub trait Locations {
    /// The location of the value that is reached through these fields, elements and rows, from a parameter or from the result.
    fn location(&self, entry: EntryId, param: Option<u32>, path: &[u32]) -> Option<u32>;
}

/// The locations that the module already names. Values without one count up from the last.
pub struct Given;

impl Locations for Given {
    fn location(&self, _: EntryId, _: Option<u32>, _: &[u32]) -> Option<u32> {
        None
    }
}

/// Replaces the entry points of a module, and all uses of `system_value`.
///
/// Gives `None` when the target cannot pass some value. The diagnostics then say which.
pub fn legalize_entries(
    m: &mut Module<Mono>,
    platform: &Platform,
    names: &mut Names,
    diags: &mut Diags,
    locations: &dyn Locations,
) -> Option<()> {
    let before = diags.errors();
    let asked = asked_systems(m);
    let sizes: List<[Count; 3]> = m
        .entries
        .iter()
        .filter(|(_, e)| asked[e.func].contains(&System::GroupSize))
        .map(|(_, e)| e.threads)
        .collect();
    let size = sizes
        .first()
        .copied()
        .filter(|s| sizes.iter().all(|t| t == s));
    let mut c = Context {
        m,
        platform,
        names,
        diags,
        locations,
        shared: Map::new(),
        size,
        before,
    };
    c.replace_system_values(&asked);
    let entries: List<EntryId> = c.m.entries.ids().collect();
    for e in entries {
        c.entry(e, &asked);
    }
    (diags.errors() == before).then_some(())
}

/// The system values that each function asks for, itself or through the functions that it calls.
fn asked_systems(m: &Module<Mono>) -> Table<FuncId, List<System>> {
    let mut out: Table<FuncId, List<System>> = Table::new();
    out.resize(m.funcs.len(), List::new());
    let mut callers: Table<FuncId, List<FuncId>> = Table::new();
    callers.resize(m.funcs.len(), List::new());
    let mut open: List<(FuncId, System)> = List::new();
    for (id, f) in m.funcs.iter() {
        for &i in f.body.order.as_slice() {
            let i = &f.body.insts[i];
            match i.op {
                Op::SystemValue => {
                    let s = System::ALL.get(i.data as usize);
                    open.extend(s.map(|s| (id, *s)));
                }
                Op::Call => callers[FuncId(i.data)].push(id),
                _ => {}
            }
        }
    }
    // Each function hands what it asks for to its callers once.
    let mut next = 0;
    while let Some(&(f, s)) = open.get(next) {
        next += 1;
        if !out[f].contains(&s) {
            out[f].push(s);
            open.extend(callers[f].iter().map(|c| (*c, s)));
        }
    }
    out
}

/// How a value of the source is made of values that the target passes.
enum Tree {
    Leaf(Leaf),
    /// A struct, array or matrix with its parts.
    Parts(TypeId, List<Tree>),
}

/// What the target passes in one piece.
struct Leaf {
    /// The type in the source.
    ty: TypeId,
    name: Text,
    io: Io,
}

impl Tree {
    fn leaves<'a>(&'a self, out: &mut List<&'a Leaf>) {
        match self {
            Tree::Leaf(l) => out.push(l),
            Tree::Parts(_, parts) => parts.iter().for_each(|p| p.leaves(out)),
        }
    }
}

/// A value on the way in or out of an entry point.
struct Slot {
    /// The type for the target.
    ty: TypeId,
    name: Text,
    io: Io,
    /// Values with the same number share a struct. Without one, the value is a parameter or result of its own.
    group: Option<usize>,
    at: At,
}

#[derive(Clone, Copy)]
enum At {
    /// Not decided yet.
    Open,
    Global(GlobalId),
    Param(usize),
    Field(usize, u32),
}

/// The entry point under construction.
struct Shell {
    id: EntryId,
    stage: Stage,
    span: Span,
    name: Text,
    /// The next free location of inputs and outputs.
    next: [u32; 2],
    inputs: List<Slot>,
    outputs: List<Slot>,
    /// The inputs that are values of the hardware, by [`key`]. None of them can be asked for twice.
    systems: Map<(System, bool), usize>,
    values: usize,
}

struct Context<'a> {
    m: &'a mut Module<Mono>,
    platform: &'a Platform,
    names: &'a mut Names,
    diags: &'a mut Diags,
    locations: &'a dyn Locations,
    /// The globals that hold a value of the hardware for all functions.
    shared: Map<System, GlobalId>,
    /// The threads in a group, if they are the same for all entry points that ask.
    size: Option<[Count; 3]>,
    /// The errors that were there before this pass.
    before: usize,
}

impl Context<'_> {
    fn is_global(&self) -> bool {
        self.platform.lang.has_global_varyings()
    }
    fn global(&mut self, name: &str, ty: TypeId, kind: GlobalKind, io: Option<Io>) -> GlobalId {
        let name = self.names.add(name);
        self.m.globals.push(Global {
            name,
            ty,
            kind,
            space: match kind {
                GlobalKind::Input => Space::Input,
                GlobalKind::Output => Space::Output,
                _ => Space::Private,
            },
            init: None,
            bindings: List::new(),
            io,
            entry: None,
            span: Span::NONE,
            note: None,
        })
    }

    /// Makes `system_value` read a global.
    ///
    /// Where the hardware gives its values to the entry point, that fills a `static` variable first.
    fn replace_system_values(&mut self, asked: &Table<FuncId, List<System>>) {
        for f in asked.ids() {
            for &s in &asked[f] {
                self.share(s);
            }
        }
        for f in asked.ids() {
            if asked[f].is_empty() {
                continue;
            }
            let read = |x: System| self.shared[&x];
            let (mut t, funcs) = split(self.m);
            let new = Copier::run(
                &funcs[f].body,
                &mut ReadSystems {
                    t: &mut t,
                    platform: self.platform,
                    read: &read,
                    size: self.size,
                },
            );
            funcs[f].body = new;
        }
    }
    /// Makes the globals from which functions compute a system value.
    fn share(&mut self, s: System) {
        if s == System::GroupSize && self.size.is_none() && !self.shared.contains_key(&s) {
            // Entry points can have groups of different sizes and use the same functions.
            let ty = self.m.types.add(Type::Vector(Scalar::U32, 3));
            let g = self.global(s.name(), ty, GlobalKind::Static, None);
            self.shared.insert(s, g);
        }
        for s in hardware(self.platform, s) {
            if self.shared.contains_key(&s) {
                continue;
            }
            let ty = system_type(self.platform, s, Type::Scalar(Scalar::U32));
            let ty = self.m.types.add(ty);
            let io = system_io(self.names, s);
            let g = match self.is_global() {
                true => self.global(s.name(), ty, GlobalKind::Input, Some(io)),
                false => self.global(s.name(), ty, GlobalKind::Static, None),
            };
            self.shared.insert(s, g);
        }
    }

    fn entry(&mut self, id: EntryId, asked: &Table<FuncId, List<System>>) {
        let e = self.m.entries[id].clone();
        let f = &self.m.funcs[e.func];
        let span = f.span;
        if !matches!(e.stage, Stage::Vertex | Stage::Fragment | Stage::Compute) {
            let (stage, lang) = (e.stage.name(), self.platform.lang.name());
            let what = format_args!("a {stage} shader for {lang}");
            self.diags.push(Diag::unsupported(span, what));
            return;
        }
        let mut s = Shell {
            id,
            stage: e.stage,
            span,
            name: self.names.get(e.name).into(),
            next: [0; 2],
            inputs: List::new(),
            outputs: List::new(),
            systems: Map::new(),
            values: 0,
        };
        let params: List<Param> = f.params.clone();
        let (result, result_io) = (f.result, f.result_io);
        let tys: List<TypeId> = f
            .body
            .params()
            .iter()
            .zip(&params)
            .map(|(v, p)| match self.m.types.get(f.body.values[v]) {
                Type::Ptr { to, .. } if p.mode != Mode::In => to,
                _ => f.body.values[v],
            })
            .collect();
        // What comes in.
        let mut inputs: List<Option<Tree>> = List::new();
        for (k, p) in params.iter().enumerate() {
            inputs.push((p.mode != Mode::Out).then(|| {
                let name: Text = self.names.get(p.name).into();
                self.tree(&mut s, false, Some(k as u32), name, tys[k], p.io)
            }));
        }
        for (k, tree) in inputs.iter().enumerate() {
            let is_struct = matches!(self.m.types.get(tys[k]), Type::Struct(_));
            let mut leaves = List::new();
            if let Some(tree) = tree {
                tree.leaves(&mut leaves);
            }
            for l in leaves {
                self.add_input(&mut s, l, is_struct.then_some(k));
            }
        }
        for &x in &asked[e.func] {
            for x in hardware(self.platform, x) {
                self.add_system(&mut s, x, None, None);
            }
        }
        // What goes out.
        let mut outputs: List<(Option<usize>, Tree)> = List::new();
        for (k, p) in params.iter().enumerate() {
            if matches!(p.mode, Mode::Out | Mode::InOut) {
                let name: Text = self.names.get(p.name).into();
                let tree = self.tree(&mut s, true, Some(k as u32), name, tys[k], p.io);
                outputs.push((Some(k), tree));
            }
        }
        if !matches!(self.m.types.get(result), Type::Void) {
            let name = text!("entryPointParam_{}", s.name);
            let io = self.meaning_of_result(s.stage, result, result_io);
            let tree = self.tree(&mut s, true, None, name, result, io);
            outputs.push((None, tree));
        }
        for (_, tree) in &outputs {
            let mut leaves = List::new();
            tree.leaves(&mut leaves);
            for l in leaves {
                self.add_output(&mut s, l);
            }
        }
        self.check_position(&s);
        if self.diags.errors() > self.before {
            return;
        }
        let name = |c: &Self, k: usize| match c.m.types.get(tys[k]) {
            Type::Struct(d) => Some(c.m.structs[d].name),
            _ => None,
        };
        let (new_params, new_tys) = self.place_inputs(&mut s, &|c, k| name(c, k), &params);
        let struct_name = match self.m.types.get(result) {
            Type::Struct(d) => Some(self.m.structs[d].name),
            _ => None,
        };
        let (new_result, new_io) = self.place_outputs(&mut s, struct_name);

        let shared = &self.shared;
        let statics: List<(System, GlobalId)> = match self.is_global() {
            true => List::new(),
            false => {
                let used = |x: &System| {
                    asked[e.func]
                        .iter()
                        .any(|a| hardware(self.platform, *a).contains(x))
                };
                let all = shared.iter().filter(|(x, _)| used(x));
                all.map(|(x, g)| (*x, *g)).collect()
            }
        };
        let platform = self.platform;
        let (mut t, funcs) = split(self.m);
        let mut b = Inner {
            t: &mut t,
            platform,
            s: &s,
            out: Builder::new(&new_tys),
        };
        b.out.loc = span.start;
        for (k, p) in new_params.iter().enumerate() {
            let v = b.out.param(k);
            b.out.name(v, p.name);
        }
        if let Some(&g) = shared.get(&System::GroupSize)
            && asked[e.func].contains(&System::GroupSize)
        {
            let size = group_size(b.t, &mut b.out, e.threads);
            let to = Val::constant(b.t.consts.add(Const::Global(g)));
            b.out.emit(Op::Store, 0, &[to, size], &[]);
        }
        for (x, g) in statics {
            let v = b.input(s.systems[&(x, false)]);
            let to = Val::constant(b.t.consts.add(Const::Global(g)));
            b.out.emit(Op::Store, 0, &[to, v], &[]);
        }
        let mut args = List::new();
        for (k, p) in params.iter().enumerate() {
            let value = inputs[k].as_ref().map(|tree| b.join(tree));
            if p.mode == Mode::In {
                args.push(value.expect("only an `out` parameter receives nothing"));
                continue;
            }
            let ptr = Facts::<Mono>::local(b.t, tys[k]);
            let var = b.out.val(Op::Var, p.name.0, &[], ptr);
            b.out.name(var, p.name);
            if let Some(v) = value {
                b.out.emit(Op::Store, 0, &[var, v], &[]);
            }
            args.push(var);
        }
        let value = expand(b.t, &funcs[e.func], &mut b.out, &args, span.start);
        let mut given: List<(Io, Val)> = List::new();
        for (k, tree) in &outputs {
            let v = match k {
                Some(k) => b.out.val(Op::Load, 0, &[args[*k]], tys[*k]),
                // A function that never returns gives nothing to the next stage.
                None => value.unwrap_or_else(|| Facts::<Mono>::undef(b.t, result)),
            };
            b.take(tree, v, &mut given);
        }
        b.leave(&given, new_result);
        let body = b.out.finish();
        self.m.entries[id].func = self.m.funcs.push(Func {
            name: e.name,
            params: new_params,
            result: new_result,
            result_io: new_io,
            body,
            inline: Inline::Free,
            span,
        });
    }

    /// Takes a type apart into what the target can pass.
    fn tree(
        &mut self,
        s: &mut Shell,
        output: bool,
        param: Option<u32>,
        name: Text,
        ty: TypeId,
        io: Option<Io>,
    ) -> Tree {
        let mut walk = Walk {
            output,
            param,
            inherited: None,
            path: List::new(),
        };
        self.walk(s, &mut walk, name, ty, io)
    }
    fn walk(
        &mut self,
        s: &mut Shell,
        w: &mut Walk,
        name: Text,
        ty: TypeId,
        io: Option<Io>,
    ) -> Tree {
        let hlsl = self.platform.lang.is_d3d();
        let system = w.inherited.or(io).and_then(|io| io.system);
        let whole = matches!(system, Some(System::ClipDistance | System::CullDistance));
        let parts: List<(Text, TypeId, Option<Io>)> = match self.m.types.get(ty) {
            Type::Struct(d) => {
                let fields = self.m.structs[d].fields.clone();
                let part = |f: Field| (text!("{name}.{}", self.names.get(f.name)), f.ty, f.io);
                fields.into_iter().map(part).collect()
            }
            Type::Array { elem, len, .. }
                if !whole && !self.is_whole_array(elem, system.is_some()) =>
            {
                let part = |k| (text!("{name}.{k}"), elem, None);
                // The number of values is limited below, so more parts than that need not be listed.
                (0..len.min(MAX_VALUES as u32 + 1)).map(part).collect()
            }
            Type::Matrix {
                scalar, rows, cols, ..
            } if !hlsl => {
                let row = self.m.types.vector(scalar, cols as u32);
                let part = |k| (text!("{name}.{k}"), row, None);
                (0..rows as u32).map(part).collect()
            }
            _ => return Tree::Leaf(self.leaf(s, w, name, ty, io)),
        };
        if parts.is_empty() {
            // It passes nothing, but arrays of it have to end, too.
            self.count(s, 1);
        }
        // The outermost semantic counts, and its index goes up with every value.
        let outermost = w.inherited.is_none();
        if outermost {
            w.inherited = io;
        }
        let mut trees = List::new();
        for (k, (name, ty, io)) in parts.into_iter().enumerate() {
            if s.values > MAX_VALUES {
                break;
            }
            w.path.push(k as u32);
            trees.push(self.walk(s, w, name, ty, io));
            w.path.pop();
        }
        if outermost {
            w.inherited = None;
        }
        Tree::Parts(ty, trees)
    }
    /// Whether an array of such elements is passed in one piece.
    fn is_whole_array(&self, elem: TypeId, system: bool) -> bool {
        match self.m.types.get(elem) {
            Type::Scalar(s) | Type::Vector(s, _) => {
                self.platform.lang.is_d3d() || self.is_global() && !system && s != Scalar::Bool
            }
            Type::Matrix { .. } => self.platform.lang.is_d3d(),
            _ => false,
        }
    }
    fn leaf(
        &mut self,
        s: &mut Shell,
        w: &mut Walk,
        name: Text,
        ty: TypeId,
        io: Option<Io>,
    ) -> Leaf {
        let mut io = w.inherited.or(io).unwrap_or_default();
        self.count(
            s,
            match io.system {
                Some(System::ClipDistance | System::CullDistance) => distances(&self.m.types, ty),
                _ => 1,
            },
        );
        if let Some(next) = &mut w.inherited {
            next.index += 1;
            next.location = next.location.map(|l| l.saturating_add(1));
        }
        let next = &mut s.next[w.output as usize];
        if io.system == Some(System::Target) {
            io.location = Some(io.location.unwrap_or(io.index));
        } else if io.system.is_none() {
            let decided = self.locations.location(s.id, w.param, &w.path);
            let at = decided.or(io.location).unwrap_or(*next);
            io.location = Some(at);
            if self.names.get(io.semantic).is_empty() && self.pairs_by_name() {
                io.semantic = self.names.add(NAMELESS);
                io.index = at;
            }
            let size = match self.m.types.get(ty) {
                Type::Array { len, .. } => len,
                Type::Matrix { rows, .. } => rows as u32,
                _ => 1,
            };
            *next = (*next).max(at.saturating_add(size));
            // The hardware interpolates floats only.
            let ends = matches!(
                (s.stage, w.output),
                (Stage::Vertex, false) | (Stage::Fragment, true)
            );
            let number = self.number_of(ty);
            if number.is_none() {
                let what = "a pointer that is passed from one stage to the next";
                self.diags.push(Diag::unsupported(s.span, what));
            }
            io.interp.flat |= !ends && number.is_some_and(|n| !n.is_float() || n == Scalar::F64);
        }
        Leaf { ty, name, io }
    }
    /// Whether the target finds the value of the stage before by its name, and not by its location.
    fn pairs_by_name(&self) -> bool {
        self.platform.lang == Lang::Metal || self.platform.lang.is_d3d()
    }
    /// Counts values, and reports it once when they are too many.
    fn count(&mut self, s: &mut Shell, n: u32) {
        let before = s.values;
        s.values = before.saturating_add(n as usize);
        if before <= MAX_VALUES && s.values > MAX_VALUES {
            let what = format_args!("more than {MAX_VALUES} values between stages");
            self.diags.push(Diag::unsupported(s.span, what));
        }
    }
    fn number_of(&self, mut ty: TypeId) -> Option<Scalar> {
        loop {
            match self.m.types.get(ty) {
                Type::Array { elem, .. } => ty = elem,
                t => return t.scalar(),
            }
        }
    }

    fn add_input(&mut self, s: &mut Shell, l: &Leaf, param: Option<usize>) {
        let hlsl = self.platform.lang.is_d3d();
        if let Some(x) = l.io.system {
            let declared = self.m.types.get(l.ty);
            let group = param.filter(|_| hlsl);
            let all = hardware(self.platform, x);
            for &h in &all {
                let named = (all.len() == 1).then_some((l, declared));
                self.add_system(s, h, named, group);
            }
            let have = system_type(self.platform, x, declared);
            self.check_type(s, x, have, declared, false);
            return;
        }
        s.inputs.push(Slot {
            ty: self.passed(l.ty),
            name: l.name.clone(),
            io: l.io,
            group: match (self.is_global(), hlsl) {
                (true, _) => None,
                (false, true) => param,
                // Metal has one struct for everything that comes from the stage before.
                (false, false) => Some(0),
            },
            at: At::Open,
        });
    }
    /// Asks the hardware for a value, unless that has been done.
    fn add_system(
        &mut self,
        s: &mut Shell,
        x: System,
        declared: Option<(&Leaf, Type)>,
        group: Option<usize>,
    ) {
        let key = declared.map_or((x, false), |d| key(x, &d.0.io));
        if s.systems.contains_key(&key) {
            return;
        }
        if !has_system(self.platform, x, s.stage, false) {
            self.no_system(s, x, false);
            return;
        }
        let own = declared.map_or(Type::Scalar(Scalar::U32), |d| d.1);
        let ty = system_type(self.platform, x, own);
        let mut io = declared.map_or_else(|| system_io(self.names, x), |d| d.0.io);
        io.system = Some(x);
        s.systems.insert(key, s.inputs.len());
        s.inputs.push(Slot {
            ty: self.m.types.add(ty),
            name: declared.map_or_else(|| x.name().into(), |d| d.0.name.clone()),
            io,
            group,
            at: At::Open,
        });
    }
    fn no_system(&mut self, s: &Shell, x: System, output: bool) {
        let (name, lang) = (x.name(), self.platform.lang.name());
        let stage = s.stage.name();
        let way = if output { "an output" } else { "an input" };
        self.diags.push(
            Diag::error(
                55202,
                s.span,
                text!("`{name}` is not supported as {way} of a {stage} shader for {lang}"),
            )
            .here("this entry point uses it")
            .help("remove it, or select it with `__target_switch` for the targets that have it"),
        );
    }
    /// The type in which the target passes a value of the program.
    fn passed(&mut self, ty: TypeId) -> TypeId {
        match self.m.types.get(ty) {
            Type::Scalar(Scalar::Bool) | Type::Vector(Scalar::Bool, _)
                if !self.platform.lang.is_d3d() =>
            {
                self.m.types.with_scalar(ty, Scalar::U32)
            }
            _ => ty,
        }
    }
    fn check_type(&mut self, s: &Shell, x: System, have: Type, declared: Type, output: bool) {
        if converts(have, declared, output) {
            return;
        }
        let name = x.name();
        let is = type_name(have);
        self.diags.push(
            Diag::error(
                55203,
                s.span,
                text!("`{name}` has the type `{is}`, and the type in the program does not fit"),
            )
            .here("this entry point declares it with another type")
            .help(text!("declare it as `{is}`")),
        );
    }
    fn add_output(&mut self, s: &mut Shell, l: &Leaf) {
        let mut ty = self.passed(l.ty);
        if let Some(x) = l.io.system {
            if !has_system(self.platform, x, s.stage, true) {
                self.no_system(s, x, true);
                return;
            }
            let declared = self.m.types.get(l.ty);
            let have = system_type(self.platform, x, declared);
            self.check_type(s, x, have, declared, true);
            ty = self.m.types.add(have);
            if x == System::ClipDistance && self.merges_distances() {
                self.add_distances(s, l);
                return;
            }
        }
        s.outputs.push(Slot {
            ty,
            name: l.name.clone(),
            io: l.io,
            group: None,
            at: At::Open,
        });
    }
    /// What the result of an entry point is, also when the program does not say it.
    ///
    /// Four numbers from a vertex shader can only be a position where no later stage could give one. Upstream sees it like this, too.
    fn meaning_of_result(&mut self, stage: Stage, ty: TypeId, io: Option<Io>) -> Option<Io> {
        let is_said = io.is_some_and(|io| {
            io.system.is_some() || io.location.is_some() || !self.names.get(io.semantic).is_empty()
        });
        let is_last = matches!(self.platform.lang, Lang::Metal | Lang::Wgsl);
        let is_position = self.m.types.get(ty) == Type::Vector(Scalar::F32, 4);
        if stage != Stage::Vertex || is_said || !is_last || !is_position {
            return io;
        }
        Some(system_io(self.names, System::Position))
    }
    /// Reports a vertex shader that gives no position to a target that cannot do without.
    ///
    /// Elsewhere a stage after it can give the position, but these targets have none that could.
    fn check_position(&mut self, s: &Shell) {
        let must = match self.platform.lang {
            Lang::Wgsl => true,
            // Without any output nothing is drawn, and that is allowed.
            Lang::Metal => !s.outputs.is_empty(),
            _ => false,
        };
        let is_there = s
            .outputs
            .iter()
            .any(|o| o.io.system == Some(System::Position));
        if s.stage != Stage::Vertex || !must || is_there {
            return;
        }
        let d = Diag::new(
            Severity::Error,
            NO_POSITION,
            s.span,
            text!(
                "a vertex shader for {} has to give a position",
                self.platform.lang.name()
            ),
        )
        .here("this entry point gives none")
        .help("add an output with the semantic `SV_Position`");
        self.diags.push(d);
    }
    fn merges_distances(&self) -> bool {
        matches!(self.platform.lang, Lang::Metal | Lang::Wgsl)
    }
    /// Makes room for more distances in the one array that holds them all.
    fn add_distances(&mut self, s: &mut Shell, l: &Leaf) {
        let more = distances(&self.m.types, l.ty);
        let float = self.m.types.scalar(Scalar::F32);
        let have = s
            .outputs
            .iter_mut()
            .find(|o| o.io.system == Some(System::ClipDistance));
        match have {
            Some(o) => {
                if let Type::Array { len, .. } = self.m.types.get(o.ty) {
                    o.ty = self.m.types.array(float, len.saturating_add(more));
                }
            }
            None => {
                let ty = self.m.types.array(float, more);
                s.outputs.push(Slot {
                    ty,
                    name: l.name.clone(),
                    io: Io { index: 0, ..l.io },
                    group: None,
                    at: At::Open,
                });
            }
        }
    }

    /// Decides whether each input is a global, a parameter or a field, and gives the parameters.
    fn place_inputs(
        &mut self,
        s: &mut Shell,
        struct_name: &dyn Fn(&Self, usize) -> Option<Name>,
        params: &[Param],
    ) -> (List<Param>, List<TypeId>) {
        let (mut out, mut tys) = (List::new(), List::new());
        if self.is_global() {
            for k in 0..s.inputs.len() {
                let i = &s.inputs[k];
                let (name, ty, io) = (i.name.clone(), i.ty, i.io);
                let shared = io.system.and_then(|x| self.shared.get(&x)).copied();
                let g = match shared {
                    Some(g) => g,
                    None => {
                        let g = self.global(&name, ty, GlobalKind::Input, Some(io));
                        self.m.globals[g].entry = Some(s.id);
                        g
                    }
                };
                s.inputs[k].at = At::Global(g);
            }
            return (out, tys);
        }
        let mut done: Map<usize, usize> = Map::new();
        for k in 0..s.inputs.len() {
            let Some(group) = s.inputs[k].group else {
                let i = &mut s.inputs[k];
                i.at = At::Param(out.len());
                tys.push(i.ty);
                out.push(Param {
                    name: self.names.add(&i.name.replace('.', "_")),
                    mode: Mode::In,
                    io: Some(i.io),
                    note: None,
                });
                continue;
            };
            if done.contains_key(&group) {
                continue;
            }
            let param = out.len();
            done.insert(group, param);
            // On targets with one struct for all, the struct of the source gives its name if it is the only one.
            let mut structs = (0..params.len()).filter(|k| params[*k].mode != Mode::Out);
            let of = match self.platform.lang.is_d3d() {
                true => Some(group),
                false => match (structs.next(), structs.next()) {
                    (Some(k), None) => Some(k),
                    _ => None,
                },
            };
            let name = of.and_then(|k| struct_name(self, k));
            let name = match name {
                Some(n) => n,
                None => self.names.add(&text!("{}_Input", s.name)),
            };
            let members: List<usize> = (0..s.inputs.len())
                .filter(|k| s.inputs[*k].group == Some(group))
                .collect();
            let fields = members
                .iter()
                .map(|k| &s.inputs[*k])
                .map(|i| (i.name.clone(), i.ty, i.io))
                .collect();
            tys.push(self.struct_of(name, fields, s.span));
            for (f, k) in members.iter().enumerate() {
                s.inputs[*k].at = At::Field(param, f as u32);
            }
            let name = of.map_or_else(|| self.names.add("input"), |k| params[k].name);
            out.push(Param {
                name,
                mode: Mode::In,
                io: None,
                note: None,
            });
        }
        (out, tys)
    }
    fn struct_of(&mut self, name: Name, fields: List<(Text, TypeId, Io)>, span: Span) -> TypeId {
        let mut taken: List<Text> = List::new();
        let mut list = List::new();
        for (name, ty, io) in fields {
            // The first part of the name is that of a parameter of the source, unless the rest is a row or an element.
            let short = match name.split_once('.') {
                Some((_, field)) if !field.starts_with(|c: char| c.is_ascii_digit()) => field,
                _ => &name[..],
            };
            let mut plain = Text::new();
            for c in short.chars() {
                plain.push(if c.is_ascii_alphanumeric() { c } else { '_' });
            }
            let mut short = plain.clone();
            let mut n = 1;
            while taken.contains(&short) {
                short = text!("{plain}_{n}");
                n += 1;
            }
            let mut f = Field::new(self.names.add(&short), ty);
            f.io = Some(io);
            list.push(f);
            taken.push(short);
        }
        let s = self.m.structs.push(StructDef {
            name,
            fields: list,
            memory: None,
            span,
            note: None,
        });
        self.m.types.add(Type::Struct(s))
    }
    /// Decides where the outputs go, and gives the result of the new function.
    fn place_outputs(&mut self, s: &mut Shell, name: Option<Name>) -> (TypeId, Option<Io>) {
        let void = self.m.types.add(Type::Void);
        if self.is_global() {
            for k in 0..s.outputs.len() {
                let o = &s.outputs[k];
                let (name, ty, io) = (o.name.clone(), o.ty, o.io);
                let g = self.global(&name, ty, GlobalKind::Output, Some(io));
                self.m.globals[g].entry = Some(s.id);
                s.outputs[k].at = At::Global(g);
            }
            return (void, None);
        }
        match &s.outputs[..] {
            [] => (void, None),
            [one] => (one.ty, Some(one.io)),
            all => {
                let fields = all.iter().map(|o| (o.name.clone(), o.ty, o.io)).collect();
                let name = match name {
                    Some(n) => n,
                    None => self.names.add(&text!("{}_Result", s.name)),
                };
                (self.struct_of(name, fields, s.span), None)
            }
        }
    }
}

/// The place in a type during [`Context::walk`].
struct Walk {
    output: bool,
    param: Option<u32>,
    /// The semantic of something around the present place, for its next value.
    inherited: Option<Io>,
    path: List<u32>,
}

/// Barycentric coordinates are two values of the hardware, of which the declaration names one.
fn key(x: System, io: &Io) -> (System, bool) {
    (x, x == System::Barycentrics && io.interp.no_perspective)
}

fn system_io(names: &mut Names, s: System) -> Io {
    Io {
        semantic: names.add(s.name()),
        system: Some(s),
        ..Io::default()
    }
}

/// The values that have to be asked for to compute this one.
fn hardware(p: &Platform, s: System) -> List<System> {
    match source_of(p, s) {
        Source::Direct => List::from([s]),
        Source::Same(a) => List::from([a]),
        Source::Sum(a, b) | Source::Difference(a, b) => List::from([a, b]),
        Source::Wave(_) | Source::Entry | Source::Never => List::new(),
    }
}

/// The number of floats in a scalar, a vector or an array of them, however deep.
fn distances(types: &Types, mut ty: TypeId) -> u32 {
    let mut n = 1u32;
    while let Type::Array { elem, len, .. } = types.get(ty) {
        n = n.saturating_mul(len);
        ty = elem;
    }
    n.saturating_mul(types.get(ty).width().unwrap_or(1))
}

/// Whether a value that the hardware has as `have` can stand for one of type `declared`.
///
/// A shader may read fewer components than there are, but has to write all.
fn converts(have: Type, declared: Type, output: bool) -> bool {
    match (have.width(), declared.width()) {
        (Some(h), Some(d)) => d == h || !output && d < h,
        _ => have == declared,
    }
}

fn type_name(t: Type) -> Text {
    match t {
        Type::Scalar(s) => s.name().into(),
        Type::Vector(s, n) => text!("{}{n}", s.name()),
        t => text!("{t:?}"),
    }
}

/// Builds the body of an entry point.
struct Inner<'a, 'b> {
    t: &'a mut Tables<'b>,
    platform: &'a Platform,
    s: &'a Shell,
    out: Builder<Mono>,
}

fn group_size(t: &mut Tables<'_>, out: &mut Builder<Mono>, threads: [Count; 3]) -> Val {
    let size = threads.map(|n| match n {
        Count::Known(n) => Facts::<Mono>::uint(t, n),
        Count::Constant(g, _) => {
            let from = Val::constant(t.consts.add(Const::Global(g)));
            let ty = t.globals[g].ty;
            let n = out.val(Op::Load, 0, &[from], ty);
            let uint = Facts::<Mono>::uint_ty(t);
            convert(t, out, n, uint)
        }
    });
    let ty = t.types.vector(Scalar::U32, 3);
    out.val(Op::Make, 0, &size, ty)
}

/// Computes a system value from those that the hardware gives, in the type that the program wants.
fn compute(
    t: &mut Tables<'_>,
    out: &mut Builder<Mono>,
    p: &Platform,
    s: System,
    want: TypeId,
    get: &mut dyn FnMut(&mut Tables<'_>, &mut Builder<Mono>, System) -> Val,
) -> Val {
    let uint = Facts::<Mono>::uint_ty(t);
    let v = match source_of(p, s) {
        Source::Direct | Source::Entry => get(t, out, s),
        Source::Same(a) => get(t, out, a),
        Source::Sum(a, b) => {
            let (a, b) = (get(t, out, a), get(t, out, b));
            out.val(Op::Add, 0, &[a, b], uint)
        }
        Source::Difference(a, b) => {
            let (a, b) = (get(t, out, a), get(t, out, b));
            out.val(Op::Sub, 0, &[a, b], uint)
        }
        Source::Wave(w) => out.val(Op::Wave, w as u32, &[], uint),
        Source::Never => Facts::<Mono>::uint(t, 0),
    };
    convert(t, out, v, want)
}

/// Drops components and converts the scalar.
fn convert(t: &mut Tables<'_>, out: &mut Builder<Mono>, v: Val, want: TypeId) -> Val {
    let have = Facts::<Mono>::ty_of(t, out, v);
    if have == want {
        return v;
    }
    let (a, b) = (t.types.get(have), t.types.get(want));
    let (Some(from), Some(s), Some(n)) = (a.scalar(), b.scalar(), b.width()) else {
        return v;
    };
    let mut v = v;
    if a.width() != Some(n) {
        let first: List<u32> = (0..n).collect();
        let ty = t.types.vector(from, n);
        v = reduce::val(t, out, Op::Swizzle, Swizzle::new(&first).0, &[v], ty);
    }
    if from != s {
        v = reduce::val(t, out, Op::Cast, 0, &[v], want);
    }
    v
}

impl Inner<'_, '_> {
    /// Reads input `k` in the type of the target.
    fn input(&mut self, k: usize) -> Val {
        let i = &self.s.inputs[k];
        match i.at {
            At::Global(g) => {
                let from = Val::constant(self.t.consts.add(Const::Global(g)));
                let ty = self.t.globals[g].ty;
                self.out.val(Op::Load, 0, &[from], ty)
            }
            At::Param(k) => self.out.param(k),
            At::Field(p, f) => {
                let p = self.out.param(p);
                self.out.val(Op::Field, f, &[p], i.ty)
            }
            At::Open => unreachable!("all inputs have a place when the body is built"),
        }
    }
    /// Builds a value of the source from the inputs.
    fn join(&mut self, tree: &Tree) -> Val {
        match tree {
            Tree::Parts(ty, parts) => {
                let args: List<Val> = parts.iter().map(|p| self.join(p)).collect();
                self.out.val(Op::Make, 0, &args, *ty)
            }
            Tree::Leaf(l) => {
                if let Some(x) = l.io.system {
                    let mut out = core::mem::replace(&mut self.out, Builder::new(&[]));
                    let s = self.s;
                    let v = compute(
                        self.t,
                        &mut out,
                        self.platform,
                        x,
                        l.ty,
                        &mut |t, out, x| {
                            let mut b = Inner {
                                t,
                                platform: self.platform,
                                s,
                                out: core::mem::replace(out, Builder::new(&[])),
                            };
                            let v = b.input(s.systems[&key(x, &l.io)]);
                            *out = b.out;
                            v
                        },
                    );
                    self.out = out;
                    return v;
                }
                let k = self
                    .s
                    .inputs
                    .iter()
                    .position(|i| i.name == l.name && i.io == l.io)
                    .expect("every value of a parameter is an input");
                let v = self.input(k);
                convert(self.t, &mut self.out, v, l.ty)
            }
        }
    }
    /// Takes a value of the source apart into outputs.
    fn take(&mut self, tree: &Tree, v: Val, given: &mut List<(Io, Val)>) {
        match tree {
            Tree::Leaf(l) => given.push((l.io, v)),
            Tree::Parts(ty, parts) => {
                let tys: List<TypeId> = match Facts::<Mono>::shape(self.t, *ty) {
                    Shape::Struct(fields) => fields,
                    Shape::Array(e, _) | Shape::Matrix(e, _) => parts.iter().map(|_| e).collect(),
                    s => unreachable!("{s:?} has no parts"),
                };
                let is_struct = matches!(self.t.types.get(*ty), Type::Struct(_));
                for (k, p) in parts.iter().enumerate() {
                    let part = if is_struct {
                        reduce::val(self.t, &mut self.out, Op::Field, k as u32, &[v], tys[k])
                    } else {
                        let k = Facts::<Mono>::uint(self.t, k as u32);
                        reduce::val(self.t, &mut self.out, Op::Elem, 0, &[v, k], tys[0])
                    };
                    self.take(p, part, given);
                }
            }
        }
    }
    /// Ends the function with the values for the next stage.
    fn leave(&mut self, given: &[(Io, Val)], result: TypeId) {
        let mut given: List<(Io, Val)> = List::from(given);
        let slots = &self.s.outputs;
        let mut vals = List::new();
        for o in slots {
            let merged = o.io.system == Some(System::ClipDistance)
                && matches!(self.platform.lang, Lang::Metal | Lang::Wgsl);
            if merged {
                vals.push(self.distances(&given, o.ty));
                given.retain(|g| g.0.system != Some(System::ClipDistance));
                continue;
            }
            // The outputs have the order of the values.
            let at = given.iter().position(|g| g.0 == o.io);
            let v = given.remove(at.expect("every output has a value")).1;
            vals.push(convert(self.t, &mut self.out, v, o.ty));
        }
        for (o, &v) in slots.iter().zip(&vals) {
            if let At::Global(g) = o.at {
                let to = Val::constant(self.t.consts.add(Const::Global(g)));
                self.out.emit(Op::Store, 0, &[to, v], &[]);
            }
        }
        if matches!(self.t.types.get(result), Type::Void) {
            self.out.emit(Op::Return, 0, &[], &[]);
            return;
        }
        let v = match vals.len() {
            1 => vals[0],
            _ => self.out.val(Op::Make, 0, &vals, result),
        };
        self.out.emit(Op::Return, 0, &[v], &[]);
    }
    /// Puts all distances into one array, in the order of their semantics.
    fn distances(&mut self, given: &[(Io, Val)], ty: TypeId) -> Val {
        let mut all: List<(u32, Val)> = given
            .iter()
            .filter(|g| g.0.system == Some(System::ClipDistance))
            .map(|g| (g.0.index, g.1))
            .collect();
        all.sort_by_key(|a| a.0);
        let float = self.t.types.scalar(Scalar::F32);
        let mut parts = List::new();
        let mut open: List<Val> = all.into_iter().rev().map(|a| a.1).collect();
        while let Some(v) = open.pop() {
            let have = Facts::<Mono>::ty_of(self.t, &self.out, v);
            match Facts::<Mono>::shape(self.t, have) {
                Shape::Array(e, n) | Shape::Vector(e, n) => {
                    let elems: List<Val> = (0..n)
                        .map(|k| {
                            let k = Facts::<Mono>::uint(self.t, k);
                            reduce::val(self.t, &mut self.out, Op::Elem, 0, &[v, k], e)
                        })
                        .collect();
                    open.extend(elems.into_iter().rev());
                }
                _ => parts.push(convert(self.t, &mut self.out, v, float)),
            }
        }
        self.out.val(Op::Make, 0, &parts, ty)
    }
}

/// Replaces `system_value` by loads from globals.
struct ReadSystems<'a, 'b> {
    t: &'a mut Tables<'b>,
    platform: &'a Platform,
    read: &'a dyn Fn(System) -> GlobalId,
    size: Option<[Count; 3]>,
}

impl Edit<Mono, Mono> for ReadSystems<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let i = c.src.insts[id];
        if i.op != Op::SystemValue {
            return false;
        }
        let Some(&s) = System::ALL.get(i.data as usize) else {
            return false;
        };
        let old = i.results.at(0);
        let want = c.src.values[old];
        let v = compute(
            self.t,
            &mut c.out,
            self.platform,
            s,
            want,
            &mut |t, out, s| {
                if let Some(size) = self.size.filter(|_| s == System::GroupSize) {
                    return group_size(t, out, size);
                }
                let g = (self.read)(s);
                let from = Val::constant(t.consts.add(Const::Global(g)));
                let ty = t.globals[g].ty;
                out.val(Op::Load, 0, &[from], ty)
            },
        );
        c.map(old, v);
        true
    }
}
