//! Gives entry points the form of a target.
//!
//! A new function takes the place of the entry point. It collects the values that the stage receives,
//! runs the body of the old function, and hands on what it leaves.
//! The new function has the parameters, the result and the globals of the target, and each of their types is one that the target gives.

use crate::calls::expand;
use crate::facts::{Facts, Shape, Tables, split};
use crate::numbers::{Clash, Numbers, Passed, common};
use crate::payload::{Sends, struct_for};
use crate::pieces::Pieces;
use crate::precise;
use crate::reduce;
use crate::subpass::TWO_TYPES;
use crate::systems::{
    Site, Source, gives_values, has_stage, has_system, has_values, other_site, source_of,
    system_type,
};
use crate::versions;
use slag_base::{
    Code, Diag, Diags, List, Loc, Map, Name, Names, Set, Severity, Span, Table, Text, text,
};
use slag_ir::*;

/// More values than any device passes between stages.
/// Structs that contain the same struct twice double the number at each level, so a short program can have too many.
const MAX_VALUES: usize = 1 << 12;

/// The semantic of values that have only a location, with the location as its index.
/// Upstream uses the same name for Metal, so stages from both compilers fit together.
const NAMELESS: &str = "_SLANG_ATTR";
/// The semantics of a variable that GLSL declares with `in` or `out`, which are those of upstream.
/// The location in the source is the index, so that a stage which uses only some variables still finds them.
const VARIABLE: &str = "COLOR";
const VERTEX_VARIABLE: &str = "VERTEX_IN_";

/// What stands before the name of an entry point in the names of its results.
const RESULT: &str = "entryPointParam_";

/// More distances than any device takes. Each is loaded and stored on its own, so there has to be a limit.
const MOST_DISTANCES: u32 = 64;

/// How many distances to planes GLSL, WGSL and every device with Vulkan have room for, of both kinds together.
const ROOM: u32 = 8;

/// Upstream's number for a parameter that the function for a patch cannot have.
const FOLD_INPUT: u32 = 57002;
/// Upstream's number for a stage that gives nothing. Upstream itself knows it only for rays.
const NO_OUTPUT: u32 = 39017;
const NO_POSITION: Code = Code::own(500);
/// Upstream writes both values at one place, and Vulkan refuses the shader.
const SHARED_PLACE: Code = Code::own(502);
/// Upstream gives one of the values another number and does not tell.
const SHARED_SEMANTIC: Code = Code::own(505);
/// Upstream writes a shader that Vulkan refuses, and does not tell.
const NO_POINTS: Code = Code::own(517);

/// Where values between stages go, as layout decided it.
pub trait Locations {
    /// The location of the value that is reached through these fields, elements and rows, from a parameter or from the result.
    fn location(&self, entry: EntryId, param: Option<u32>, path: &[u32]) -> Option<u32>;
    /// The location and the second number that the source gives to an output of a fragment shader, instead of the number in its semantic.
    fn target(&self, _: EntryId, _: Option<u32>, _: &[u32]) -> Option<(u32, u32)> {
        None
    }
    /// The location in the source of a variable that both stages declare, for targets that pair values by name.
    fn paired(&self, _: EntryId, _: Option<u32>, _: &[u32]) -> Option<u32> {
        None
    }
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
    let entries = m.entries.iter().map(|(_, e)| e);
    let asking: List<&EntryPoint> = entries
        .filter(|e| asked[e.func].contains(&System::GroupSize))
        .collect();
    let size = match &asking[..] {
        [first, others @ ..] if others.iter().all(|e| is_one_size(first, e)) => Some(first.threads),
        _ => None,
    };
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
    c.exported_payloads();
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
                op if op.names_function() => callers[FuncId(i.data)].push(id),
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
#[derive(Clone)]
pub enum Tree {
    Leaf(Leaf),
    /// A struct, array or matrix with its parts.
    Parts(TypeId, List<Tree>),
    /// A matrix with its columns, and the type of the matrix that has them as rows.
    Columns(TypeId, TypeId, List<Tree>),
    /// A vector of more than 128 bits, with its first two components and the rest of them.
    Halves(TypeId, List<Tree>),
}

/// What the target passes in one piece.
#[derive(Clone)]
pub struct Leaf {
    /// The type in the source.
    pub ty: TypeId,
    name: Text,
    pub io: Io,
    /// How many of them there are, one for each vertex or primitive. 0 when it exists once.
    each: u32,
    site: Site,
    /// Where the field or parameter with its semantic is declared. `NONE` when the result has it.
    at: Span,
    /// Whether only the order of the outputs says which render target this is.
    is_counted: bool,
}

impl Tree {
    /// The type in the source.
    pub fn ty(&self) -> TypeId {
        match self {
            Tree::Leaf(l) => l.ty,
            Tree::Parts(ty, _) | Tree::Columns(ty, ..) | Tree::Halves(ty, _) => *ty,
        }
    }
    pub fn count(&self) -> usize {
        match self {
            Tree::Leaf(_) => 1,
            Tree::Parts(_, parts) | Tree::Columns(_, _, parts) | Tree::Halves(_, parts) => {
                parts.iter().map(Tree::count).sum()
            }
        }
    }
    fn leaves<'a>(&'a self, out: &mut List<&'a Leaf>) {
        match self {
            Tree::Leaf(l) => out.push(l),
            Tree::Parts(_, parts) | Tree::Columns(_, _, parts) | Tree::Halves(_, parts) => {
                parts.iter().for_each(|p| p.leaves(out));
            }
        }
    }
    fn leaves_mut<'a>(&'a mut self, out: &mut List<&'a mut Leaf>) {
        match self {
            Tree::Leaf(l) => out.push(l),
            Tree::Parts(_, parts) | Tree::Columns(_, _, parts) | Tree::Halves(_, parts) => {
                parts.iter_mut().for_each(|p| p.leaves_mut(out));
            }
        }
    }
}

/// A value on the way in or out of an entry point.
pub struct Slot {
    /// The type for the target.
    pub ty: TypeId,
    name: Text,
    pub io: Io,
    /// The length of the array that it is in, as in [`Leaf`].
    each: u32,
    /// Values with the same number share a struct. Without one, the value is a parameter or result of its own.
    group: Option<usize>,
    /// Where the source declares it. `NONE` when only the pass asks for it.
    span: Span,
    pub at: At,
}

impl Slot {
    /// Whether an element of an array for all vertices passes this value.
    ///
    /// Functions that share global variables may call the same vertices by different names.
    fn is(&self, l: &Leaf, global: bool) -> bool {
        let known = |io: &Io| (io.location, io.system, io.index);
        l.each != 0
            && self.each == l.each
            && match global {
                true => known(&self.io) == known(&l.io),
                false => self.name == l.name && self.io == l.io,
            }
    }
    /// Whether another output is this one, because the hardware takes only one of its kind.
    fn is_same_system(&self, io: &Io, each: u32) -> bool {
        let is_single = self.io.system.is_some_and(|x| !has_number(x));
        is_single
            && (self.io.system, self.io.index) == (io.system, io.index)
            && self.io.interp.per_patch == io.interp.per_patch
            && self.each == each
    }
}

#[derive(Clone, Copy)]
pub enum At {
    /// Not decided yet.
    Open,
    Global(GlobalId),
    /// Numbers in an array that several values share, from this one on.
    Part(GlobalId, u32),
    Param(usize),
    Field(usize, u32),
}

/// What a system value is asked for by: its number, whether the perspective is left out, and whether each vertex has its own.
type Key = (System, u32, bool, bool);

/// The locations of a value.
struct Taken {
    value: Passed,
    from: u32,
    to: u32,
    second: bool,
    is_chosen: bool,
    /// A variable has it, whose location is in a layout.
    is_variable: bool,
}

/// The entry point under construction.
pub struct Shell {
    id: EntryId,
    pub stage: Stage,
    pub span: Span,
    name: Text,
    /// The next free location of inputs and outputs.
    next: [u32; 2],
    /// Where the inputs and outputs are.
    taken: [List<Taken>; 2],
    /// The semantics of the present function, for inputs or outputs that go one way.
    numbers: Map<(bool, usize), Numbers>,
    pub(crate) inputs: List<Slot>,
    outputs: List<Slot>,
    /// The inputs that are values of the hardware, by [`key`]. None of them can be asked for twice.
    systems: Map<Key, usize>,
    values: usize,
    /// The structs that take the place of those of the source, where values are passed in structs.
    /// The functions of a hull shader have to agree on them.
    structs: Map<TypeId, List<TypeId>>,
}

/// A function of the source that an entry point runs, and what it exchanges.
pub struct Part {
    pub func: FuncId,
    pub(crate) params: List<Param>,
    /// The types of the parameters, without the pointers around those that are written.
    pub(crate) tys: List<TypeId>,
    pub args: List<Arg>,
    /// What comes out, with the number of the parameter unless it is the result.
    outputs: List<(Option<usize>, Tree)>,
    result: TypeId,
    /// How many outputs the entry point has with those of this function.
    outputs_so_far: usize,
}

impl Part {
    pub fn result(&self) -> TypeId {
        self.result
    }
}

/// What a parameter of the source receives.
pub enum Arg {
    /// It is only written.
    Nothing,
    Once(Tree),
    /// An array with an element for each vertex.
    Each {
        tree: Tree,
        len: u32,
        /// The elements are what the same entry point has written before.
        back: bool,
    },
    /// What the amplification shader has given.
    Payload(At),
    /// Vertices or primitives that it makes.
    Outlet(Pile),
    /// The parameter of the new entry point that stands for the same records or the same node.
    Node(usize),
}

/// Where a stage puts vertices or primitives.
pub struct Pile {
    /// The type in the source.
    pub ty: TypeId,
    pub kind: Outlet,
    pub tree: Tree,
    pub slots: List<Slot>,
    /// For each value of the tree, which of the slots passes it.
    pub places: List<usize>,
    /// The type of one of them for the target, and the parameter that stands for all, unless they are globals.
    pub param: Option<(TypeId, usize)>,
}

/// How the values below a parameter or result are passed.
#[derive(Clone, Copy, Default)]
struct How {
    site: Site,
    /// Where the parameter is declared. `NONE` for a result.
    at: Span,
    /// Which other values go the same way. Two of them cannot have one semantic.
    way: usize,
    param: Option<u32>,
    /// Whether layout has given them places.
    known: bool,
    each: u32,
    /// Whether layout sees them as the elements of an array.
    in_array: bool,
}

