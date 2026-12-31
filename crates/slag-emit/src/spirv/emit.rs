//! Writes a module of target IR as SPIR-V.

use super::block::Asked;
use super::debug::{Debug, Descriptions};
use super::func;
use super::heap::{HeapStrides, Heaps};
use super::late::Touch;
use super::module::{Lacking, Writer};
use super::names::{
    built_in, capability, decoration, execution_mode, execution_model, op, scope, storage_class,
};
use super::rays::class_of;
use super::rules::Mode;
use super::system::BuiltInKey;
use super::texture::{atomic_format, has_word};
use super::types::{Content, Marked};
use crate::Length;
use crate::exported;
use crate::formats::{named_format, unusual_format};
use crate::hits::{Vendor, location};
use slag_base::*;
use slag_ir::spirv::Block;
use slag_ir::spirv::grammar::kind;
use slag_ir::*;

const TOO_LONG: &str = "an instruction with more than 65535 words in SPIR-V";
/// The length of an instruction has 16 bits, and three words come before the values that it puts together.
pub const MOST_VALUES: u32 = u16::MAX as u32 - 3;

/// What the host asks for besides the platform.
#[derive(Clone, Copy, Default)]
pub struct Options<'a> {
    pub debug: Debug<'a>,
    /// The host has promised `SPV_EXT_demote_to_helper_invocation`, so `discard` lets the pixel go on as a helper even before version 1.6.
    pub can_demote: bool,
    pub heap_strides: HeapStrides,
    /// The host has promised the memory model of Vulkan, which is then used even if nothing needs it.
    pub has_vulkan_memory: bool,
    /// The host has promised `SPV_NV_shader_invocation_reorder`, which is then used for hit objects instead of the extension for all devices.
    pub has_nv_hits: bool,
    /// The host has promised `SPV_NV_shader_subgroup_partitioned`, which is then named instead of the extension for all devices.
    pub has_nv_partitions: bool,
    pub denormals: Denormals,
    /// The module has the texts of its files even if it only tells lines. With descriptions it always has them.
    pub has_sources: bool,
    /// The module is going to be [separated](super::separate) from what it tells about its source.
    pub is_separate: bool,
    /// What the code calls its entry points, if not as the source does. Diagnostics say the name in the source.
    pub entry_name: Option<Name>,
}

/// How a global appears in the module.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Slot {
    /// A variable with the content of the global.
    Variable { id: u32, class: u32 },
    /// A constant. It has no address.
    Constant(u32),
    /// An array or a struct whose first part is the global.
    First { id: u32, class: u32 },
    /// A variable of another type, whose first components are converted by each load.
    Convert { id: u32, ty: Type },
    /// What the hardware counts from another start: the difference of two variables.
    Difference { id: u32, start: u32, ty: Type },
    /// The low two bits of a variable.
    LowBits { id: u32, ty: Type },
    /// The descriptors of one type in a heap: its variable, and the array as which the type sees it.
    /// The class is the one of the memory of buffers, and `UniformConstant` for everything else.
    Heap { id: u32, array: u32, class: u32 },
}

/// A second variable for the memory or the counter of a buffer.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum View {
    /// The hidden counter of a structured buffer.
    Counter,
    /// A raw buffer as an array of something else than `uint`: another scalar, or a vector of two or four.
    Elements(Type),
}

/// What the functions of the module need, found before any of them is written.
#[derive(Clone, Default)]
pub struct FuncInfo {
    pub id: u32,
    /// The stages of the entry points that reach the function, as bits.
    pub stages: u32,
    globals: Set<GlobalId>,
    /// The storage images from which it reads in the ordinary way.
    reads: Set<GlobalId>,
    calls: List<FuncId>,
    /// Computes differences between neighbouring threads.
    pub crosses: Option<Loc>,
    /// Its result can depend on which threads run it together.
    pub is_joint: bool,
    pub touch: Touch,
    /// The variables that the written function refers to, with their storage classes.
    pub variables: List<(u32, u32)>,
    /// What blocks in the function say about the entry points that reach it: `OpExecutionMode` or its relative, and the words.
    pub modes: List<Mode>,
}

pub struct Emitter<'a> {
    pub m: &'a Module<Target>,
    pub names: &'a Names,
    pub options: &'a Options<'a>,
    pub diags: &'a mut Diags,
    pub w: Writer,
    /// The place of the instruction that is being written.
    pub loc: Loc,
    pub depth: u32,
    pub types: Map<Type, u32>,
    pub marked: Map<Marked, u32>,
    pub open_structs: List<StructId>,
    /// Pointer types that are used before their target is complete: the id, the target and the stride.
    pub waiting: List<(u32, TypeId, u32)>,
    pub constants: Map<ConstId, u32>,
    pub funcs: Table<FuncId, FuncInfo>,
    pub slots: Map<GlobalId, Slot>,
    /// The variables for values of the hardware.
    pub built_ins: Map<BuiltInKey, u32>,
    /// The input variables whose loads have to say that the value can change.
    pub volatile: Set<u32>,
    views: Map<(GlobalId, View), u32>,
    bound_types: Map<GlobalId, u32>,
    pub heaps: Heaps,
    /// Variables for constants that are indexed by a value.
    tables: Map<u32, u32>,
    /// Storage images without a format that atomic instructions use.
    atomic_images: Set<GlobalId>,
    /// The storage images from which the entry points read in the ordinary way.
    pub read_images: Set<GlobalId>,
    /// The pixel goes on as a helper after a `discard`, whatever the version.
    pub demotes: bool,
    /// The module has the memory model of Vulkan.
    pub has_vulkan_memory: bool,
    /// Where the module has its hit objects from, once it needs them.
    pub hits_of: Option<Vendor>,
    /// The one entry point of the module, for which all holds that holds for the module.
    alone: Option<EntryId>,
    /// The specialization constants in the vector with the size of a group.
    sizes: Map<GlobalId, u32>,
    pub told: Descriptions,
    /// The blocks of `spirv_asm`, by their code.
    pub blocks: Map<Name, Shared<Block>>,
    /// What these blocks need, until the module declares it.
    pub asked: List<Asked>,
    /// Where a block uses the decoration `BufferBlock`, which only old versions have.
    pub old_block: Option<Loc>,
    /// What these blocks declare for themselves, by the block, the line and the words.
    pub own: Map<List<u32>, u32>,
    reported: Set<Text>,
    reported_here: OncePerPlace<Text>,
    failed: bool,
}

