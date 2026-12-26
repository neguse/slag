//! Turns what the emitter collected into a finished program.

use super::emit::Emitter;
use super::flags::Needs;
use super::ir::{Const, FnId, Function, MdId, Module, Ty, Value};
use super::signature::Side;
use super::table::op;
use super::{container, hash, parts, tidy, write};
use slag_base::{List, list};
use slag_ir::Stage;

/// The version of the rules that the program follows, by shader model.
///
/// A validator accepts the programs of all versions up to its own, so this is as old as the shader model allows.
fn rules(minor: u8) -> u32 {
    match minor {
        0..=8 => 8,
        n => n as u32,
    }
}

/// With numbers of 16 bits that are exactly that, they are not padded to 32 bits in memory.
const LAYOUT: &str =
    "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64";
const LAYOUT_16: &str =
    "e-m:e-p:32:32-i1:32-i8:8-i16:16-i32:32-i64:64-f16:16-f32:32-f64:64-n8:16:32:64";

/// A finished module, and the parts of its container.
pub struct Finished {
    pub module: Module,
    pub parts: List<(container::Name, List<u8>)>,
}

pub fn finish(mut e: Emitter) -> Option<Finished> {
    e.place_signatures()?;
    let own = e.function_needs(&e.build.f);
    let needs = e.needs(own | e.before.as_ref().map_or(0, |b| b.flags));
    let uses_view = needs.flags & super::flags::flag::VIEW_ID != 0;
    if uses_view && !e.has_room_for_view() {
        return None;
    }
    let depends = e.dependencies();
    let (before, told) = match e.join_first() {
        Some(b) => (Some(b.code), b.told),
        None => (None, None),
    };
    // The function that the host starts is the first one.
    let empty = e.empty_function();
    let mut all: List<Function> = before.into_iter().collect();
    all.push(core::mem::replace(&mut e.build.f, empty));
    tidy::drop_globals(&mut all, &mut e.out);
    let resources = e.describe_module(match e.stage() {
        Some(Stage::Vertex) => "vs",
        Some(Stage::Fragment) => "ps",
        Some(Stage::Geometry) => "gs",
        Some(Stage::Hull) => "hs",
        Some(Stage::Domain) => "ds",
        Some(Stage::Mesh) => "ms",
        Some(Stage::Amplification) => "as",
        _ => "cs",
    });
    if e.stage() != Some(Stage::Compute) {
        let words = depends.words(uses_view);
        if words.iter().any(|&w| w != 0) {
            let node = e.words_node(&words);
            e.out.add_named("dx.viewIdState", node);
        }
    }
    let functions: List<FnId> = all.into_iter().map(|f| e.out.funcs.push(f)).collect();
    let fold = functions.get(1).map(|&f| Value::Func(f));
    let entry = e.entry_node(Value::Func(functions[0]), fold, resources, &needs);
    e.out.add_named("dx.entryPoints", entry);
    if e.options.lines.is_some() {
        let program = e.program();
        let programs: List<(MdId, FnId)> = told
            .into_iter()
            .chain([program])
            .zip(functions.iter().copied())
            .collect();
        e.finish_debug(&programs);
    }

    let (code, hash) = e.code_parts(e.shader_kind());
    let domain = e.setup().domain;
    let mut parts = list![
        (*b"SFI0", needs.features.to_le_bytes()[..].into()),
        (*b"ISG1", parts::signature(&e.inputs, false, domain)),
        (*b"OSG1", parts::signature(&e.outputs, true, domain)),
    ];
    if !e.patch.elements.is_empty() {
        let is_output = matches!(e.stage(), Some(Stage::Hull | Stage::Mesh));
        parts.push((*b"PSG1", parts::signature(&e.patch, is_output, domain)));
    }
    parts.push((*b"PSV0", e.validation_part(&functions, &depends, uses_view)));
    parts.extend([hash, code]);
    Some(Finished {
        module: e.out,
        parts,
    })
}

/// The list of values that an operation reads from or writes to.
pub fn side_of(op: u16) -> Option<Side> {
    match op {
        op::LOAD_INPUT
        | op::ATTRIBUTE_AT_VERTEX
        | op::EVAL_CENTROID
        | op::EVAL_SAMPLE_INDEX
        | op::EVAL_SNAPPED => Some(Side::Input),
        op::STORE_OUTPUT | op::LOAD_OUTPUT_CONTROL_POINT | op::STORE_VERTEX_OUTPUT => {
            Some(Side::Output)
        }
        op::STORE_PATCH_CONSTANT | op::LOAD_PATCH_CONSTANT | op::STORE_PRIMITIVE_OUTPUT => {
            Some(Side::Patch)
        }
        _ => None,
    }
}

