//! Writes a module of target IR as DXIL.
//!
//! DXIL knows no vectors, matrices or structs as values, so every value here is the list of its scalars.
//! Vectors list their components, matrices their rows, arrays and structs their members.
//! A cooperative matrix is one value among them, because only the driver knows its numbers.

use super::build::{Build, Common};
use super::io::Spot;
use super::ir::{self as ll, FnId, TyId, Value};
use super::linalg::Shape;
use super::memory::{Object, Place};
use super::mesh::Mesh;
use super::module::Finished;
use super::primitives::{Before, Points, Stream};
use super::rays::Rays;
use super::resource::{Bound, Handle};
use super::signature::Signature;
use super::source::{Described, Told};
use super::table::stage;
use super::{check, container, library, module, parts, tidy};
use crate::exported::{self, Exported};
use crate::limits;
use crate::text::Namer;
use slag_base::*;
use slag_ir::*;

/// The most scalars that one value may have.
pub const MAX_LEAVES: u64 = 1 << 14;
/// The newest shader model that is known here.
pub const NEWEST: u8 = 10;

/// What the host asks for besides the platform.
#[derive(Clone, Copy, Default)]
pub struct Options<'a> {
    /// One program with all entry points, which the host picks by their names, instead of a shader for one pipeline.
    pub library: bool,
    /// The source that the program tells about: its files, and the places, names and types of what it computes.
    pub lines: Option<&'a Sources>,
    /// What happens to denormal numbers of 32 bits. Numbers of other sizes are always kept.
    pub denormals: Denormal,
    /// What the code calls its entry points, if not as the source does. Diagnostics say the name in the source.
    pub entry_name: Option<Name>,
}

/// A finished shader.
pub struct Program {
    /// The shader model that the code names. All entry points in it have the same one.
    pub version: (u8, u8),
    pub module: ll::Module,
    /// The container with the bitcode of the module.
    pub container: List<u8>,
}

/// What an instruction gave.
#[derive(Clone, Debug)]
pub enum Known {
    /// The place in `Emitter::leaves` where the scalars start.
    Leaves(u32),
    Place(Place),
    Handle(Handle),
    /// The handle of records or a node.
    Node(Value),
    /// A variable of the source for a debugger. Nothing if its type has no description.
    Variable(Option<Described>),
}

/// A function that something outside of the module starts or calls.
#[derive(Clone, Copy)]
struct Root<'a> {
    entry: Option<&'a EntryPoint>,
    func: FuncId,
    name: &'a str,
}

pub struct Emitter<'a> {
    pub m: &'a Module<Target>,
    pub names: &'a Names,
    pub options: &'a Options<'a>,
    pub exported: &'a Exported,
    diags: &'a mut Diags,
    /// How many instructions there may be, and how many the functions before this one have.
    most: usize,
    pub size: usize,
    /// The second number of the shader model that the output has: 6.`minor`.
    pub minor: u8,
    /// The lowest number that has everything that was used so far.
    wants: u8,
    limit: u8,
    pub out: ll::Module,
    pub t: Common,
    /// The functions of `dx.op`, by their class and the type that they work on.
    pub ops: Map<(&'static str, TyId), FnId>,
    /// What the types of matrices stand for.
    pub matrices: Map<TyId, Shape>,
    /// Those that give the same value wherever they are called.
    pub repeatable: Set<FnId>,
    /// What the host starts. An exported function has none, because other code calls it.
    pub entry: Option<&'a EntryPoint>,
    /// What the host or the other code calls the function.
    pub name: &'a str,
    pub func: &'a Func<Target>,
    pub b: &'a Body<Target>,
    pub build: Build,
    pub frames: List<super::flow::Frame>,
    pub depth: u32,
    /// The place of the instruction that is being written.
    pub loc: Loc,
    pub known: Map<ValueId, Known>,
    leaves: List<Value>,
    shapes: Map<TypeId, List<Scalar>>,
    /// Memory of the shader itself.
    pub objects: List<Object>,
    pub globals: Map<GlobalId, u32>,
    /// Constants that are indexed by a value.
    pub tables: Map<List<Value>, u32>,
    /// Values that were copied to memory because a value indexes them. Only the code after the copy may use it.
    pub spills: List<(ValueId, u32)>,
    /// The arrays of which code reads an element that is known only when it runs, with their lengths.
    pub indexed: Map<ValueId, usize>,
    /// The first place that compares neighbouring threads, outside of fragment shaders.
    pub neighbours: Option<Loc>,
    pub bound: Bound,
    pub inputs: Signature,
    pub outputs: Signature,
    /// What a hull shader gives and a domain shader receives once for the patch.
    pub patch: Signature,
    /// The parameters that hold several points.
    pub points_of: Map<ValueId, Points>,
    /// How many points the shader receives.
    pub points: u32,
    /// The parameters that take vertices, by the number of the stream.
    pub streams: List<Stream>,
    /// What only mesh and amplification shaders have.
    pub mesh: Mesh,
    /// What passes between the shaders that a ray runs.
    pub rays: Rays,
    /// The structs in the records of nodes. Those that a ray carries look different, so these are types of their own.
    pub records: Map<StructId, TyId>,
    /// The first function of a hull shader, while this is the second one.
    pub before: Option<Before>,
    /// What loads from buffers give, with their status, while somebody asks for it.
    pub rows: Option<List<Value>>,
    /// For each number of the result its output.
    pub sent: List<Spot>,
    /// Some number has 16 bits.
    pub native_16: bool,
    /// Indices that the program marks as different between threads.
    pub nonuniform: Set<Value>,
    pub told: Told,
    reported: Set<Text>,
    failed: bool,
    /// Where it became too large, if that is why.
    too_large: Option<Span>,
}

