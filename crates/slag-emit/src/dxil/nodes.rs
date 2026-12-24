//! Work graphs: nodes, and the records that one sends to the other.
//!
//! A record is a struct in memory whose layout each program that sends or receives it has to know, so it is the one that DXC makes:
//! a vector is an array, and so is a matrix, by rows or by columns as its type says.

use super::emit::{Emitter, Known};
use super::ir::{Const as LlConst, MdId, Value};
use super::memory::Place;
use super::mesh::Packed;
use super::runtime::{Lists, Rows, Texts, table};
use super::table::op;
use slag_base::*;
use slag_ir::*;

/// The address space of records.
const RECORDS: u32 = 6;
/// The semantic of the field that says how many groups a record starts.
const GRID: &str = "SV_DispatchGrid";

/// What the metadata and the runtime want to know about records, by the kind of what stands for them.
fn flags_of(kind: NodeKind) -> u32 {
    match kind {
        NodeKind::DispatchInput => 97,
        NodeKind::ThreadInput => 33,
        NodeKind::GroupInputs => 65,
        NodeKind::EmptyInput => 9,
        NodeKind::Output => 6,
        NodeKind::OutputArray => 22,
        NodeKind::EmptyOutput => 10,
        NodeKind::EmptyOutputArray => 26,
        NodeKind::ThreadOutputs => 38,
        NodeKind::GroupOutputs => 70,
    }
}

fn launch_of(launch: Launch) -> u32 {
    match launch {
        Launch::Broadcasting => 1,
        Launch::Coalescing => 2,
        Launch::Thread => 3,
    }
}

/// Whether the runtime can write a barrier in the way of older shader models, and whether the threads have to be in a group for it.
pub fn barrier_needs([memory, waits]: [u32; 2]) -> (bool, bool) {
    use slag_ir::nodes::{memory as of, waits as until};
    // All memory means what the shader has of it, and that need not be shared.
    let is_all = memory == of::ALL;
    let memory = match is_all {
        true => of::BUFFERS | of::SHARED,
        false => memory,
    };
    let in_group = waits & (until::GROUP | until::GROUP_SYNC) != 0;
    let orders = memory & of::SHARED != 0
        || memory & of::BUFFERS != 0 && waits & (until::GROUP | until::DEVICE) != 0
        || waits & until::GROUP_SYNC != 0;
    let is_old = memory & (of::INPUT | of::OUTPUT) == 0 && orders;
    (is_old, in_group || !is_all && memory & of::SHARED != 0)
}

/// The field by which a record says how many groups it starts.
struct GridField {
    offset: u32,
    /// The number of the type of its components in the metadata.
    component: u32,
    count: u32,
}

/// Records that a node receives, or another node to which it sends some.
struct Side {
    flags: u32,
    /// Bytes of a record and its alignment. Records without content have none.
    size: u32,
    align: u32,
    grid: Option<GridField>,
    port: Port,
    /// The node that gets the records.
    to: Option<(Text, u32)>,
}

/// A node, as the runtime wants to know it before it makes a graph.
pub struct Described {
    pub is_program_entry: bool,
    launch: Launch,
    id: (Text, u32),
    threads: [u32; 3],
    grid: Option<Grid>,
    /// Bytes of the memory that the threads of a group share.
    pub shared: u32,
    inputs: List<Side>,
    outputs: List<Side>,
}

