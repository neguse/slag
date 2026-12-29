//! Work graphs: the parameters of a node that stand for records, and what Direct3D does not let a program do with them.

use crate::entry::{Arg, Context, Part, Shell};
use slag_base::{Code, Diag, Diags, List, Map, Names, Set, Severity, Span, Table, Text, text};
use slag_ir::nodes::{memory, waits};
use slag_ir::*;

/// Direct3D has no such node.
const NO_NODE: Code = Code::own(803);
/// Only while the program runs is it known which records or nodes it means.
const CHOSEN: Code = Code::own(511);
/// The stage does not have the memory, or nobody for whom it could be ordered.
const NO_MEMORY: Code = Code::own(512);

fn error(code: Code, at: Span, what: Text) -> Diag {
    Diag::new(Severity::Error, code, at, what)
}

impl Context<'_> {
    /// Gives each parameter that stands for records or a node to the new entry point as it is.
    ///
    /// They come first, so that a program that names its records first keeps their order.
    pub(crate) fn place_nodes(
        &mut self,
        part: &mut Part,
        params: &mut List<Param>,
        tys: &mut List<TypeId>,
    ) {
        for (k, a) in part.args.iter_mut().enumerate() {
            let Arg::Node(at) = a else { continue };
            *at = params.len();
            params.push(Param {
                name: part.params[k].name,
                port: part.params[k].port,
                note: part.params[k].note,
                ..Param::default()
            });
            tys.push(part.tys[k]);
        }
    }
    /// Reports values of the hardware that the launch mode does not have.
    ///
    /// A coalescing node knows no grid, and a thread of its own knows no group either.
    pub(crate) fn check_launch(&mut self, s: &Shell, e: &EntryPoint) {
        let Some(node) = e.setup.node else { return };
        for i in &s.inputs {
            let Some(x) = i.io.system else { continue };
            let fits = match x {
                System::DispatchThreadId | System::GroupId => node.launch == Launch::Broadcasting,
                System::GroupThreadId | System::GroupIndex => node.launch != Launch::Thread,
                _ => true,
            };
            if !fits {
                let (x, how) = (self.names.get(i.io.semantic), node.launch.name());
                let what = text!("a {how} node has no value '{x}'");
                let help = match node.launch {
                    Launch::Thread => "remove it, because each record starts one thread by itself",
                    _ => {
                        "use 'SV_GroupThreadID' or 'SV_GroupIndex', or write '[NodeLaunch(\"broadcasting\")]'"
                    }
                };
                self.diags.push(error(NO_NODE, s.span, what).help(help));
            }
        }
    }
}

/// Whether the program has records or nodes at all.
pub(crate) fn are_there<P: Expanded>(m: &Module<P>) -> bool {
    m.types.iter().any(|(_, t)| matches!(t, Type::Node { .. }))
}

/// Whether a function takes or gives records or a node. Direct3D has to see in the entry point where they come from.
pub(crate) fn is_passed(m: &Module<Mono>, f: FuncId) -> bool {
    let f = &m.funcs[f];
    let mut params = f.body.params().iter().map(|v| f.body.values[v]);
    holds_node(m, f.result) || params.any(|t| holds_node(m, t))
}

/// Whether a value of a type stands for records or a node.
fn holds_node<P: Expanded>(m: &Module<P>, ty: TypeId) -> bool {
    let mut open = List::from([ty]);
    let mut seen: Map<TypeId, ()> = Map::new();
    while let Some(ty) = open.pop() {
        if seen.insert(ty, ()).is_some() {
            continue;
        }
        match m.ty(ty) {
            Type::Node { .. } => return true,
            Type::Array { elem, .. } => open.push(elem),
            Type::Ptr { to, .. } => open.push(to),
            Type::Struct(s) => open.extend(m.structs[s].fields.iter().map(|f| f.ty)),
            _ => {}
        }
    }
    false
}

/// Reports what is left in a finished program that Direct3D cannot do with records, nodes and the memory of a node.
pub(crate) fn check(m: &Module<Target>, platform: &Platform, names: &Names, diags: &mut Diags) {
    let mut entries = m.entries.iter().map(|(_, e)| e);
    if let Some(e) = entries.find(|e| e.stage == Stage::Node)
        && platform.version >= (6, 10)
    {
        // Compilers of HLSL and the validator refuse the whole program.
        let what = "Direct3D has no work graphs any more from shader model 6.10 on";
        diags.push(
            Diag::error(55204, m.funcs[e.func].span, what).help("choose shader model 6.8 or 6.9"),
        );
        return;
    }
    if are_there(m) {
        check_chosen(m, names, diags);
    }
    let is_ours = |i: &Inst| i.op == Op::MemoryBarrier;
    let has_barrier = m
        .funcs
        .iter()
        .any(|(_, f)| f.body.insts.iter().any(|(_, i)| is_ours(i)));
    for (_, e) in m.entries.iter() {
        if has_barrier || e.stage == Stage::Node {
            check_memory(m, e, diags);
        }
    }
}