/// Writes a module with the given entry points and with the functions that the module exports.
///
/// The version of the platform is a limit. Without one the program gets the lowest shader model that has everything it uses.
/// Reports what cannot be expressed and gives nothing then.
pub fn emit(
    m: &Module<Target>,
    platform: &Platform,
    entries: &[EntryId],
    options: &Options,
    room: &mut Room,
    names: &Names,
    diags: &mut Diags,
) -> Option<Program> {
    let has_exported = m.funcs.iter().any(|(_, f)| f.inline.is_exported());
    // Nodes, the shaders that a ray runs and functions that other code calls exist only in libraries.
    let is_of_library = |e: &EntryId| m.entries[*e].stage.is_of_library();
    let options = &Options {
        library: options.library || has_exported || entries.iter().any(is_of_library),
        ..*options
    };
    if entries.is_empty() && !has_exported {
        let what = "Direct3D has no programs without an entry point";
        diags.push(Diag::error(55204, Span::NONE, what).help(
            "mark a function with its stage, such as '[shader(\"compute\")]', or name one with '-entry'",
        ));
        return None;
    }
    if entries.len() > 1 && !options.library {
        diags.push(Diag::unsupported(
            Span::NONE,
            "several entry points in one program of DXIL that is not a library",
            "compile the entry points one by one",
        ));
        return None;
    }
    // Constants say only which scalar they are, and what follows looks their types up.
    let missing = missing_types(m);
    let mut whole = None;
    if !missing.is_empty() {
        let whole = whole.insert(m.clone());
        for s in missing {
            whole.types.scalar(s);
        }
    }
    let m = whole.as_ref().unwrap_or(m);
    let before = diags.errors();
    exported::check_matrices(m, Lang::Dxil, names, diags);
    exported::check_entries(m, Lang::Dxil, entries, options.entry_name, names, diags);
    crate::limits::nodes_beside_matrices(m, entries, diags);
    if diags.errors() != before {
        return None;
    }
    let mut namer = Namer::default();
    for &e in entries {
        namer.reserve(names.get(options.entry_name.unwrap_or(m.entries[e].name)));
    }
    let exported = Exported::new(m, Lang::Dxil, names, &mut namer, |_| "");
    let mut roots: List<Root> = List::new();
    for &e in entries {
        let entry = &m.entries[e];
        roots.push(Root {
            entry: Some(entry),
            func: entry.func,
            name: names.get(options.entry_name.unwrap_or(entry.name)),
        });
    }
    roots.extend(exported.functions.iter().map(|(&func, name)| Root {
        entry: None,
        func,
        name,
    }));
    let (mut minor, limit) = models(platform);
    // Some things are written in another way in later shader models, so a program that needs one is written again.
    // The number only grows, so this ends.
    let plain = Options {
        lines: None,
        ..*options
    };
    let most = room.insts(Room::MOST);
    let mut program = loop {
        let bounds = Bounds { minor, limit, most };
        match emit_for(m, &roots, bounds, &plain, &exported, names, diags) {
            Ok(program) => break program,
            Err(Failed::Newer(more)) => minor = more,
            Err(Failed::Reported) => return None,
            Err(Failed::TooLarge(at)) => {
                room.refuse(Room::MOST, diags, too_large(at));
                return None;
            }
        }
    };
    if options.lines.is_some() {
        // What is told about the source must not change what runs, so it is in a second copy that only tools read.
        let bounds = Bounds { minor, limit, most };
        let told = match emit_for(m, &roots, bounds, options, &exported, names, diags) {
            Ok(told) => told,
            Err(why) => {
                if let Failed::TooLarge(at) = why {
                    room.refuse(Room::MOST, diags, too_large(at));
                }
                return None;
            }
        };
        let bitcode = told.parts.into_iter().find(|p| p.0 == container::CODE)?;
        program.parts.push((container::TOLD, bitcode.1));
        program.module = told.module;
    }
    let renamed = exported.renamed.iter();
    renamed.for_each(|r| diags.push(r.warning(Lang::Dxil)));
    Some(Program {
        version: (6, minor),
        module: program.module,
        container: container::pack(&program.parts),
    })
}