impl Emitter<'_> {
    /// Whether this type stands for records or a node, and for which.
    fn node_type(&self, t: TypeId) -> Option<(TypeId, NodeKind)> {
        match self.m.ty(t) {
            Type::Node { of, kind } => Some((of, kind)),
            _ => None,
        }
    }
    /// Stops when the program does not say what starts the node.
    pub fn check_node(&mut self) {
        if self.stage() == Stage::Node && self.entry.setup.node.is_none() {
            self.loc = self.func.span.start;
            let name = self.names.get(self.entry.name);
            let d = Diag::error(
                31127,
                self.func.span,
                text!("the node '{name}' does not say what starts it, and DXIL needs that"),
            );
            self.report(d.help(
                "write 'import experimental.workgraph;', and '[NodeLaunch(\"broadcasting\")]' before the function",
            ));
        }
    }
    /// The bytes of a record, and its alignment.
    fn record_size(&mut self, of: TypeId, kind: NodeKind) -> (u32, u32) {
        match kind.is_empty() {
            true => (0, 0),
            false => {
                let ty = self.packed_type(of);
                self.size_of(ty)
            }
        }
    }
    /// Says next to a handle what it stands for, because later instructions have nothing else to go by.
    fn describe_handle(&mut self, handle: Value, t: TypeId, kind: NodeKind) -> Value {
        let Some((of, _)) = self.node_type(t) else {
            return handle;
        };
        let size = self.record_size(of, kind).0;
        let (op, name) = match kind.is_records() {
            true => (op::ANNOTATE_NODE_RECORD_HANDLE, "NodeRecordInfo"),
            false => (op::ANNOTATE_NODE_HANDLE, "NodeInfo"),
        };
        let ty = self.pair_type(name);
        let words = [flags_of(kind), size].map(|n| self.int(n));
        let info = self.out.add_const(LlConst::Aggregate(ty, words.into()));
        self.dx_call(op, self.t.void, &[handle, info])
    }
    /// A parameter that stands for records or a node.
    pub fn receive_node(&mut self, v: ValueId) -> bool {
        let t = self.b.values[v];
        let Some((_, kind)) = self.node_type(t) else {
            return false;
        };
        let own = kind.is_input();
        let before = self.b.params().iter().take_while(|&p| p != v);
        let alike = |p: &ValueId| {
            self.node_type(self.b.values[*p])
                .is_some_and(|(_, k)| k.is_input() == own)
        };
        // Inputs and outputs have numbers of their own.
        let number = self.int(before.filter(alike).count() as u32);
        let op = match own {
            true => op::CREATE_NODE_INPUT_RECORD_HANDLE,
            false => op::CREATE_NODE_OUTPUT_HANDLE,
        };
        let handle = self.dx_call(op, self.t.void, &[number]);
        let handle = self.describe_handle(handle, t, kind);
        self.set(v, Known::Node(handle));
        true
    }
    pub fn node_op(&mut self, i: &Inst, args: &[Val]) {
        let void = self.t.void;
        if i.op == Op::MemoryBarrier {
            let flags = [self.leaf(args[0]), self.leaf(args[1])];
            self.dx_call(op::BARRIER_BY_MEMORY_TYPE, void, &flags);
            return;
        }
        let Some(&Known::Node(handle)) = self.known(args[0]) else {
            self.internal(text!("`{}` has no records or node", i.op.name()));
            return;
        };
        let result = i.results.first();
        let to = result.map(|r| self.b.values[r]);
        match i.op {
            Op::NodeRecord => {
                let Some((of, _)) = self.node_type(self.type_id(args[0])) else {
                    return;
                };
                let index = self.index(args[1]);
                let ty = self.packed_type(of);
                let ptr = self.out.ptr(ty, RECORDS);
                let ptr = self.dx_call(op::GET_NODE_RECORD_PTR, ptr, &[handle, index]);
                if let Some(r) = result {
                    self.set(r, Known::Place(Place::Packed(Packed::new(ptr))));
                }
            }
            Op::NodeElem => {
                let index = self.index(args[1]);
                let node = self.dx_call(op::INDEX_NODE_HANDLE, void, &[handle, index]);
                let array = self.node_type(self.type_id(args[0]));
                if let (Some(r), Some(t), Some((_, kind))) = (result, to, array) {
                    // What is said about an element is what is said about the array.
                    let node = self.describe_handle(node, t, kind);
                    self.set(r, Known::Node(node));
                }
            }
            Op::NodeAllocate => {
                let count = self.leaf(args[1]);
                let Some((r, t)) = result.zip(to) else { return };
                let kind = self.node_type(t).map_or(NodeKind::ThreadOutputs, |n| n.1);
                let own = self.bit(kind == NodeKind::ThreadOutputs);
                let records = self.dx_call(
                    op::ALLOCATE_NODE_OUTPUT_RECORDS,
                    void,
                    &[handle, count, own],
                );
                let records = self.describe_handle(records, t, kind);
                self.set(r, Known::Node(records));
            }
            Op::NodeIncrement => {
                let count = self.leaf(args[1]);
                let own = self.bit(i.data == 0);
                self.dx_call(op::INCREMENT_OUTPUT_COUNT, void, &[handle, count, own]);
            }
            Op::NodeComplete => {
                self.dx_call(op::OUTPUT_COMPLETE, void, &[handle]);
            }
            Op::NodeCount => {
                let n = self.dx_call(op::GET_INPUT_RECORD_COUNT, void, &[handle]);
                self.give(i, &[n]);
            }
            _ => {
                let is_there = self.dx_call(op::NODE_OUTPUT_IS_VALID, void, &[handle]);
                self.give(i, &[is_there]);
            }
        }
    }

    // What a node says about itself.

    /// Where in a record the size of the grid is.
    fn grid_field(&mut self, of: TypeId, base: u32) -> Option<GridField> {
        let m = self.m;
        let Type::Struct(id) = m.ty(of) else {
            return None;
        };
        let mut offset = base;
        for f in &m.structs[id].fields {
            let ty = self.packed_type(f.ty);
            let (size, align) = self.size_of(ty);
            offset = offset.checked_next_multiple_of(align).unwrap_or(offset);
            let semantic = f.io.map(|io| self.names.get(io.semantic));
            if semantic.is_some_and(|s| s.eq_ignore_ascii_case(GRID)) {
                let component = match self.scalars(f.ty).first() {
                    Some(Scalar::U16) => 3,
                    _ => 5,
                };
                let count = self.leaf_count(f.ty) as u32;
                return Some(GridField {
                    offset,
                    component,
                    count,
                });
            }
            if let Some(found) = self.grid_field(f.ty, offset) {
                return Some(found);
            }
            offset = offset.saturating_add(size);
        }
        None
    }
    fn describe_side(&mut self, p: &Param, of: TypeId, kind: NodeKind) -> Side {
        let port = p.port.unwrap_or_default();
        let (size, align) = self.record_size(of, kind);
        let name = |n: NodeId| (Text::from(self.names.get(n.name)), n.index);
        let to = (!kind.is_input()).then(|| match port.id {
            Some(id) => name(id),
            None => (self.names.get(p.name).into(), 0),
        });
        Side {
            flags: flags_of(kind),
            size,
            align,
            grid: self.grid_field(of, 0).filter(|_| !kind.is_empty()),
            port,
            to,
        }
    }
    /// Collects what the metadata and the runtime get to know.
    pub fn describe_node(&mut self) -> Option<Described> {
        let node = self.entry.setup.node?;
        let (mut inputs, mut outputs) = (List::new(), List::new());
        for (v, p) in self.b.params().iter().zip(&self.func.params) {
            if let Some((of, kind)) = self.node_type(self.b.values[v]) {
                let side = self.describe_side(p, of, kind);
                match kind.is_input() {
                    true => inputs.push(side),
                    false => outputs.push(side),
                }
            }
        }
        let id = match node.id {
            Some(id) => (self.names.get(id.name).into(), id.index),
            None => (self.names.get(self.entry.name).into(), 0),
        };
        Some(Described {
            is_program_entry: node.is_program_entry,
            launch: node.launch,
            id,
            threads: self.entry.threads.map(|n| n.known().unwrap_or(1)),
            grid: node.grid,
            shared: 0,
            inputs,
            outputs,
        })
    }
    fn numbers_node(&mut self, all: &[u32]) -> MdId {
        let all = all.iter().map(|&n| Some(self.out.md_int(32, n)));
        let all = all.collect();
        self.out.md_node(all)
    }
    fn id_node(&mut self, (name, index): &(Text, u32)) -> MdId {
        let items = list![
            Some(self.out.md_text(name)),
            Some(self.out.md_int(32, *index))
        ];
        self.out.md_node(items)
    }
    fn side_node(&mut self, s: &Side) -> MdId {
        const FLAGS: u32 = 1;
        const TYPE: u32 = 2;
        const MAX_RECORDS: u32 = 3;
        const ARRAY_SIZE: u32 = 5;
        const SPARSE: u32 = 6;
        const ID: u32 = 0;
        const SIZE: u32 = 0;
        const GRID: u32 = 1;
        const ALIGN: u32 = 2;
        let all = [FLAGS, s.flags].map(|n| Some(self.out.md_int(32, n)));
        let mut all = List::from(all);
        if s.size != 0 {
            let ty = [SIZE, s.size].map(|n| Some(self.out.md_int(32, n)));
            let mut ty = List::from(ty);
            if let Some(g) = &s.grid {
                let node = self.numbers_node(&[g.offset, g.component, g.count]);
                ty.extend([Some(self.out.md_int(32, GRID)), Some(node)]);
            }
            ty.extend([ALIGN, s.align].map(|n| Some(self.out.md_int(32, n))));
            let node = self.out.md_node(ty);
            all.extend([Some(self.out.md_int(32, TYPE)), Some(node)]);
        }
        let most = match &s.to {
            Some(_) => Some(s.port.max_records.unwrap_or(0)),
            None => s.port.max_records,
        };
        for (tag, n) in [(MAX_RECORDS, most), (ARRAY_SIZE, s.port.array_size)] {
            if let Some(n) = n {
                all.extend([tag, n].map(|n| Some(self.out.md_int(32, n))));
            }
        }
        if s.port.is_sparse {
            all.extend([
                Some(self.out.md_int(32, SPARSE)),
                Some(self.out.md_int(1, 1)),
            ]);
        }
        if let Some(to) = &s.to {
            let node = self.id_node(to);
            all.extend([Some(self.out.md_int(32, ID)), Some(node)]);
        }
        self.out.md_node(all)
    }
    /// Adds what is special about a node: pairs of a tag and a value.
    pub fn node_properties(&mut self, d: &Described, more: &mut List<Option<MdId>>) {
        const LAUNCH: u32 = 13;
        const PROGRAM_ENTRY: u32 = 14;
        const ID: u32 = 15;
        const ROOT_ARGUMENTS: u32 = 16;
        const GRID: u32 = 18;
        const MAX_GRID: u32 = 22;
        const INPUTS: u32 = 20;
        const OUTPUTS: u32 = 21;
        more.extend([LAUNCH, launch_of(d.launch)].map(|n| Some(self.out.md_int(32, n))));
        self.lanes_property(more);
        if d.is_program_entry {
            let tag = self.out.md_int(32, PROGRAM_ENTRY);
            more.extend([Some(tag), Some(self.out.md_int(1, 1))]);
        }
        let id = self.id_node(&d.id);
        more.extend([Some(self.out.md_int(32, ID)), Some(id)]);
        // No table of local root arguments. The host can choose one for each node.
        more.extend([ROOT_ARGUMENTS, u32::MAX].map(|n| Some(self.out.md_int(32, n))));
        if let Some(Grid { size, is_limit }) = d.grid {
            let tag = if is_limit { MAX_GRID } else { GRID };
            let node = self.numbers_node(&size);
            more.extend([Some(self.out.md_int(32, tag)), Some(node)]);
        }
        for (tag, sides) in [(INPUTS, &d.inputs), (OUTPUTS, &d.outputs)] {
            if !sides.is_empty() {
                let nodes = sides.iter().map(|s| Some(self.side_node(s))).collect();
                let node = self.out.md_node(nodes);
                more.extend([Some(self.out.md_int(32, tag)), Some(node)]);
            }
        }
    }
}