/// Writes a module with the given entry points.
///
/// The version of the platform is a limit. The module gets the lowest version that has everything it uses.
/// Reports what cannot be expressed and gives nothing then.
pub fn emit(
    module: &Module<Target>,
    platform: &Platform,
    entries: &[EntryId],
    options: &Options,
    room: &mut Room,
    names: &Names,
    diags: &mut Diags,
) -> Option<List<u32>> {
    if entries.is_empty() {
        let what =
            "the SPIR-V would be empty, because no function of this program is an entry point";
        diags.push(Diag::error(57004, Span::NONE, what).help(
            "mark a function with its stage, such as '[shader(\"compute\")]', or name one with '-entry'",
        ));
        return None;
    }
    let before = diags.errors();
    exported::check_entries(
        module,
        Lang::Spirv,
        entries,
        options.entry_name,
        names,
        diags,
    );
    let has_names = diags.errors() == before;
    let mut e = Emitter {
        m: module,
        names,
        options,
        diags,
        w: Writer::new(platform.version, room.code(module)),
        loc: Loc::NONE,
        depth: 0,
        types: Map::new(),
        marked: Map::new(),
        open_structs: List::new(),
        waiting: List::new(),
        constants: Map::new(),
        funcs: Table::new(),
        slots: Map::new(),
        built_ins: Map::new(),
        volatile: Set::new(),
        views: Map::new(),
        bound_types: Map::new(),
        heaps: Heaps::default(),
        tables: Map::new(),
        atomic_images: Set::new(),
        read_images: Set::new(),
        demotes: options.can_demote || module.uses(Op::IsHelper),
        has_vulkan_memory: false,
        hits_of: None,
        alone: match entries {
            &[only] => Some(only),
            _ => None,
        },
        sizes: Map::new(),
        told: Descriptions::default(),
        blocks: Map::new(),
        asked: List::new(),
        old_block: None,
        own: Map::new(),
        reported: Set::new(),
        reported_here: OncePerPlace::new(),
        failed: false,
    };
    e.tell_language(false);
    e.survey(entries);
    e.choose_memory_model();
    for (f, _) in module.funcs.iter() {
        if e.funcs[f].stages != 0 && !e.failed {
            func::function(&mut e, f);
        }
    }
    if !e.failed {
        e.settle_asked();
        e.check_pushed(entries);
    }
    // What is wrong with one entry point says nothing about the others.
    if !e.failed {
        e.entries(entries);
    }
    e.check_old_block();
    e.tell_language(true);
    if e.w.is_full() {
        room.overflow();
        return None;
    }
    if e.w.overflow {
        e.unsupported(TOO_LONG);
    }
    if e.failed || !has_names {
        return None;
    }
    let addresses =
        e.w.has_capability(capability::PhysicalStorageBufferAddresses);
    let addressing = if addresses { ADDRESSES } else { LOGICAL };
    let memory = if e.has_vulkan_memory { VULKAN } else { GLSL450 };
    Some(e.w.finish(addressing, memory))
}

const LOGICAL: u32 = 0;
const ADDRESSES: u32 = 5348;
const GLSL450: u32 = 1;
const VULKAN: u32 = 3;

impl<'a> Emitter<'a> {
    // Messages.

    pub fn span(&self) -> Span {
        Span::at(self.loc, 1)
    }
    pub fn report(&mut self, d: Diag) {
        self.failed = true;
        if self.reported.insert(d.message.clone()) {
            self.diags.push(d);
        }
    }
    /// Reports a mistake that a program can make at several places, each of which has to change.
    pub fn report_here(&mut self, d: Diag) {
        self.failed = true;
        if self.reported_here.is_first(self.loc, d.message.clone()) {
            self.diags.push(d);
        }
    }
    /// Says something about code that is written all the same.
    pub fn warn(&mut self, d: Diag) {
        if self.reported.insert(d.message.clone()) {
            self.diags.push(d);
        }
    }
    pub fn unsupported(&mut self, what: impl core::fmt::Display) {
        self.refuse(what, crate::instead::NOTHING);
    }
    /// The same for something that a program can write in another way.
    pub fn refuse(&mut self, what: impl core::fmt::Display, help: &str) {
        self.report(Diag::unsupported(self.span(), what, help));
    }
    /// Whether one instruction would have to put more values together than it can hold. It is reported.
    pub fn is_too_long(&mut self, len: u32) -> bool {
        let is_so = len > MOST_VALUES;
        if is_so {
            let what = text!("way to make an array from more than {MOST_VALUES} values");
            let help = "read the values from a buffer, or use several arrays with fewer values";
            self.report(Diag::absent(self.span(), "SPIR-V", what).help(help));
        }
        is_so
    }
    /// The module breaks a promise of [`slag_ir::target`]. Gives an id that nobody will see.
    pub fn internal(&mut self, what: Text) -> u32 {
        // Values are missing after an error, and only the error itself helps the user.
        if self.failed {
            return 0;
        }
        let d = Diag::new(Severity::Error, Code::INTERNAL, self.span(), what);
        self.report(d);
        0
    }
    /// Something needs a later version than the target allows.
    pub fn lacking(&mut self, what: &str, needs: Lacking) {
        let allowed = Platform {
            version: self.w.ceiling(),
            ..Platform::new(Lang::Spirv)
        };
        self.report(allowed.too_old(needs.0, what, self.span()));
    }
    /// Raises the version. Tells whether the target allows it.
    pub fn need(&mut self, version: (u8, u8), what: &str) -> bool {
        let r = self.w.need(version);
        if let Err(l) = r {
            self.lacking(what, l);
        }
        r.is_ok()
    }
    pub fn capability(&mut self, c: u32) {
        if let Err(l) = self.w.capability(c) {
            let name = spirv::enum_row(kind::Capability, c).map_or("", |r| r.name);
            self.lacking(&text!("the capability {name}"), l);
        }
    }

    pub fn extension(&mut self, name: &str) {
        if let Err(l) = self.w.extension(name) {
            self.lacking(&text!("the extension '{name}'"), l);
        }
    }
    /// A capability that several extensions have, when not the first of them is the one that devices know.
    pub fn capability_by(&mut self, c: u32, extension: &'static str) {
        if let Err(l) = self.w.capability_by(c, extension) {
            self.lacking(&text!("the extension '{extension}'"), l);
        }
    }

    /// Asks whether the pixel is a helper. No version has the instruction without the extension.
    pub fn is_helper(&mut self) {
        let c = capability::DemoteToHelperInvocation;
        self.capability_by(c, "SPV_EXT_demote_to_helper_invocation");
    }