pub(crate) struct Context<'a> {
    m: &'a mut Module<Mono>,
    platform: &'a Platform,
    pub(crate) names: &'a mut Names,
    pub(crate) diags: &'a mut Diags,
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
        self.m.globals.push(variable(name, ty, kind, io))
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
            let ty = system_type(self.platform, s).unwrap_or(Type::Scalar(Scalar::U32));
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
        let span = self.m.funcs[e.func].span;
        if !has_stage(self.platform, e.stage) {
            let (shader, device) = (e.stage.title(), self.platform.lang.device());
            self.diags.push(match self.platform.lang.is_khronos() {
                // An extension of Vulkan has the nodes of work graphs.
                true => Diag::unsupported(
                    span,
                    format_args!("{shader} for {device}"),
                    "leave this entry point out for this target",
                ),
                false => Diag::error(36107, span, text!("{device} has no stage for {shader}"))
                    .help(text!("leave this entry point out for {device}")),
            });
            return;
        }
        let since = versions::of_stage(self.platform.lang, e.stage);
        if !self.platform.allows(since) {
            let d = self.platform.too_old(since, e.stage.title(), span);
            self.diags.push(d);
            return;
        }
        if e.stage.is_of_rays() {
            // What they exchange already has the form of the target.
            return;
        }
        let mut s = Shell {
            id,
            stage: e.stage,
            span,
            name: self.names.get(e.name).into(),
            next: [0; 2],
            taken: Default::default(),
            numbers: Map::new(),
            inputs: List::new(),
            outputs: List::new(),
            systems: Map::new(),
            values: 0,
            structs: Map::new(),
        };
        let main = self.part(&mut s, e.func, false, asked);
        // Where stages have a function each, what runs once for a patch is a function beside the entry point.
        let patch = e.setup.patch.filter(|_| self.is_global());
        let patch = patch.map(|f| self.part(&mut s, f, true, asked));
        if self.is_global() && s.stage == Stage::Hull {
            if e.setup.vertices == 0 {
                let what = "this hull shader does not say how many points a patch has after it";
                let d = Diag::new(Severity::Error, NO_POINTS, span, what);
                self.diags.push(d.help(
                    "write '[outputcontrolpoints(3)]' before the function, with the number of points",
                ));
            }
            let point = System::OutputControlPointId;
            self.add_system(&mut s, point, Site::Input, None, None, 0);
        }
        self.check_position(&s);
        if let Some((func, setup)) = self.build(&mut s, &e, main, patch, asked) {
            self.m.entries[id].func = func;
            self.m.entries[id].setup = setup;
        }
        // Also after a mistake, because the function for the patch can have others.
        let Some(f) = e.setup.patch.filter(|_| !self.is_global()) else {
            return;
        };
        (s.inputs, s.outputs, s.systems) = (List::new(), List::new(), Map::new());
        s.name = self.names.get(self.m.funcs[f].name).into();
        let part = self.part(&mut s, f, true, asked);
        if let Some((func, _)) = self.build(&mut s, &e, part, None, asked) {
            self.m.funcs[func].name = self.m.funcs[f].name;
            self.m.entries[id].setup.patch = Some(func);
        }
    }

    /// Finds out what a function of the source exchanges. `once` says that it runs once for a patch, after the entry point itself.
    fn part(
        &mut self,
        s: &mut Shell,
        func: FuncId,
        once: bool,
        asked: &Table<FuncId, List<System>>,
    ) -> Part {
        let f = &self.m.funcs[func];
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
        let hull = s.stage == Stage::Hull;
        // Where outputs are globals, the entry point writes the output of one vertex into an array.
        let points = match self.is_global() && hull {
            true => self.m.entries[s.id].setup.vertices,
            false => 0,
        };
        // Both functions of a hull shader give something, and the names tell which.
        let own: Text = match once {
            true => self.names.get(self.m.funcs[func].name).into(),
            false => s.name.clone(),
        };
        let result_name = text!("{RESULT}{own}");
        s.numbers = Map::new();
        for (k, p) in params.iter().enumerate() {
            let way = self.way_of(k, p, tys[k]);
            let (ty, comes, goes) = match self.m.types.get(tys[k]) {
                Type::Outlet { of, .. } => (of, false, true),
                _ => {
                    let goes = matches!(p.mode, Mode::Out | Mode::InOut);
                    (tys[k], p.mode != Mode::Out, goes)
                }
            };
            for (output, is_so) in [(false, comes), (true, goes)] {
                if is_so {
                    let value = Passed::new(self.names.get(p.name), Span::from(p.loc));
                    self.note_written(s, (output, way), value, ty, p.io);
                }
            }
        }
        let value = Passed::new(&result_name, Span::NONE);
        self.note_written(s, (true, 0), value, result, result_io);
        let taken = if once { Site::Fold } else { Site::Input };
        let gives = gives_values(s.stage);
        let mut args = List::new();
        for (k, p) in params.iter().enumerate() {
            let name: Text = self.names.get(p.name).into();
            let how = How {
                site: taken,
                at: Span::from(p.loc),
                way: self.way_of(k, p, tys[k]),
                param: Some(k as u32),
                known: !once,
                ..How::default()
            };
            let ty = self.m.types.get(tys[k]);
            let vertices = p.patch.is_some() || s.stage == Stage::Geometry && p.mode == Mode::In;
            args.push(match ty {
                Type::Outlet { of, kind } => self.pile(s, how, name, tys[k], of, kind, p.io),
                Type::Node { .. } => Arg::Node(0),
                _ if p.mode == Mode::Out || p.mode == Mode::InOut && !gives => Arg::Nothing,
                _ if p.io.and_then(|io| io.system) == Some(System::MeshPayload) => {
                    self.payload(s, p, tys[k])
                }
                Type::Array { elem, len, .. } if vertices => {
                    let back = once && self.is_global() && p.patch == Some(Patch::Made);
                    let how = How {
                        each: len,
                        site: if back { Site::Output } else { Site::Corner },
                        in_array: true,
                        ..how
                    };
                    self.vertices(s, how, name, elem, p.io, k)
                }
                _ => {
                    let tree = self.tree(s, how, name, tys[k], p.io);
                    let is_struct = matches!(ty, Type::Struct(_));
                    self.add_inputs(s, &tree, is_struct.then_some(k));
                    Arg::Once(tree)
                }
            });
        }
        for &x in &asked[func] {
            for x in hardware(self.platform, x) {
                self.check_version(x, s.span);
                self.add_system(s, x, taken, None, None, 0);
            }
        }
        // What goes out.
        let how = How {
            site: if once { Site::Patch } else { Site::Output },
            at: match once {
                true => self.m.funcs[func].span,
                false => Span::NONE,
            },
            known: !once,
            each: if once { 0 } else { points },
            ..How::default()
        };
        let mut outputs: List<(Option<usize>, Tree)> = List::new();
        for (k, p) in params.iter().enumerate() {
            let is_outlet = matches!(args[k], Arg::Outlet(_));
            if matches!(p.mode, Mode::Out | Mode::InOut) && !is_outlet {
                let name: Text = self.names.get(p.name).into();
                let (param, at) = (Some(k as u32), Span::from(p.loc));
                if !gives {
                    self.no_output(s, Some(at));
                    continue;
                }
                let tree = self.tree(s, How { param, at, ..how }, name, tys[k], p.io);
                outputs.push((Some(k), tree));
            }
        }
        if !matches!(self.m.types.get(result), Type::Void) {
            let io = self.meaning_of_result(s.stage, result, result_io);
            let tree = self.tree(s, how, result_name, result, io);
            let mut leaves = List::new();
            tree.leaves(&mut leaves);
            if gives {
                outputs.push((None, tree));
            } else if !leaves.is_empty() {
                self.no_output(s, None);
            }
        }
        self.settle_targets(s, &mut outputs);
        for (_, tree) in &outputs {
            self.add_outputs(s, tree);
        }
        self.check_tiles(s, &args);
        self.check_blending(s);
        Part {
            func,
            params,
            tys,
            args,
            outputs,
            result,
            outputs_so_far: s.outputs.len(),
        }
    }
    /// Reports a render target that the shader reads as another type than the one that it writes.
    fn check_tiles(&mut self, s: &Shell, args: &[Arg]) {
        for a in args {
            let Arg::Once(tree) = a else { continue };
            let mut leaves = List::new();
            tree.leaves(&mut leaves);
            for l in leaves {
                let (Some(System::Target), Some(at)) = (l.io.system, l.io.location) else {
                    continue;
                };
                let read = self.passed(l.ty, true);
                let is_same = |o: &&Slot| o.io.location == Some(at) && o.ty != read;
                let Some(o) = s.outputs.iter().find(is_same) else {
                    continue;
                };
                let [read, written] = [read, o.ty].map(|t| type_name(self.m.types.get(t)));
                let (name, lang) = (called(&l.name), self.platform.lang.title());
                let what = text!(
                    "{name} reads render target {at} as '{read}', and the shader writes it as '{written}', but {lang} has one type for both"
                );
                let d = Diag::new(Severity::Error, TWO_TYPES, l.at.or(s.span), what);
                self.diags
                    .push(d.help(text!("read it as '{written}', or write it as '{read}'")));
            }
        }
    }
    /// Reports a second color with which the target cannot blend.
    fn check_blending(&mut self, s: &Shell) {
        let lang = self.platform.lang;
        if !matches!(lang, Lang::Metal | Lang::Wgsl) {
            return;
        }
        let Some(second) = s.outputs.iter().find(|o| o.io.second) else {
            return;
        };
        let is_first = |o: &&Slot| {
            let is_color = matches!(o.io.system, None | Some(System::Target));
            is_color && !o.io.second
        };
        let mut others = s.outputs.iter().filter(is_first);
        let first = others.clone().find(|o| o.io.location == second.io.location);
        let name = |o: &Slot| called(&o.name);
        let (what, help) = match (first, lang) {
            (Some(o), _) if o.ty != second.ty => {
                let [a, b] = [o.ty, second.ty].map(|t| type_name(self.m.types.get(t)));
                let what = text!(
                    "{} blends two colors of one type, but {} is '{a}' and {} is '{b}'",
                    lang.title(),
                    name(o),
                    name(second)
                );
                (what, "give both colors the same type")
            }
            (None, Lang::Wgsl) => {
                let what = text!(
                    "WGSL blends with {} only if the shader also gives the first color",
                    name(second)
                );
                (
                    what,
                    "add an output with the same location, and without an index",
                )
            }
            (Some(o), Lang::Wgsl) => {
                let Some(other) = others.find(|x| x.io.location != o.io.location) else {
                    return;
                };
                let what = text!(
                    "WGSL blends with a second color only if there is no other output, but there is {}",
                    name(other)
                );
                (what, "write it with a shader of its own")
            }
            _ => return,
        };
        let place = second.span.or(s.span);
        self.diags.push(Diag::error(55204, place, what).help(help));
    }
    /// Moves outputs whose render target only follows from their order away from those that the source names.
    fn settle_targets(&mut self, s: &Shell, outputs: &mut [(Option<usize>, Tree)]) {
        if s.stage != Stage::Fragment || s.values > MAX_VALUES {
            return;
        }
        let mut leaves = List::new();
        for (_, tree) in outputs {
            tree.leaves_mut(&mut leaves);
        }
        // The outputs that have their targets, with the first of these and the first behind them.
        // An array can have any length, so nothing here counts single targets.
        let mut owners: List<(Passed, u32, u32)> = List::new();
        for l in leaves.iter().filter(|l| !l.is_counted) {
            if let Some(from) = l.io.location {
                let end = from.saturating_add(self.m.types.locations(l.ty));
                owners.push((Passed::new(&l.name, l.at), from, end));
            }
        }
        for l in leaves.into_iter().filter(|l| l.is_counted) {
            let from = l.io.location.unwrap_or(0);
            let size = self.m.types.locations(l.ty);
            let meets = |at: u32, first: u32, end: u32| first < at.saturating_add(size) && at < end;
            let mut at = from;
            while let Some(o) = owners.iter().find(|o| meets(at, o.1, o.2)) {
                at = o.2;
            }
            let own = called(&l.name);
            let others = owners.iter().filter(|o| meets(from, o.1, o.2));
            if let Some((other, first, _)) = others.min_by_key(|o| from.max(o.1)) {
                let first = from.max(*first);
                let what = text!(
                    "{} has render target {first}, so {own} goes to render target {at}",
                    called(&other.name)
                );
                let why = match self.names.get(l.io.semantic) {
                    "" => text!("no semantic names the render target of {own}"),
                    semantic => text!("the semantic '{semantic}' names no render target"),
                };
                let help =
                    text!("choose the render target with a semantic such as 'SV_Target{at}'");
                let value = Passed::new(&l.name, l.at);
                let d = about_both(s, &value, other, Some(why), |place| {
                    Diag::new(Severity::Warning, SHARED_SEMANTIC, place, what)
                });
                self.diags.push(d.help(help));
            }
            l.io.location = Some(at);
            let value = Passed::new(&l.name, l.at);
            owners.push((value, at, at.saturating_add(size)));
        }
    }
    /// Which of the ways through a stage a parameter goes.
    ///
    /// The vertices of a patch have a way of their own, and so has each list that the stage fills.
    fn way_of(&self, k: usize, p: &Param, ty: TypeId) -> usize {
        match p.patch.is_some() || matches!(self.m.types.get(ty), Type::Outlet { .. }) {
            true => k + 1,
            false => 0,
        }
    }
    fn note_written(
        &mut self,
        s: &mut Shell,
        way: (bool, usize),
        value: Passed,
        ty: TypeId,
        io: Option<Io>,
    ) {
        let numbers = s.numbers.get_or_insert_with(way, Numbers::default);
        numbers.note_written(self.m, self.names, value, ty, io);
    }
    /// The vertices of a patch or primitive.
    fn vertices(
        &mut self,
        s: &mut Shell,
        how: How,
        name: Text,
        elem: TypeId,
        io: Option<Io>,
        param: usize,
    ) -> Arg {
        let (len, back) = (how.each, how.site.is_output());
        let before = s.next;
        if !how.known {
            // The entry point has passed the same vertices before, and they have the same locations again.
            s.next = [0; 2];
        }
        let tree = self.tree(s, how, name, elem, io);
        if !how.known {
            s.next = [0, 1].map(|k| before[k].max(s.next[k]));
        }
        let mut leaves = List::new();
        tree.leaves(&mut leaves);
        for l in leaves {
            // A value of the hardware is asked for only once, but each declaration of it has to fit.
            let is_there = |i: &Slot| l.io.system.is_none() && i.is(l, self.is_global());
            if !back && !s.inputs.iter().any(is_there) {
                // DXC crashes or writes invalid code when a point or vertex is no struct.
                self.add_input(s, l, Some(param));
            }
        }
        Arg::Each { tree, len, back }
    }
    /// The length of a list that a mesh shader makes. All lists of primitives have the same.
    fn room(&self, s: &Shell, kind: Outlet, len: u32) -> u32 {
        let setup = &self.m.entries[s.id].setup;
        len.max(match kind {
            Outlet::Vertices => setup.vertices,
            _ => setup.primitives,
        })
    }
    /// The place for the vertices or primitives that the stage makes.
    #[allow(clippy::too_many_arguments)]
    fn pile(
        &mut self,
        s: &mut Shell,
        how: How,
        name: Text,
        ty: TypeId,
        of: TypeId,
        kind: Outlet,
        io: Option<Io>,
    ) -> Arg {
        let (elem, each) = match self.m.types.get(of) {
            Type::Array { elem, len, .. } if !kind.is_stream() => (elem, self.room(s, kind, len)),
            _ => (of, 0),
        };
        let how = How {
            site: match kind {
                Outlet::Primitives => Site::Primitive,
                _ => Site::Output,
            },
            each,
            in_array: !kind.is_stream(),
            ..how
        };
        let io = match kind {
            Outlet::Indices => Some(system_io(self.names, System::PrimitiveIndices)),
            _ => io,
        };
        let tree = self.tree(s, how, name, elem, io);
        // They have a list of their own, because they do not leave with the result.
        let others = core::mem::take(&mut s.outputs);
        let places = self.add_outputs(s, &tree);
        let slots = core::mem::replace(&mut s.outputs, others);
        Arg::Outlet(Pile {
            ty,
            kind,
            tree,
            slots,
            places,
            param: None,
        })
    }
    /// What an amplification shader has written for this mesh shader.
    fn payload(&mut self, s: &Shell, p: &Param, ty: TypeId) -> Arg {
        if !has_system(self.platform, System::MeshPayload, s.stage, Site::Input) {
            self.no_system(s, System::MeshPayload, Site::Input, Span::from(p.loc));
        }
        Arg::Payload(match self.is_global() {
            true => At::Global(self.payload_global(p.name, ty)),
            false => At::Open,
        })
    }
    fn payload_global(&mut self, name: Name, ty: TypeId) -> GlobalId {
        self.m.globals.push(Global {
            format: Format::UNKNOWN,
            coherent: false,
            memory_words: MemoryWords::default(),
            exchange: None,
            is_kept: false,
            called: None,
            semantic: None,
            made: true,
            name,
            ty,
            kind: GlobalKind::Shared,
            space: Space::Payload,
            init: None,
            bindings: List::new(),
            io: None,
            entry: None,
            span: Span::NONE,
            note: None,
        })
    }

    /// Makes the function of the target for one function of the source, or for two of which the second runs once for a patch.
    fn build(
        &mut self,
        s: &mut Shell,
        e: &EntryPoint,
        mut main: Part,
        patch: Option<Part>,
        asked: &Table<FuncId, List<System>>,
    ) -> Option<(FuncId, Setup)> {
        if self.diags.errors() > self.before {
            return None;
        }
        self.check_launch(s, e);
        let (mut new_params, mut new_tys) = (List::new(), List::new());
        self.place_nodes(&mut main, &mut new_params, &mut new_tys);
        self.place_inputs(s, &main, &mut new_params, &mut new_tys);
        // The other function of a hull shader takes the points, and FXC wants to see the same struct there.
        let is_point = s.stage == Stage::Hull && self.platform.lang == Lang::Hlsl;
        let result_struct = match self.m.types.get(main.result) {
            Type::Struct(_) => Some(main.result),
            _ => is_point.then_some(main.result),
        };
        let (new_result, new_io) = self.place_outputs(s, result_struct);
        self.place_piles(s, &mut main, &mut new_params, &mut new_tys);
        let payload = self.place_payload(&mut main, &mut new_params, &mut new_tys);

        let own: List<System> = {
            let mut all = asked[main.func].clone();
            all.extend(patch.iter().flat_map(|p| asked[p.func].iter().copied()));
            all
        };
        let shared = &self.shared;
        let statics: List<(System, GlobalId)> = match self.is_global() {
            true => List::new(),
            false => {
                let used = |x: &System| own.iter().any(|a| hardware(self.platform, *a).contains(x));
                let all = shared.iter().filter(|(x, _)| used(x));
                all.map(|(x, g)| (*x, *g)).collect()
            }
        };
        let platform = self.platform;
        let (mut t, funcs) = split(self.m);
        let mut b = Inner {
            t: &mut t,
            platform,
            s,
            out: Builder::new(&new_tys),
            first: 0,
            piece: None,
            back: false,
        };
        b.out.loc = s.span.start;
        for (k, p) in new_params.iter().enumerate() {
            let v = b.out.param(k);
            b.out.name(v, p.name);
        }
        if let Some(&g) = shared.get(&System::GroupSize)
            && own.contains(&System::GroupSize)
        {
            let size = group_size(b.t, &mut b.out, e.threads);
            let to = Val::constant(b.t.consts.add(Const::Global(g)));
            b.out.emit(Op::Store, 0, &[to, size], &[]);
        }
        for (x, g) in statics {
            let v = b.input(s.systems[&(x, 0, false, false)]);
            let to = Val::constant(b.t.consts.add(Const::Global(g)));
            b.out.emit(Op::Store, 0, &[to, v], &[]);
        }
        let mut piles = Piles {
            names: self.names,
            diags: self.diags,
            payload,
            is_alone: e.threads.iter().all(|n| n.known() == Some(1)),
        };
        let given = b.run(funcs, &main, &mut piles);
        let (first, second) = s.outputs.split_at(main.outputs_so_far);
        match &patch {
            None => {
                let own = s
                    .systems
                    .get(&key(System::OutputControlPointId, &Io::default(), 0));
                let own = own.filter(|_| s.stage == Stage::Hull && new_params.is_empty());
                let vertex = own.map(|&k| b.input(k));
                b.leave(&given, new_result, vertex);
            }
            Some(patch) => {
                let id = b.input(s.systems[&key(System::OutputControlPointId, &Io::default(), 0)]);
                let vals = b.vals(first, &given);
                b.store(first, &vals, Some(id));
                let mut wait = Barrier::from_bits(0);
                wait.sync = true;
                b.out.emit(Op::Barrier, wait.to_bits(), &[], &[]);
                let bool_ty = Facts::<Mono>::bool_ty(b.t);
                let zero = Facts::<Mono>::uint(b.t, 0);
                let one = b.out.val(Op::Eq, 0, &[id, zero], bool_ty);
                let choice = b.out.begin(Op::If, 0, &[one], 2, &[]);
                b.out.open(choice, 0, &[]);
                let given = b.run(funcs, patch, &mut piles);
                let vals = b.vals(second, &given);
                b.store(second, &vals, None);
                b.out.jump(Op::Break, choice, &[]);
                b.out.close();
                b.out.open(choice, 1, &[]);
                b.out.jump(Op::Break, choice, &[]);
                b.out.close();
                b.out.emit(Op::Return, 0, &[], &[]);
            }
        }
        let body = b.out.finish();
        let func = self.m.funcs.push(Func {
            name: e.name,
            params: new_params,
            result: new_result,
            result_io: new_io,
            body,
            inline: Inline::Free,
            library: false,
            span: s.span,
        });
        let setup = Setup {
            patch: None,
            ..e.setup
        };
        (self.diags.errors() == self.before).then_some((func, setup))
    }

    /// Takes a type apart into what the target can pass.
    fn tree(&mut self, s: &mut Shell, how: How, name: Text, ty: TypeId, io: Option<Io>) -> Tree {
        let mut walk = Walk {
            how,
            inherited: None,
            is_past: false,
            is_written: true,
            words: Io::default(),
            path: List::new(),
            at: how.at,
        };
        if how.in_array {
            walk.path.push(0);
        }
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
        // A render target is one vector, also where a matrix can go from stage to stage as a whole.
        let is_colour = is_colour(s, w.how.site);
        let system = w.inherited.or(io).and_then(|io| io.system);
        let system = system.filter(|x| !self.is_handed_on(s, w.how.site, *x));
        // Several elements would all get the same number, so this stays in one piece and does not fit.
        let is_single = system.is_some_and(|x| !has_number(x) && !is_factor(x));
        let mut turned = None;
        let parts: List<(Text, TypeId, Option<Io>, Span)> = match self.m.types.get(ty) {
            Type::Struct(d) => {
                let fields = self.m.structs[d].fields.clone();
                let part = |f: Field| {
                    let name = text!("{name}.{}", self.names.get(f.name));
                    (name, f.ty, f.io, Span::from(f.loc))
                };
                fields.into_iter().map(part).collect()
            }
            // An array without elements takes no place, so what comes next would have the same one if the target passed it.
            Type::Array { elem, len, .. }
                if !is_single
                    && (!self.is_whole_array(ty, system, is_colour)
                        || elements(&self.m.types, ty) == 0 && !system.is_some_and(is_factor)) =>
            {
                let part = |k| (text!("{name}.{k}"), elem, None, Span::NONE);
                // The number of values is limited below, so more parts than that need not be listed.
                (0..len.min(MAX_VALUES as u32 + 1)).map(part).collect()
            }
            // What is next to each other in memory is in one place here, too.
            Type::Matrix {
                scalar,
                rows,
                cols,
                major,
            } if !is_single && (!hlsl || scalar.bits() == 64 || is_colour) => {
                let (lines, width) = match major {
                    Major::Row => (rows, cols),
                    Major::Column => (cols, rows),
                };
                if major == Major::Column {
                    turned = Some(self.m.types.add(Type::Matrix {
                        scalar,
                        rows: lines,
                        cols: width,
                        major: Major::Row,
                    }));
                }
                let line = self.m.types.vector(scalar, width as u32);
                let part = |k| (text!("{name}.{k}"), line, None, Span::NONE);
                (0..lines as u32).map(part).collect()
            }
            t @ Type::Vector(scalar, n) if system.is_none() && self.has_halves(t) => {
                let part = |at: &str, ty| (text!("{name}.{at}"), ty, None, Span::NONE);
                let [first, rest] = [2, n as u32 - 2].map(|n| self.m.types.vector(scalar, n));
                List::from([part("0", first), part("1", rest)])
            }
            _ => return Tree::Leaf(self.leaf(s, w, name, ty, io)),
        };
        if parts.is_empty() {
            // It passes nothing, but arrays of it have to end, too.
            self.count(s, 1);
        }
        // The outermost semantic counts, and its number goes up with every value.
        let named = io.filter(|io| {
            let is_silent = self.names.get(io.semantic).is_empty();
            io.system.is_some() || io.location.is_some() || !is_silent
        });
        let outermost = w.inherited.is_none() && named.is_some();
        if outermost {
            (w.inherited, w.is_written) = (named, true);
        }
        let words = w.words;
        w.words = below(&io.unwrap_or_default(), &words);
        let mut trees = List::new();
        let outer = w.at;
        for (k, (name, ty, io, at)) in parts.into_iter().enumerate() {
            if s.values > MAX_VALUES {
                break;
            }
            if w.inherited.is_none() {
                w.at = at.or(outer);
            }
            w.path.push(k as u32);
            trees.push(self.walk(s, w, name, ty, io));
            w.path.pop();
            w.at = outer;
        }
        w.words = words;
        if outermost {
            (w.inherited, w.is_past, w.is_written) = (None, false, true);
            let mut all = List::new();
            trees.iter().for_each(|t| t.leaves(&mut all));
            if let (Some(x), true) = (system.filter(|_| is_single), all.len() > 1) {
                self.misfit(s, x, w.at);
            }
        }
        match turned {
            Some(turned) => Tree::Columns(ty, turned, trees),
            None if self.has_halves(self.m.types.get(ty)) => Tree::Halves(ty, trees),
            None => Tree::Parts(ty, trees),
        }
    }
    /// Whether the stage passes a value with the name of one of the hardware like any other value.
    fn is_handed_on(&self, s: &Shell, site: Site, x: System) -> bool {
        match x {
            // Only the first stage gets the number from the hardware. It can give it to the next one.
            System::InstanceId => {
                let is_first = (s.stage, site) == (Stage::Vertex, Site::Input);
                let is_refused = self.platform.lang.is_d3d() && is_of_patch(s.stage, site);
                !is_first && !is_refused && has_values(s.stage, site)
            }
            // Metal takes a size only for a mesh that is made of points, and elsewhere it has no effect.
            System::PointSize => {
                let gives = self.m.entries[s.id].setup.gives;
                let is_vertex = (s.stage, site) == (Stage::Mesh, Site::Output);
                self.platform.lang == Lang::Metal && is_vertex && gives != Some(Primitive::Point)
            }
            _ => false,
        }
    }
    /// Whether a vector needs two variables. Only in Khronos can one variable have two locations.
    fn has_halves(&self, t: Type) -> bool {
        t.is_long_vector() && !self.platform.lang.is_khronos()
    }
    /// Whether an array is passed in one piece.
    fn is_whole_array(&self, ty: TypeId, system: Option<System>, is_colour: bool) -> bool {
        let Type::Array { elem, .. } = self.m.types.get(ty) else {
            return false;
        };
        let is_d3d = self.platform.lang.is_d3d();
        match system {
            Some(System::TessFactor | System::InsideTessFactor) => return true,
            // Direct3D has two registers for all distances, and each element of an array takes one. DXC crashes for more.
            Some(System::ClipDistance | System::CullDistance) => {
                // The variable of the hardware is an array of numbers, so everything else is taken apart into them.
                let inner = self.m.types.get(innermost(&self.m.types, ty));
                return matches!(inner, Type::Scalar(_) | Type::Vector(..))
                    && (!is_d3d || elements(&self.m.types, ty) <= 2);
            }
            _ => {}
        }
        let is_plain = self.is_global() && system.is_none();
        match self.m.types.get(elem) {
            t if self.has_halves(t) => false,
            Type::Scalar(s) | Type::Vector(s, _) => is_d3d || is_plain && s != Scalar::Bool,
            Type::Matrix { scalar, .. } => is_d3d && scalar.bits() != 64 && !is_colour,
            Type::Ptr { .. } => is_plain,
            Type::Array { elem: inner, .. } if self.number_of(inner).is_none() => {
                self.is_whole_array(elem, system, is_colour)
            }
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
        let own = io.unwrap_or_default();
        let mut io = w.inherited.unwrap_or(own);
        let outer = match io.system {
            None => w.words,
            // The hardware knows how it makes its values, unless the source speaks of just this one.
            Some(_) => w.inherited.unwrap_or_default(),
        };
        let words = below(&own, &outer);
        (io.interp, io.invariant) = (words.interp, words.invariant);
        let is_distance = matches!(io.system, Some(System::ClipDistance | System::CullDistance));
        let distances = if is_distance {
            count_numbers(&self.m.types, ty)
        } else {
            1
        };
        // An array that is passed in one piece takes as many locations as its elements.
        let size = self.m.types.locations(ty);
        self.count(s, distances.max(size));
        let since = (6, 0);
        if is_distance && self.platform.lang == Lang::Hlsl && !self.platform.allows(since) {
            // Its compiler has two registers for them, one for each number, and Slang puts one distance into each.
            let end = io.index.saturating_add(size);
            if end > 2 {
                let (name, last) = (self.names.get(io.semantic), end - 1);
                let what = text!("'{name}{last}'");
                let d = self.platform.too_old(since, &what, w.at.or(s.span));
                self.diags
                    .push(d.help("or leave out all planes but two, with the numbers 0 and 1"));
            }
        }
        let is_written = w.is_written;
        let is_past = w.is_past || io.index.checked_add(size.saturating_sub(1)).is_none();
        // What has too many values is reported already.
        let is_past = is_past && s.values <= MAX_VALUES;
        if let Some(next) = &mut w.inherited {
            w.is_past = next.index.checked_add(size).is_none();
            next.index = next.index.saturating_add(size);
            next.location = next.location.map(|l| l.saturating_add(size));
            w.is_written = false;
        }
        let how = w.how;
        let is_output = how.site.is_output();
        if let Some(x) = io.system
            && self.is_handed_on(s, how.site, x)
        {
            io.system = None;
        } else if io.system.is_none() && is_of_hardware(self.names.get(io.semantic)) {
            let what = text!("the semantic '{}'", self.names.get(io.semantic));
            self.diags
                .push(Diag::unsupported(s.span, what, "use another semantic"));
        }
        if let Some(x) = io.system.filter(|&x| !has_number(x)) {
            // The source may number what exists once, but Direct3D refuses such a number.
            if !self.refuses_some_factors(s, x, io.index, ty, w.at) {
                io.index = 0;
            }
        } else if is_past {
            let name = self.names.get(io.semantic);
            let what = text!("the number of the semantic '{name}' is above 4294967295");
            let d = Diag::new(Severity::Error, Code::UNSUPPORTED, w.at.or(s.span), what);
            self.diags.push(d.help("use a smaller number"));
        }
        let factor = matches!(
            io.system,
            Some(System::TessFactor | System::InsideTessFactor)
        );
        io.interp.per_patch = is_of_patch(s.stage, how.site) && (io.system.is_none() || factor);
        io.interp.per_primitive = how.site == Site::Primitive;
        let chosen = how
            .known
            .then(|| self.locations.target(s.id, how.param, &w.path))
            .flatten();
        let is_colour = is_colour(s, how.site);
        let mut is_chosen = chosen.is_some();
        // Elsewhere the semantic says first which render target it is.
        let is_khronos = self.platform.lang.is_khronos();
        let chosen = chosen.filter(|_| is_khronos || is_colour && io.system.is_none());
        is_chosen &= !is_colour || chosen.is_some();
        let mut is_counted = false;
        if chosen.is_none() && self.goes_by_number(s.stage, is_output, &io) {
            let value = Passed::new(&name, w.at);
            io.index = self.number(s, &how, value, &io, size, is_written);
        }
        io.second = is_colour && chosen.is_some_and(|c| c.1 == 1);
        if io.system == Some(System::Target) {
            let chosen = chosen.map(|c| c.0).or(io.location);
            io.location = Some(chosen.unwrap_or(io.index));
        } else if io.system.is_none() {
            if self.platform.lang == Lang::Metal {
                io.semantic = common(self.names, io.semantic);
            }
            let decided = how
                .known
                .then(|| self.locations.location(s.id, how.param, &w.path))
                .flatten();
            let next = s.next[is_output as usize];
            is_counted = is_colour && !is_chosen && io.location.is_none();
            let at = decided.or(io.location).unwrap_or(next);
            io.location = Some(at);
            if self.names.get(io.semantic).is_empty() && self.pairs_by_name() {
                let paired = how
                    .known
                    .then(|| self.locations.paired(s.id, how.param, &w.path))
                    .flatten();
                let (name, index) = match paired {
                    // The host names the values of the vertices, and it knows their numbers from the reflection.
                    Some(_) if s.stage == Stage::Vertex && !is_output => (VERTEX_VARIABLE, at),
                    Some(n) => (VARIABLE, n),
                    None => (NAMELESS, at),
                };
                io.semantic = self.names.add(name);
                io.index = index;
            }
            let next = &mut s.next[is_output as usize];
            *next = (*next).max(at.saturating_add(size));
            // The hardware interpolates floats only.
            let ends = matches!(
                (s.stage, is_output),
                (Stage::Vertex, false) | (Stage::Fragment, true)
            );
            let passed = self.passed(ty, is_colour);
            let number = self.number_of(passed);
            if number.is_none() {
                let what = "a value without numbers that is passed from one stage to the next";
                self.diags.push(Diag::unsupported(
                    s.span,
                    what,
                    "pass its numbers, or bind it as a resource",
                ));
            }
            io.interp.flat |= !ends && number.is_some_and(|n| !n.is_float() || n == Scalar::F64);
        }
        if let Some(from) = io.location
            && matches!(s.stage, Stage::Vertex | Stage::Fragment)
        {
            let to = from.saturating_add(size);
            self.take(
                s,
                is_output,
                Taken {
                    value: Passed::new(&name, w.at),
                    from,
                    to,
                    second: io.second,
                    is_chosen,
                    is_variable: self.locations.paired(s.id, how.param, &[]).is_some(),
                },
            );
        }
        let each = how.each;
        let at = w.at;
        if io.invariant && is_output {
            precise::warn_output(at.or(s.span), &io, self.platform.lang, self.diags);
        }
        Leaf {
            ty,
            name,
            io,
            each,
            site: how.site,
            at,
            is_counted,
        }
    }
    /// Whether the number in the semantic of a value says which one it is.
    fn goes_by_number(&self, stage: Stage, output: bool, io: &Io) -> bool {
        match io.system {
            Some(x) => has_number(x),
            None if self.names.get(io.semantic).is_empty() => false,
            // Metal finds what comes from vertex buffers by its location.
            None if self.platform.lang == Lang::Metal => output || stage != Stage::Vertex,
            None => self.pairs_by_name(),
        }
    }
    /// The number of a value among those with its semantic. No other value on its way has the same one.
    fn number(
        &mut self,
        s: &mut Shell,
        how: &How,
        value: Passed,
        io: &Io,
        count: u32,
        is_written: bool,
    ) -> u32 {
        let semantic = common(self.names, io.semantic);
        let numbers = s
            .numbers
            .get_or_insert_with((how.site.is_output(), how.way), Numbers::default);
        let (at, clash) = numbers.take(semantic, io.index, count, is_written, value.clone());
        // Among too many values there is no order any more.
        let clash = clash.filter(|_| s.values <= MAX_VALUES);
        let Some(Clash {
            number,
            other,
            range,
        }) = clash
        else {
            return at;
        };
        let own = called(&value.name);
        let shown = |n: u32| text!("{}{n}", self.names.get(io.semantic));
        let both = shared_semantic(&other.name, &value.name, &shown(number));
        let (who, (from, many)) = match count > 1 {
            true => (own.clone(), (io.index, count)),
            false => (called(&other.name), range),
        };
        let help = if many > 1 {
            text!(
                "{who} takes {many} numbers from '{}' on, so let the next semantic start behind them",
                shown(from)
            )
        } else if is_written {
            text!(
                "give each value a number of its own, as in '{}' and '{}'",
                shown(io.index),
                shown(io.index.saturating_add(1))
            )
        } else {
            "a semantic at a struct, array or matrix gives a number to each part, so let the next semantic start behind them".into()
        };
        let is_d3d = self.platform.lang.is_d3d();
        let why = (!is_d3d).then(|| text!("{own} becomes '{}'", shown(at)));
        let d = about_both(s, &value, &other, why, |place| match is_d3d {
            true => {
                let what = text!("{both}, and Direct3D knows them only by it");
                Diag::error(55204, place, what)
            }
            false => Diag::new(Severity::Warning, SHARED_SEMANTIC, place, both),
        });
        self.diags.push(d.help(help));
        at
    }
    /// Notes the locations of a value, and reports another one that is there because the source says so.
    fn take(&mut self, s: &mut Shell, output: bool, new: Taken) {
        let other = s.taken[output as usize].iter().find(|t| {
            let meets = t.from < new.to && new.from < t.to && t.second == new.second;
            meets && (t.is_chosen || new.is_chosen)
        });
        if let Some(other) = other {
            let is_target = output && s.stage == Stage::Fragment;
            let is_d3d = is_target && self.platform.lang.is_d3d();
            let (one, two) = (called(&other.value.name), called(&new.value.name));
            let at = new.from.max(other.from);
            let what = match is_d3d {
                true => text!("{one} and {two} both go to render target {at}"),
                false => text!("{one} and {two} are both at location {at}"),
            };
            // Upstream refuses every result beside such outputs, but only one at the same location is a mistake.
            let is_result = |t: &Taken| t.value.name.starts_with(RESULT);
            let is_beside = output && is_result(other) != is_result(&new);
            let mut d = about_both(s, &new.value, &other.value, None, |place| match is_beside {
                true => Diag::error(58001, place, what),
                false => Diag::new(Severity::Error, SHARED_PLACE, place, what),
            });
            for t in [other, &new].into_iter().filter(|t| t.to - t.from > 1) {
                let why = "each has room for one vector of at most 128 bits";
                let (name, last) = (called(&t.value.name), t.to - 1);
                let what = text!(
                    "{name} takes the locations {} to {last}, because {why}",
                    t.from
                );
                d = d.note(Span::NONE, what);
            }
            let (words, second) = match other.is_variable && new.is_variable {
                true => (
                    "layout(location = ...)",
                    "layout(location = ..., index = 1)",
                ),
                false => ("[[vk::location(...)]]", "[[vk::index(1)]]"),
            };
            let mut help = text!("choose another '{words}'");
            if is_d3d {
                help.push_str(" for one of them, and leave render target 1 to the second color if the shader blends with two");
            } else if is_target {
                help.push_str(&text!(
                    ", or give one of them '{second}' to blend with both"
                ));
            }
            self.diags.push(d.help(help));
        }
        s.taken[output as usize].push(new);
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
            self.diags.push(Diag::unsupported(
                s.span,
                what,
                "pass fewer values, for example an index into a buffer",
            ));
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

    fn add_inputs(&mut self, s: &mut Shell, tree: &Tree, param: Option<usize>) {
        let mut leaves = List::new();
        tree.leaves(&mut leaves);
        let is_there = |l: &&Leaf| l.io.system.is_some() || has_values(s.stage, l.site);
        if let Some(wrong) = leaves.iter().copied().find(|l| !is_there(l)) {
            // All other parts of the parameter have the same fault.
            if !self.no_value(s, wrong) {
                return;
            }
        }
        for l in leaves {
            self.add_input(s, l, param);
        }
    }
    /// Gives the number of the output for each value.
    fn add_outputs(&mut self, s: &mut Shell, tree: &Tree) -> List<usize> {
        let mut leaves = List::new();
        tree.leaves(&mut leaves);
        leaves.into_iter().map(|l| self.add_output(s, l)).collect()
    }
    fn add_input(&mut self, s: &mut Shell, l: &Leaf, param: Option<usize>) {
        let hlsl = self.platform.lang.is_d3d();
        if let Some(x) = l.io.system {
            if !has_system(self.platform, x, s.stage, l.site) {
                // A struct that two stages share holds what only the first of them has, and the second need not read it.
                // [`settle_absent`] says later whether it does, and until then only numbers can stand for it.
                let numbers = match self.m.types.get(l.ty) {
                    Type::Array { elem, .. } => elem,
                    _ => l.ty,
                };
                if l.site != Site::Input || self.m.types.get(numbers).width().is_none() {
                    self.no_system(s, x, l.site, l.at);
                }
                return;
            }
            let group = param.filter(|_| hlsl);
            let all = hardware(self.platform, x);
            for &h in &all {
                self.check_version(h, l.at);
                let named = (all.len() == 1).then_some(l);
                self.add_system(s, h, l.site, named, group, l.each);
            }
            self.check_type(s, x, l, false);
            return;
        }
        s.inputs.push(Slot {
            ty: self.passed(l.ty, false),
            name: l.name.clone(),
            io: l.io,
            each: l.each,
            group: match (self.is_global(), hlsl) {
                (true, _) => None,
                (false, true) => param,
                // Metal has one struct for everything that comes from the stage before.
                (false, false) => Some(0),
            },
            span: l.at,
            at: At::Open,
        });
    }
    /// Reports a value that only a later version of the target has than the host allows.
    fn check_version(&mut self, x: System, at: Span) {
        let since = versions::of_system(self.platform.lang, x);
        if !self.platform.allows(since) {
            let what = text!("'{}'", x.name());
            self.diags.push(self.platform.too_old(since, &what, at));
        }
    }
    /// Asks the hardware for a value, unless that has been done.
    fn add_system(
        &mut self,
        s: &mut Shell,
        x: System,
        site: Site,
        declared: Option<&Leaf>,
        group: Option<usize>,
        each: u32,
    ) {
        let key = key(x, &declared.map_or(Io::default(), |d| d.io), each);
        if s.systems.contains_key(&key) {
            return;
        }
        if !has_system(self.platform, x, s.stage, site) {
            self.no_system(s, x, site, declared.map_or(Span::NONE, |d| d.at));
            return;
        }
        let own = declared.map_or_else(|| self.m.types.scalar(Scalar::U32), |d| d.ty);
        let mut ty = self.type_of_system(x, own);
        let has_two = self.platform.lang.is_d3d()
            && x == System::DomainLocation
            && self.m.entries[s.id].setup.domain != Some(Domain::Triangle);
        if has_two {
            // Only a triangle has a third number in Direct3D. Vulkan gives a zero there.
            ty = self.m.types.vector(Scalar::F32, 2);
        }
        let mut io = declared.map_or_else(|| system_io(self.names, x), |d| d.io);
        io.system = Some(x);
        if x == System::Barycentrics && self.platform.lang.is_d3d() {
            // With and without perspective they are two inputs, which the source need not number.
            let of_same = |i: &&Slot| i.io.system == Some(x);
            let others: List<u32> = s
                .inputs
                .iter()
                .filter(of_same)
                .map(|i| i.io.index)
                .collect();
            while others.contains(&io.index) {
                io.index = io.index.wrapping_add(1);
            }
        }
        s.systems.insert(key, s.inputs.len());
        s.inputs.push(Slot {
            ty,
            name: declared.map_or_else(|| x.name().into(), |d| d.name.clone()),
            io,
            each,
            group,
            span: declared.map_or(Span::NONE, |d| d.at),
            at: At::Open,
        });
    }
    /// Reports a value of the hardware in a place where the target has none.
    fn no_system(&mut self, s: &Shell, x: System, site: Site, at: Span) {
        let d = no_system(self.platform, (s.stage, s.span), x, site, at);
        self.diags.push(d);
    }
    /// Reports a value of the program in a place where no shader has any, and says whether the target takes it nevertheless.
    fn no_value(&mut self, s: &Shell, l: &Leaf) -> bool {
        let (name, shader) = (called(&l.name), s.stage.title());
        let (what, help) = match (l.site, s.stage) {
            (Site::Fold, _) => (
                text!("the function that runs once for a patch cannot receive {name}"),
                "take the points as an 'InputPatch' or 'OutputPatch', and read it there",
            ),
            (_, Stage::Hull) => (
                text!("{shader} cannot receive {name}, because only the points have values"),
                "take the points as an 'InputPatch', and read it there",
            ),
            (_, Stage::Geometry) => (
                text!("{shader} cannot receive {name}, because only the vertices have values"),
                "take the vertices as an array, and read it there",
            ),
            (_, Stage::Mesh) => (
                text!("{shader} cannot receive {name}, because no stage gives it"),
                "put it into the payload of the amplification shader, or write 'uniform' in front of it if the host sets it",
            ),
            _ => (
                text!("{shader} cannot receive {name}, because no stage gives it"),
                "write 'uniform' in front of it if the host sets it",
            ),
        };
        let code = match l.site {
            Site::Fold => FOLD_INPUT,
            _ => 39028,
        };
        // A module of SPIR-V can declare it. Its value means nothing then, but the rest of the shader works.
        let is_first = matches!(s.stage, Stage::Compute | Stage::Amplification | Stage::Mesh);
        let is_taken = is_first && self.platform.lang == Lang::Spirv;
        let mut d = placed(s.span, code, l.at, what, help);
        if is_taken {
            d.severity = Severity::Warning;
        }
        self.diags.push(d);
        is_taken
    }
    /// Reports an `out` parameter or a result that no other stage would receive.
    fn no_output(&mut self, s: &Shell, param: Option<Span>) {
        let help = match s.stage {
            Stage::Geometry => "append it to the stream as a part of the vertices",
            Stage::Mesh => "put it into the vertices or primitives of the mesh",
            _ => "write it into a buffer, such as an 'RWStructuredBuffer'",
        };
        match param {
            Some(at) => {
                let what = text!("the {} stage has no 'out' parameters", s.stage.name());
                self.misplaced(s, NO_OUTPUT, at, what, help);
            }
            None => {
                let what = text!("{} cannot return a value", s.stage.title());
                let d = Diag::error(NO_OUTPUT, s.span, what).here("no stage receives its result");
                self.diags.push(d.help(help));
            }
        }
    }
    fn misplaced(&mut self, s: &Shell, code: u32, at: Span, what: Text, help: &str) {
        self.diags.push(placed(s.span, code, at, what, help));
    }
    /// The type in which the target passes a value of the program, or has it in a render target.
    fn passed(&mut self, ty: TypeId, is_colour: bool) -> TypeId {
        let lang = self.platform.lang;
        let t = match self.m.types.get(ty) {
            Type::Array { elem, len, .. } => {
                return match self.passed(elem, is_colour) {
                    new if new == elem => ty,
                    new => self.m.types.array(new, len),
                };
            }
            // No variable between stages can be a pointer, but its number can go there.
            Type::Ptr { .. } => {
                let number = self.m.types.scalar(Scalar::U64);
                return self.passed(number, is_colour);
            }
            t => t,
        };
        let new = match t.scalar() {
            Some(Scalar::Bool) if !lang.is_d3d() => Scalar::U32,
            // Vulkan has no such variables, and Metal has no such render targets.
            Some(Scalar::I8) if lang.is_khronos() || is_colour => Scalar::I32,
            Some(Scalar::U8) if lang.is_khronos() || is_colour => Scalar::U32,
            // Only Khronos has variables with numbers of 64 bits. The halves fit into the registers of the others.
            Some(s) if s.bits() == 64 && !lang.is_khronos() => {
                return self.m.types.vector(Scalar::U32, 2 * t.width().unwrap_or(1));
            }
            _ => return ty,
        };
        self.m.types.with_scalar(ty, new)
    }
    /// The type in which the target has a value of the hardware.
    fn type_of_system(&mut self, x: System, declared: TypeId) -> TypeId {
        if let Some(t) = system_type(self.platform, x) {
            return self.m.types.add(t);
        }
        match x {
            System::Target => self.passed(declared, true),
            System::ClipDistance | System::CullDistance => {
                with_numbers(&mut self.m.types, declared, Scalar::F32)
            }
            _ => self.factors(x, declared).unwrap_or(declared),
        }
    }
    /// Checks that a value of the hardware can become one of the type that the program declares.
    fn check_type(&mut self, s: &Shell, x: System, l: &Leaf, output: bool) {
        if let Some(n) = most_factors(self.platform, x) {
            self.check_factors(s, x, l, n);
        }
        if x == System::Target {
            self.check_colour(s, l);
        }
        let declared = self.m.types.get(l.ty);
        if system_type(self.platform, x).is_some_and(|t| !converts(t, declared, output)) {
            self.misfit(s, x, l.at);
        }
    }
    /// Reports a declaration whose type cannot take the value of the hardware.
    fn misfit(&mut self, s: &Shell, x: System, at: Span) {
        let Some(t) = system_type(self.platform, x) else {
            return;
        };
        let (name, is) = (x.name(), type_name(t));
        let what = text!("'{name}' has the type '{is}', and the type in the program does not fit");
        self.misplaced(s, 55203, at, what, &text!("declare it as '{is}'"));
    }
    /// Reports numbers of 64 bits in a render target. Only Vulkan has formats with them.
    fn check_colour(&mut self, s: &Shell, l: &Leaf) {
        let ty = innermost(&self.m.types, l.ty);
        let t = self.m.types.get(ty);
        let fits = match t.scalar() {
            Some(Scalar::F64) => Some(Scalar::F32),
            Some(Scalar::I64) => Some(Scalar::I32),
            Some(Scalar::U64) => Some(Scalar::U32),
            None => None,
            _ => return,
        };
        if self.platform.lang == Lang::Spirv {
            return;
        }
        let (is, way) = match fits {
            Some(s) => {
                let fits = self.m.types.with_scalar(ty, s);
                let fits = type_name(self.m.types.get(fits));
                let way = text!("convert it to '{fits}'");
                (text!("'{}'", type_name(t)), way)
            }
            None => ("a pointer".into(), "write its two halves as 'uint2'".into()),
        };
        let what = text!("{is} is too wide for a render target");
        let help = text!("a render target holds numbers of at most 32 bits, so {way}");
        self.misplaced(s, 38051, l.at, what, &help);
    }
    /// Reports a number that should say at which factor of tessellation a declaration begins.
    ///
    /// The target has one array of them, and a declaration always begins with the first one, so the others would be lost or read from the wrong place.
    /// The number of a declaration that has all factors of the domain changes nothing.
    fn refuses_some_factors(&mut self, s: &Shell, x: System, n: u32, ty: TypeId, at: Span) -> bool {
        let domain = self.m.entries[s.id].setup.domain;
        let all = match (x, domain) {
            (System::TessFactor, Some(Domain::Isoline)) => 2,
            (System::TessFactor, Some(Domain::Triangle)) => 3,
            (System::TessFactor, _) => MOST_EDGES,
            (System::InsideTessFactor, Some(Domain::Triangle)) => 1,
            (System::InsideTessFactor, _) => 2,
            _ => return false,
        };
        if n == 0 || count_numbers(&self.m.types, ty) >= all {
            return false;
        }
        let name = x.name();
        let what = text!(
            "'{name}{n}' names some of the factors of a patch, and the target has them only all together"
        );
        let help = text!("declare one array for all of them, 'float factors[{all}] : {name}'");
        self.misplaced(s, 55204, at, what, &help);
        true
    }
    /// Reports more factors of tessellation than any patch has.
    fn check_factors(&mut self, s: &Shell, x: System, l: &Leaf, most: u32) {
        let len = count_numbers(&self.m.types, l.ty);
        if len > most {
            let what = text!(
                "array size mismatch prevents conversion: {} has {len} elements here, and there are at most {most}",
                x.name()
            );
            let help = text!("give it no more than {most} elements");
            self.misplaced(s, 30024, l.at, what, &help);
        }
    }
    /// The type in which the target has factors of tessellation, where it is not the one of the program.
    fn factors(&mut self, x: System, declared: TypeId) -> Option<TypeId> {
        let types = &mut self.m.types;
        let float = types.scalar(Scalar::F32);
        if let Some(most) = most_factors(self.platform, x) {
            return Some(types.array(float, most));
        }
        let len = count_numbers(types, declared);
        // The emitter reports more factors than any patch has.
        if !is_factor(x) || len > MOST_EDGES {
            return None;
        }
        let elem = innermost(types, declared);
        let elem = match types.get(elem).scalar() {
            Some(s) if s.is_float() && s.bits() <= 32 => types.scalar(s),
            // Direct3D has factors only as `float`.
            _ => float,
        };
        // DXC takes only a function that gives an array of them for the one that runs for a patch.
        let ty = match types.get(declared) {
            Type::Scalar(_) => elem,
            _ => types.array(elem, len),
        };
        (ty != declared).then_some(ty)
    }
    /// Gives the number of the output that passes the value.
    fn add_output(&mut self, s: &mut Shell, l: &Leaf) -> usize {
        let is_colour = is_colour(s, l.site);
        let mut ty = self.passed(l.ty, is_colour);
        if is_colour && l.io.system.is_none() {
            self.check_colour(s, l);
        }
        if let Some(x) = l.io.system {
            if !has_system(self.platform, x, s.stage, l.site) {
                self.no_system(s, x, l.site, l.at);
                return 0;
            }
            self.check_version(x, l.at);
            self.check_type(s, x, l, true);
            ty = self.type_of_system(x, l.ty);
            if x == System::ClipDistance && self.merges_distances() {
                return self.add_distances(s, l);
            }
            let is_same = |o: &Slot| o.is_same_system(&l.io, l.each);
            if let Some(same) = s.outputs.iter().position(is_same) {
                let first = &s.outputs[same];
                let other = Passed::new(&first.name, first.span);
                let value = Passed::new(&l.name, l.at);
                let what = shared_semantic(&other.name, &l.name, x.name());
                let why = text!(
                    "only {} counts, because it is written last",
                    called(&l.name)
                );
                let d = about_both(s, &value, &other, Some(why), |place| {
                    Diag::new(Severity::Warning, SHARED_SEMANTIC, place, what)
                });
                self.diags.push(d.help("remove the other one"));
                return same;
            }
        }
        s.outputs.push(Slot {
            ty,
            name: l.name.clone(),
            io: l.io,
            each: l.each,
            group: None,
            span: l.at,
            at: At::Open,
        });
        s.outputs.len() - 1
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
                self.platform.lang.title()
            ),
        )
        .here("this entry point gives none")
        .help("add an output with the semantic 'SV_Position'");
        self.diags.push(d);
    }
    /// Whether the distances are one member of a struct. Other targets with an array for all have it as a variable.
    fn merges_distances(&self) -> bool {
        matches!(self.platform.lang, Lang::Metal | Lang::Wgsl)
    }
    /// Makes room for more distances in the one array that holds them all, and gives its number.
    fn add_distances(&mut self, s: &mut Shell, l: &Leaf) -> usize {
        let more = count_numbers(&self.m.types, l.ty);
        let float = self.m.types.scalar(Scalar::F32);
        let is_same = |o: &Slot| o.io.system == Some(System::ClipDistance);
        let place = s.outputs.iter().position(is_same);
        let before = place.map_or(0, |k| count_numbers(&self.m.types, s.outputs[k].ty));
        let len = self.count_distances(s, before, more, l.at);
        match place {
            Some(k) => {
                s.outputs[k].ty = self.m.types.array(float, len);
                k
            }
            None => {
                let ty = self.m.types.array(float, more);
                s.outputs.push(Slot {
                    ty,
                    name: l.name.clone(),
                    io: Io { index: 0, ..l.io },
                    each: l.each,
                    group: None,
                    span: l.at,
                    at: At::Open,
                });
                s.outputs.len() - 1
            }
        }
    }
    /// Adds a number of distances to those before them, and says so when a target has no room for them.
    fn count_distances(&mut self, s: &Shell, before: u32, more: u32, at: Span) -> u32 {
        let len = before.saturating_add(more);
        if before > ROOM || len <= ROOM {
            return len;
        }
        let help = "leave out some of the planes, or discard pixels in the fragment shader";
        match self.platform.lang {
            Lang::Glsl | Lang::Wgsl => {
                let what =
                    text!("a vertex has room for {ROOM} distances to planes, and these are more");
                self.misplaced(s, 55204, at, what, help);
            }
            Lang::Spirv => {
                let what =
                    text!("only some devices have room for more than {ROOM} distances to planes");
                self.diags
                    .push(Diag::warning(55204, at.or(s.span), what).help(help));
            }
            // Direct3D counts registers, as for every other value.
            _ => {}
        }
        len
    }
    /// Puts the distances of a kind into one variable, in the order of their numbers.
    ///
    /// The stages may declare them in different orders and use only some.
    /// So this looks at all of them, before those that nothing uses disappear.
    fn place_distances(&mut self, s: &Shell, kind: GlobalKind, slots: &mut [Slot]) {
        let mut both = 0;
        for x in [System::ClipDistance, System::CullDistance] {
            let is_kind = |k: &usize| slots[*k].io.system == Some(x);
            let mut own: List<usize> = (0..slots.len()).filter(is_kind).collect();
            own.sort_by_key(|k| slots[*k].io.index);
            let Some(&first) = own.first() else { continue };
            let mut len = 0;
            let mut parts = List::new();
            for k in own {
                parts.push((k, len));
                len = u32::saturating_add(len, count_numbers(&self.m.types, slots[k].ty));
            }
            if len > MOST_DISTANCES {
                let what = text!("more than {MOST_DISTANCES} numbers in {}", x.name());
                self.diags
                    .push(Diag::unsupported(s.span, what, "use fewer planes"));
                return;
            }
            for &(k, _) in &parts {
                let more = count_numbers(&self.m.types, slots[k].ty);
                both = self.count_distances(s, both, more, slots[k].span);
            }
            let float = self.m.types.scalar(Scalar::F32);
            let all = self.m.types.array(float, len);
            let ty = self.each(all, slots[first].each);
            let io = Io {
                index: 0,
                ..slots[first].io
            };
            let g = self.global(x.name(), ty, kind, Some(io));
            self.m.globals[g].entry = Some(s.id);
            for (k, at) in parts {
                slots[k].at = match slots[k].ty == all {
                    true => At::Global(g),
                    false => At::Part(g, at),
                };
            }
        }
    }

    /// Decides whether each input is a global, a parameter or a field, and gives the parameters.
    fn place_inputs(
        &mut self,
        s: &mut Shell,
        part: &Part,
        out: &mut List<Param>,
        tys: &mut List<TypeId>,
    ) {
        let params = &part.params;
        if self.is_global() {
            let mut inputs = core::mem::take(&mut s.inputs);
            self.place_distances(s, GlobalKind::Input, &mut inputs);
            s.inputs = inputs;
            for k in 0..s.inputs.len() {
                let i = &s.inputs[k];
                if !matches!(i.at, At::Open) {
                    continue;
                }
                let (name, ty, io, span) = (i.name.clone(), i.ty, i.io, i.span);
                let ty = self.each(ty, i.each);
                let shared = io.system.filter(|_| i.each == 0);
                let shared = shared.and_then(|x| self.shared.get(&x)).copied();
                let g = match shared {
                    Some(g) => g,
                    None => {
                        let g = self.global(&name, ty, GlobalKind::Input, Some(io));
                        self.m.globals[g].entry = Some(s.id);
                        self.m.globals[g].span = span;
                        g
                    }
                };
                s.inputs[k].at = At::Global(g);
            }
            return;
        }
        let mut done: Map<usize, usize> = Map::new();
        for k in 0..s.inputs.len() {
            let each = s.inputs[k].each;
            let Some(group) = s.inputs[k].group else {
                let i = &mut s.inputs[k];
                i.at = At::Param(out.len());
                tys.push(self.each(s.inputs[k].ty, each));
                let i = &s.inputs[k];
                let name = self.names.add(&i.name.replace('.', "_"));
                let of = params.iter().find(|p| each != 0 && p.name == name);
                out.push(Param {
                    name,
                    loc: of.map_or(Loc::NONE, |p| p.loc),
                    io: Some(i.io),
                    patch: of.and_then(|p| p.patch),
                    ..Param::default()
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
            let source = of.map(|k| match part.args[k] {
                Arg::Each { .. } => self.m.types.get(part.tys[k]),
                _ => Type::Array {
                    elem: part.tys[k],
                    len: 0,
                    stride: 0,
                },
            });
            let source = source.and_then(|t| match t {
                Type::Array { elem, .. } => Some(elem),
                _ => None,
            });
            let name = match source.map(|t| self.m.types.get(t)) {
                Some(Type::Struct(d)) => self.m.structs[d].name,
                _ => self.names.add(&text!("{}_Input", s.name)),
            };
            let members: List<usize> = (0..s.inputs.len())
                .filter(|k| s.inputs[*k].group == Some(group))
                .collect();
            let fields = members
                .iter()
                .map(|k| &s.inputs[*k])
                .map(|i| (i.name.clone(), i.ty, i.io))
                .collect();
            let ty = self.struct_for(s, source, name, fields);
            tys.push(self.each(ty, each));
            for (f, k) in members.iter().enumerate() {
                s.inputs[*k].at = At::Field(param, f as u32);
            }
            let name = of.map_or_else(|| self.names.add("input"), |k| params[k].name);
            out.push(Param {
                name,
                loc: of.map_or(Loc::NONE, |k| params[k].loc),
                patch: of.and_then(|k| params[k].patch),
                ..Param::default()
            });
        }
    }
    fn each(&mut self, ty: TypeId, n: u32) -> TypeId {
        match n {
            0 => ty,
            _ => self.m.types.array(ty, n),
        }
    }
    /// The struct that takes the place of one of the source.
    fn struct_for(
        &mut self,
        s: &mut Shell,
        source: Option<TypeId>,
        name: Name,
        fields: List<(Text, TypeId, Io)>,
    ) -> TypeId {
        let ty = self.struct_of(name, fields, s.span);
        let Some(source) = source.filter(|_| self.platform.lang.is_d3d()) else {
            return ty;
        };
        // The functions of a hull shader and streams of the same vertices have to share one.
        // Two parameters of one function cannot, because each of their values has a number of its own.
        // A single value has the name of its parameter, which the functions choose for themselves.
        let fields = |t: TypeId| match self.m.types.get(t) {
            Type::Struct(d) => &self.m.structs[d].fields[..],
            _ => &[],
        };
        let is_same = |t: TypeId| {
            let (a, b) = (fields(t), fields(ty));
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a.ty, a.io) == (b.ty, b.io))
        };
        let all = s.structs.get_or_insert_with(source, List::new);
        if let Some(&same) = all.iter().find(|&&t| is_same(t)) {
            return same;
        }
        all.push(ty);
        ty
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
            outside: None,
            keeps: false,
            declared: None,
            span,
            note: None,
        });
        self.m.types.add(Type::Struct(s))
    }
    /// Decides where the outputs go, and gives the result of the new function.
    fn place_outputs(&mut self, s: &mut Shell, of: Option<TypeId>) -> (TypeId, Option<Io>) {
        let void = self.m.types.add(Type::Void);
        if self.is_global() {
            let mut outputs = core::mem::take(&mut s.outputs);
            self.place_output_globals(s, &mut outputs);
            s.outputs = outputs;
            return (void, None);
        }
        match &s.outputs[..] {
            [] => (void, None),
            // No function of a text can give an array.
            [one]
                if !matches!(self.m.types.get(one.ty), Type::Array { .. })
                    && !of.is_some_and(|t| !matches!(self.m.types.get(t), Type::Struct(_))) =>
            {
                (one.ty, Some(one.io))
            }
            all => {
                let fields = all.iter().map(|o| (o.name.clone(), o.ty, o.io)).collect();
                let name = match of.map(|t| self.m.types.get(t)) {
                    Some(Type::Struct(d)) => self.m.structs[d].name,
                    _ => self.names.add(&text!("{}_Result", s.name)),
                };
                (self.struct_for(s, of, name, fields), None)
            }
        }
    }
    fn place_output_globals(&mut self, s: &Shell, slots: &mut [Slot]) {
        self.place_distances(s, GlobalKind::Output, slots);
        for o in slots {
            if matches!(o.at, At::Open) {
                let ty = self.each(o.ty, o.each);
                let g = self.global(&o.name, ty, GlobalKind::Output, Some(o.io));
                self.m.globals[g].entry = Some(s.id);
                self.m.globals[g].span = o.span;
                o.at = At::Global(g);
            }
        }
    }
    /// Decides where the vertices and primitives go that the stage makes.
    fn place_piles(
        &mut self,
        s: &mut Shell,
        part: &mut Part,
        params: &mut List<Param>,
        tys: &mut List<TypeId>,
    ) {
        if self.is_global() && s.stage == Stage::Geometry {
            let mut streams = part.args.iter().filter(|a| matches!(a, Arg::Outlet(_)));
            if streams.nth(1).is_some() {
                let what = "a geometry shader with more than one stream";
                self.diags.push(Diag::unsupported(
                    s.span,
                    what,
                    "write a shader for each stream",
                ));
            }
        }
        for (k, a) in part.args.iter_mut().enumerate() {
            let Arg::Outlet(pile) = a else { continue };
            if self.is_global() {
                self.place_output_globals(s, &mut pile.slots);
                continue;
            }
            let is_bare = pile.slots.is_empty();
            let is_position = |o: &Slot| o.io.system == Some(System::Position);
            if self.platform.lang == Lang::Metal
                && pile.kind == Outlet::Vertices
                && !pile.slots.iter().any(is_position)
            {
                let what = "mesh without positions";
                let d = Diag::absent(s.span, self.platform.lang.title(), what);
                self.diags
                    .push(d.help("give the vertices a member with 'SV_Position'"));
            } else if is_bare && pile.kind.is_stream() {
                let what = "a geometry shader for Direct3D whose vertices have no members";
                let help = "give the vertices a member, for example one with 'SV_Position'";
                self.diags.push(Diag::unsupported(s.span, what, help));
            }
            if is_bare {
                // Vertices and primitives of a mesh without members are nothing but a number, which `SetMeshOutputCounts` says.
                continue;
            }
            // Metal puts the meaning of a value on the member of a struct, and DXC fails without one.
            let bare = pile.slots.first();
            let bare = bare.filter(|_| pile.kind == Outlet::Indices);
            let io = bare.map(|one| one.io);
            let one = match (bare, &pile.slots[..]) {
                (Some(one), _) => one.ty,
                (None, slots) => {
                    let fields = slots.iter().map(|o| (o.name.clone(), o.ty, o.io)).collect();
                    let source = pile.tree.ty();
                    let name = match self.m.types.get(source) {
                        Type::Struct(d) => self.m.structs[d].name,
                        _ => self.names.add(&text!("{}_Result", s.name)),
                    };
                    self.struct_for(s, Some(source), name, fields)
                }
            };
            let of = match self.m.types.get(pile.ty) {
                Type::Outlet { of, .. } => match self.m.types.get(of) {
                    Type::Array { len, .. } if !pile.kind.is_stream() => {
                        let len = self.room(s, pile.kind, len);
                        self.m.types.array(one, len)
                    }
                    _ => one,
                },
                _ => one,
            };
            pile.param = Some((one, params.len()));
            let kind = pile.kind;
            tys.push(self.m.types.add(Type::Outlet { of, kind }));
            params.push(Param {
                name: part.params[k].name,
                loc: part.params[k].loc,
                io,
                ..Param::default()
            });
        }
    }
    /// Gives the payload a parameter where it is one, and tells where an amplification shader puts its own.
    fn place_payload(
        &mut self,
        part: &mut Part,
        params: &mut List<Param>,
        tys: &mut List<TypeId>,
    ) -> Option<Payload> {
        let metal = self.platform.lang == Lang::Metal;
        let mut io = system_io(self.names, System::MeshPayload);
        io.system = Some(System::MeshPayload);
        for (k, a) in part.args.iter_mut().enumerate() {
            let Arg::Payload(at @ At::Open) = a else {
                continue;
            };
            *at = At::Param(params.len());
            tys.push(match self.platform.lang {
                // It gives the address.
                Lang::Metal => self.m.types.ptr(part.tys[k], Space::Payload),
                Lang::Hlsl | Lang::Dxil => self.payload_struct(part.tys[k]),
                _ => part.tys[k],
            });
            params.push(Param {
                name: part.params[k].name,
                loc: part.params[k].loc,
                mode: if metal { Mode::Ref } else { Mode::In },
                io: Some(io),
                ..Param::default()
            });
        }
        let (own, to) = self.sent(part.func)?;
        if !metal {
            return Some(self.place_of_sent(own, to));
        }
        let k = params.len();
        tys.push(self.m.types.ptr(to, Space::Payload));
        params.push(Param {
            name: self.names.add("payload_out"),
            mode: Mode::Ref,
            io: Some(io),
            ..Param::default()
        });
        Some(Payload::Param(k))
    }
    /// Gives the data for meshes its place in the exported functions of GLSL that start them.
    ///
    /// A shader has only one such place, so all functions that a shader could call share it.
    /// Direct3D takes the data from any variable of such a function, and Metal has no such functions.
    fn exported_payloads(&mut self) {
        if !self.platform.lang.is_khronos() {
            return;
        }
        let exported = self.m.funcs.iter().filter(|(_, f)| f.inline.is_exported());
        let exported: List<FuncId> = exported.map(|(f, _)| f).collect();
        let mut place: Option<(GlobalId, FuncId)> = None;
        for f in exported {
            let Some((own, ty)) = self.sent(f) else {
                continue;
            };
            let to = match place {
                Some((g, _)) if self.m.globals[g].ty == ty => g,
                Some((_, first)) => {
                    let (span, first) = (self.m.funcs[f].span, self.m.funcs[first].span);
                    let what = "the exported functions of a file in GLSL can hand only one type of data to mesh shaders";
                    self.diags.push(
                        Diag::error(55204, span, what)
                            .here("this one hands on another type")
                            .note(first, "this is the first one")
                            .help("put what both need into one struct, or compile them apart"),
                    );
                    continue;
                }
                None => match self.place_of_sent(own, ty) {
                    Payload::Global(g) => g,
                    _ => continue,
                },
            };
            place.get_or_insert((to, f));
            let (mut t, funcs) = split(self.m);
            funcs[f].body = Copier::run(&funcs[f].body, &mut Sends { t: &mut t, to });
        }
    }
    /// What a function gives to the meshes that it starts, which is a variable or something else, and the type of that.
    fn sent(&mut self, func: FuncId) -> Option<(Option<GlobalId>, TypeId)> {
        // The type of what it gives is that of what the call names.
        let body = &self.m.funcs[func].body;
        let mut all = body.order.as_slice().iter().map(|i| (i, &body.insts[*i]));
        let (&call, _) = all.find(|(_, i)| i.op == Op::DispatchMesh)?;
        let address = body.args(call)[3];
        let own = address
            .as_const::<ConstId>()
            .and_then(|c| match self.m.consts.get(c) {
                Const::Global(g) => Some(*g),
                _ => None,
            });
        let ptr = match address.as_value() {
            Some(v) => body.values[v],
            None => self.m.const_type(
                address
                    .as_const()
                    .expect("an operand is a value or a constant"),
            ),
        };
        match self.m.types.get(ptr) {
            Type::Ptr { to, .. } => Some((own, to)),
            _ => None,
        }
    }
    /// Where the targets with a variable for it have what [`Context::sent`] finds.
    fn place_of_sent(&mut self, own: Option<GlobalId>, to: TypeId) -> Payload {
        let name = own.map(|g| self.m.globals[g].name);
        let name = name.unwrap_or_else(|| self.names.add("payload"));
        if !self.platform.lang.is_d3d() {
            return match own.is_some_and(|g| self.m.globals[g].space == Space::Payload) {
                true => Payload::Own,
                false => Payload::Global(self.payload_global(name, to)),
            };
        }
        // It has to be a variable of the group there, and a struct.
        let ty = self.payload_struct(to);
        let is_shared = own.is_some_and(|g| self.m.globals[g].kind == GlobalKind::Shared);
        if is_shared && ty == to {
            return Payload::Own;
        }
        let g = self.payload_global(name, ty);
        self.m.globals[g].space = Space::Shared;
        Payload::Global(g)
    }
    /// What Direct3D passes to meshes, which has to be a struct.
    fn payload_struct(&mut self, of: TypeId) -> TypeId {
        match self.m.types.get(of) {
            Type::Struct(_) => of,
            _ => struct_for(self.m, self.names, of),
        }
    }
}