/// The tables about nodes, in the order in which they stand in the part for the runtime.
#[derive(Default)]
pub struct NodeTables {
    ids: Rows,
    of_functions: Rows,
    of_sides: Rows,
    sides: Rows,
    nodes: Rows,
}

impl NodeTables {
    fn add_id(&mut self, (name, index): &(Text, u32), texts: &mut Texts) -> u32 {
        self.ids.add(list![texts.add(name), *index])
    }
    fn add_sides(&mut self, sides: &[Side], texts: &mut Texts, lists: &mut Lists) -> u32 {
        const TO: u32 = 1;
        const MAX_RECORDS: u32 = 2;
        const SIZE: u32 = 4;
        const GRID: u32 = 5;
        const ARRAY_SIZE: u32 = 6;
        const SPARSE: u32 = 7;
        const ALIGN: u32 = 8;
        let mut all = List::new();
        for s in sides {
            let mut own = List::new();
            let mut say = |tables: &mut NodeTables, kind: u32, value: u32| {
                own.push(tables.of_sides.add(list![kind, value]));
            };
            if let Some(to) = &s.to {
                let id = self.add_id(to, texts);
                say(self, TO, id);
                say(self, ARRAY_SIZE, s.port.array_size.unwrap_or(0));
            }
            if let Some(n @ 1..) = s.port.max_records {
                say(self, MAX_RECORDS, n);
            }
            if s.port.is_sparse {
                say(self, SPARSE, 1);
            }
            if s.size != 0 {
                say(self, SIZE, s.size);
                if let Some(g) = &s.grid {
                    say(
                        self,
                        GRID,
                        g.offset & 0xffff | (g.component << 2 | g.count) << 16,
                    );
                }
                say(self, ALIGN, s.align);
            }
            let own = lists.add(own);
            all.push(self.sides.add(list![s.flags, own]));
        }
        lists.add(all)
    }
    /// The place of what is said about a node.
    ///
    /// The validator makes the tables again, so everything has to be added in the same order as there.
    pub fn add(&mut self, d: &Described, texts: &mut Texts, lists: &mut Lists) -> u32 {
        const ID: u32 = 1;
        const THREADS: u32 = 2;
        const GRID: u32 = 4;
        const MAX_GRID: u32 = 7;
        let id = self.add_id(&d.id, texts);
        let mut own = list![self.of_functions.add(list![ID, id])];
        let threads = lists.add(d.threads.into());
        own.push(self.of_functions.add(list![THREADS, threads]));
        if let Some(Grid { size, is_limit }) = d.grid {
            let size = lists.add(size.into());
            let kind = if is_limit { MAX_GRID } else { GRID };
            own.push(self.of_functions.add(list![kind, size]));
        }
        let own = lists.add(own);
        let inputs = self.add_sides(&d.inputs, texts, lists);
        let outputs = self.add_sides(&d.outputs, texts, lists);
        let row = list![launch_of(d.launch), d.shared, own, outputs, inputs];
        self.nodes.add(row)
    }
    /// The tables with their numbers.
    pub fn parts(&self) -> [(u32, List<u8>); 5] {
        [
            (7, &self.ids),
            (9, &self.of_functions),
            (8, &self.of_sides),
            (10, &self.sides),
            (11, &self.nodes),
        ]
        .map(|(number, rows)| (number, table(&rows.all)))
    }
}
