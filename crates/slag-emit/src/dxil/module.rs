//! Turns what the emitter collected into a finished program.

use super::emit::Emitter;
use super::flags::Needs;
use super::ir::{Const, Function, MdId, Module, Ty, Value};
use super::table::op;
use super::{container, hash, parts, tidy, write};
use slag_base::{List, list};
use slag_ir::{Count, Stage};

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
    let needs = {
        let f = &e.build.f;
        e.needs(e.function_needs(f))
    };
    let uses_view = needs.flags & super::flags::flag::VIEW_ID != 0;
    let depends = {
        let f = &e.build.f;
        e.dependencies(f)
    };
    tidy::drop_globals(core::slice::from_mut(&mut e.build.f), &mut e.out);
    let resources = e.describe_module(match e.stage() {
        Stage::Vertex => "vs",
        Stage::Fragment => "ps",
        _ => "cs",
    });
    if e.stage() != Stage::Compute {
        let words = depends.words(uses_view);
        if words.iter().any(|&w| w != 0) {
            let node = e.words_node(&words);
            e.out.add_named("dx.viewIdState", node);
        }
    }
    let f = e.add_function()?;
    let entry = e.entry_node(Value::Func(f), resources, &needs);
    e.out.add_named("dx.entryPoints", entry);
    if e.options.lines.is_some() {
        let program = e.program();
        e.finish_debug(&[(program, f)]);
    }

    let (code, hash) = e.code_parts(parts::shader_kind(e.stage()));
    let parts = list![
        (*b"SFI0", needs.features.to_le_bytes()[..].into()),
        (*b"ISG1", parts::signature(&e.inputs, false)),
        (*b"OSG1", parts::signature(&e.outputs, true)),
        (*b"PSV0", e.validation_part(&depends, uses_view)),
        hash,
        code,
    ];
    Some(Finished {
        module: e.out,
        parts,
    })
}

impl Emitter<'_> {
    /// Gives the inputs and outputs of the finished function their registers.
    pub fn place_signatures(&mut self) -> Option<()> {
        let from_buffers = self.stage() == Stage::Vertex;
        let placed = self.inputs.place(from_buffers);
        if let Err(what) = placed.and_then(|()| self.outputs.place(false)) {
            self.loc = self.func.span.start;
            self.exceeds(
                what.into(),
                "pass fewer values, or put several numbers into one vector",
            );
            return None;
        }
        self.count_used();
        Some(())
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
    /// The threads of a group. Other stages than compute have none.
    pub fn group_size(&self) -> [u32; 3] {
        if self.stage() != Stage::Compute {
            return [0; 3];
        }
        self.entry.threads.map(|n| match n {
            Count::Known(n) => n,
            _ => 1,
        })
    }
    /// Notes which components the function reads and writes.
    fn count_used(&mut self) {
        let mut found = List::new();
        let f: &Function = &self.build.f;
        for (_, block) in f.blocks.iter() {
            for &i in block {
                let Some((op, args)) = self.operation(f, i) else {
                    continue;
                };
                if !matches!(
                    op,
                    op::LOAD_INPUT
                        | op::ATTRIBUTE_AT_VERTEX
                        | op::EVAL_CENTROID
                        | op::EVAL_SAMPLE_INDEX
                        | op::EVAL_SNAPPED
                        | op::STORE_OUTPUT
                ) {
                    continue;
                }
                if let (Some(id), Some(col)) = (self.out.as_int(args[0]), self.out.as_int(args[2]))
                {
                    found.push((op == op::STORE_OUTPUT, id as usize, 1 << col));
                }
            }
        }
        for (is_output, id, bit) in found {
            let s = if is_output {
                &mut self.outputs
            } else {
                &mut self.inputs
            };
            if let Some(e) = s.elements.get_mut(id) {
                e.used |= bit;
            }
        }
    }
    /// The node with the inputs and outputs, if there are any.
    pub fn signatures(&mut self) -> Option<MdId> {
        let (inputs, outputs) = (
            self.signature_metadata(false),
            self.signature_metadata(true),
        );
        match (inputs, outputs) {
            (None, None) => None,
            _ => Some(self.out.md_node(list![inputs, outputs, None])),
        }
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
    fn entry_node(&mut self, f: Value, resources: Option<MdId>, needs: &Needs) -> MdId {
        let signatures = self.signatures();
        let mut more = self.flag_property(needs.flags);
        self.add_properties(&mut more);
        let more = match more.is_empty() {
            true => None,
            false => Some(self.out.md_node(more)),
        };
        let name = self.names.get(self.entry.name);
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
    pub fn add_properties(&mut self, more: &mut List<Option<MdId>>) {
        const THREADS: u32 = 4;
        const LANES: u32 = 11;
        const LANES_FROM_TO: u32 = 23;
        if self.stage() == Stage::Compute {
            more.push(Some(self.out.md_int(32, THREADS)));
            let size = self.group_size();
            let size = size.iter().map(|&n| Some(self.out.md_int(32, n))).collect();
            more.push(Some(self.out.md_node(size)));
            let lanes = self.entry.setup.lanes;
            if lanes != 0 {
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
    }
}