/// Direct3D has to see where a value that stands for records comes from, so no variable, branch or loop can give one.
fn check_chosen(m: &Module<Target>, names: &Names, diags: &mut Diags) {
    let before = diags.errors();
    for (_, g) in m.globals.iter().filter(|(_, g)| holds_node(m, g.ty)) {
        let name = names.get(g.name);
        let what = text!("the variable '{name}' cannot hold records or a node");
        diags.push(error(CHOSEN, g.span, what).help(PASS));
    }
    if diags.errors() != before {
        return;
    }
    for (_, f) in m.funcs.iter() {
        let b = &f.body;
        for &i in b.order.as_slice() {
            let inst = &b.insts[i];
            let is_node = |v: ValueId| holds_node(m, b.values[v]);
            let mut rounds = inst.regions.iter().flat_map(|r| b.regions[r].params.iter());
            let is_known = matches!(inst.op, Op::NodeElem | Op::NodeAllocate | Op::Call);
            let is_chosen = rounds.any(is_node) || !is_known && inst.results.iter().any(is_node);
            let is_unset = |v: &Val| {
                let known = v.as_const().map(|k| m.consts.get(k));
                matches!(known, Some(Const::Undef(t) | Const::Zero(t)) if holds_node(m, *t))
            };
            let at = Span::at(inst.loc, 1);
            if b.args(i).iter().any(is_unset) {
                let what = "this uses records or a node that the program never got";
                diags.push(error(CHOSEN, at, what.into()).help(PASS));
            } else if is_chosen {
                let what =
                    "which records or which node this means is only known while the shader runs";
                diags.push(error(CHOSEN, at, what.into()).help(PASS));
            } else if inst.op == Op::NodeComplete
                && matches!(b.args(i)[0].as_value().map(|v| m.ty(b.values[v])),
                    Some(Type::Node { kind, .. }) if !kind.is_records())
            {
                let what = "records without content are complete as soon as they are counted";
                diags.push(error(NO_NODE, at, what.into()).help("remove 'OutputComplete'"));
                continue;
            } else {
                continue;
            }
            // What follows uses the same value.
            break;
        }
        if let Some((used, sent)) = use_after_complete(b) {
            let [at, there] = [used, sent].map(|i| Span::at(b.insts[i].loc, 1));
            let what =
                "these records may be on their way already, so nothing can use them any more";
            let mut d = error(NO_NODE, at, what.into());
            if at != there {
                d = d.label(there, "this sends them");
            }
            diags.push(d.help("move this before 'OutputComplete', or get new records for it"));
        }
    }
}

/// An instruction that can come to use records after another one has sent them, and that other one.
///
/// The validator only finds a use that every way leads to from there, and says nothing about a branch or a loop that sends them sometimes.
fn use_after_complete(b: &Body<Target>) -> Option<(InstId, InstId)> {
    let all = b.order.as_slice();
    let sends = |i: &&InstId| b.insts[**i].op == Op::NodeComplete;
    if !all.iter().any(|i| sends(&i)) {
        return None;
    }
    let first = |r: RegionId| b.order.slice(b.regions[r].insts).first().copied();
    // What follows an instruction that does not jump. The end of a case can go on with the next one.
    let mut after: Table<InstId, Option<InstId>> = Table::new();
    after.resize(b.insts.len(), None);
    for (_, r) in b.regions.iter() {
        for pair in b.order.slice(r.insts).windows(2) {
            after[pair[0]] = Some(pair[1]);
        }
    }
    for &i in all.iter().filter(|&&i| b.insts[i].op == Op::Switch) {
        let regions: List<RegionId> = b.insts[i].regions.iter().collect();
        for pair in regions.windows(2) {
            if let Some(&end) = b.order.slice(b.regions[pair[0]].insts).last() {
                after[end] = first(pair[1]);
            }
        }
    }
    let follow = |i: InstId, open: &mut List<InstId>| {
        let inst = &b.insts[i];
        let part = |of: InstId, k: usize| first(b.insts[of].regions.at(k));
        match inst.op {
            Op::Return | Op::Unreachable => {}
            Op::Break => open.extend(after[InstId(inst.data)]),
            Op::Continue => open.extend(part(InstId(inst.data), 1)),
            Op::Next => open.extend(part(InstId(inst.data), 0)),
            Op::Block | Op::Loop => open.extend(part(i, 0)),
            op if op.has_regions() => open.extend(inst.regions.iter().filter_map(first)),
            _ => open.extend(after[i]),
        }
    };
    for &sent in all.iter().filter(sends) {
        let records = b.args(sent)[0];
        let Some(made) = records.as_value() else {
            continue;
        };
        let mut seen: Set<InstId> = Set::new();
        let mut open = List::new();
        follow(sent, &mut open);
        while let Some(i) = open.pop() {
            // Where the program gets new records, nothing has sent those yet.
            if !seen.insert(i) || b.insts[i].results.iter().any(|v| v == made) {
                continue;
            }
            if b.args(i).contains(&records) {
                return Some((i, sent));
            }
            follow(i, &mut open);
        }
    }
    None
}