/// What a program may have.
#[derive(Clone, Copy)]
struct Bounds {
    /// The shader model for which it is written, as 6.x.
    minor: u8,
    /// The last one that it may need.
    limit: u8,
    /// The number of instructions.
    most: usize,
}

/// Why there is no program.
enum Failed {
    /// Diagnostics say it.
    Reported,
    /// It needs this shader model.
    Newer(u8),
    /// It got too many instructions here.
    TooLarge(Span),
}

fn too_large(at: Span) -> Diag {
    let what = "the program becomes too large in DXIL, which reads and writes each number of an array or struct on its own";
    let help = "copy single elements and fields instead of whole arrays and structs";
    Diag::error(55204, at, what).help(help)
}

/// Writes a module for one shader model.
fn emit_for(
    m: &Module<Target>,
    roots: &[Root],
    bounds: Bounds,
    options: &Options,
    exported: &Exported,
    names: &Names,
    diags: &mut Diags,
) -> Result<Finished, Failed> {
    let mut roots = roots.iter();
    let mut made = List::new();
    let first = *roots.next().ok_or(Failed::Reported)?;
    let mut e = Emitter::new(m, first, bounds, options, exported, names, diags);
    loop {
        e.run();
        if e.failed {
            return Err(e.too_large.map_or(Failed::Reported, Failed::TooLarge));
        }
        if e.wants != bounds.minor {
            return Err(Failed::Newer(e.wants));
        }
        if let (Some(Stage::Hull), false, Some(fold)) = (e.stage(), e.is_fold(), e.setup().patch) {
            e = e.start_fold(fold);
            continue;
        }
        if !options.library {
            return module::finish(e).ok_or(Failed::Reported);
        }
        made.push(e.finish_function().ok_or(Failed::Reported)?);
        match roots.next() {
            Some(&root) => e = e.next(root),
            None => return library::finish(e, made).ok_or(Failed::Reported),
        }
    }
}

/// The first and the last shader model that the program may have, as 6.x.
///
/// A program has at least the one that the host chose, because the runtime treats some of them in another way.
fn models(platform: &Platform) -> (u8, u8) {
    let newest = (0..=NEWEST).rev().find(|&x| platform.allows((6, x)));
    match newest {
        // Without a choice the numbers of the version are zero.
        Some(newest) => (platform.version.1.min(newest), newest),
        // DXIL begins with 6.0, so a profile from before allows no more than that.
        None => (0, 0),
    }
}

