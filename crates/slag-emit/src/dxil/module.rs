//! Turns what the emitter collected into a finished program.

use super::emit::Emitter;
use super::flags::Needs;
use super::ir::{Const, Function, MdId, Module, Ty, Value};
use super::table::op;
use super::{container, hash, parts, write};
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
    let from_buffers = e.stage() == Stage::Vertex;
    let placed = e.inputs.place(from_buffers);
    if let Err(what) = placed.and_then(|()| e.outputs.place(false)) {
        e.loc = e.func.span.start;
        e.exceeds(
            what.into(),
            "pass fewer values, or put several numbers into one vector",
        );
        return None;
    }
    e.count_used();
    let needs = {
        let f = &e.build.f;
        e.needs(f)
    };
    let uses_view = needs.flags & super::flags::flag::VIEW_ID != 0;
    let depends = {
        let f = &e.build.f;
        e.dependencies(f)
    };
    e.out.layout = if e.uses_native_16() {
        LAYOUT_16
    } else {
        LAYOUT
    }
    .into();

    let ident = e.out.md_text("slag");
    let ident = e.out.md_node(list![Some(ident)]);
    e.out.add_named("llvm.ident", ident);
    let minor = e.minor as u32;
    e.version("dx.version", minor);
    e.version("dx.valver", rules(e.minor));
    let kind = match e.stage() {
        Stage::Vertex => "vs",
        Stage::Fragment => "ps",
        _ => "cs",
    };
    let model = list![
        Some(e.out.md_text(kind)),
        Some(e.out.md_int(32, 6)),
        Some(e.out.md_int(32, minor)),
    ];
    let model = e.out.md_node(model);
    e.out.add_named("dx.shaderModel", model);
    let resources = e.resource_metadata();
    if let Some(r) = resources {
        e.out.add_named("dx.resources", r);
    }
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
    e.finish_debug(f);

    let bitcode = write(&e.out);
    let bytes: List<u8> = bitcode.iter().flat_map(|w| w.to_le_bytes()).collect();
    let mut hash = list![0, 0, 0, 0];
    hash.extend_from_slice(&hash::md5(&bytes));
    let parts = list![
        (*b"SFI0", needs.features.to_le_bytes()[..].into()),
        (*b"ISG1", parts::signature(&e.inputs, false)),
        (*b"OSG1", parts::signature(&e.outputs, true)),
        (*b"PSV0", e.validation_part(&depends, uses_view)),
        (*b"HASH", hash),
        (
            container::CODE,
            container::program(parts::shader_kind(e.stage()), minor, &bitcode),
        ),
    ];
    Some(Finished {
        module: e.out,
        parts,
    })
}

impl Emitter<'_> {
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
    fn entry_node(&mut self, f: Value, resources: Option<MdId>, needs: &Needs) -> MdId {
        const FLAGS: u32 = 0;
        const THREADS: u32 = 4;
        const LANES: u32 = 11;
        const LANES_FROM_TO: u32 = 23;
        let (inputs, outputs) = (
            self.signature_metadata(false),
            self.signature_metadata(true),
        );
        let signatures = match (inputs, outputs) {
            (None, None) => None,
            _ => Some(self.out.md_node(list![inputs, outputs, None])),
        };
        let mut more = List::new();
        if needs.flags != 0 {
            more.push(Some(self.out.md_int(32, FLAGS)));
            let flags = self.out.int_const(64, needs.flags);
            more.push(Some(self.out.md_value(self.t.long, flags)));
        }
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
        let more = if more.is_empty() {
            None
        } else {
            Some(self.out.md_node(more))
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
}