/// Where an amplification shader leaves what it gives to mesh shaders.
#[derive(Clone, Copy)]
pub enum Payload {
    /// Where it is.
    Own,
    /// It is copied there before the mesh shaders start.
    Global(GlobalId),
    Param(usize),
}

/// What the parts of an entry point share while they are built.
pub struct Piles<'a> {
    pub names: &'a mut Names,
    pub diags: &'a mut Diags,
    pub payload: Option<Payload>,
    /// Whether a group has one thread, which never waits for others.
    pub is_alone: bool,
}

/// The place in a type during [`Context::walk`].
struct Walk {
    how: How,
    /// The semantic of something around the present place, for its next value.
    inherited: Option<Io>,
    /// Whether the value before has the last number that there is.
    is_past: bool,
    /// Whether the source writes the number of the next value, and it does not follow from another one.
    is_written: bool,
    /// What the declarations around the present place say about all values in them.
    words: Io,
    path: List<u32>,
    /// Where the field is declared that has the semantic of the present place.
    at: Span,
}

/// What the declaration of a value and those around it say together.
fn below(own: &Io, outer: &Io) -> Io {
    Io {
        interp: own.interp.below(outer.interp),
        invariant: own.invariant || outer.invariant,
        ..Io::default()
    }
}

/// Whether the groups of two entry points have one size, which a function that both call can name.
///
/// What the host sets is one size only for entry points with the same name, stage and constants, as the copies of a generic function have.
/// Others get sizes of their own, even where one declaration of GLSL gives all of them the same constants.
/// That costs a variable but is never wrong, because each of them puts its own constants there.
fn is_one_size(a: &EntryPoint, b: &EntryPoint) -> bool {
    let is_copy = (a.name, a.stage) == (b.name, b.stage);
    a.threads.iter().zip(&b.threads).all(|pair| match pair {
        (Count::Known(a), Count::Known(b)) => a == b,
        (Count::Constant(a, _), Count::Constant(b, _)) => is_copy && a == b,
        _ => false,
    })
}