/// The scalars of constants that nothing else in the module has as its type.
fn missing_types(m: &Module<Target>) -> List<Scalar> {
    let mut out = List::new();
    for (_, c) in m.consts.iter() {
        if let Const::Scalar(s, _) = c
            && m.types.find(&Type::Scalar(*s)).is_none()
            && !out.contains(s)
        {
            out.push(*s);
        }
    }
    out
}

impl<'a> Emitter<'a> {
    fn new(
        m: &'a Module<Target>,
        Root { entry, func, name }: Root<'a>,
        Bounds { minor, limit, most }: Bounds,
        options: &'a Options<'a>,
        exported: &'a Exported,
        names: &'a Names,
        diags: &'a mut Diags,
    ) -> Emitter<'a> {
        let mut out = ll::Module::new();
        out.triple = "dxil-ms-dx".into();
        for k in ll::FIXED_KINDS {
            out.kind(k);
        }
        let t = Common::new(&mut out);
        let func = &m.funcs[func];
        let f = new_function(&mut out, name, options.denormals);
        Emitter {
            m,
            names,
            options,
            exported,
            diags,
            most,
            size: 0,
            minor,
            wants: minor,
            limit,
            out,
            t,
            ops: Map::new(),
            matrices: Map::new(),
            repeatable: Set::new(),
            entry,
            name,
            func,
            b: &func.body,
            build: Build::new(f),
            frames: List::new(),
            depth: 0,
            loc: Loc::NONE,
            known: Map::new(),
            leaves: List::new(),
            shapes: Map::new(),
            objects: List::new(),
            globals: Map::new(),
            tables: Map::new(),
            spills: List::new(),
            neighbours: None,
            indexed: super::memory::indexed(m, &func.body),
            bound: Bound::default(),
            inputs: Signature::default(),
            outputs: Signature::default(),
            patch: Signature::default(),
            points_of: Map::new(),
            points: 0,
            streams: List::new(),
            mesh: Mesh::default(),
            rays: Rays::default(),
            records: Map::new(),
            before: None,
            rows: None,
            sent: List::new(),
            native_16: false,
            nonuniform: Set::new(),
            told: Told::default(),
            reported: Set::new(),
            failed: false,
            too_large: None,
        }
    }
    /// The one for an entry point alone, in the newest shader model.
    pub fn for_entry(
        m: &'a Module<Target>,
        entry: &'a EntryPoint,
        options: &'a Options<'a>,
        exported: &'a Exported,
        names: &'a Names,
        diags: &'a mut Diags,
    ) -> Emitter<'a> {
        let root = Root {
            entry: Some(entry),
            func: entry.func,
            name: names.get(options.entry_name.unwrap_or(entry.name)),
        };
        let bounds = Bounds {
            minor: 0,
            limit: NEWEST,
            most: usize::MAX,
        };
        Emitter::new(m, root, bounds, options, exported, names, diags)
    }
    /// Goes on with the next function of the same module.
    fn next(mut self, root: Root<'a>) -> Emitter<'a> {
        let bounds = Bounds {
            minor: self.minor,
            limit: self.limit,
            most: self.most,
        };
        let shared = self.leave_function();
        let (m, options, exported, names) = (self.m, self.options, self.exported, self.names);
        let mut e = Emitter::new(m, root, bounds, options, exported, names, self.diags);
        e.size = self.size;
        let f = new_function(&mut self.out, root.name, options.denormals);
        e.build = Build::new(f);
        (e.out, e.t, e.ops, e.repeatable) = (self.out, self.t, self.ops, self.repeatable);
        e.matrices = self.matrices;
        (e.objects, e.globals, e.tables) = shared;
        (e.bound, e.told) = (self.bound, self.told);
        (e.native_16, e.reported) = (self.native_16, self.reported);
        (e.rays.structs, e.records) = (self.rays.structs, self.records);
        e
    }
    /// Goes on with the function of a hull shader that runs once for the patch.
    pub fn start_fold(mut self, func: FuncId) -> Emitter<'a> {
        let before = self.leave_first();
        let (inputs, outputs) = (
            core::mem::take(&mut self.inputs),
            core::mem::take(&mut self.outputs),
        );
        let points = self.points;
        let (entry, name) = (self.entry, self.name);
        let mut e = self.next(Root { entry, func, name });
        e.build.f.name = e.free_name(e.name_of(e.func.name));
        (e.inputs, e.outputs, e.points) = (inputs, outputs, points);
        e.before = Some(before);
        e
    }
    fn run(&mut self) {
        if self.options.denormals != Denormal::Any {
            self.loc = self.func.span.start;
            self.need(2, "a choice for denormal numbers");
        }
        if self.options.library {
            self.loc = self.func.span.start;
            match self.stage() {
                None => self.need(3, "a function that other code calls"),
                Some(stage) if stage.is_of_rays() => self.need(3, "a shader that a ray runs"),
                _ => self.need(3, "a program with several entry points"),
            }
        }
        if let Some(stage @ (Stage::Hull | Stage::Mesh | Stage::Amplification)) = self.stage()
            && self.options.library
        {
            self.loc = self.func.span.start;
            self.unsupported(format_args!("{} in a library of DXIL", stage.title()));
            return;
        }
        if matches!(self.stage(), Some(Stage::Mesh | Stage::Amplification)) {
            self.loc = self.func.span.start;
            self.need(5, "a mesh or amplification shader");
        }
        if self.stage() == Some(Stage::Node) {
            self.loc = self.func.span.start;
            self.need(8, "a node of a work graph");
            self.check_node();
        }
        let is_open = |n: &Count| !matches!(n, Count::Known(_));
        if self.has_groups() && self.entry.is_some_and(|e| e.threads.iter().any(is_open)) {
            self.loc = self.func.span.start;
            let what = "groups of threads whose size is a specialization constant";
            self.absent(what, "write the size as a number");
            return;
        }
        if self.setup().lanes != Lanes::Any {
            self.loc = self.func.span.start;
            match self.setup().lanes {
                Lanes::Within(..) => self.need(8, "a range for the number of lanes"),
                _ => self.need(6, "a number of lanes for each wave"),
            }
            if !matches!(self.stage(), Some(Stage::Compute | Stage::Node)) {
                self.unsupported("a number of lanes outside of compute shaders in DXIL");
                return;
            }
        }
        self.find_resources();
        self.find_payloads();
        self.find_sent();
        self.find_filled();
        self.receive();
        let result = self.whole_body();
        self.loc = Loc::NONE;
        if self.build.block.is_some() {
            if self.entry.is_none() {
                self.give_back(&result);
            } else {
                self.send(&result);
                self.close_streams();
                self.inst(ll::Op::Ret, self.t.void, &[], 0);
            }
        }
        if !self.failed {
            let empty = self.empty_function();
            let f = core::mem::replace(&mut self.build, Build::new(empty));
            let mut f = f.finish();
            self.finish_properties(&mut f);
            tidy::tidy(&mut f, &mut self.out);
            self.drop_resources(&f);
            self.number_handles(&mut f);
            if let Some(op) = check::check(&self.out, &f) {
                self.internal(text!("'{op}' in DXIL has operands of other types"));
            }
            self.build.f = f;
            self.check_limits();
        }
    }
    pub fn empty_function(&self) -> ll::Function {
        ll::Function::new(Text::new(), self.t.void, self.t.void)
    }

    // Messages.

    pub fn has_failed(&self) -> bool {
        self.failed
    }
    /// Gives up when the program has become too large. One instruction on an array can become thousands here.
    pub fn check_size(&mut self) {
        if self.size + self.build.f.insts.len() > self.most {
            self.failed = true;
            self.too_large = Some(self.span());
        }
    }
    pub fn span(&self) -> Span {
        Span::at(self.loc, 1)
    }
    pub fn report(&mut self, d: Diag) {
        self.failed = true;
        if self.reported.insert(d.message.clone()) {
            self.diags.push(d);
        }
    }
    pub fn unsupported(&mut self, what: impl core::fmt::Display) {
        self.report(Diag::unsupported(
            self.span(),
            what,
            crate::instead::NOTHING,
        ));
    }
    /// Reports something that Direct3D does not have, with what to write in its place.
    pub fn absent(&mut self, what: impl core::fmt::Display, help: &str) {
        self.report(Diag::absent(self.span(), "Direct3D", what).help(help));
    }
    /// The module breaks a promise of [`slag_ir::target`].
    pub fn internal(&mut self, what: Text) {
        // Values are missing after an error, and only the error itself helps the user.
        if !self.failed {
            let d = Diag::new(Severity::Error, Code::INTERNAL, self.span(), what);
            self.report(d);
        }
    }
    /// Says that the program uses something that came with shader model 6.`minor`.
    pub fn need(&mut self, minor: u8, what: &str) {
        if minor > self.limit {
            let allowed = Platform {
                version: (6, self.limit),
                ..Platform::new(Lang::Dxil)
            };
            self.report(allowed.too_old((6, minor), what, self.span()));
        }
        self.wants = self.wants.max(minor);
    }
    /// The stage of the shader. An exported function has none.
    pub fn stage(&self) -> Option<Stage> {
        self.entry.map(|e| e.stage)
    }
    /// What the shader says about itself.
    pub fn setup(&self) -> Setup {
        self.entry.map(|e| e.setup).unwrap_or_default()
    }
    /// What the function is, as messages call it.
    pub fn title(&self) -> &'static str {
        limits::title(self.stage())
    }
    /// The bit of the stage in the table of operations. What an exported function may use exists in all libraries.
    pub fn stage_bit(&self) -> u16 {
        self.stage().map_or(stage::LIBRARY, bit_of)
    }
    /// The kind of the function, as the headers and the runtime know it.
    pub fn shader_kind(&self) -> u32 {
        self.stage().map_or(parts::LIBRARY, parts::shader_kind)
    }

    // Types.

    /// The scalars of which a value consists.
    pub fn scalars(&mut self, t: TypeId) -> List<Scalar> {
        if let Some(l) = self.shapes.get(&t) {
            return l.clone();
        }
        let mut out = List::new();
        if self.leaf_count(t) > MAX_LEAVES {
            self.unsupported("values with so many numbers in DXIL");
            return out;
        }
        self.add_scalars(t, &mut out);
        self.shapes.insert(t, out.clone());
        out
    }
    fn add_scalars(&self, t: TypeId, out: &mut List<Scalar>) {
        match self.m.ty(t) {
            Type::Array { elem, len, .. } => {
                for _ in 0..len {
                    self.add_scalars(elem, out);
                }
            }
            Type::Struct(s) => {
                for f in &self.m.structs[s].fields {
                    self.add_scalars(f.ty, out);
                }
            }
            ty => {
                if let Some(s) = ty.scalar() {
                    out.resize(out.len() + scalars_of(ty) as usize, s);
                }
            }
        }
    }
    /// How many scalars a value has. A cooperative matrix counts as one.
    pub fn leaf_count(&self, t: TypeId) -> u64 {
        match self.m.ty(t) {
            Type::Array { elem, len, .. } => self.leaf_count(elem).saturating_mul(len as u64),
            Type::Struct(s) => self.m.structs[s]
                .fields
                .iter()
                .fold(0, |n: u64, f| n.saturating_add(self.leaf_count(f.ty))),
            ty => scalars_of(ty) as u64,
        }
    }
    pub fn leaf_types(&mut self, t: TypeId) -> List<TyId> {
        let mut out = List::new();
        if self.leaf_count(t) <= MAX_LEAVES {
            self.add_leaf_types(t, &mut out);
        } else {
            self.unsupported("values with so many numbers in DXIL");
        }
        out
    }
    fn add_leaf_types(&mut self, t: TypeId, out: &mut List<TyId>) {
        match self.m.ty(t) {
            Type::Array { elem, len, .. } => {
                let start = out.len();
                self.add_leaf_types(elem, out);
                let one: List<TyId> = out[start..].into();
                out.truncate(start);
                (0..len).for_each(|_| out.extend_from_slice(&one));
            }
            Type::Struct(s) => {
                let m = self.m;
                for f in &m.structs[s].fields {
                    self.add_leaf_types(f.ty, out);
                }
            }
            Type::CoopMat { .. } => {
                let ty = self.shared_matrix_type(t);
                out.push(ty);
            }
            ty => {
                if let Some(s) = ty.scalar() {
                    out.resize(out.len() + scalars_of(ty) as usize, self.t.scalar(s));
                }
            }
        }
    }
    /// The type of an operand. Constants of globals have the type of the address, which has no meaning here.
    pub fn type_id(&self, v: Val) -> TypeId {
        match v.operand() {
            Operand::Value(v) => self.b.values[v],
            Operand::Const(c) => self.const_type(c),
        }
    }
    pub fn ty(&self, v: Val) -> Type {
        self.m.ty(self.type_id(v))
    }
    pub fn scalar_of(&self, v: Val) -> Option<Scalar> {
        match v.operand() {
            Operand::Const(c) => match self.m.consts.get(c) {
                Const::Scalar(s, _) => Some(*s),
                _ => self.m.ty(self.const_type(c)).scalar(),
            },
            Operand::Value(v) => self.m.ty(self.b.values[v]).scalar(),
        }
    }
    fn const_type(&self, c: ConstId) -> TypeId {
        let t = match self.m.consts.get(c) {
            Const::Scalar(s, _) => self.m.types.find(&Type::Scalar(*s)),
            Const::Composite(t, _) | Const::Zero(t) | Const::Undef(t) => Some(*t),
            Const::Calc { ty, .. } => Some(*ty),
            Const::Global(g) => {
                let g = &self.m.globals[*g];
                self.m.types.find(&Type::Ptr {
                    to: g.ty,
                    space: g.space,
                })
            }
            Const::String(_) => self.m.types.find(&Type::String),
        };
        // [`emit`] has added the scalars that were missing, and only code with a string has that type.
        t.unwrap_or(TypeId(0))
    }

    // Values.

    pub fn set_leaves(&mut self, v: ValueId, leaves: &[Value]) {
        let at = self.leaves.len() as u32;
        self.leaves.extend_from_slice(leaves);
        self.known.insert(v, Known::Leaves(at));
        // The hardware finds a point by a number that is known only when the code runs, so it needs no copy in memory.
        if let Some(&len) = self.indexed.get(&v)
            && self.build.block.is_some()
            && self.points_of.get(&v).is_none()
        {
            // Memory that is filled only where the value is read would be filled again in each round of a loop.
            self.spill(Some(v), leaves, len, leaves.len() / len);
        }
    }
    pub fn set(&mut self, v: ValueId, k: Known) {
        self.known.insert(v, k);
    }
    pub fn known(&self, v: Val) -> Option<&Known> {
        match v.operand::<ConstId>() {
            Operand::Value(v) => self.known.get(&v),
            Operand::Const(_) => None,
        }
    }
    /// The scalars of an operand.
    pub fn leaves(&mut self, v: Val) -> List<Value> {
        match v.operand() {
            Operand::Const(c) => {
                let mut out = List::new();
                self.constant(c, MAX_LEAVES, &mut out);
                out
            }
            Operand::Value(id) => {
                if let Some(p) = self.packed(v) {
                    return self.load_packed(&p, self.b.values[id]);
                }
                let n = self.leaf_count(self.b.values[id]) as usize;
                if let Some(&Known::Leaves(at)) = self.known.get(&id)
                    && let Some(l) = self.leaves.get(at as usize..at as usize + n)
                {
                    return l.into();
                }
                self.internal(text!("a value of the type {:?} has no scalars", self.ty(v)));
                let types = self.leaf_types(self.b.values[id]);
                types.iter().map(|&t| self.undef(t)).collect()
            }
        }
    }
    /// The first scalar of an operand.
    pub fn leaf(&mut self, v: Val) -> Value {
        let l = self.leaves(v);
        l.first().copied().unwrap_or(Value::Arg(0))
    }
    /// The first scalar of the first operand of an instruction.
    pub fn first_leaf(&mut self, id: InstId) -> Value {
        match self.b.args(id).first() {
            Some(&v) => self.leaf(v),
            None => Value::Arg(0),
        }
    }
    /// Adds the scalars of a constant to a list.
    pub fn constant(&mut self, c: ConstId, limit: u64, out: &mut List<Value>) {
        match self.m.consts.get(c) {
            Const::Scalar(s, bits) => out.push(self.scalar(*s, *bits)),
            Const::Composite(_, parts) => {
                for &p in parts {
                    if out.len() as u64 > limit {
                        self.unsupported("constants with so many numbers in DXIL");
                        return;
                    }
                    self.constant(p, limit, out);
                }
            }
            Const::Zero(t) | Const::Undef(t) => {
                if self.leaf_count(*t).saturating_add(out.len() as u64) > limit {
                    self.unsupported("constants with so many numbers in DXIL");
                    return;
                }
                let is_undef = matches!(self.m.consts.get(c), Const::Undef(_));
                let mut scalars = List::new();
                self.add_scalars(*t, &mut scalars);
                let types = self.leaf_types(*t);
                for (s, t) in scalars.into_iter().zip(types) {
                    out.push(if is_undef || self.matrices.contains_key(&t) {
                        self.unset(t)
                    } else {
                        self.scalar(s, 0)
                    });
                }
            }
            Const::Calc { .. } => {
                self.internal(text!(
                    "a constant that waits for the host is in a module for DXIL"
                ));
            }
            Const::Global(_) | Const::String(_) => {
                self.internal(text!("an address is used as a number"));
            }
        }
    }
    /// The results of an instruction, one after the other.
    pub fn give(&mut self, i: &Inst, leaves: &[Value]) {
        let mut at = 0;
        for v in i.results.iter() {
            let n = self.leaf_count(self.b.values[v]) as usize;
            let Some(l) = leaves.get(at..at + n) else {
                self.internal(text!("'{}' gives too few numbers", i.op.name()));
                return;
            };
            self.set_leaves(v, l);
            at += n;
        }
    }
    /// The scalar type of the first result.
    pub fn result_scalar(&self, i: &Inst) -> Scalar {
        i.results
            .first()
            .and_then(|v| self.m.ty(self.b.values[v]).scalar())
            .unwrap_or(Scalar::U32)
    }
}