const PASS: &str = "use the parameter of the node itself, or write the code once for each of them";

/// What a shader asks of memory that its stage does not have, with a way out.
fn misses(e: &EntryPoint, memory: u32, waits: u32) -> Option<(Text, &'static str)> {
    let is_node = e.stage == Stage::Node;
    let has_group = match e.setup.node {
        Some(node) => node.launch != Launch::Thread,
        None => is_node || matches!(e.stage, Stage::Compute | Stage::Mesh | Stage::Amplification),
    };
    let stage = match e.setup.node {
        Some(node) => text!("a {} node", node.launch.name()),
        None => text!("the stage '{}'", e.stage.name()),
    };
    let is_all = memory == memory::ALL;
    Some(if !has_group && !is_all && memory & memory::SHARED != 0 {
        (
            text!("{stage} has no group whose threads could share memory"),
            "use a buffer, or 'static' variables where each thread has its own",
        )
    } else if !is_node && !is_all && memory & (memory::INPUT | memory::OUTPUT) != 0 {
        (
            text!("{stage} has no records that a barrier could order"),
            "remove 'NODE_INPUT_MEMORY' and 'NODE_OUTPUT_MEMORY'",
        )
    } else if !has_group && waits & (waits::GROUP_SYNC | waits::GROUP) != 0 {
        (
            text!("{stage} has no group for which a barrier could wait"),
            "remove 'GROUP_SYNC' and 'GROUP_SCOPE', or use a barrier for the memory of the device",
        )
    } else {
        return None;
    })
}

/// Reports memory and barriers that the stage does not have. The validator of Direct3D refuses them, so the text for HLSL would be of no use.
fn check_memory(m: &Module<Target>, e: &EntryPoint, diags: &mut Diags) {
    let is_shared = |v: &Val| match v.as_const().map(|k| m.consts.get(k)) {
        Some(Const::Global(g)) => m.globals[*g].space == Space::Shared,
        _ => false,
    };
    let mut seen: Table<FuncId, bool> = Table::new();
    seen.resize(m.funcs.len(), false);
    let mut open = List::from([e.func]);
    while let Some(f) = open.pop() {
        if core::mem::replace(&mut seen[f], true) {
            continue;
        }
        let b = &m.funcs[f].body;
        for &i in b.order.as_slice() {
            let inst = &b.insts[i];
            if inst.op.names_function() {
                open.push(FuncId(inst.data));
            }
            let number = |k: usize| match b.args(i)[k].as_const().map(|c| m.consts.get(c)) {
                Some(&Const::Scalar(_, n)) => n as u32,
                _ => 0,
            };
            let (memory, waits) = match inst.op {
                Op::MemoryBarrier => (number(0), number(1)),
                Op::Barrier if e.stage == Stage::Node => {
                    let b = Barrier::from_bits(inst.data);
                    let of = if b.shared {
                        memory::SHARED
                    } else {
                        memory::BUFFERS
                    };
                    let waits = if b.sync && !b.wave {
                        waits::GROUP_SYNC
                    } else {
                        0
                    };
                    (of, waits)
                }
                _ if b.args(i).iter().any(is_shared) => (memory::SHARED, 0),
                _ => continue,
            };
            if let Some((what, help)) = misses(e, memory, waits) {
                diags.push(error(NO_MEMORY, Span::at(inst.loc, 1), what).help(help));
                return;
            }
            if waits & waits::DEVICE != 0 && memory == memory::SHARED {
                let what = "only a group sees this memory, so 'DEVICE_SCOPE' orders nothing";
                let d = Diag::new(Severity::Warning, NO_MEMORY, Span::at(inst.loc, 1), what);
                diags.push(
                    d.help("remove 'DEVICE_SCOPE', which DXC refuses here, or add 'UAV_MEMORY'"),
                );
            }
        }
    }
}