/// A mistake in what an entry point takes or gives.
fn placed(shader: Span, code: u32, at: Span, what: Text, help: &str) -> Diag {
    Diag::error(code, at.or(shader), what)
        .because(shader, "this entry point uses it")
        .help(help)
}

/// Says that the target has no such value of the hardware in this place. `shader` is where the entry point is declared.
fn no_system(
    platform: &Platform,
    (stage, shader): (Stage, Span),
    x: System,
    site: Site,
    at: Span,
) -> Diag {
    let (name, lang) = (x.name(), platform.lang.title());
    let title = stage.title();
    let place = match (site, stage) {
        (Site::Input, _) => text!("an input of {title}"),
        (Site::Corner, Stage::Geometry) => text!("a value of each vertex that {title} takes"),
        (Site::Corner, _) => text!("a value of each point that {title} takes"),
        (Site::Fold, _) => "an input of the function that runs once for a patch".into(),
        (Site::Output, Stage::Hull) => text!("a value of each point that {title} gives"),
        (Site::Output, Stage::Mesh) => "a value of each vertex of a mesh".into(),
        (Site::Output, _) => text!("an output of {title}"),
        (Site::Patch, _) => "a value of a whole patch".into(),
        (Site::Primitive, _) => "a value of each primitive of a mesh".into(),
    };
    let has = |l: &Lang| has_system(&Platform::new(*l), x, stage, site);
    let what = match Lang::ALL.iter().any(has) {
        true => text!("'{name}' is not supported as {place} for {lang}"),
        false => text!("'{name}' cannot be {place}"),
    };
    let help = match other_site(platform, x, stage, site) {
        Some(Site::Input) if site == Site::Fold => {
            "take it as a parameter of the entry point, which runs once for each point"
        }
        Some(Site::Input) => {
            "take it as a parameter of the entry point, because it is the same for all of them"
        }
        Some(Site::Corner) if stage == Stage::Geometry => {
            "take it from the vertices, because each has its own"
        }
        Some(Site::Corner) => "take it from the points, because each has its own",
        Some(Site::Patch) => "return it from the function that runs once for a patch",
        Some(Site::Primitive) => "move it into the struct of an 'out primitives' parameter",
        Some(_) => "move it to the vertices, because each has its own",
        None if site == Site::Patch => "give it a semantic of its own, without 'SV_'",
        None if site == Site::Input && is_given_before(x, stage) => {
            "hand on the same number in a field with a semantic of your own, and read that one here"
        }
        None => "remove it, or select it with '__target_switch' for the targets that have it",
    };
    let code = match site {
        Site::Fold => FOLD_INPUT,
        _ => 55202,
    };
    placed(shader, code, at, what, help)
}