    /// Asks for sets of threads. The two extensions share the numbers of the capability and of the instructions.
    pub fn partitions(&mut self) {
        let c = capability::GroupNonUniformPartitionedEXT;
        match self.options.has_nv_partitions {
            true => self.capability_by(c, "SPV_NV_shader_subgroup_partitioned"),
            false => self.capability(c),
        }
    }

    // What is needed.

    /// Finds the functions, the globals and the stages that belong together.
    fn survey(&mut self, entries: &[EntryId]) {
        let m = self.m;
        for (_, f) in m.funcs.iter() {
            let b = &f.body;
            let mut info = FuncInfo {
                touch: Touch::of(m, b),
                ..FuncInfo::default()
            };
            let mut handles: Map<ValueId, GlobalId> = Map::new();
            for &i in b.order.as_slice() {
                let inst = &b.insts[i];
                for a in b.args(i) {
                    if let Some(Const::Global(g)) = a.as_const().map(|c| m.consts.get(c)) {
                        info.globals.insert(*g);
                        if let Some(v) = inst.results.first() {
                            handles.insert(v, *g);
                        }
                    }
                }
                // A handle and the pointer it was loaded from lead back to the global.
                let from = b.args(i).first().and_then(|a| a.as_value());
                if let (Some(&g), Some(v)) =
                    (from.and_then(|v| handles.get(&v)), inst.results.first())
                    && matches!(inst.op, Op::Load | Op::ElemPtr)
                {
                    handles.insert(v, g);
                }
                match inst.op {
                    op if op.names_function() => info.calls.push(FuncId(inst.data)),
                    Op::TexAtomic => {
                        if let Some(&g) = from.and_then(|v| handles.get(&v)) {
                            self.atomic_images.insert(g);
                        }
                    }
                    Op::TexLoad => {
                        if let Some(&g) = from.and_then(|v| handles.get(&v)) {
                            info.reads.insert(g);
                        }
                    }
                    Op::Asm => self.survey_block(inst, &mut info),
                    Op::Header => self.wish_version(inst, b.args(i)),
                    Op::Wave => info.is_joint = true,
                    _ if inst.has_slopes() => {
                        info.crosses.get_or_insert(inst.loc);
                        info.is_joint = true;
                    }
                    _ => {}
                }
            }
            self.funcs.push(info);
        }
        self.tell_callers();
        for &e in entries {
            let e = &m.entries[e];
            for f in self.reached(e.func) {
                self.funcs[f].stages |= 1 << e.stage as u32;
            }
        }
        for f in m.funcs.ids() {
            let info = &mut self.funcs[f];
            if info.stages != 0 {
                info.id = self.w.id();
                for &g in info.reads.iter() {
                    self.read_images.insert(g);
                }
            }
        }
        for &e in entries {
            let called = |f: FuncId| self.funcs.iter().any(|(_, i)| i.calls.contains(&f));
            let e = &m.entries[e];
            if called(e.func) {
                let name = self.names.get(e.name);
                self.internal(text!("the entry point '{name}' is also called"));
            }
        }
    }
    /// Lets the callers of a function know what they do through it.
    fn tell_callers(&mut self) {
        let mut callers: Map<FuncId, List<FuncId>> = Map::new();
        for (f, info) in self.funcs.iter() {
            for &c in &info.calls {
                callers.get_or_insert_with(c, List::new).push(f);
            }
        }
        let mut open: List<FuncId> = callers.keys().copied().collect();
        while let Some(f) = open.pop() {
            let (is_joint, touch) = (self.funcs[f].is_joint, self.funcs[f].touch);
            for &c in callers.get(&f).into_iter().flatten() {
                let info = &mut self.funcs[c];
                let is_new = info.touch.add(touch) | (is_joint && !info.is_joint);
                info.is_joint |= is_joint;
                if is_new {
                    open.push(c);
                }
            }
        }
    }
    /// Follows `__spirv_version` as far as the target allows. What code really needs is asked for where that code is written.
    fn wish_version(&mut self, inst: &Inst, args: &[Val]) {
        let text = args.first().and_then(|a| a.as_const::<ConstId>());
        if Header::from_bits(inst.data) == Header::SpirvVersion
            && let Some(&Const::String(text)) = text.map(|c| self.m.consts.get(c))
            && let Some((major, minor)) = self.names.get(text).split_once('.')
            && let (Ok(major), Ok(minor)) = (major.parse(), minor.parse())
        {
            _ = self.w.need((major, minor));
        }
    }
    /// The function and all that it calls, directly or not.
    fn reached(&self, f: FuncId) -> List<FuncId> {
        let mut seen = Set::new();
        seen.insert(f);
        let mut out = List::from([f]);
        let mut at = 0;
        while at < out.len() {
            for &c in &self.funcs[out[at]].calls {
                if seen.insert(c) {
                    out.push(c);
                }
            }
            at += 1;
        }
        out
    }

    // Entry points.

