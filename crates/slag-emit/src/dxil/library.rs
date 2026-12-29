//! Libraries: one program with several functions, which the host or a linker picks by their names.
//!
//! A library has no registers in its handles: each resource is a variable of the module, and code loads it from there.

use super::algebra::Matrices;
use super::emit::{Emitter, bit_of};
use super::flags::{compares, feature_bits, flag};
use super::ir::{
    self as ll, Attribute, FnId, Function, InstId as LlInst, MdId, SHARED, Value, Var, attribute,
};
use super::memory::Object;
use super::module::Finished;
use super::nodes::{Described, barrier_needs};
use super::table::{OPS, op, stage};
use super::{parts, runtime, tidy};
use slag_base::*;
use slag_ir::nodes::memory;
use slag_ir::*;

/// The flags of the module that say nothing about one function.
const OF_MODULE: u64 = flag::RAW_BUFFERS
    | flag::MANY_UNORDERED
    | flag::UNORDERED_AT_EVERY_STAGE
    | flag::ORDERED
    | flag::NATIVE_16;
/// The alignment of a word: one more than the exponent of 2.
const WORD: u8 = 3;
/// Features that only functions have: comparing neighbouring threads, and being one of a group.
const COMPARES: u64 = 1 << 40;
const IN_GROUP: u64 = 1 << 41;

/// The barrier that no other thread of the group has to take part in.
const BETWEEN_GROUPS: u32 = 2;

/// What the variables of the module that functions share are, by what the program calls them.
pub type Shared = (List<Object>, Map<GlobalId, u32>, Map<List<Value>, u32>);

/// A finished function of a library.
pub struct Made {
    code: Function,
    /// The instructions that give handles, with the places of their resources in `Bound::records`.
    handles: Map<LlInst, u32>,
    /// The resources that are in use, by their places in `Bound::records`.
    used: Set<u32>,
    flags: u64,
    signatures: Option<MdId>,
    /// What the host has to know about an entry point.
    properties: Option<MdId>,
    /// The description for tools.
    told: Option<MdId>,
    pub about: About,
    pub matrices: Matrices,
}

/// What the runtime wants to know about a function before it has the state of a pipeline.
pub struct About {
    /// What the source calls it.
    pub name: Text,
    /// The name by which others find it.
    pub linked: Text,
    pub span: Span,
    pub kind: u32,
    /// The kinds of shaders in which it can run, as the bits of their numbers.
    pub kinds: u32,
    /// The features of the hardware.
    pub features: u64,
    /// The lowest shader model that has everything the function uses, as 6.x.
    pub minor: u8,
    /// The fewest and the most lanes of a wave, or zeros.
    pub lanes: (u8, u8),
    /// The bytes that a ray carries, and those that describe where it hit.
    pub passed: [u32; 2],
    pub node: Option<Described>,
}

impl Made {
    /// Whether the function uses a resource, given by its place in `Bound::records`.
    pub fn uses(&self, record: u32) -> bool {
        self.used.contains(&record)
    }
}