/// Whether the stage before can have given this to the hardware.
fn is_given_before(x: System, stage: Stage) -> bool {
    let gives = |l: &Lang| has_system(&Platform::new(*l), x, Stage::Vertex, Site::Output);
    stage == Stage::Fragment && Lang::ALL.iter().any(gives)
}

/// Reports the inputs that the target does not have and that the shader reads, and lets go of the others.
///
/// Only the code that is left tells this, so what has no use has to be gone.
pub fn settle_absent(m: &mut Module<Mono>, platform: &Platform, diags: &mut Diags) {
    let mut unread: List<(FuncId, ValueId)> = List::new();
    for (_, e) in m.entries.iter() {
        let f = &m.funcs[e.func];
        for id in f.body.walk() {
            let i = &f.body.insts[id];
            let asked = System::ALL.get(i.data as usize);
            let Some(&x) = asked.filter(|_| i.op == Op::SystemValue) else {
                continue;
            };
            let v = i.results.at(0);
            let Some(reader) = reader(m, e.func, v) else {
                unread.push((e.func, v));
                continue;
            };
            let d = no_system(
                platform,
                (e.stage, f.span),
                x,
                Site::Input,
                Span::from(i.loc),
            );
            // What the source does not have itself has the place of the entry point.
            diags.push(match Span::from(reader).apart_from(f.span.start.into()) {
                Some(reader) => d.label(reader, "this reads it"),
                None => d,
            });
        }
    }
    let (mut t, funcs) = split(m);
    for (f, v) in unread {
        let b = &mut funcs[f].body;
        let none = Facts::<Mono>::undef(&mut t, b.values[v]);
        for &id in b.order.as_slice() {
            for a in b.args.slice_mut(b.insts[id].args) {
                if a.as_value() == Some(v) {
                    *a = none;
                }
            }
        }
    }
}