    /// Reports entry points that use too many blocks of push constants.
    ///
    /// The functions have to be written, because what follows an `OpKill` is not. The program can name more blocks than the module does.
    fn check_pushed(&mut self, entries: &[EntryId]) {
        for &e in entries {
            let reached = self.reached(self.m.entries[e].func);
            let is_used = |id: u32| {
                let named = (id, storage_class::PushConstant);
                let mut funcs = reached.iter();
                funcs.any(|&f| self.funcs[f].variables.contains(&named))
            };
            let blocks = self.slots.iter().filter_map(|(&g, s)| match s {
                Slot::Variable { id, .. } if is_used(*id) => Some(g),
                _ => None,
            });
            let blocks = blocks.collect();
            if let Some(d) = crate::pushed::too_many(self.m, e, blocks, "Vulkan", self.names) {
                self.report(d);
            }
        }
    }
    /// Declares the entry points.
    ///
    /// Which variables one has to list depends on the version of the module, which any other one can raise.
    fn entries(&mut self, entries: &[EntryId]) {
        let started: List<_> = entries.iter().map(|&id| self.start_entry(id)).collect();
        self.settle_scenes();
        for (&id, (model, reached)) in entries.iter().zip(&started) {
            self.finish_entry(id, *model, reached);
        }
    }
    /// Declares what an entry point needs besides its code.
    fn start_entry(&mut self, id: EntryId) -> (u32, List<FuncId>) {
        let e = &self.m.entries[id];
        self.loc = self.m.funcs[e.func].span.start;
        let reached = self.reached(e.func);
        let func = self.funcs[e.func].id;
        let model = self.model(e.stage);
        self.modes(e, func, &reached);
        self.block_modes(e.stage, func, &reached);
        for (g, global) in self.m.globals.iter() {
            if global.is_kept && global.entry.is_none_or(|e| e == id) {
                self.slot(g, 1 << e.stage as u32);
            }
        }
        (model, reached)
    }
    fn finish_entry(&mut self, id: EntryId, model: u32, reached: &[FuncId]) {
        let e = &self.m.entries[id];
        let func = self.funcs[e.func].id;
        let mut words = List::from([model, func]);
        super::asm::push_string(
            &mut words,
            self.names.get(self.options.entry_name.unwrap_or(e.name)),
        );
        // Up to version 1.3 the interface holds only what stages exchange, later it holds every variable.
        let all = self.w.version() >= (1, 4);
        let mut variables: List<u32> = List::new();
        for f in reached {
            for &(id, class) in &self.funcs[*f].variables {
                if all || class == storage_class::Input || class == storage_class::Output {
                    variables.push(id);
                }
            }
        }
        for (g, global) in self.m.globals.iter().filter(|_| all) {
            let is_received = global.space.is_received() && global.entry == Some(id);
            let is_kept = global.is_kept && global.entry.is_none_or(|e| e == id);
            if (is_received || is_kept)
                && let Slot::Variable { id, .. } = self.slot(g, 1 << e.stage as u32)
            {
                variables.push(id);
            }
        }
        variables.sort_unstable();
        variables.dedup();
        words.extend_from_slice(&variables);
        self.w.put(|s| &mut s.entries, op::EntryPoint, &words);
        self.describe_entry(e.func);
    }
    /// A scene that no ray uses still needs a capability that has its type.
    fn settle_scenes(&mut self) {
        let has_rays = [capability::RayTracingKHR, capability::RayQueryKHR]
            .iter()
            .any(|&c| self.w.has_capability(c));
        if !has_rays && self.types.contains_key(&Type::AccelerationStructure) {
            self.capability(capability::RayQueryKHR);
        }
    }
    fn model(&mut self, stage: Stage) -> u32 {
        if stage.is_of_rays() {
            self.need_rays();
        }
        match stage {
            Stage::Vertex => execution_model::Vertex,
            Stage::Fragment => execution_model::Fragment,
            Stage::Compute => execution_model::GLCompute,
            Stage::Hull => {
                self.capability(capability::Tessellation);
                execution_model::TessellationControl
            }
            Stage::Domain => {
                self.capability(capability::Tessellation);
                execution_model::TessellationEvaluation
            }
            Stage::Geometry => {
                self.capability(capability::Geometry);
                execution_model::Geometry
            }
            Stage::Mesh | Stage::Amplification => {
                // The extension needs this version.
                self.need((1, 4), "a mesh shader");
                self.capability(capability::MeshShadingEXT);
                match stage {
                    Stage::Mesh => execution_model::MeshEXT,
                    _ => execution_model::TaskEXT,
                }
            }
            Stage::RayGeneration => execution_model::RayGenerationKHR,
            Stage::Intersection => execution_model::IntersectionKHR,
            Stage::AnyHit => execution_model::AnyHitKHR,
            Stage::ClosestHit => execution_model::ClosestHitKHR,
            Stage::Miss => execution_model::MissKHR,
            Stage::Callable => execution_model::CallableKHR,
            Stage::Node => {
                self.internal(text!("SPIR-V has no work graphs"));
                execution_model::GLCompute
            }
        }
    }
    fn mode(&mut self, func: u32, mode: u32, words: &[u32]) {
        let mut all = List::from([func, mode]);
        all.extend_from_slice(words);
        self.w.put(|s| &mut s.modes, op::ExecutionMode, &all);
    }
    /// How many threads run together.
    fn group_size(&mut self, func: u32, threads: [Count; 3]) {
        let m = self.m;
        // A constant without a default value has to be set by the host, so any number will do.
        let sizes = threads.map(|t| match t {
            Count::Known(n) => n.max(1),
            Count::Constant(g, _) => match m.globals[g].init.map(|c| m.consts.get(c)) {
                Some(Const::Scalar(_, n)) => (*n as u32).max(1),
                _ => 1,
            },
        });
        if threads.iter().all(|t| t.known().is_some()) {
            return self.mode(func, execution_mode::LocalSize, &sizes);
        }
        let is_old = self.has_old_sizes();
        let ids = threads.map(|t| match t {
            Count::Known(n) if is_old => self.number(Scalar::U32, n as u64),
            Count::Known(n) => self.number(Scalar::I32, n as u64),
            Count::Constant(g, _) if is_old => self.size_constant(g),
            Count::Constant(g, _) => match self.slot(g, 0) {
                Slot::Constant(id) => id,
                _ => self.internal(text!("a number of threads is a variable")),
            },
        });
        if is_old {
            let ty = self.ty(Type::Vector(Scalar::U32, 3));
            let size = self
                .w
                .declare_new(op::SpecConstantComposite, Some(ty), &ids);
            let meaning = [built_in::WorkgroupSize];
            self.w.decorate(size, decoration::BuiltIn, &meaning);
            self.mode(func, execution_mode::LocalSize, &sizes);
        } else if self.need((1, 2), "a number of threads from a specialization constant") {
            let mut words = List::from([func, execution_mode::LocalSizeId]);
            words.extend_from_slice(&ids);
            self.w.put(|s| &mut s.modes, op::ExecutionModeId, &words);
        }
    }
    /// Whether a vector gives the size of a group that specialization constants choose.
    ///
    /// Vulkan before 1.3 has `LocalSizeId` only with an extension, and a host that allows only old versions may have devices without it.
    /// The form that every device knows speaks for all entry points of the module.
    fn has_old_sizes(&self) -> bool {
        !self.w.prefers((1, 6)) && self.alone.is_some()
    }
    /// Whether this vector has the specialization constant.
    fn is_size(&self, id: GlobalId) -> bool {
        let is_same = |t: &Count| matches!(t, Count::Constant(g, _) if *g == id);
        self.has_old_sizes()
            && self
                .alone
                .is_some_and(|e| self.m.entries[e].threads.iter().any(is_same))
    }
    /// A specialization constant that stands in this vector.
    ///
    /// Who sets the constants looks for them there, so they need the type of its numbers. Metal, to which MoltenVK hands it on, allows only numbers without a sign.
    fn size_constant(&mut self, id: GlobalId) -> u32 {
        if let Some(&size) = self.sizes.get(&id) {
            return size;
        }
        let g = &self.m.globals[id];
        let size = match g.kind {
            GlobalKind::Specialization(n) => self.specialization(g, Type::Scalar(Scalar::U32), n),
            _ => self.internal(text!("a number of threads is a variable")),
        };
        self.sizes.insert(id, size);
        size
    }
    fn modes(&mut self, e: &EntryPoint, func: u32, reached: &[FuncId]) {
        use execution_mode::*;
        if e.stage == Stage::Fragment {
            self.mode(func, OriginUpperLeft, &[]);
            // What the depth test leaves is known only when it comes first.
            if e.early_depth || e.setup.post_depth {
                self.mode(func, EarlyFragmentTests, &[]);
            }
            if e.setup.post_depth {
                self.capability(capability::SampleMaskPostDepthCoverage);
                self.mode(func, PostDepthCoverage, &[]);
            }
            if e.setup.full_quads {
                self.capability(capability::QuadControlKHR);
                self.mode(func, RequireFullQuadsKHR, &[]);
            }
            for s in self.outputs(reached) {
                match s {
                    System::Depth => self.mode(func, DepthReplacing, &[]),
                    System::DepthGreaterEqual => {
                        self.mode(func, DepthReplacing, &[]);
                        self.mode(func, DepthGreater, &[]);
                    }
                    System::DepthLessEqual => {
                        self.mode(func, DepthReplacing, &[]);
                        self.mode(func, DepthLess, &[]);
                    }
                    System::StencilRef => self.mode(func, StencilRefReplacingEXT, &[]),
                    _ => {}
                }
            }
            if self.is_ordered(reached) {
                self.capability(capability::FragmentShaderPixelInterlockEXT);
                self.mode(func, PixelInterlockOrderedEXT, &[]);
            }
        }
        self.setup(e.stage, &e.setup, func);
        let groups = [Stage::Compute, Stage::Mesh, Stage::Amplification];
        if groups.contains(&e.stage) {
            self.group_size(func, e.threads);
        }
        if e.wide_indices {
            self.capability(capability::Shader64BitIndexingEXT);
            self.mode(func, Shader64BitIndexingEXT, &[]);
        }
        if e.setup.quad_slopes {
            self.capability(capability::QuadControlKHR);
            self.mode(func, QuadDerivativesKHR, &[]);
        }
        for (bits, d) in self.options.denormals.chosen() {
            let (capability, mode) = match d {
                Denormal::Flush => (capability::DenormFlushToZero, DenormFlushToZero),
                _ => (capability::DenormPreserve, DenormPreserve),
            };
            self.capability(capability);
            self.extension("SPV_KHR_float_controls");
            self.mode(func, mode, &[bits]);
        }
        if e.setup.reconverges {
            self.extension("SPV_KHR_maximal_reconvergence");
            self.mode(func, MaximallyReconvergesKHR, &[]);
        }
        let fours = e.setup.fours.named();
        match fours {
            Some(Fours::Rows) => {
                self.capability(capability::ComputeDerivativeGroupLinearKHR);
                self.mode(func, DerivativeGroupLinearKHR, &[]);
            }
            Some(Fours::Quads) => {
                self.capability(capability::ComputeDerivativeGroupQuadsKHR);
                self.mode(func, DerivativeGroupQuadsKHR, &[]);
            }
            None => {}
        }
        let crosses = reached.iter().find_map(|&f| self.funcs[f].crosses);
        let Some(loc) = crosses.filter(|_| e.stage != Stage::Fragment && fours.is_none()) else {
            return;
        };
        self.loc = loc;
        let d = Diag::error(
            36107,
            self.span(),
            text!(
                "entrypoint '{}' uses features that are not available in '{}' stage for 'spirv' compilation target.",
                self.names.get(e.name),
                e.stage.name()
            ),
        )
        .here("this needs the difference to neighbouring threads")
        .help("name the mip level, for example with SampleLevel");
        self.report(d);
    }
    /// The modes of stages that make vertices.
    fn setup(&mut self, stage: Stage, s: &Setup, func: u32) {
        use execution_mode::*;
        let takes = s.takes.map(|p| match p {
            Primitive::Point => InputPoints,
            Primitive::Line => InputLines,
            Primitive::LineAdj => InputLinesAdjacency,
            Primitive::TriangleAdj => InputTrianglesAdjacency,
            _ => Triangles,
        });
        let domain = s.domain.map(|d| match d {
            Domain::Triangle => Triangles,
            Domain::Quad => Quads,
            Domain::Isoline => Isolines,
        });
        let spacing = s.partitioning.map(|p| match p {
            Partitioning::FractionalEven => SpacingFractionalEven,
            Partitioning::FractionalOdd => SpacingFractionalOdd,
            // Vulkan does not round to powers of two, and the nearest that it has are whole numbers.
            Partitioning::Integer | Partitioning::Pow2 => SpacingEqual,
        });
        let gives = s.gives.map(|p| match (stage, p) {
            (Stage::Geometry, Primitive::Point) | (Stage::Mesh, Primitive::Point) => OutputPoints,
            (Stage::Geometry, Primitive::Line) => OutputLineStrip,
            (Stage::Geometry, _) => OutputTriangleStrip,
            (Stage::Mesh, Primitive::Line) => OutputLinesEXT,
            (Stage::Mesh, _) => OutputTrianglesEXT,
            (_, Primitive::Point) => PointMode,
            (_, Primitive::TriangleCcw) => VertexOrderCcw,
            _ => VertexOrderCw,
        });
        // Lines have no order of their vertices.
        let gives = gives.filter(|_| s.domain.is_none() || s.gives != Some(Primitive::Line));
        for mode in [takes, domain, spacing].into_iter().flatten() {
            self.mode(func, mode, &[]);
        }
        let counts = [
            (OutputVertices, s.vertices),
            (OutputPrimitivesEXT, s.primitives),
            (Invocations, s.instances),
        ];
        for (mode, n) in counts {
            if n != 0 {
                self.mode(func, mode, &[n]);
            }
        }
        if let Some(mode) = gives {
            self.mode(func, mode, &[]);
        }
    }
    /// The values for the hardware that the functions write.
    fn outputs(&self, reached: &[FuncId]) -> List<System> {
        let mut out = List::new();
        for f in reached {
            for g in self.funcs[*f].globals.iter() {
                let g = &self.m.globals[*g];
                if let (GlobalKind::Output, Some(s)) = (g.kind, g.io.and_then(|io| io.system))
                    && !out.contains(&s)
                {
                    out.push(s);
                }
            }
        }
        out
    }
    /// Whether threads of the same pixel run a part of the functions one after the other.
    fn is_ordered(&self, reached: &[FuncId]) -> bool {
        reached.iter().any(|&f| {
            let b = &self.m.funcs[f].body;
            let mut all = b.order.as_slice().iter();
            all.any(|&i| b.insts[i].op == Op::Interlock)
        })
    }