impl Emitter<'_> {
    /// Forgets the function that is finished, and gives what the next one can use as well.
    pub fn leave_function(&mut self) -> Shared {
        self.bound.ready = Map::new();
        self.bound.made = Map::new();
        self.told.leave_function();
        let objects = core::mem::take(&mut self.objects);
        let stays = |o: &u32| {
            let parts = &objects[*o as usize].parts;
            parts.iter().all(|p| matches!(p.ptr, Value::Var(_)))
        };
        let globals = self.globals.iter().filter(|g| stays(g.1));
        let globals = globals.map(|(&g, &o)| (g, o)).collect();
        let tables = self.tables.iter().filter(|t| stays(t.1));
        let tables = tables.map(|(t, &o)| (t.clone(), o)).collect();
        (objects, globals, tables)
    }
    /// Takes the finished function out, with everything that is known about it.
    pub fn finish_function(&mut self) -> Option<Made> {
        self.place_signatures()?;
        let flags = self.function_needs(&self.build.f);
        let signatures = self.signatures();
        let kind = self.shader_kind();
        let node = self.describe_node();
        let properties = self.entry.map(|_| {
            const KIND: u32 = 8;
            // Only this flag is one of the function's own properties.
            let mut all = self.flag_property(flags & flag::EARLY_DEPTH);
            all.extend([KIND, kind].map(|n| Some(self.out.md_int(32, n))));
            if let Some(node) = &node {
                self.node_properties(node, &mut all);
            }
            self.add_properties(None, &mut all);
            self.out.md_node(all)
        });
        let lines = self.options.lines;
        let empty = self.empty_function();
        let code = core::mem::replace(&mut self.build.f, empty);
        self.size += code.insts.len();
        let (minor, more) = self.least_model(&code, flags);
        let kinds = match self.entry {
            Some(_) => 1 << kind,
            None => self.callers(&code),
        };
        let node = node.map(|mut node| {
            let used = tidy::used_variables(&code, &self.out);
            node.shared = self.shared_bytes(used.iter().map(|&v| &self.out.vars[v]));
            node
        });
        let records = self.bound.records.iter().enumerate();
        Some(Made {
            used: records
                .filter(|(_, r)| r.is_used)
                .map(|(k, _)| k as u32)
                .collect(),
            handles: core::mem::take(&mut self.bound.made),
            flags: flags & !flag::EARLY_DEPTH,
            signatures,
            properties,
            told: lines.is_some().then(|| self.program()),
            about: About {
                name: self.name.into(),
                linked: code.name.clone(),
                span: self.func.span,
                kind,
                kinds,
                features: feature_bits(flags & !OF_MODULE) | more,
                minor,
                lanes: self
                    .setup()
                    .lanes
                    .ends()
                    .map_or((0, 0), |(a, b)| (a as u8, b as u8)),
                passed: self.rays.received,
                node,
            },
            matrices: self.matrices_in([&code].into_iter()),
            code,
        })
    }
    /// The lowest shader model that has everything that a function uses, and the features that only functions have.
    fn least_model(&self, f: &Function, flags: u64) -> (u8, u64) {
        /// The runtime writes these in another way for the hardware that does not have them.
        const TRANSLATED: [u16; 7] = [
            op::RAW_BUFFER_LOAD,
            op::RAW_BUFFER_STORE,
            op::CREATE_HANDLE_FOR_LIB,
            op::ANNOTATE_HANDLE,
            op::CREATE_HANDLE_FROM_BINDING,
            op::QUAD_VOTE,
            // Only some of them, see below.
            op::BARRIER_BY_MEMORY_TYPE,
        ];
        const BY_FLAGS: [(u8, u64); 6] = [
            (1, flag::VIEW_ID | flag::BARYCENTRICS),
            (2, flag::LOW_PRECISION),
            (4, flag::SHADING_RATE),
            (5, flag::INLINE_RAYS),
            (
                6,
                flag::TYPED_ATOMICS_64
                    | flag::SHARED_ATOMICS_64
                    | flag::HEAP_ATOMICS_64
                    | flag::RESOURCE_HEAP
                    | flag::SAMPLER_HEAP,
            ),
            (7, flag::ADVANCED_TEXTURES | flag::WRITABLE_MULTISAMPLED),
        ];
        let mut more = 0;
        let mut minor = match self.setup().lanes {
            Lanes::Any if self.stage().is_some_and(Stage::is_of_rays) => 3,
            _ if self.stage() == Some(Stage::Node) => 8,
            Lanes::Any => 0,
            Lanes::Exactly(_) => 6,
            Lanes::Within(..) => 8,
        };
        for (n, bits) in BY_FLAGS {
            if flags & bits != 0 {
                minor = minor.max(n);
            }
        }
        if flags & (flag::COMPARE_GRADIENT | flag::COMMAND_INFO) != 0 {
            minor = minor.max(8);
        }
        for &i in f.blocks.iter().flat_map(|b| b.1) {
            if let Some((op, args)) = self.operation(f, i) {
                if !TRANSLATED.contains(&op) {
                    minor = minor.max(OPS[op as usize].minor);
                }
                match op {
                    op if compares(op) => more |= COMPARES,
                    op::BARRIER if self.out.as_int(args[0]) != Some(BETWEEN_GROUPS as u64) => {
                        more |= IN_GROUP;
                    }
                    op::BARRIER_BY_MEMORY_TYPE => {
                        let flags = [0, 1].map(|k| self.out.as_int(args[k]).unwrap_or(0) as u32);
                        let (is_old, has_group) = barrier_needs(flags);
                        minor = minor.max(if is_old { 0 } else { 8 });
                        more |= if has_group { IN_GROUP } else { 0 };
                    }
                    op::ATOMIC_BIN_OP | op::ATOMIC_COMPARE_EXCHANGE
                        if f.insts[i].ty == self.t.long =>
                    {
                        minor = minor.max(6);
                    }
                    _ => {}
                }
            }
        }
        let is_shared = |v: &ll::VarId| self.out.vars[*v].space == SHARED;
        if tidy::used_variables(f, &self.out).iter().any(is_shared) {
            more |= IN_GROUP;
        }
        if more & COMPARES != 0 && self.stage() == Some(Stage::Compute) {
            minor = minor.max(6);
        }
        (minor, more)
    }
    /// The kinds of shaders that can call an exported function, as the bits of their numbers. The validator finds out the same.
    fn callers(&self, f: &Function) -> u32 {
        const OF_NODES: u16 = stage::LIBRARY | stage::NODE;
        const OF_GROUPS: u16 = OF_NODES | stage::COMPUTE | stage::MESH | stage::AMPLIFICATION;
        let mut all = u16::MAX;
        for &i in f.blocks.iter().flat_map(|b| b.1) {
            let Some((op, args)) = self.operation(f, i) else {
                continue;
            };
            // Nothing stands for every stage.
            all &= match OPS[op as usize].stages {
                0 => u16::MAX,
                stages => stages,
            };
            let number = |k: usize| self.out.as_int(args[k]).unwrap_or(0) as u32;
            let (is_of_nodes, has_group) = match op {
                op::BARRIER => (false, number(0) != BETWEEN_GROUPS),
                op::BARRIER_BY_MEMORY_TYPE => {
                    let own = memory::INPUT | memory::OUTPUT;
                    let is_of_nodes = number(0) != memory::ALL && number(0) & own != 0;
                    (is_of_nodes, barrier_needs([number(0), number(1)]).1)
                }
                _ => continue,
            };
            all &= match has_group {
                _ if is_of_nodes => OF_NODES,
                true => OF_GROUPS,
                false => u16::MAX,
            };
        }
        let kinds = Stage::ALL
            .iter()
            .map(|&s| (bit_of(s), parts::shader_kind(s)));
        let kinds = kinds.chain([(stage::LIBRARY, parts::LIBRARY)]);
        let kinds = kinds.filter(|(bit, _)| all & bit != 0);
        kinds.fold(0, |all, (_, kind)| all | 1 << kind)
    }

    // Resources.

    /// The variable that stands for a resource, and the type of what it holds.
    fn resource_variable(&mut self, record: u32) -> (Value, ll::TyId) {
        let r = &self.bound.records[record as usize];
        let (is_array, count) = (r.is_array, r.count);
        let (ty, global, var) = (r.ty, r.global, r.var);
        // Later versions of the library have handles that do not know their resources yet.
        let one = match self.minor {
            6.. => self.handle_type(),
            _ => ty,
        };
        if let Some(v) = var {
            return (Value::Var(v), one);
        }
        let all = self.all_of(is_array, count, one);
        let var = Var {
            name: self.free_name(self.name_of(self.m.globals[global].name)),
            ty: all,
            ptr: self.out.ptr(all, 0),
            space: 0,
            constant: true,
            init: None,
            linkage: ll::EXTERNAL,
            align: WORD,
            unnamed_addr: false,
        };
        let v = self.out.vars.push(var);
        self.bound.records[record as usize].var = Some(v);
        (Value::Var(v), one)
    }
    /// A name that no function and no other variable has. The host finds entry points by their names, so these keep theirs.
    pub fn free_name(&self, name: Text) -> Text {
        let mut whole = name.clone();
        let mut n = 0;
        let is_taken = |name: &Text| {
            let mut entries = self.m.entries.iter();
            self.out.vars.iter().any(|v| v.1.name == *name)
                || entries.any(|e| self.names.get(e.1.name) == name.as_str())
        };
        while is_taken(&whole) {
            n += 1;
            whole = text!("{name}.{n}");
        }
        whole
    }
    pub fn make_library_handle(&mut self, record: u32, index: Value, nonuniform: bool) -> Value {
        let (mut place, one) = self.resource_variable(record);
        let r = &self.bound.records[record as usize];
        let (is_array, count) = (r.is_array, r.count);
        if is_array {
            let zero = self.int(0);
            let ptr = self.out.ptr(one, 0);
            let all = self.all_of(is_array, count, one);
            place = if self.is_constant(index) {
                // The validator takes every place in an array without a length for one after its end, but does not look into constants.
                self.out.add_const(ll::Const::Gep {
                    ty: ptr,
                    source: all,
                    inbounds: true,
                    args: list![place, zero, index],
                })
            } else {
                let i = self.raw(ll::Op::Gep, ptr, &[place, zero, index], 0);
                self.build.f.insts[i].inner = Some(all);
                if nonuniform {
                    let yes = self.out.md_int(32, 1);
                    let node = self.out.md_node(list![Some(yes)]);
                    let kind = self.out.kind("dx.nonuniform");
                    self.build.f.attached.push((i, kind, node));
                }
                Value::Inst(i)
            };
        }
        let i = self.raw(ll::Op::Load, one, &[place], 0);
        self.build.f.insts[i].align = WORD;
        let number = self.int(op::CREATE_HANDLE_FOR_LIB as u32);
        let callee = self.handle_function(one);
        let handle = self.handle_type();
        let i = self.raw(ll::Op::Call(callee), handle, &[number, Value::Inst(i)], 0);
        if self.minor >= 6 {
            return self.annotate(record, Value::Inst(i));
        }
        self.bound.made.insert(i, record);
        Value::Inst(i)
    }
    /// The function that makes handles from what a variable of this type holds.
    fn handle_function(&mut self, ty: ll::TyId) -> FnId {
        let class = OPS[op::CREATE_HANDLE_FOR_LIB as usize].class;
        if let Some(&f) = self.ops.get(&(class, ty)) {
            return f;
        }
        let of = match self.out.ty(ty) {
            ll::Ty::Struct { name, .. } => name.clone(),
            _ => Text::new(),
        };
        let handle = self.handle_type();
        let attributes = [attribute::NO_UNWIND, attribute::READ_ONLY];
        let attributes = attributes.map(Attribute::Kind).into();
        let name = text!("dx.op.{class}.{of}");
        let f = self.declare(name, handle, list![self.t.int, ty], attributes);
        self.ops.insert((class, ty), f);
        f
    }
}