impl Emitter<'_> {
    /// Gives the inputs and outputs of the finished function their registers.
    pub fn place_signatures(&mut self) -> Option<()> {
        let from_buffers = self.stage() == Some(Stage::Vertex);
        let placed = self.inputs.place(from_buffers);
        let placed = placed.and_then(|()| self.outputs.place(false));
        let placed = placed.and_then(|()| self.patch.place(false));
        let of_mesh = self.outputs.rows[0] + self.patch.rows[0];
        let placed = match self.stage() {
            Some(Stage::Mesh) if of_mesh > super::mesh::ROWS => placed.and(Err(
                "more values of vertices and primitives than 32 registers can hold",
            )),
            _ => placed,
        };
        if let Err(what) = placed {
            self.loc = self.func.span.start;
            self.exceeds(
                what.into(),
                "pass fewer values, or put several numbers into one vector",
            );
            return None;
        }
        self.count_used();
        self.check_written();
        (!self.has_failed()).then_some(())
    }
    /// Whether the number of the view finds a register beside the inputs of a fragment shader that reads it.
    ///
    /// The inputs need their places before.
    pub fn has_room_for_view(&mut self) -> bool {
        const ROWS: u32 = 32;
        if self.stage() != Some(Stage::Fragment) || self.inputs.rows[0] < ROWS {
            return true;
        }
        self.loc = self.func.span.start;
        self.exceeds(
            "the inputs take all 32 registers, and `SV_ViewID` needs one in Direct3D".into(),
            "pass fewer values, or put several numbers into one vector",
        );
        false
    }
    /// Tells everything about the module but its entry points, and gives the node with the resources.
    pub fn describe_module(&mut self, kind: &str) -> Option<MdId> {
        self.out.layout = if self.uses_native_16() {
            LAYOUT_16
        } else {
            LAYOUT
        }
        .into();
        let ident = self.out.md_text("slag");
        let ident = self.out.md_node(list![Some(ident)]);
        self.out.add_named("llvm.ident", ident);
        let minor = self.minor as u32;
        self.version("dx.version", minor);
        self.version("dx.valver", rules(self.minor));
        let model = list![
            Some(self.out.md_text(kind)),
            Some(self.out.md_int(32, 6)),
            Some(self.out.md_int(32, minor)),
        ];
        let model = self.out.md_node(model);
        self.out.add_named("dx.shaderModel", model);
        let resources = self.resource_metadata()?;
        self.out.add_named("dx.resources", resources);
        Some(resources)
    }
    /// The parts with the finished module and with its digest.
    pub fn code_parts(
        &self,
        kind: u32,
    ) -> ((container::Name, List<u8>), (container::Name, List<u8>)) {
        let bitcode = write(&self.out);
        let bytes: List<u8> = bitcode.iter().flat_map(|w| w.to_le_bytes()).collect();
        let mut hash = list![0, 0, 0, 0];
        hash.extend_from_slice(&hash::md5(&bytes));
        let program = container::program(kind, self.minor as u32, &bitcode);
        ((container::CODE, program), (*b"HASH", hash))
    }
    fn version(&mut self, name: &str, minor: u32) {
        let node = list![
            Some(self.out.md_int(32, 1)),
            Some(self.out.md_int(32, minor))
        ];
        let node = self.out.md_node(node);
        self.out.add_named(name, node);
    }
    fn words_node(&mut self, words: &[u32]) -> MdId {
        let ty = Ty::Array(words.len() as u64, self.t.int);
        let ty = self.out.add_type(ty);
        let items = words.iter().map(|&w| self.int(w)).collect();
        let v = self.out.add_const(Const::Aggregate(ty, items));
        let v = self.out.md_value(ty, v);
        self.out.md_node(list![Some(v)])
    }
    /// The threads of a group, for the stages that have groups.
    pub fn group_size(&self) -> [u32; 3] {
        match self.entry {
            Some(entry) if self.has_groups() => entry.threads.map(|n| n.known().unwrap_or(1)),
            _ => [0; 3],
        }
    }
    /// Notes which components the shader reads and writes.
    fn count_used(&mut self) {
        let mut found = List::new();
        let before = self.before.as_ref().map(|b| &b.code);
        for f in before.into_iter().chain([&self.build.f]) {
            for &i in f.blocks.iter().flat_map(|b| b.1) {
                let Some((op, args)) = self.operation(f, i) else {
                    continue;
                };
                let Some(side) = side_of(op) else {
                    continue;
                };
                if let (Some(id), Some(col)) = (self.out.as_int(args[0]), self.out.as_int(args[2]))
                {
                    let is_chosen = self.out.as_int(args[1]).is_none();
                    found.push((side, id as usize, 1 << col, is_chosen));
                }
            }
        }
        for (side, id, bit, is_chosen) in found {
            if let Some(e) = self.side_mut(side).elements.get_mut(id) {
                e.used |= bit;
                if is_chosen {
                    e.chosen |= bit;
                }
            }
        }
    }
    /// The node with the inputs and outputs, if there are any.
    pub fn signatures(&mut self) -> Option<MdId> {
        let sides = [Side::Input, Side::Output, Side::Patch];
        let nodes: List<Option<MdId>> = sides.map(|s| self.signature_metadata(s)).into();
        let has_any = nodes.iter().any(|n| n.is_some());
        has_any.then(|| self.out.md_node(nodes))
    }
    /// The property with the flags, if any is set.
    pub fn flag_property(&mut self, flags: u64) -> List<Option<MdId>> {
        const FLAGS: u32 = 0;
        if flags == 0 {
            return List::new();
        }
        let tag = self.out.md_int(32, FLAGS);
        let flags = self.out.int_const(64, flags);
        list![Some(tag), Some(self.out.md_value(self.t.long, flags))]
    }
    fn entry_node(
        &mut self,
        f: Value,
        fold: Option<Value>,
        resources: Option<MdId>,
        needs: &Needs,
    ) -> MdId {
        let signatures = self.signatures();
        let mut more = self.flag_property(needs.flags);
        self.add_properties(fold, &mut more);
        let more = match more.is_empty() {
            true => None,
            false => Some(self.out.md_node(more)),
        };
        let name = self.name;
        let ty = self.out.type_in(&self.build.f, f).unwrap_or(self.t.void);
        let items = list![
            Some(self.out.md_value(ty, f)),
            Some(self.out.md_text(name)),
            signatures,
            resources,
            more,
        ];
        self.out.md_node(items)
    }
    /// Adds what is special about the stage: pairs of a tag and a value.
    pub fn add_properties(&mut self, fold: Option<Value>, more: &mut List<Option<MdId>>) {
        let own = self.primitive_properties(fold);
        if let Some((tag, node)) = own.or_else(|| self.mesh_properties()) {
            more.extend([Some(self.out.md_int(32, tag)), Some(node)]);
        }
        self.ray_properties(more);
        const THREADS: u32 = 4;
        if matches!(self.stage(), Some(Stage::Compute | Stage::Node)) {
            more.push(Some(self.out.md_int(32, THREADS)));
            let size = match self.has_groups() {
                true => self.group_size(),
                false => [1; 3],
            };
            let size = size.iter().map(|&n| Some(self.out.md_int(32, n))).collect();
            more.push(Some(self.out.md_node(size)));
        }
        if self.stage() == Some(Stage::Compute) {
            self.lanes_property(more);
        }
    }
    /// Adds how many lanes each wave has, if the program chooses it.
    pub fn lanes_property(&mut self, more: &mut List<Option<MdId>>) {
        const LANES: u32 = 11;
        const LANES_FROM_TO: u32 = 23;
        let lanes = self.setup().lanes;
        if lanes == 0 {
            return;
        }
        // Shader model 6.8 has a range with a favourite, in which zeros stand for a single number.
        let (tag, numbers): (u32, &[u32]) = match self.minor {
            8.. => (LANES_FROM_TO, &[lanes, 0, 0]),
            _ => (LANES, &[lanes]),
        };
        more.push(Some(self.out.md_int(32, tag)));
        let numbers = numbers.iter().map(|&n| Some(self.out.md_int(32, n)));
        let numbers = numbers.collect();
        more.push(Some(self.out.md_node(numbers)));
    }
}
