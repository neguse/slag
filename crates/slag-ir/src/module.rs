//! A program after expansion: the functions, globals and structs that one set of entry points needs.

use crate::body::{Body, Phase, Val};
use crate::nodes::Port;
use crate::note::{Note, NoteId};
use crate::op::Op;
use crate::setup::{Patch, Setup};
use crate::types::*;
use slag_base::{List, Loc, Name, Set, Span, Table, bytes_in, id};

id!(FuncId, EntryId);

/// Checked once, with generic parameters still open. Types, constants and functions are terms.
///
/// The type of an address is [`crate::Term::Mode`] with [`crate::Pass::Ref`], because the memory it points into is only known after expansion.
/// A constant that names a variable outside of functions is the address of that variable.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Generic;

impl Phase for Generic {
    type Ty = crate::TermId;
    type Const = crate::TermId;
    type Callee = crate::TermId;
    const NAME: &'static str = "generic";
}

/// Expanded, but not yet changed for a target. The interpreter runs this form.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mono;

/// Only instructions, types and places that the target allows. Emitters write this form down.
/// [`crate::target`] lists what holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Target;

/// The two forms that have types and functions of their own.
pub trait Expanded: Phase<Ty = TypeId, Const = ConstId, Callee = FuncId> {}

impl Phase for Mono {
    type Ty = TypeId;
    type Const = ConstId;
    type Callee = FuncId;
    const NAME: &'static str = "mono";
}
impl Phase for Target {
    type Ty = TypeId;
    type Const = ConstId;
    type Callee = FuncId;
    const NAME: &'static str = "target";
}
impl Expanded for Mono {}
impl Expanded for Target {}