/// The place of the first instruction that reads a value.
///
/// A struct can go to a function as a whole, and that only reads the value when it looks at the field with it.
fn reader(m: &Module<Mono>, f: FuncId, v: ValueId) -> Option<Loc> {
    // The values that have it inside, with the numbers of the fields that lead to it. The last one is the outermost.
    let mut open: List<(FuncId, ValueId, List<u32>)> = List::from([(f, v, List::new())]);
    let mut seen = Set::new();
    while let Some(next) = open.pop() {
        if !seen.insert(next.clone()) {
            continue;
        }
        let (f, v, path) = next;
        let b = &m.funcs[f].body;
        for id in b.walk() {
            let i = &b.insts[id];
            let args = b.args(id).iter().enumerate();
            for (k, _) in args.filter(|(_, a)| a.as_value() == Some(v)) {
                let mut path = path.clone();
                let (f, v) = match i.op {
                    Op::Make => {
                        path.push(k as u32);
                        (f, i.results.at(0))
                    }
                    Op::Field => match path.pop() {
                        Some(field) if field == i.data => (f, i.results.at(0)),
                        Some(_) => continue,
                        None => return Some(i.loc),
                    },
                    Op::Call => {
                        let callee = FuncId(i.data);
                        (callee, m.funcs[callee].body.params().at(k))
                    }
                    // A debugger shows it, and the shader does the same without it.
                    Op::Tell => continue,
                    _ => return Some(i.loc),
                };
                open.push((f, v, path));
            }
        }
    }
    None
}