/// Puts the functions of a library together.
pub fn finish(mut e: Emitter, mut all: List<Made>) -> Option<Finished> {
    for (k, made) in all.iter().enumerate() {
        let name = &made.about.linked;
        if all[..k].iter().any(|o| o.about.linked == *name) {
            e.loc = made.about.span.start;
            e.exceeds(
                text!("two entry points of a library have the name '{name}'"),
                "rename one of them, or ask for a code of its own for each entry point",
            );
        }
    }
    for (k, r) in e.bound.records.iter_mut().enumerate() {
        r.is_used = all.iter().any(|made| made.used.contains(&(k as u32)));
    }
    e.count_resources();
    e.check_registers();
    if e.has_failed() {
        return None;
    }
    // What one function does with a resource can change what all others say about it.
    let mut code = List::new();
    for made in all.iter_mut() {
        e.bound.made = core::mem::take(&mut made.handles);
        let mut f = core::mem::replace(&mut made.code, e.empty_function());
        e.finish_properties(&mut f);
        code.push(f);
    }
    let places = tidy::drop_globals(&mut code, &mut e.out);
    for r in e.bound.records.iter_mut() {
        r.var = r.var.and_then(|v| places.get(&v).copied());
    }

    let flags = all.iter().fold(0, |n, made| n | made.flags);
    let needs = e.needs(flags);
    let resources = e.describe_module("lib");
    e.describe_payloads();
    let properties = e.flag_property(needs.flags);
    let properties = match properties.is_empty() {
        true => None,
        false => Some(e.out.md_node(properties)),
    };
    let nameless = e.out.md_text("");
    let node = e
        .out
        .md_node(list![None, Some(nameless), None, resources, properties]);
    e.out.add_named("dx.entryPoints", node);
    let mut told = List::new();
    for (made, f) in all.iter().zip(code) {
        let ptr = f.ptr;
        let f = e.out.funcs.push(f);
        told.extend(made.told.map(|t| (t, f)));
        // What other code calls is no entry point.
        if made.properties.is_none() {
            continue;
        }
        let items = list![
            Some(e.out.md_value(ptr, Value::Func(f))),
            Some(e.out.md_text(&made.about.name)),
            made.signatures,
            None,
            made.properties,
        ];
        let node = e.out.md_node(items);
        e.out.add_named("dx.entryPoints", node);
    }
    if !told.is_empty() {
        e.finish_debug(&told);
    }

    let (code, hash) = e.code_parts(parts::LIBRARY);
    let parts = list![
        (*b"SFI0", needs.features.to_le_bytes()[..].into()),
        (*b"RDAT", runtime::describe(&e, &all)),
        hash,
        code,
    ];
    Some(Finished {
        module: e.out,
        parts,
    })
}