    // Globals.

    /// What a global binds, and the lengths of the arrays around it, the outermost first.
    pub fn resource(&self, t: TypeId) -> (Type, List<Length>) {
        let mut lengths = List::new();
        let mut t = self.m.ty(t);
        loop {
            let Some((elem, len)) = Length::of(t) else {
                return (t, lengths);
            };
            lengths.push(len);
            t = self.m.ty(elem);
        }
    }
    /// The global in the module. Its variable is declared when it is first asked for.
    pub fn slot(&mut self, id: GlobalId, stages: u32) -> Slot {
        if let Some(s) = self.slots.get(&id) {
            return *s;
        }
        let g = &self.m.globals[id];
        let loc = self.loc;
        self.loc = g.span.or(loc.into()).start;
        let slot = match g.kind {
            GlobalKind::Param | GlobalKind::Heap => self.param(id),
            GlobalKind::Static | GlobalKind::Shared => {
                let own = match g.kind {
                    GlobalKind::Static => storage_class::Private,
                    _ => storage_class::Workgroup,
                };
                let class = match g.space {
                    Space::HitObjectAttribute => match self.need_hits() {
                        Vendor::Nv => storage_class::HitObjectAttributeNV,
                        Vendor::Ext => storage_class::HitObjectAttributeEXT,
                    },
                    space => class_of(space).unwrap_or(own),
                };
                let slot = self.variable(g, class);
                if let (Slot::Variable { id: v, .. }, Some(n)) = (slot, location(self.m, id)) {
                    self.w.decorate(v, decoration::Location, &[n]);
                }
                slot
            }
            GlobalKind::Const => match g.init {
                Some(c) => Slot::Constant(self.constant(c)),
                None => Slot::Constant(self.internal(text!("a constant has no value"))),
            },
            GlobalKind::Specialization(n) => {
                let t = self.m.ty(g.ty);
                Slot::Constant(match t.scalar() {
                    Some(from) if self.is_size(id) => {
                        let size = self.size_constant(id);
                        self.special_cast(size, Scalar::U32, Type::Scalar(from))
                    }
                    _ => self.specialization(g, t, n),
                })
            }
            GlobalKind::Input | GlobalKind::Output => self.varying(id, stages),
        };
        if let Slot::Variable { id: variable, .. } = slot {
            self.describe_global(id, variable);
        }
        self.loc = loc;
        self.slots.insert(id, slot);
        slot
    }
    fn variable(&mut self, g: &Global, class: u32) -> Slot {
        let name = self.names.get(g.name);
        // SPIRV-Cross declares an address in shared memory with two kinds of memory at once, unless it lies in a struct.
        if class == storage_class::Workgroup && self.is_address(g.ty) {
            let ty = self.cell(g.ty);
            let init = (g.init).map(|_| self.w.declare(op::ConstantNull, Some(ty), &[]));
            let id = self.new_variable(class, ty, init, name);
            self.note_address(id, g.ty);
            return Slot::First { id, class };
        }
        let ty = self.type_id(g.ty);
        let init = g.init.map(|c| {
            let zero = matches!(self.m.consts.get(c), Const::Zero(_));
            if class == storage_class::Workgroup && !zero {
                self.unsupported("groupshared variables with a value other than zero in SPIR-V");
            }
            self.constant(c)
        });
        let id = self.new_variable(class, ty, init, name);
        self.note_address(id, g.ty);
        Slot::Variable { id, class }
    }
    /// Says that an address in a variable may be the same as another one.
    ///
    /// Without the word a compiler may assume that nobody else has the address.
    pub fn note_address(&mut self, variable: u32, t: TypeId) {
        if self.has_address(t) {
            self.w.decorate(variable, decoration::AliasedPointer, &[]);
        }
    }
    pub fn new_variable(&mut self, class: u32, ty: u32, init: Option<u32>, name: &str) -> u32 {
        let ptr = Some(self.pointer(class, ty));
        let id = match init {
            Some(c) => self.w.declare_new(op::Variable, ptr, &[class, c]),
            None => self.w.declare_new(op::Variable, ptr, &[class]),
        };
        self.w.name(id, name);
        id
    }
    /// A variable that holds a constant.
    pub fn constant_variable(&mut self, c: u32, ty: u32) -> u32 {
        if let Some(&id) = self.tables.get(&c) {
            return id;
        }
        let id = self.new_variable(storage_class::Private, ty, Some(c), "");
        self.tables.insert(c, id);
        id
    }
    /// Whether a variable holds a constant of the program.
    pub fn is_table(&self, variable: u32) -> bool {
        self.tables.values().any(|&id| id == variable)
    }
    /// Declares a specialization constant with the type `t`, which can differ from its own only in the sign.
    fn specialization(&mut self, g: &Global, t: Type, number: u32) -> u32 {
        let ty = Some(self.ty(t));
        let bits = match g.init.map(|c| self.m.consts.get(c)) {
            Some(Const::Scalar(_, bits)) => *bits,
            None | Some(Const::Zero(_)) => 0,
            _ => return self.internal(text!("a specialization constant is not a scalar")),
        };
        let id = match t {
            Type::Scalar(Scalar::Bool) if bits != 0 => {
                self.w.declare_new(op::SpecConstantTrue, ty, &[])
            }
            Type::Scalar(Scalar::Bool) => self.w.declare_new(op::SpecConstantFalse, ty, &[]),
            Type::Scalar(s) => {
                let words = [bits as u32, (bits >> 32) as u32];
                let len = if s.bits() == 64 { 2 } else { 1 };
                self.w.declare_new(op::SpecConstant, ty, &words[..len])
            }
            _ => return self.internal(text!("a specialization constant is not a scalar")),
        };
        self.w.decorate(id, decoration::SpecId, &[number]);
        self.w.name(id, self.names.get(g.name));
        id
    }
    /// The class of storage buffers and the mark of their structs.
    fn storage(&mut self) -> (u32, Content) {
        if self.w.need((1, 3)).is_ok() {
            (storage_class::StorageBuffer, Content::Whole)
        } else {
            (storage_class::Uniform, Content::OldStorage)
        }
    }
    fn param(&mut self, id: GlobalId) -> Slot {
        let g = &self.m.globals[id];
        let (t, lengths) = self.resource(g.ty);
        let pushed = |b: &Binding| b.class == BindClass::PushConstant;
        let recorded = |b: &Binding| b.class == BindClass::ShaderRecord;
        let (class, ty) = match t {
            Type::Texture(t) => {
                let t = named_format(self.m, id, t);
                if !has_word(self.m, &t) && t.format.is_known() {
                    let d = unusual_format(Lang::Spirv, t.format, g.span);
                    self.diags.push(d);
                }
                let format = self.atomic_format_of(id, &t);
                (
                    storage_class::UniformConstant,
                    self.texture_type(&t, format),
                )
            }
            Type::Sampler { .. } => (storage_class::UniformConstant, self.ty(t)),
            Type::StructuredBuffer {
                elem, single: true, ..
            } => {
                let (class, block) = self.storage();
                self.small_storage(elem, class, block);
                (class, self.whole(elem, block, "Buffer"))
            }
            Type::StructuredBuffer {
                elem,
                rules,
                access,
                ..
            } => {
                let (class, block) = self.storage();
                let stride = self.stride(elem, rules);
                self.small_storage(elem, class, block);
                let elem = self.type_id(elem);
                let content = self.array(elem, 0, stride);
                (class, self.wrapper(content, block, buffer_name(access)))
            }
            Type::ByteBuffer { access } => {
                let (class, block) = self.storage();
                let uint = self.scalar(Scalar::U32);
                let content = self.array(uint, 0, 4);
                (class, self.wrapper(content, block, buffer_name(access)))
            }
            Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } => {
                let class = if g.bindings.iter().any(pushed) || g.space == Space::Push {
                    storage_class::PushConstant
                } else if g.bindings.iter().any(recorded) {
                    self.need_rays();
                    storage_class::ShaderRecordBufferKHR
                } else {
                    storage_class::Uniform
                };
                self.small_storage(elem, class, Content::Whole);
                (class, self.whole(elem, Content::Whole, "ConstantBuffer"))
            }
            Type::AccelerationStructure => (storage_class::UniformConstant, self.ty(t)),
            _ => {
                let name = self.names.get(g.name);
                let id = self.internal(text!("the parameter '{name}' is not a resource"));
                return Slot::Constant(id);
            }
        };
        self.bound_types.insert(id, ty);
        if self.is_native_heap(id) {
            return self.heap(t, class, ty);
        }
        let name = self.names.get(g.name);
        let name = match t {
            // Upstream calls the two variables of such a buffer like this.
            Type::StructuredBuffer {
                access: Access::Append | Access::Consume,
                ..
            } => text!("{name}_elements"),
            _ => name.into(),
        };
        let id = self.bound_variable(g, class, ty, &lengths, 0, &name);
        let access = match t {
            Type::StructuredBuffer { access, .. } | Type::ByteBuffer { access } => Some(access),
            Type::Texture(t) if t.is_storage() => Some(t.access),
            _ => None,
        };
        // What the declaration says is not said again because of the type.
        let words = g.memory_words;
        match access {
            Some(Access::Read) if words.is_read_only => {}
            Some(Access::Write) if words.is_write_only => {}
            Some(access) => self.limit_access(id, access),
            None => {}
        }
        self.share(g, id);
        self.tell_type(g, id);
        Slot::Variable { id, class }
    }
    /// Says what the source calls the type of a parameter, for tools that show parameters to people.
    fn tell_type(&mut self, g: &Global, id: u32) {
        let Some(name) = g.called else { return };
        self.extension("SPV_GOOGLE_user_type");
        let name = self.names.get(name);
        self.w.decorate_string(id, decoration::UserTypeGOOGLE, name);
        if let Some(s) = g.semantic {
            let s = self.names.get(s);
            self.w.decorate_string(id, decoration::UserSemantic, s);
        }
    }
    /// The type of a buffer that is one element. Content that is not a struct has one around it, with this name.
    fn whole(&mut self, elem: TypeId, mark: Content, name: &'static str) -> u32 {
        match self.m.ty(elem) {
            Type::Struct(s) => self.struct_type(s, mark),
            t => {
                let content = self.ty(t);
                self.wrapper(content, mark, name)
            }
        }
    }
    /// Says that all threads see what is written to the variable of a coherent resource.
    fn share(&mut self, g: &Global, id: u32) {
        let mut words = g.memory_words;
        // Several variables lead to the memory of such a buffer when it is read as elements of several types.
        let (t, _) = self.resource(g.ty);
        words.is_restrict &= !matches!(t, Type::ByteBuffer { .. });
        if words.is_volatile && self.has_vulkan_memory {
            self.report(Diag::unsupported(
                g.span,
                "'volatile' in the memory model of Vulkan",
                "write 'coherent' or 'globallycoherent' instead",
            ));
        }
        for d in self.memory_words(g.coherent, words) {
            self.w.decorate(id, d, &[]);
        }
    }
    /// What the output says of a variable or member because of its declaration.
    pub fn memory_words(&self, coherent: bool, words: MemoryWords) -> List<u32> {
        // In the model of Vulkan every access says these by itself.
        let by_access = self.has_vulkan_memory;
        let all = [
            (coherent && !by_access, decoration::Coherent),
            (words.is_volatile && !by_access, decoration::Volatile),
            (words.is_restrict, decoration::Restrict),
            (words.is_read_only, decoration::NonWritable),
            (words.is_write_only, decoration::NonReadable),
        ];
        let said = all.into_iter().filter(|(is_said, _)| *is_said);
        said.map(|(_, d)| d).collect()
    }
    /// Says that the shader only reads or only writes.
    pub fn limit_access(&mut self, id: u32, access: Access) {
        match access {
            Access::Read => self.w.decorate(id, decoration::NonWritable, &[]),
            Access::Write => self.w.decorate(id, decoration::NonReadable, &[]),
            _ => {}
        }
    }
    /// The type of one element of what a global binds. The global has a slot already.
    pub fn bound_type(&self, id: GlobalId) -> u32 {
        self.bound_types.get(&id).copied().unwrap_or(0)
    }
    /// The format that an image gets because of its atomic instructions, when the source does not name one.
    fn atomic_format_of(&self, id: GlobalId, t: &Texture) -> Option<u32> {
        if !self.atomic_images.contains(&id) || t.format.is_known() {
            return None;
        }
        self.m.ty(t.elem).scalar().and_then(atomic_format)
    }
    /// Whether the module names a format for the image although the source does not.
    pub fn has_format(&self, g: GlobalId) -> bool {
        match self.resource(self.m.globals[g].ty).0 {
            Type::Texture(t) => {
                let t = named_format(self.m, g, t);
                has_word(self.m, &t) || self.atomic_format_of(g, &t).is_some()
            }
            _ => false,
        }
    }
    /// Declares the variable of a resource, or of an array of them, with the binding of the given number.
    fn bound_variable(
        &mut self,
        g: &Global,
        class: u32,
        mut ty: u32,
        lengths: &[Length],
        number: usize,
        name: &str,
    ) -> u32 {
        for &len in lengths.iter().rev() {
            ty = match len {
                Length::Known(len) => self.array(ty, len, 0),
                Length::Late(len) => self.late_array(ty, len, 0),
                Length::Open => {
                    self.capability(capability::RuntimeDescriptorArray);
                    self.array(ty, 0, 0)
                }
            };
        }
        let id = self.new_variable(class, ty, None, name);
        if class == storage_class::PushConstant || class == storage_class::ShaderRecordBufferKHR {
            return id;
        }
        let mut found = g
            .bindings
            .iter()
            .filter(|b| b.class == BindClass::Descriptor);
        // A counter without a binding of its own has the number after that of its buffer.
        let binding = match (found.clone().nth(number), found.next()) {
            (Some(b), _) => *b,
            (None, Some(b)) => Binding {
                index: b.index.saturating_add(number as u32),
                ..*b
            },
            _ => {
                self.internal(text!("the parameter '{name}' has no binding"));
                return id;
            }
        };
        self.w.decorate(id, decoration::Binding, &[binding.index]);
        self.w
            .decorate(id, decoration::DescriptorSet, &[binding.set]);
        let mut all = g.bindings.iter();
        if let Some(b) = all.find(|b| b.class == BindClass::InputAttachment) {
            self.w
                .decorate(id, decoration::InputAttachmentIndex, &[b.index]);
        }
        id
    }
    /// The memory of a buffer as an array of elements of the given type.
    pub fn elements_type(&mut self, id: GlobalId, elem: Type) -> u32 {
        let (_, block) = self.storage();
        let (t, _) = self.resource(self.m.globals[id].ty);
        let size = elem.scalar().map_or(4, |s| s.bits() / 8) * elem.width().unwrap_or(1);
        if elem.scalar().is_some_and(|s| s.bits() == 16) {
            self.capability(capability::StorageBuffer16BitAccess);
        }
        let elem = self.ty(elem);
        let content = self.array(elem, 0, size);
        let access = match t {
            Type::StructuredBuffer { access, .. } | Type::ByteBuffer { access } => access,
            _ => Access::ReadWrite,
        };
        self.wrapper(content, block, buffer_name(access))
    }
    /// The variable of another view of a buffer, with its storage class.
    pub fn view(&mut self, id: GlobalId, view: View) -> (u32, u32) {
        let (class, _) = self.storage();
        if let Some(&id) = self.views.get(&(id, view)) {
            return (id, class);
        }
        let g = &self.m.globals[id];
        let (_, lengths) = self.resource(g.ty);
        let name = self.names.get(g.name);
        let (elem, number, name) = match view {
            View::Counter => (Type::Scalar(Scalar::U32), 1, text!("{name}_counter")),
            View::Elements(t) => (t, 0, Text::from(name)),
        };
        let ty = self.elements_type(id, elem);
        let var = self.bound_variable(g, class, ty, &lengths, number, &name);
        self.tell_type(g, var);
        if view == View::Counter
            && g.called.is_some()
            && let Slot::Variable { id: buffer, .. } = self.slot(id, 0)
        {
            self.w.decorate_id(buffer, decoration::CounterBuffer, var);
        }
        if let View::Elements(_) = view {
            self.share(g, var);
            // Both variables change the same memory, which compilers may otherwise assume not to happen.
            if let Slot::Variable { id: first, .. } = self.slot(id, 0)
                && !self
                    .views
                    .iter()
                    .any(|((g, v), _)| *g == id && matches!(v, View::Elements(_)))
            {
                self.w.decorate(first, decoration::Aliased, &[]);
            }
            self.w.decorate(var, decoration::Aliased, &[]);
        }
        self.views.insert((id, view), var);
        (var, class)
    }
    /// Declares what a class needs for memory that contains 8-bit or 16-bit numbers.
    pub fn small_storage(&mut self, t: TypeId, class: u32, block: Content) {
        let (mut has8, mut has16) = (false, false);
        let mut seen = Set::new();
        let mut open = List::from([t]);
        while let Some(t) = open.pop() {
            if !seen.insert(t) {
                continue;
            }
            match self.m.ty(t) {
                Type::Array { elem, .. }
                | Type::LateArray { elem, .. }
                | Type::RuntimeArray { elem, .. } => open.push(elem),
                Type::Struct(s) => open.extend(self.m.structs[s].fields.iter().map(|f| f.ty)),
                t => {
                    has8 |= t.scalar().is_some_and(|s| s.bits() == 8);
                    has16 |= t.scalar().is_some_and(|s| s.bits() == 16);
                }
            }
        }
        let (c8, c16) = match class {
            storage_class::PushConstant => (
                Some(capability::StoragePushConstant8),
                capability::StoragePushConstant16,
            ),
            storage_class::Input | storage_class::Output => {
                (None, capability::StorageInputOutput16)
            }
            storage_class::Uniform if block == Content::Whole => (
                Some(capability::UniformAndStorageBuffer8BitAccess),
                capability::UniformAndStorageBuffer16BitAccess,
            ),
            _ => (
                Some(capability::StorageBuffer8BitAccess),
                capability::StorageBuffer16BitAccess,
            ),
        };
        if has16 {
            self.capability(c16);
        }
        if has8 {
            match c8 {
                Some(c) => self.capability(c),
                None => self.unsupported("8-bit values between stages in SPIR-V"),
            }
        }
    }
    /// The width of the scope over which a wave operation or an atomic instruction acts.
    pub fn scope(&mut self, s: Scope) -> u32 {
        self.uint(scope_number(s))
    }
}

/// The number of a scope, which the core library uses too.
pub fn scope_number(s: Scope) -> u32 {
    match s {
        Scope::Device => scope::Device,
        Scope::QueueFamily => scope::QueueFamily,
        Scope::Workgroup => scope::Workgroup,
        Scope::Subgroup => scope::Subgroup,
        Scope::Invocation => scope::Invocation,
    }
}

pub fn buffer_name(access: Access) -> &'static str {
    match access {
        Access::Read => "StructuredBuffer",
        _ => "RWStructuredBuffer",
    }
}