/// Reports that a value is in the way of another one, and shows both. `why` is what to say at the value.
///
/// One declaration can be passed twice, and then only the entry point has both.
fn about_both(
    s: &Shell,
    value: &Passed,
    other: &Passed,
    why: Option<Text>,
    new: impl FnOnce(Span) -> Diag,
) -> Diag {
    let shown = value.at.apart_from(other.at);
    let d = new(shown.unwrap_or(s.span));
    let d = match why {
        Some(why) => d.here(why),
        None if shown.is_some() => d,
        None => d.here("this entry point passes both"),
    };
    match shown {
        Some(_) => d.elsewhere(other.at, text!("this is {}", called(&other.name))),
        None => d,
    }
}

/// Whether what stands in this place is the same for one patch or for all its points.
fn is_of_patch(stage: Stage, site: Site) -> bool {
    site == Site::Patch || (stage, site) == (Stage::Domain, Site::Input)
}

/// Whether what stands in this place goes to the render targets.
fn is_colour(s: &Shell, site: Site) -> bool {
    (s.stage, site) == (Stage::Fragment, Site::Output)
}

/// Whether there can be several values of this kind, with different numbers.
fn has_number(x: System) -> bool {
    matches!(
        x,
        System::Target | System::ClipDistance | System::CullDistance
    )
}

/// What the program calls the value of a leaf, for messages.
fn called(name: &Text) -> Text {
    let own = match name.strip_prefix(RESULT) {
        // Behind it stands the name of the entry point.
        Some(rest) => rest.split_once('.').map_or("", |r| r.1),
        None => name,
    };
    if own.is_empty() {
        return "the result".into();
    }
    let mut out = Text::from("'");
    for (k, part) in own.split('.').enumerate() {
        match part.parse::<u32>() {
            Ok(n) => out.push_str(&text!("[{n}]")),
            Err(_) if k > 0 => out.push_str(&text!(".{part}")),
            Err(_) => out.push_str(part),
        }
    }
    out.push('\'');
    out
}

fn shared_semantic(a: &Text, b: &Text, semantic: &str) -> Text {
    text!(
        "{} and {} both have the semantic '{semantic}'",
        called(a),
        called(b)
    )
}

/// Barycentric coordinates are two values of the hardware, of which the declaration names one.
fn key(x: System, io: &Io, each: u32) -> Key {
    let linear = x == System::Barycentrics && io.interp.no_perspective;
    let number = if has_number(x) { io.index } else { 0 };
    (x, number, linear, each != 0)
}

fn is_factor(x: System) -> bool {
    matches!(x, System::TessFactor | System::InsideTessFactor)
}

/// The most edges that a patch has.
const MOST_EDGES: u32 = 4;

/// The length of the array in which the target has factors of tessellation, whatever the domain needs.
fn most_factors(p: &Platform, x: System) -> Option<u32> {
    match x {
        System::TessFactor if p.lang.is_khronos() => Some(MOST_EDGES),
        System::InsideTessFactor if p.lang.is_khronos() => Some(2),
        _ => None,
    }
}

/// A variable that a shader exchanges with the hardware or keeps for itself.
pub(crate) fn variable(name: Name, ty: TypeId, kind: GlobalKind, io: Option<Io>) -> Global {
    Global {
        format: Format::UNKNOWN,
        coherent: false,
        memory_words: MemoryWords::default(),
        exchange: None,
        is_kept: false,
        called: None,
        semantic: None,
        made: true,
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
    }
}

pub(crate) fn system_io(names: &mut Names, s: System) -> Io {
    Io {
        semantic: names.add(s.name()),
        system: Some(s),
        ..Io::default()
    }
}