macro_rules! stages {
    ($($(#[$m:meta])* $id:ident $article:literal $name:literal),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
        #[repr(u8)]
        pub enum Stage { $($(#[$m])* $id),* }
        impl Stage {
            pub const ALL: &'static [Stage] = &[$(Stage::$id),*];
            pub fn name(self) -> &'static str {
                match self { $(Stage::$id => $name),* }
            }
            /// What messages call a shader of the stage.
            pub fn title(self) -> &'static str {
                match self { $(Stage::$id => concat!($article, " ", $name, " shader")),* }
            }
        }
    };
}

stages! {
    Vertex "a" "vertex",
    Hull "a" "hull",
    Domain "a" "domain",
    Geometry "a" "geometry",
    Fragment "a" "fragment",
    Compute "a" "compute",
    RayGeneration "a" "raygeneration",
    Intersection "an" "intersection",
    AnyHit "an" "anyhit",
    ClosestHit "a" "closesthit",
    Miss "a" "miss",
    Callable "a" "callable",
    Mesh "a" "mesh",
    Amplification "an" "amplification",
    /// A part of a work graph, which runs when other nodes or the program send records to it.
    Node "a" "node",
}

impl Stage {
    pub fn from_name(s: &str) -> Option<Stage> {
        let s = match s {
            "pixel" => "fragment",
            "raygen" => "raygeneration",
            "task" => "amplification",
            "tesscontrol" => "hull",
            "tesseval" => "domain",
            s => s,
        };
        Stage::ALL.iter().copied().find(|v| v.name() == s)
    }
    /// Whether rays or shaders that follow them run it.
    pub fn is_of_rays(self) -> bool {
        use Stage::*;
        matches!(
            self,
            RayGeneration | Intersection | AnyHit | ClosestHit | Miss | Callable
        )
    }
    /// Whether its threads run in groups. Some nodes have none, which is found out where the ways to start a node are known.
    pub fn has_groups(self) -> bool {
        use Stage::*;
        matches!(self, Compute | Mesh | Amplification | Node)
    }
    /// Whether Direct3D knows it only as a function of a library, not as a shader of its own.
    pub fn is_of_library(self) -> bool {
        self.is_of_rays() || self == Stage::Node
    }
}

/// The kinds of numbers with which hosts name a binding. Which ones are used depends on the target.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum BindClass {
    /// Vulkan and WebGPU: `set` and `index` are the descriptor set or bind group and the binding.
    Descriptor,
    /// Direct3D registers `b`, `t`, `u` and `s`; `set` is the register space.
    ConstantRegister,
    ResourceRegister,
    UnorderedRegister,
    SamplerRegister,
    /// Metal argument indices.
    MetalBuffer,
    MetalTexture,
    MetalSampler,
    /// Push constants have no number.
    PushConstant,
    /// The data of a shader record has no number either.
    ShaderRecord,
    /// Which attachment of the render pass an input attachment reads. It comes in addition to a descriptor.
    InputAttachment,
}

impl BindClass {
    pub const ALL: [BindClass; 11] = [
        BindClass::Descriptor,
        BindClass::ConstantRegister,
        BindClass::ResourceRegister,
        BindClass::UnorderedRegister,
        BindClass::SamplerRegister,
        BindClass::MetalBuffer,
        BindClass::MetalTexture,
        BindClass::MetalSampler,
        BindClass::PushConstant,
        BindClass::ShaderRecord,
        BindClass::InputAttachment,
    ];
    pub fn name(self) -> &'static str {
        match self {
            BindClass::Descriptor => "descriptor",
            BindClass::ConstantRegister => "b",
            BindClass::ResourceRegister => "t",
            BindClass::UnorderedRegister => "u",
            BindClass::SamplerRegister => "s",
            BindClass::MetalBuffer => "buffer",
            BindClass::MetalTexture => "texture",
            BindClass::MetalSampler => "sampler",
            BindClass::PushConstant => "push",
            BindClass::ShaderRecord => "record",
            BindClass::InputAttachment => "attachment",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Binding {
    pub class: BindClass,
    pub set: u32,
    pub index: u32,
    /// The next compiler may choose another place, because the source names none and the host does not want ours.
    pub is_open: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum GlobalKind {
    /// Provided by the host.
    Param,
    /// An array of descriptors from which shaders take what they choose by a number, without a declaration in the source.
    /// Direct3D has such arrays by itself. Elsewhere the global has bindings like a parameter.
    Heap,
    /// A `static` variable of each thread.
    Static,
    /// `groupshared` memory.
    Shared,
    /// A constant that is too large to repeat at every use.
    Const,
    /// A constant that the host may replace when it creates a pipeline, with its number.
    Specialization(u32),
    /// A value the stage receives. Only target IR has these.
    Input,
    /// A value the stage produces. Only target IR has these.
    Output,
}

impl GlobalKind {
    /// The number of a specialization constant for which the source gives none. Layout chooses one.
    pub const UNNUMBERED: u32 = u32::MAX;
}

#[derive(Clone, PartialEq, Debug)]
pub struct Global {
    pub name: Name,
    /// The type of what is stored. The constant that refers to the global is a pointer to it.
    pub ty: TypeId,
    pub kind: GlobalKind,
    pub space: Space,
    pub init: Option<ConstId>,
    /// Decided by layout. A resource that needs several numbers on a target has several.
    pub bindings: List<Binding>,
    pub io: Option<Io>,
    /// The format that a storage image is declared with, or that all images in an array have.
    ///
    /// It belongs to the declaration and not to the type, so that functions take images of any format.
    pub format: Format,
    /// Other threads see what the shader writes there while it still runs, even those of other groups.
    pub coherent: bool,
    pub memory_words: MemoryWords,
    /// Set for a variable that every entry point exchanges with another stage, as `in` and `out` say in GLSL.
    ///
    /// The variable itself keeps the value while the shader runs, and a parameter of each entry point brings it in or out.
    pub exchange: Option<Mode>,
    /// The output declares the parameter even if nothing uses it, because the host relies on it.
    pub is_kept: bool,
    /// What tools should call the type of a parameter, when the host wants the output to say it.
    pub called: Option<Name>,
    /// The word that the source puts behind a parameter to name it for the host, with the number at its end as written.
    pub semantic: Option<Name>,
    /// Set when only one entry point has this parameter.
    pub entry: Option<EntryId>,
    /// A pass made it, and the program declares no such variable.
    pub made: bool,
    pub note: Option<NoteId>,
    pub span: Span,
}

/// How an argument is passed.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Mode {
    /// By value.
    #[default]
    In,
    /// The parameter is a pointer to a variable of the caller. `Out` starts undefined.
    Out,
    InOut,
    /// A pointer that may alias other memory.
    Ref,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Param {
    pub name: Name,
    /// Where the source declares it.
    pub loc: Loc,
    pub mode: Mode,
    pub io: Option<Io>,
    pub note: Option<NoteId>,
    /// The variable that the parameter brings in or out.
    pub variable: Option<GlobalId>,
    /// The resource that comes in here. The code names the global, as it does for one that the host binds, and never the value.
    pub holds: Option<GlobalId>,
    pub patch: Option<Patch>,
    pub port: Option<Port>,
}

#[derive(Clone, Debug)]
pub struct Func<P: Phase> {
    pub name: Name,
    /// The types are those of the parameters of the body.
    pub params: List<Param>,
    pub result: P::Ty,
    pub result_io: Option<Io>,
    pub body: Body<P>,
    pub inline: Inline,
    /// It comes with the compiler, so nobody who reads the program knows its code.
    /// Its instructions have the place of the call that asked for it first.
    pub library: bool,
    pub span: Span,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Inline {
    #[default]
    Free,
    /// Asked for by `[noinline]`.
    Never,
    /// Asked for by `[ForceInline]`, or needed because the function cannot exist on its own.
    Always,
    /// It belongs to the library, so nobody misses it in the code of a target.
    Small,
    /// Code outside of the module calls it by its name, in these stages as bits. So it stays, with its parameters.
    Exported(u32),
}

impl Inline {
    pub fn is_exported(self) -> bool {
        matches!(self, Inline::Exported(_))
    }
}

/// How many threads a group has in one direction.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Count {
    Known(u32),
    /// The value of a specialization constant, so the host decides when it makes the pipeline. The place is where the source says so.
    Constant(GlobalId, Span),
}

impl Default for Count {
    fn default() -> Count {
        Count::Known(0)
    }
}

impl Count {
    pub fn known(self) -> Option<u32> {
        match self {
            Count::Known(n) => Some(n),
            Count::Constant(..) => None,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct EntryPoint {
    pub func: FuncId,
    pub stage: Stage,
    pub name: Name,
    /// Threads in a group, for the stages that have groups.
    pub threads: [Count; 3],
    /// Requires depth and stencil tests before the shader runs.
    pub early_depth: bool,
    /// Indices of buffers have 64 bits. Without it, only 32 of them count, whatever the type of the index is.
    pub wide_indices: bool,
    pub setup: Setup,
    /// The parameters in the order of the source, which decides their numbers and the order in reflection.
    /// Empty when nobody asked: then come those of the function, followed by the globals of the entry point.
    pub params: List<EntryParam>,
    /// Describes the function and its result.
    pub note: Option<NoteId>,
}

/// Where a parameter of an entry point went.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum EntryParam {
    /// A value exchanged with another stage or the hardware is a parameter of the function, with this number.
    Varying(u32),
    /// A `uniform` parameter is a global whose `entry` is set.
    Uniform(GlobalId),
}

#[derive(Clone, Debug)]
pub struct Module<P: Expanded> {
    pub types: Types,
    pub consts: Consts,
    pub structs: Structs,
    pub globals: Table<GlobalId, Global>,
    pub funcs: Table<FuncId, Func<P>>,
    pub entries: Table<EntryId, EntryPoint>,
    pub notes: Table<NoteId, Note>,
    /// Texts that the program may know only by their hash. The host needs them to turn a hash back into text.
    pub hashed: List<Name>,
}

/// Whether `wanted` accepts a type, or the type of something in its arrays and structs.
pub fn contains(
    types: &Types,
    structs: &Structs,
    t: TypeId,
    wanted: impl Fn(Type) -> bool,
) -> bool {
    find_in(types, structs, t, |t| wanted(t).then_some(())).is_some()
}

/// What `wanted` gives for a type, or for the first type in its arrays and structs for which it gives something.
pub fn find_in<R>(
    types: &Types,
    structs: &Structs,
    mut t: TypeId,
    wanted: impl Fn(Type) -> Option<R>,
) -> Option<R> {
    let mut open: List<TypeId> = List::new();
    // A struct can hold the same struct many times, and looking into each of them would double the work at every level.
    let mut seen: Set<StructId> = Set::new();
    loop {
        let ty = types.get(t);
        if let Some(found) = wanted(ty) {
            return Some(found);
        }
        match ty {
            Type::Array { elem, .. }
            | Type::LateArray { elem, .. }
            | Type::RuntimeArray { elem, .. } => {
                t = elem;
                continue;
            }
            Type::Struct(s) if seen.insert(s) => {
                open.extend(structs[s].fields.iter().map(|f| f.ty));
            }
            _ => {}
        }
        t = open.pop()?;
    }
}

/// Whether something of this type is or holds a pointer of the source language. The address of a variable leads to what is in the variable.
pub fn holds_pointers(types: &Types, structs: &Structs, t: TypeId) -> bool {
    let t = match types.get(t) {
        ty @ Type::Ptr { to, .. } if !ty.is_source_pointer() => to,
        _ => t,
    };
    contains(types, structs, t, Type::is_source_pointer)
}

impl<P: Expanded> Default for Module<P> {
    fn default() -> Self {
        Module {
            types: Types::default(),
            consts: Consts::default(),
            structs: Table::new(),
            globals: Table::new(),
            funcs: Table::new(),
            entries: Table::new(),
            notes: Table::new(),
            hashed: List::new(),
        }
    }
}

impl<P: Expanded> Module<P> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn ty(&self, id: TypeId) -> Type {
        self.types.get(id)
    }
    /// How many instructions all functions have together.
    pub fn insts(&self) -> usize {
        self.funcs.iter().map(|(_, f)| f.body.insts.len()).sum()
    }
    /// Whether the type is a payload that says which shaders use its fields.
    pub fn names_users(&self, id: TypeId) -> bool {
        matches!(self.ty(id), Type::Struct(s) if self.structs[s].names_users())
    }
    /// The last member of a storage block if it is an array whose length only the host knows.
    pub fn open_member(&self, block: Type) -> Option<u32> {
        let Type::StructuredBuffer {
            elem, single: true, ..
        } = block
        else {
            return None;
        };
        let Type::Struct(s) = self.ty(elem) else {
            return None;
        };
        let (last, field) = self.structs[s].fields.iter().enumerate().next_back()?;
        matches!(self.ty(field.ty), Type::RuntimeArray { .. }).then_some(last as u32)
    }
    pub fn const_type(&mut self, id: ConstId) -> TypeId {
        match *self.consts.get(id) {
            Const::Scalar(s, _) => self.types.scalar(s),
            Const::Composite(t, _)
            | Const::Zero(t)
            | Const::Undef(t)
            | Const::Calc { ty: t, .. } => t,
            Const::Global(g) => {
                let g = &self.globals[g];
                self.types.ptr(g.ty, g.space)
            }
            Const::String(_) => self.types.add(Type::String),
        }
    }
    /// The type of an operand of `body`, which has to be a body of this module.
    pub fn val_type(&mut self, body: &Body<P>, v: Val) -> TypeId {
        match v.as_value() {
            Some(v) => body.values[v],
            None => self.const_type(v.as_const().expect("an operand is a value or a constant")),
        }
    }
    pub fn scalar_const(&mut self, s: Scalar, bits: u64) -> Val {
        Val::constant(self.consts.add(Const::Scalar(s, bits)))
    }
    pub fn int(&mut self, n: i64) -> Val {
        self.scalar_const(Scalar::I32, n as u64)
    }
    pub fn uint(&mut self, n: u32) -> Val {
        self.scalar_const(Scalar::U32, n as u64)
    }
    pub fn global_addr(&mut self, g: GlobalId) -> Val {
        Val::constant(self.consts.add(Const::Global(g)))
    }
    /// The type of an element, component or row.
    pub fn elem_type(&mut self, t: TypeId) -> Option<TypeId> {
        match self.types.get(t) {
            Type::Vector(s, _)
            | Type::CoopVec { scalar: s, .. }
            | Type::CoopMat { scalar: s, .. } => Some(self.types.scalar(s)),
            Type::Matrix { scalar, cols, .. } => Some(self.types.vector(scalar, cols as u32)),
            Type::Array { elem, .. }
            | Type::LateArray { elem, .. }
            | Type::RuntimeArray { elem, .. } => Some(elem),
            _ => None,
        }
    }
    /// Whether some function has this instruction.
    pub fn uses(&self, op: Op) -> bool {
        let mut funcs = self.funcs.iter();
        funcs.any(|(_, f)| f.body.insts.iter().any(|(_, i)| i.op == op))
    }
    /// The resources that come in through parameters, so that the host gives them no place.
    pub fn taken(&self) -> Set<GlobalId> {
        let params = self.funcs.iter().flat_map(|(_, f)| f.params.iter());
        params.filter_map(|p| p.holds).collect()
    }
    /// The functions that something outside of the module starts.
    pub fn roots(&self) -> List<FuncId> {
        let mut out = List::new();
        for (_, e) in self.entries.iter() {
            out.push(e.func);
            out.extend(e.setup.patch);
        }
        let is_exported = |f: &FuncId| self.funcs[*f].inline.is_exported();
        out.extend(self.funcs.ids().filter(is_exported));
        out
    }
    /// The functions that code comes to from these, which belong to them, and the globals that all of them name.
    pub fn reached(
        &self,
        starts: impl IntoIterator<Item = FuncId>,
    ) -> (Set<FuncId>, Set<GlobalId>) {
        let mut funcs: Set<FuncId> = starts.into_iter().collect();
        let mut globals = Set::new();
        let mut next = 0;
        while next < funcs.len() {
            let func = &self.funcs[*funcs.at(next)];
            let body = &func.body;
            next += 1;
            for g in func.params.iter().filter_map(|p| p.holds) {
                globals.insert(g);
            }
            for &i in body.order.as_slice() {
                for c in body.args(i).iter().filter_map(|a| a.as_const()) {
                    if let Const::Global(g) = self.consts.get(c) {
                        globals.insert(*g);
                    }
                }
                if body.insts[i].op.names_function() {
                    funcs.insert(FuncId(body.insts[i].data));
                }
            }
        }
        (funcs, globals)
    }
    /// Whether a value of the type contains something that the host binds.
    pub fn has_resource(&self, t: TypeId) -> bool {
        contains(&self.types, &self.structs, t, |t| {
            t.is_resource() || matches!(t, Type::RayQuery { .. } | Type::HitObject)
        })
    }
    pub fn bytes(&self) -> usize {
        let Module {
            types,
            consts,
            structs,
            globals,
            funcs,
            entries,
            notes,
            hashed,
        } = self;
        let tables = [
            types.bytes(),
            consts.bytes(),
            structs.bytes(),
            globals.bytes(),
            funcs.bytes(),
            entries.bytes(),
            notes.bytes(),
            hashed.bytes(),
        ];
        let all = funcs.iter();
        let funcs: usize = all.map(|(_, f)| f.params.bytes() + f.body.bytes()).sum();
        let all = notes.iter();
        let notes: usize = all.map(|(_, n)| n.bytes()).sum();
        let lists = bytes_in(structs.iter().map(|(_, s)| &s.fields))
            + bytes_in(globals.iter().map(|(_, g)| &g.bindings))
            + bytes_in(entries.iter().map(|(_, e)| &e.params));
        tables.into_iter().sum::<usize>() + funcs + notes + lists
    }
    /// Declares that a module meets the conditions of another phase. The verifier checks the claim.
    pub fn into_phase<Q: Expanded>(self) -> Module<Q> {
        let funcs = self.funcs;
        Module {
            types: self.types,
            consts: self.consts,
            structs: self.structs,
            globals: self.globals,
            funcs: funcs
                .iter()
                .map(|(_, f)| Func {
                    name: f.name,
                    params: f.params.clone(),
                    result: f.result,
                    result_io: f.result_io,
                    body: Body {
                        values: f.body.values.clone(),
                        insts: f.body.insts.clone(),
                        regions: f.body.regions.clone(),
                        order: f.body.order.clone(),
                        args: f.body.args.clone(),
                        cases: f.body.cases.clone(),
                        names: f.body.names.clone(),
                        root: f.body.root,
                    },
                    inline: f.inline,
                    library: f.library,
                    span: f.span,
                })
                .collect(),
            entries: self.entries,
            notes: self.notes,
            hashed: self.hashed,
        }
    }
}