/// The bit of a stage in the table of operations.
pub fn bit_of(stage: Stage) -> u16 {
    match stage {
        Stage::Vertex => stage::VERTEX,
        Stage::Fragment => stage::PIXEL,
        Stage::Compute => stage::COMPUTE,
        Stage::Geometry => stage::GEOMETRY,
        Stage::Hull => stage::HULL,
        Stage::Domain => stage::DOMAIN,
        Stage::Mesh => stage::MESH,
        Stage::Amplification => stage::AMPLIFICATION,
        Stage::RayGeneration => stage::RAYGENERATION,
        Stage::Intersection => stage::INTERSECTION,
        Stage::AnyHit => stage::ANYHIT,
        Stage::ClosestHit => stage::CLOSESTHIT,
        Stage::Miss => stage::MISS,
        Stage::Callable => stage::CALLABLE,
        Stage::Node => stage::NODE,
    }
}

/// How a function treats denormal numbers of 32 bits, if the host has chosen that.
pub fn mode_for(denormals: Denormal) -> Option<ll::Attribute> {
    let mode = match denormals {
        Denormal::Any => return None,
        Denormal::Preserve => "preserve",
        Denormal::Flush => "ftz",
    };
    let name = "fp32-denorm-mode".into();
    Some(ll::Attribute::Text(name, mode.into()))
}

/// A function that takes nothing and gives nothing, as all entry points of DXIL.
fn new_function(m: &mut ll::Module, name: &str, denormals: Denormal) -> ll::Function {
    let ret = m.add_type(ll::Ty::Void);
    let ty = m.add_type(ll::Ty::Func {
        ret,
        params: List::new(),
        varargs: false,
    });
    let ptr = m.ptr(ty, 0);
    let mut f = ll::Function::new(name.into(), ty, ptr);
    if let Some(mode) = mode_for(denormals) {
        f.attributes = m.attribute_set(list![(u32::MAX, list![mode])]);
    }
    f
}

/// The scalars of a scalar, vector or matrix. A cooperative matrix is one value here, and other types have none.
fn scalars_of(t: Type) -> u32 {
    match t {
        Type::Scalar(_) => 1,
        Type::Vector(_, n) => n as u32,
        Type::Matrix { rows, cols, .. } => rows as u32 * cols as u32,
        Type::CoopMat { .. } => 1,
        _ => 0,
    }
}