/// Whether a semantic names a value of the hardware, which no stage can give under another name.
fn is_of_hardware(semantic: &str) -> bool {
    let start = semantic.as_bytes().get(..3);
    start.is_some_and(|s| s.eq_ignore_ascii_case(b"SV_"))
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

/// The number of scalars or vectors in an array, however deep.
fn elements(types: &Types, mut ty: TypeId) -> u32 {
    let mut n = 1u32;
    while let Type::Array { elem, len, .. } = types.get(ty) {
        n = n.saturating_mul(len);
        ty = elem;
    }
    n
}

/// What an array holds, however deep.
pub(crate) fn innermost(types: &Types, mut ty: TypeId) -> TypeId {
    while let Type::Array { elem, .. } = types.get(ty) {
        ty = elem;
    }
    ty
}

/// The same shape with other numbers.
fn with_numbers(types: &mut Types, ty: TypeId, s: Scalar) -> TypeId {
    match types.get(ty) {
        Type::Array { elem, len, .. } => {
            let elem = with_numbers(types, elem, s);
            types.array(elem, len)
        }
        _ => types.with_scalar(ty, s),
    }
}

/// The number of scalars in a scalar, a vector or an array of them, however deep.
fn count_numbers(types: &Types, ty: TypeId) -> u32 {
    let width = types.get(innermost(types, ty)).width().unwrap_or(1);
    elements(types, ty).saturating_mul(width)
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

pub fn type_name(t: Type) -> Text {
    match t {
        Type::Scalar(s) => s.name().into(),
        Type::Vector(s, n) => text!("{}{n}", s.name()),
        t => text!("{t:?}"),
    }
}

/// Builds the body of an entry point.
pub struct Inner<'a, 'b> {
    pub t: &'a mut Tables<'b>,
    pub platform: &'a Platform,
    pub s: &'a Shell,
    pub out: Builder<Mono>,
    /// The number of the first parameter of the entry point among those of the function that is built.
    pub first: usize,
    /// The vertex that is read, from an array of them.
    pub piece: Option<Val>,
    /// Whether outputs are read.
    pub back: bool,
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

fn int(t: &mut Tables<'_>, n: u32) -> Val {
    Val::constant(t.consts.add(Const::Scalar(Scalar::I32, n as u64)))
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
pub fn convert(t: &mut Tables<'_>, out: &mut Builder<Mono>, v: Val, want: TypeId) -> Val {
    let have = Facts::<Mono>::ty_of(t, out, v);
    if have == want {
        return v;
    }
    let (a, b) = (t.types.get(have), t.types.get(want));
    match (a, b) {
        (Type::Ptr { .. }, _) => {
            let number = t.types.scalar(Scalar::U64);
            let v = out.val(Op::PtrToInt, 0, &[v], number);
            return convert(t, out, v, want);
        }
        (_, Type::Ptr { .. }) => {
            let number = t.types.scalar(Scalar::U64);
            let v = convert(t, out, v, number);
            return out.val(Op::IntToPtr, 0, &[v], want);
        }
        _ if is_halves(a, b) || is_halves(b, a) => {
            return out.val(Op::BitCast, 0, &[v], want);
        }
        (
            Type::Array {
                elem: from, len, ..
            },
            Type::Array { elem: to, .. },
        ) if is_carried(t, have, want) => {
            let elems: List<Val> = (0..len)
                .map(|k| {
                    let k = Facts::<Mono>::uint(t, k);
                    let v = reduce::val(t, out, Op::Elem, 0, &[v, k], from);
                    convert(t, out, v, to)
                })
                .collect();
            return out.val(Op::Make, 0, &elems, want);
        }
        (Type::Matrix { .. }, Type::Matrix { .. }) => {
            return reduce::val(t, out, Op::Cast, 0, &[v], want);
        }
        _ => {}
    }
    if matches!(a, Type::Array { .. }) || matches!(b, Type::Array { .. }) {
        return resize(t, out, v, want);
    }
    let (Some(from), Some(s), Some(n)) = (a.scalar(), b.scalar(), b.width()) else {
        return v;
    };
    let mut v = v;
    if a.width() < Some(n) {
        // What the hardware does not have is zero.
        return resize(t, out, v, want);
    }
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

/// Whether one type has two numbers of 32 bits for each number of 64 bits in the other.
fn is_halves(halves: Type, whole: Type) -> bool {
    let is_long = whole.scalar().is_some_and(|s| s.bits() == 64);
    let count = |t: Type| t.width().unwrap_or(1);
    is_long && halves.scalar() == Some(Scalar::U32) && count(halves) == 2 * count(whole)
}

/// Whether arrays of these types say the same, one of them with other numbers in the place of pointers or long numbers.
fn is_carried(t: &Tables<'_>, a: TypeId, b: TypeId) -> bool {
    match (t.types.get(a), t.types.get(b)) {
        (
            Type::Array { elem: a, len, .. },
            Type::Array {
                elem: b,
                len: other,
                ..
            },
        ) => len == other && is_carried(t, a, b),
        (Type::Ptr { .. }, _) | (_, Type::Ptr { .. }) => a != b,
        (a, b) => is_halves(a, b) || is_halves(b, a),
    }
}

/// Leaves out the last numbers of an array, or adds zeros. One number or a vector counts as an array.
fn resize(t: &mut Tables<'_>, out: &mut Builder<Mono>, v: Val, want: TypeId) -> Val {
    let mut all = numbers_of(t, out, v).into_iter();
    put_together(t, out, &mut all, want)
}

/// The numbers in an array, a vector or a number, in their order.
fn numbers_of(t: &mut Tables<'_>, out: &mut Builder<Mono>, v: Val) -> List<Val> {
    let mut parts = List::new();
    let mut open = List::from([v]);
    while let Some(v) = open.pop() {
        let have = Facts::<Mono>::ty_of(t, out, v);
        let (Shape::Array(e, n) | Shape::Vector(e, n)) = Facts::<Mono>::shape(t, have) else {
            parts.push(v);
            continue;
        };
        let elems: List<Val> = (0..n)
            .map(|k| {
                let k = Facts::<Mono>::uint(t, k);
                reduce::val(t, out, Op::Elem, 0, &[v, k], e)
            })
            .collect();
        open.extend(elems.into_iter().rev());
    }
    parts
}

fn put_together(
    t: &mut Tables<'_>,
    out: &mut Builder<Mono>,
    rest: &mut dyn Iterator<Item = Val>,
    want: TypeId,
) -> Val {
    let (Shape::Array(e, n) | Shape::Vector(e, n)) = Facts::<Mono>::shape(t, want) else {
        // The target can have more places than the program has numbers.
        let v = rest.next();
        let v = v.unwrap_or_else(|| Val::constant(t.consts.add(Const::Scalar(Scalar::F32, 0))));
        return convert(t, out, v, want);
    };
    let elems: List<Val> = (0..n).map(|_| put_together(t, out, rest, e)).collect();
    out.val(Op::Make, 0, &elems, want)
}

impl Inner<'_, '_> {
    /// Runs a function of the source in the function that is built, and gives what it leaves.
    fn run(
        &mut self,
        funcs: &Table<FuncId, Func<Mono>>,
        part: &Part,
        piles: &mut Piles<'_>,
    ) -> List<(Io, Val)> {
        let changed = Pieces::run(self, &funcs[part.func], part, piles);
        let mut args = List::new();
        for (k, p) in part.params.iter().enumerate() {
            let value = match &part.args[k] {
                Arg::Nothing => None,
                Arg::Once(tree) => Some(self.join(tree)),
                Arg::Payload(at) => Some(self.read(*at, part.tys[k])),
                Arg::Node(at) => Some(self.out.param(*at)),
                // The changed function reads and writes these by itself.
                Arg::Each { .. } | Arg::Outlet(_) => {
                    let old = &funcs[part.func].body;
                    let ty = old.values[old.params().at(k)];
                    args.push(Facts::<Mono>::undef(self.t, ty));
                    continue;
                }
            };
            if p.mode == Mode::In {
                args.push(value.expect("only an 'out' parameter receives nothing"));
                continue;
            }
            let ptr = Facts::<Mono>::local(self.t, part.tys[k]);
            let var = self.out.val(Op::Var, p.name.0, &[], ptr);
            self.out.name(var, p.name);
            if let Some(v) = value {
                self.out.emit(Op::Store, 0, &[var, v], &[]);
            }
            args.push(var);
        }
        if changed.is_some() {
            let own = self.out.body().params().iter().map(Val::value);
            args.extend(own.collect::<List<Val>>());
        }
        let f = changed.as_ref().unwrap_or(&funcs[part.func]);
        let loc = self.s.span.start;
        let value = expand(self.t, f, &mut self.out, &args, loc);
        let mut given: List<(Io, Val)> = List::new();
        for (k, tree) in &part.outputs {
            let v = match k {
                Some(k) => self.out.val(Op::Load, 0, &[args[*k]], part.tys[*k]),
                // A function that never returns gives nothing to the next stage.
                None => value.unwrap_or_else(|| Facts::<Mono>::undef(self.t, part.result)),
            };
            self.take(tree, v, &mut given);
        }
        given
    }
    /// The address of a global, or of the element for the present vertex.
    fn place(&mut self, g: GlobalId, ty: TypeId) -> Val {
        let from = Val::constant(self.t.consts.add(Const::Global(g)));
        match self.piece {
            Some(k) => {
                let ptr = self.t.types.ptr(ty, self.t.globals[g].space);
                self.out.val(Op::ElemPtr, 0, &[from, k], ptr)
            }
            None => from,
        }
    }
    /// The address of one number in an array that several values share.
    pub fn number_at(&mut self, g: GlobalId, k: Val) -> Val {
        let g_ref = &self.t.globals[g];
        let (space, mut all) = (g_ref.space, g_ref.ty);
        if let Type::Array { elem, .. } = self.t.types.get(all)
            && self.piece.is_some()
        {
            all = elem;
        }
        let from = self.place(g, all);
        let float = self.t.types.scalar(Scalar::F32);
        let ptr = self.t.types.ptr(float, space);
        self.out.val(Op::ElemPtr, 0, &[from, k], ptr)
    }
    /// The number that comes so many after another one.
    pub fn behind(&mut self, first: u32, k: Val) -> Val {
        if let Some(n) = Facts::<Mono>::number(self.t, k) {
            return int(self.t, first.wrapping_add(n as u32));
        }
        let ty = self.t.types.scalar(Scalar::I32);
        let k = convert(self.t, &mut self.out, k, ty);
        match first {
            0 => k,
            _ => {
                let first = int(self.t, first);
                self.out.val(Op::Add, 0, &[k, first], ty)
            }
        }
    }
    /// Reads a value whose numbers follow each other in such an array.
    fn gather(&mut self, g: GlobalId, next: &mut u32, ty: TypeId) -> Val {
        if let Shape::Array(e, n) | Shape::Vector(e, n) = Facts::<Mono>::shape(self.t, ty) {
            let parts: List<Val> = (0..n).map(|_| self.gather(g, next, e)).collect();
            return self.out.val(Op::Make, 0, &parts, ty);
        }
        let k = int(self.t, *next);
        *next += 1;
        let from = self.number_at(g, k);
        let float = self.t.types.scalar(Scalar::F32);
        let v = self.out.val(Op::Load, 0, &[from], float);
        convert(self.t, &mut self.out, v, ty)
    }
    /// Reads a whole parameter or global.
    fn read(&mut self, at: At, ty: TypeId) -> Val {
        let from = match at {
            At::Param(k) => self.out.param(self.first + k),
            At::Global(g) => Val::constant(self.t.consts.add(Const::Global(g))),
            _ => unreachable!("only a global or a parameter is read as a whole"),
        };
        let have = Facts::<Mono>::ty_of(self.t, &self.out, from);
        match self.t.types.get(have) {
            Type::Ptr { .. } if have != ty => self.out.val(Op::Load, 0, &[from], ty),
            Type::Struct(_) if have != ty => self.out.val(Op::Field, 0, &[from], ty),
            _ => from,
        }
    }
    /// Parameter `k` of the entry point, or its element for the present vertex.
    fn param(&mut self, k: usize) -> Val {
        let p = self.out.param(self.first + k);
        let Some(vertex) = self.piece else {
            return p;
        };
        let have = Facts::<Mono>::ty_of(self.t, &self.out, p);
        match self.t.types.get(have) {
            Type::Array { elem, .. } => self.out.val(Op::Elem, 0, &[p, vertex], elem),
            _ => p,
        }
    }
    /// Reads an input or output in the type of the target.
    fn slot(&mut self, i: &Slot) -> Val {
        // A value that is there once is the same for all vertices.
        let vertex = self.piece.take();
        self.piece = vertex.filter(|_| i.each != 0);
        let v = match i.at {
            At::Global(g) => {
                let from = self.place(g, i.ty);
                self.out.val(Op::Load, 0, &[from], i.ty)
            }
            At::Part(g, first) => self.gather(g, &mut { first }, i.ty),
            At::Param(k) => self.param(k),
            At::Field(p, f) => {
                let p = self.param(p);
                self.out.val(Op::Field, f, &[p], i.ty)
            }
            At::Open => unreachable!("all inputs have a place when the body is built"),
        };
        self.piece = vertex;
        v
    }
    /// Reads input `k` in the type of the target.
    fn input(&mut self, k: usize) -> Val {
        let s = self.s;
        self.slot(&s.inputs[k])
    }
    /// Builds a value of the source from the inputs.
    pub fn join(&mut self, tree: &Tree) -> Val {
        match tree {
            Tree::Parts(ty, parts) | Tree::Halves(ty, parts) => {
                let args: List<Val> = parts.iter().map(|p| self.join(p)).collect();
                self.out.val(Op::Make, 0, &args, *ty)
            }
            Tree::Columns(ty, turned, parts) => {
                let args: List<Val> = parts.iter().map(|p| self.join(p)).collect();
                let v = self.out.val(Op::Make, 0, &args, *turned);
                self.out.val(Op::Transpose, 0, &[v], *ty)
            }
            Tree::Leaf(l) if self.back => {
                let s = self.s;
                // The result has another name than the parameter by which its parts are read.
                match s.outputs.iter().find(|o| o.is(l, true)) {
                    Some(o) => {
                        let v = self.slot(o);
                        convert(self.t, &mut self.out, v, l.ty)
                    }
                    None => Facts::<Mono>::undef(self.t, l.ty),
                }
            }
            Tree::Leaf(l) => {
                if let Some(x) = l.io.system {
                    if !has_system(self.platform, x, self.s.stage, l.site) {
                        // This stands for the value until [`settle_absent`] has seen whether anybody reads it.
                        let loc = core::mem::replace(&mut self.out.loc, l.at.start);
                        let v = self.out.val(Op::SystemValue, x as u32, &[], l.ty);
                        self.out.loc = loc;
                        return v;
                    }
                    let mut out = core::mem::replace(&mut self.out, Builder::new(&[]));
                    let (s, first, piece, back) = (self.s, self.first, self.piece, self.back);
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
                                first,
                                piece,
                                back,
                            };
                            let v = b.input(s.systems[&key(x, &l.io, l.each)]);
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
                    .position(|i| match l.each {
                        0 => i.name == l.name && i.io == l.io,
                        _ => i.is(l, self.platform.lang.has_global_varyings()),
                    })
                    .expect("every value of a parameter is an input");
                let v = self.input(k);
                convert(self.t, &mut self.out, v, l.ty)
            }
        }
    }
    /// Takes a value of the source apart into outputs.
    pub fn take(&mut self, tree: &Tree, v: Val, given: &mut List<(Io, Val)>) {
        match tree {
            Tree::Leaf(l) => given.push((l.io, v)),
            Tree::Parts(ty, parts) => self.take_parts(*ty, parts, v, given),
            Tree::Columns(_, turned, parts) => {
                let v = self.out.val(Op::Transpose, 0, &[v], *turned);
                self.take_parts(*turned, parts, v, given);
            }
            Tree::Halves(_, halves) => {
                for (half, components) in halves.iter().zip([&[0, 1][..], &[2, 3]]) {
                    let n = self.t.types.get(half.ty()).width().unwrap_or(1) as usize;
                    let which = Swizzle::new(&components[..n]).0;
                    let v = reduce::val(self.t, &mut self.out, Op::Swizzle, which, &[v], half.ty());
                    self.take(half, v, given);
                }
            }
        }
    }
    fn take_parts(&mut self, ty: TypeId, parts: &[Tree], v: Val, given: &mut List<(Io, Val)>) {
        let tys: List<TypeId> = match Facts::<Mono>::shape(self.t, ty) {
            Shape::Struct(fields) => fields,
            Shape::Array(e, _) | Shape::Matrix(e, _) => parts.iter().map(|_| e).collect(),
            s => unreachable!("{s:?} has no parts"),
        };
        let is_struct = matches!(self.t.types.get(ty), Type::Struct(_));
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
    /// What each of the outputs gets, in its type.
    pub fn vals(&mut self, slots: &[Slot], given: &[(Io, Val)]) -> List<Val> {
        let mut given: List<(Io, Val)> = List::from(given);
        let mut vals = List::new();
        for o in slots {
            let merged = o.io.system == Some(System::ClipDistance)
                && matches!(self.platform.lang, Lang::Metal | Lang::Wgsl);
            if merged {
                vals.push(self.distances(&given, o.ty));
                given.retain(|g| g.0.system != Some(System::ClipDistance));
                continue;
            }
            // The outputs have the order of the values, and of several values for one output the last counts.
            let is_same = |g: &(Io, Val)| g.0 == o.io || o.is_same_system(&g.0, o.each);
            let at = match o.is_same_system(&o.io, o.each) {
                true => given.iter().rposition(is_same),
                false => given.iter().position(is_same),
            };
            let v = given[at.expect("every output has a value")].1;
            given.retain(|g| !is_same(g));
            vals.push(convert(self.t, &mut self.out, v, o.ty));
        }
        vals
    }
    /// Writes the outputs that are globals.
    pub fn store(&mut self, slots: &[Slot], vals: &[Val], vertex: Option<Val>) {
        self.piece = vertex;
        for (o, &v) in slots.iter().zip(vals) {
            self.put(o, v);
        }
        self.piece = None;
    }
    /// Writes an output that is a global, or numbers of one.
    pub fn put(&mut self, o: &Slot, v: Val) {
        let v = convert(self.t, &mut self.out, v, o.ty);
        let g = match o.at {
            At::Global(g) => g,
            At::Part(g, first) => {
                for (k, v) in self.numbers(v).into_iter().enumerate() {
                    let k = int(self.t, first + k as u32);
                    let to = self.number_at(g, k);
                    self.out.emit(Op::Store, 0, &[to, v], &[]);
                }
                return;
            }
            _ => return,
        };
        let to = self.place(g, o.ty);
        let by_element = self.platform.lang == Lang::Glsl && o.io.system.is_some_and(is_factor);
        if by_element && let Shape::Array(elem, n) = Facts::<Mono>::shape(self.t, o.ty) {
            // Some compilers of GLSL take these arrays only element by element.
            let ptr = self.t.types.ptr(elem, Space::Output);
            for k in 0..n {
                let k = int(self.t, k);
                let v = reduce::val(self.t, &mut self.out, Op::Elem, 0, &[v, k], elem);
                let to = self.out.val(Op::ElemPtr, 0, &[to, k], ptr);
                self.out.emit(Op::Store, 0, &[to, v], &[]);
            }
            return;
        }
        self.out.emit(Op::Store, 0, &[to, v], &[]);
    }
    /// Ends the function with the values for the next stage.
    ///
    /// A hull shader without a function for the patch leaves only its own control point, the one with the number `vertex`.
    fn leave(&mut self, given: &[(Io, Val)], result: TypeId, vertex: Option<Val>) {
        let slots = &self.s.outputs;
        let vals = self.vals(slots, given);
        self.store(slots, &vals, vertex);
        let v = match self.t.types.get(result) {
            Type::Void => {
                self.out.emit(Op::Return, 0, &[], &[]);
                return;
            }
            Type::Struct(_) => self.out.val(Op::Make, 0, &vals, result),
            _ => vals[0],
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
        let mut parts = List::new();
        for (_, v) in all {
            parts.append(&mut self.numbers(v));
        }
        self.out.val(Op::Make, 0, &parts, ty)
    }
    /// The numbers that a value consists of, as floats.
    fn numbers(&mut self, v: Val) -> List<Val> {
        let float = self.t.types.scalar(Scalar::F32);
        let all = numbers_of(self.t, &mut self.out, v).into_iter();
        all.map(|v| convert(self.t, &mut self.out, v, float))
            .collect()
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
