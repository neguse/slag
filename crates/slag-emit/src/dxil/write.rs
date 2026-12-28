//! Writes a module as LLVM 3.7 bitcode.

use super::bits::Writer;
use super::ir::*;
use slag_base::{List, Map, Table, list};

/// Numbers of blocks.
pub mod block {
    pub const MODULE: u32 = 8;
    pub const ATTRIBUTES: u32 = 9;
    pub const ATTRIBUTE_GROUPS: u32 = 10;
    pub const CONSTANTS: u32 = 11;
    pub const FUNCTION: u32 = 12;
    pub const SYMBOLS: u32 = 14;
    pub const METADATA: u32 = 15;
    pub const ATTACHED: u32 = 16;
    pub const TYPES: u32 = 17;
}

/// Bitcode starts with this word.
pub const MAGIC: u32 = 0xdec0_4342;

/// Which number each value has in the bitcode.
struct Ids {
    consts: Table<ConstId, u32>,
    /// The number of the first parameter of a function.
    first_local: u32,
    vars: u32,
}

/// The numbers of one function's instructions, and the number the next instruction gets.
struct Local<'a> {
    ids: &'a Ids,
    insts: Table<InstId, u32>,
    first_arg: u32,
    /// How many nodes of metadata the module has. Those of the function follow them.
    metadata: u32,
    now: u32,
}

impl Ids {
    fn global(&self, v: Value) -> u32 {
        match v {
            Value::Const(c) => self.consts[c],
            Value::Var(g) => g.0,
            Value::Func(f) => self.vars + f.0,
            _ => u32::MAX,
        }
    }
}

impl Local<'_> {
    fn absolute(&self, v: Value) -> u32 {
        match v {
            Value::Arg(i) => self.first_arg + i,
            Value::Inst(i) => self.insts[i],
            Value::Block(b) => b.0,
            Value::Md(m) => m.0,
            Value::Local(i) => self.metadata + i,
            v => self.ids.global(v),
        }
    }
    /// Operands count back from the instruction, so most take few bits.
    fn relative(&self, v: Value) -> u64 {
        u64::from(self.now.wrapping_sub(self.absolute(v)))
    }
}

/// Marks what the constant needs. Constants only refer to older ones, so one walk from the newest finds all.
fn used_consts(m: &Module) -> Table<ConstId, bool> {
    let mut used: Table<ConstId, bool> = m.consts.iter().map(|_| false).collect();
    let mut mark = |v: Value| {
        if let Value::Const(c) = v {
            used[c] = true;
        }
    };
    m.vars
        .iter()
        .filter_map(|(_, g)| g.init)
        .for_each(&mut mark);
    for (_, md) in m.metadata.iter() {
        if let Md::Value(_, v) = md {
            mark(*v);
        }
    }
    for (_, f) in m.funcs.iter() {
        for (_, insts) in f.blocks.iter() {
            insts
                .iter()
                .flat_map(|&i| f.args(i))
                .copied()
                .for_each(&mut mark);
        }
        f.local.iter().for_each(|&(_, v)| mark(v));
    }
    for i in (0..m.consts.len()).rev() {
        let c = ConstId(i as u32);
        if !used[c] {
            continue;
        }
        let args = match m.constant(c) {
            Const::Aggregate(..) if data(m, c).is_some() => continue,
            Const::Aggregate(_, l) | Const::Gep { args: l, .. } => l.clone(),
            Const::Cast(_, _, v) => list![*v],
            _ => continue,
        };
        for v in args {
            if let Value::Const(c) = v {
                used[c] = true;
            }
        }
    }
    used
}

/// The numbers of an array or vector that is written without constants of its own for them.
///
/// LLVM always writes it so when it can, and some programs that read DXIL know only this form.
fn data(m: &Module, c: ConstId) -> Option<List<u64>> {
    let Const::Aggregate(t, items) = m.constant(c) else {
        return None;
    };
    let (Ty::Array(_, elem) | Ty::Vector(_, elem)) = *m.ty(*t) else {
        return None;
    };
    if !matches!(
        m.ty(elem),
        Ty::Float | Ty::Double | Ty::Int(8 | 16 | 32 | 64)
    ) {
        return None;
    }
    let bits = |v: &Value| match *v {
        Value::Const(c) => match *m.constant(c) {
            Const::Null(_) => Some(0),
            Const::Int(_, bits) | Const::Float(_, bits) => Some(bits),
            _ => None,
        },
        _ => None,
    };
    items.iter().map(bits).collect()
}

fn chars(s: &str) -> List<u64> {
    s.bytes().map(u64::from).collect()
}

/// Integers in constants keep their sign in the lowest bit.
fn signed(n: i64) -> u64 {
    if n >= 0 {
        (n as u64) << 1
    } else {
        // The smallest number has no positive counterpart and wraps to a bare sign.
        (n.unsigned_abs() << 1) | 1
    }
}

pub fn write(m: &Module) -> List<u32> {
    let mut w = Writer::new();
    w.fixed(MAGIC, 32);
    w.enter(block::MODULE, 3);
    w.record(1, &[1]);
    write_attributes(m, &mut w);
    write_types(m, &mut w);
    w.record(2, &chars(&m.triple));
    w.record(3, &chars(&m.layout));

    let used = used_consts(m);
    let mut order: List<ConstId> = used.iter().filter(|(_, u)| **u).map(|(c, _)| c).collect();
    // Constants name their type only where it changes.
    order.sort_by_key(|&c| (m.const_type(c), c));
    let mut ids = Ids {
        consts: m.consts.iter().map(|_| 0).collect(),
        first_local: 0,
        vars: m.vars.len() as u32,
    };
    let mut next = (m.vars.len() + m.funcs.len()) as u32;
    for &c in &order {
        ids.consts[c] = next;
        next += 1;
    }
    ids.first_local = next;

    for (_, g) in m.vars.iter() {
        let init = g.init.map_or(0, |v| ids.global(v) + 1);
        w.record(
            7,
            &[
                u64::from(g.ty.0),
                u64::from(g.space << 2 | 2 | u32::from(g.constant)),
                u64::from(init),
                u64::from(g.linkage),
                u64::from(g.align),
                0,
                0,
                0,
                u64::from(g.unnamed_addr),
                0,
                0,
                0,
            ],
        );
    }
    for (_, f) in m.funcs.iter() {
        w.record(
            8,
            &[
                u64::from(f.ty.0),
                u64::from(f.calling),
                u64::from(f.blocks.is_empty()),
                u64::from(f.linkage),
                u64::from(f.attributes),
                0,
                0,
                0,
                0,
                u64::from(f.unnamed_addr),
                0,
                0,
                0,
                0,
                0,
            ],
        );
    }
    write_consts(m, &ids, &order, &mut w);
    write_metadata(m, &ids, &mut w);

    w.enter(block::SYMBOLS, 4);
    // The names are looked up in a table, so their order does not matter, but it must always be the same.
    let vars = m.vars.iter().map(|(i, g)| (i.0, &g.name));
    let funcs = m.funcs.iter().map(|(i, f)| (ids.vars + i.0, &f.name));
    for (id, name) in vars.chain(funcs).filter(|(_, n)| !n.is_empty()) {
        let mut fields = list![u64::from(id)];
        fields.extend(name.as_str().bytes().map(u64::from));
        w.record(1, &fields);
    }
    w.exit();
    for (_, f) in m.funcs.iter().filter(|(_, f)| !f.blocks.is_empty()) {
        write_function(m, &ids, f, &mut w);
    }
    w.exit();
    w.finish()
}

fn write_attributes(m: &Module, w: &mut Writer) {
    if m.attributes.is_empty() {
        return;
    }
    // Every part of a set gets its own group, even if another set has an equal one.
    w.enter(block::ATTRIBUTE_GROUPS, 3);
    let mut group = 0;
    for (index, attributes) in m.attributes.iter().flatten() {
        group += 1;
        let mut fields = list![group, u64::from(*index)];
        for a in attributes {
            match a {
                Attribute::Kind(k) => fields.extend([0, u64::from(*k)]),
                Attribute::Number(k, n) => fields.extend([1, u64::from(*k), *n]),
                Attribute::Text(k, v) => {
                    fields.push(if v.is_empty() { 3 } else { 4 });
                    fields.extend(k.as_str().bytes().map(u64::from).chain([0]));
                    if !v.is_empty() {
                        fields.extend(v.as_str().bytes().map(u64::from).chain([0]));
                    }
                }
            }
        }
        w.record(3, &fields);
    }
    w.exit();
    w.enter(block::ATTRIBUTES, 3);
    let mut group = 0;
    for set in &m.attributes {
        let first = group + 1;
        group += set.len() as u64;
        let fields: List<u64> = (first..=group).collect();
        w.record(2, &fields);
    }
    w.exit();
}

fn write_types(m: &Module, w: &mut Writer) {
    w.enter(block::TYPES, 4);
    // LLVM gives this type to every module, and programs that read DXIL without LLVM look for it.
    let extra = Some(&Ty::Metadata).filter(|t| !m.types.contains(t));
    let count = m.types.len() + usize::from(extra.is_some());
    w.record(1, &[count as u64]);
    for t in m.types.iter().chain(extra) {
        match t {
            Ty::Void => w.record(2, &[]),
            Ty::Float => w.record(3, &[]),
            Ty::Double => w.record(4, &[]),
            Ty::Label => w.record(5, &[]),
            Ty::Int(n) => w.record(7, &[u64::from(*n)]),
            Ty::Ptr(to, space) => w.record(8, &[u64::from(to.0), u64::from(*space)]),
            Ty::Half => w.record(10, &[]),
            Ty::Array(n, t) => w.record(11, &[*n, u64::from(t.0)]),
            Ty::Vector(n, t) => w.record(12, &[u64::from(*n), u64::from(t.0)]),
            Ty::Metadata => w.record(16, &[]),
            Ty::Struct {
                name,
                fields,
                packed,
            } => {
                if !name.is_empty() {
                    w.record(19, &chars(name));
                }
                let mut out = list![u64::from(*packed)];
                out.extend(fields.iter().map(|t| u64::from(t.0)));
                w.record(if name.is_empty() { 18 } else { 20 }, &out);
            }
            Ty::Opaque(name) => {
                w.record(19, &chars(name));
                w.record(6, &[0]);
            }
            Ty::Func {
                ret,
                params,
                varargs,
            } => {
                let mut out = list![u64::from(*varargs), u64::from(ret.0)];
                out.extend(params.iter().map(|t| u64::from(t.0)));
                w.record(21, &out);
            }
        }
    }
    w.exit();
}

fn write_consts(m: &Module, ids: &Ids, order: &[ConstId], w: &mut Writer) {
    if order.is_empty() {
        return;
    }
    w.enter(block::CONSTANTS, 4);
    let mut ty = None;
    let id = |v: &Value| u64::from(ids.global(*v));
    // The type that a constant's operand has where it is used.
    let operand_type = |v: &Value| match *v {
        Value::Const(c) => m.const_type(c).0,
        Value::Var(g) => m.vars[g].ptr.0,
        Value::Func(f) => m.funcs[f].ptr.0,
        _ => 0,
    };
    for &c in order {
        let t = m.const_type(c);
        if ty != Some(t) {
            w.record(1, &[u64::from(t.0)]);
            ty = Some(t);
        }
        match m.constant(c) {
            Const::Null(_) => w.record(2, &[]),
            Const::Undef(_) => w.record(3, &[]),
            Const::Int(t, n) => {
                let bits = match m.ty(*t) {
                    Ty::Int(n) => *n,
                    _ => 64,
                };
                let shift = 64 - bits.clamp(1, 64);
                w.record(4, &[signed(((*n << shift) as i64) >> shift)]);
            }
            Const::Float(_, bits) => w.record(6, &[*bits]),
            Const::Aggregate(_, l) => match data(m, c) {
                Some(numbers) => w.record(22, &numbers),
                None => {
                    let fields: List<u64> = l.iter().map(id).collect();
                    w.record(7, &fields);
                }
            },
            Const::Cast(_, op, v) => {
                w.record(11, &[*op as u64, u64::from(operand_type(v)), id(v)]);
            }
            Const::Gep {
                source,
                inbounds,
                args,
                ..
            } => {
                let mut fields = list![u64::from(source.0)];
                for a in args {
                    fields.extend([u64::from(operand_type(a)), id(a)]);
                }
                w.record(if *inbounds { 20 } else { 12 }, &fields);
            }
        }
    }
    w.exit();
}

fn write_metadata(m: &Module, ids: &Ids, w: &mut Writer) {
    w.enter(block::METADATA, 3);
    let node = |n: &Option<MdId>| n.map_or(0, |n| u64::from(n.0) + 1);
    for (_, md) in m.metadata.iter() {
        match md {
            Md::Text(s) => w.record(1, &chars(s)),
            Md::Value(t, v) => w.record(2, &[u64::from(t.0), u64::from(ids.global(*v))]),
            Md::Node { distinct, items } => {
                let fields: List<u64> = items.iter().map(node).collect();
                w.record(if *distinct { 5 } else { 3 }, &fields);
            }
            Md::Debug { code, fields } => w.record(*code, fields),
        }
    }
    for (name, nodes) in &m.named {
        w.record(4, &chars(name));
        let nodes: List<u64> = nodes.iter().map(|n| u64::from(n.0)).collect();
        w.record(10, &nodes);
    }
    w.exit();
    w.enter(block::METADATA, 3);
    for (i, k) in m.kinds.iter().enumerate() {
        let mut fields = list![i as u64];
        fields.extend(k.as_str().bytes().map(u64::from));
        w.record(6, &fields);
    }
    w.exit();
}

fn write_function(m: &Module, ids: &Ids, f: &Function, w: &mut Writer) {
    let params = match m.ty(f.ty) {
        Ty::Func { params, .. } => params.len() as u32,
        _ => 0,
    };
    let is_void = |t: TyId| *m.ty(t) == Ty::Void;
    let mut l = Local {
        ids,
        insts: f.insts.iter().map(|_| 0).collect(),
        first_arg: ids.first_local,
        metadata: m.metadata.len() as u32,
        now: ids.first_local + params,
    };
    let first = l.now;
    for &i in f.blocks.iter().flat_map(|(_, b)| b) {
        l.insts[i] = l.now;
        l.now += u32::from(!is_void(f.insts[i].ty));
    }
    l.now = first;
    w.enter(block::FUNCTION, 4);
    w.record(1, &[f.blocks.len() as u64]);
    if !f.local.is_empty() {
        w.enter(block::METADATA, 3);
        for &(t, v) in &f.local {
            w.record(2, &[u64::from(t.0), u64::from(l.absolute(v))]);
        }
        w.exit();
    }
    let mut last = None;
    for &i in f.blocks.iter().flat_map(|(_, b)| b) {
        let inst = &f.insts[i];
        write_inst(m, f, &l, inst, w);
        if let Some(loc) = inst.loc {
            if last == Some(loc) {
                w.record(33, &[]);
            } else {
                let node = |n: Option<MdId>| n.map_or(0, |n| u64::from(n.0) + 1);
                let (line, column) = (u64::from(loc.line), u64::from(loc.column));
                w.record(35, &[line, column, node(loc.scope), node(loc.inlined_at)]);
                last = Some(loc);
            }
        }
        l.now += u32::from(!is_void(inst.ty));
    }
    if !f.names.is_empty() {
        w.enter(block::SYMBOLS, 4);
        for (v, name) in f.names.iter() {
            let mut fields = list![u64::from(l.absolute(*v))];
            fields.extend(name.as_str().bytes().map(u64::from));
            w.record(if matches!(v, Value::Block(_)) { 2 } else { 1 }, &fields);
        }
        w.exit();
    }
    if !f.attached.is_empty() || !f.own.is_empty() {
        w.enter(block::ATTACHED, 3);
        if !f.own.is_empty() {
            let own = f
                .own
                .iter()
                .flat_map(|(k, n)| [u64::from(*k), u64::from(n.0)]);
            let own: List<u64> = own.collect();
            w.record(11, &own);
        }
        // Here instructions count from the start of the function, those without a result included.
        let mut attached: Map<InstId, List<u64>> = Map::new();
        for &(i, k, n) in &f.attached {
            let list = attached.get_or_insert_with(i, List::new);
            list.extend([u64::from(k), u64::from(n.0)]);
        }
        for (number, &i) in f.blocks.iter().flat_map(|(_, b)| b).enumerate() {
            if let Some(list) = attached.get(&i) {
                let mut fields = list![number as u64];
                fields.extend_from_slice(list);
                w.record(11, &fields);
            }
        }
        w.exit();
    }
    w.exit();
}

fn write_inst(m: &Module, f: &Function, l: &Local<'_>, inst: &Inst, w: &mut Writer) {
    let args = f.args_of(inst);
    let mut out: List<u64> = List::with_capacity(args.len() + 4);
    // An operand that comes later also needs its type.
    let typed = |out: &mut List<u64>, v: Value| {
        out.push(l.relative(v));
        if l.absolute(v) >= l.now {
            out.push(m.type_in(f, v).map_or(0, |t| u64::from(t.0)));
        }
    };
    let flags = u64::from(inst.flags);
    let ty = u64::from(inst.ty.0);
    let align = u64::from(inst.align);
    let code = match inst.op {
        Op::Binary(op) => {
            typed(&mut out, args[0]);
            out.extend([l.relative(args[1]), op as u64]);
            if flags != 0 {
                out.push(flags);
            }
            2
        }
        Op::Cast(op) => {
            typed(&mut out, args[0]);
            out.extend([ty, op as u64]);
            3
        }
        Op::Cmp(p) => {
            typed(&mut out, args[0]);
            out.extend([l.relative(args[1]), p as u64]);
            if flags != 0 {
                out.push(flags);
            }
            28
        }
        Op::Select => {
            typed(&mut out, args[1]);
            out.push(l.relative(args[2]));
            typed(&mut out, args[0]);
            29
        }
        Op::Phi => {
            out.push(ty);
            for pair in args.as_chunks::<2>().0 {
                let back = i64::from(l.now) - i64::from(l.absolute(pair[0]));
                out.extend([signed(back), u64::from(l.absolute(pair[1]))]);
            }
            16
        }
        Op::Alloca => {
            let count = args[0];
            let count_type = m.type_in(f, count).map_or(0, |t| t.0);
            let inner = inst.inner.map_or(0, |t| t.0);
            // The bit says that the type is that of the contents and not that of the pointer.
            let align = align | 1 << 6;
            out.extend([
                u64::from(inner),
                u64::from(count_type),
                u64::from(l.absolute(count)),
                align,
            ]);
            19
        }
        Op::Load => {
            typed(&mut out, args[0]);
            out.extend([ty, align, flags]);
            20
        }
        Op::Store => {
            typed(&mut out, args[0]);
            typed(&mut out, args[1]);
            out.extend([align, flags]);
            44
        }
        Op::Gep => {
            out.extend([flags, inst.inner.map_or(0, |t| u64::from(t.0))]);
            args.iter().for_each(|&a| typed(&mut out, a));
            43
        }
        Op::ExtractValue(i) => {
            typed(&mut out, args[0]);
            out.push(u64::from(i));
            26
        }
        Op::ExtractElement => {
            typed(&mut out, args[0]);
            typed(&mut out, args[1]);
            6
        }
        Op::InsertElement => {
            typed(&mut out, args[0]);
            out.push(l.relative(args[1]));
            typed(&mut out, args[2]);
            7
        }
        Op::ShuffleVector => {
            typed(&mut out, args[0]);
            out.push(l.relative(args[1]));
            typed(&mut out, args[2]);
            8
        }
        Op::Call(callee) => {
            let callee_type = m.funcs[callee].ty;
            // The highest bit says that the type of the function follows.
            let cc = u64::from(m.funcs[callee].calling) << 1 | flags | 1 << 15;
            out.extend([
                0,
                cc,
                u64::from(callee_type.0),
                l.relative(Value::Func(callee)),
            ]);
            out.extend(args.iter().map(|&a| l.relative(a)));
            34
        }
        Op::Rmw(op) => {
            typed(&mut out, args[0]);
            // Sequentially consistent, and visible to all threads.
            out.extend([l.relative(args[1]), op as u64, flags, SEQ_CST, 1]);
            38
        }
        Op::CmpXchg => {
            typed(&mut out, args[0]);
            typed(&mut out, args[1]);
            out.extend([l.relative(args[2]), flags, SEQ_CST, 1, SEQ_CST, 0]);
            46
        }
        Op::Br => {
            out.push(u64::from(l.absolute(args[0])));
            if let [_, no, cond] = args {
                out.extend([u64::from(l.absolute(*no)), l.relative(*cond)]);
            }
            11
        }
        Op::Switch => {
            let t = m.type_in(f, args[0]).map_or(0, |t| t.0);
            out.extend([u64::from(t), l.relative(args[0])]);
            out.extend(args[1..].iter().map(|&a| u64::from(l.absolute(a))));
            12
        }
        Op::Ret => {
            if let Some(&v) = args.first() {
                typed(&mut out, v);
            }
            10
        }
        Op::Unreachable => 15,
    };
    w.record(code, &out);
}

/// Sequentially consistent, the only order that DXIL has.
const SEQ_CST: u64 = 6;

#[cfg(test)]
mod tests {
    use super::super::bits::{Item, Reader};
    use super::*;

    /// The block, the code and the fields of each record in the bitcode.
    fn records(m: &Module) -> List<(u32, u32, List<u64>)> {
        let words = write(m);
        let bytes: List<u8> = words[1..].iter().flat_map(|w| w.to_le_bytes()).collect();
        let mut r = Reader::new(&bytes);
        let mut open = list![0];
        let mut out = List::new();
        while let Some(&block) = open.last() {
            match r.next().expect("own bitcode") {
                Item::Block(b) => {
                    r.enter(b).expect("own bitcode");
                    open.push(b);
                }
                Item::Record(code) => out.push((block, code, r.fields.clone())),
                Item::End => {
                    open.pop();
                }
            }
        }
        out
    }

    /// LLVM reads other forms as well, but not every program that takes DXIL is made from LLVM.
    #[test]
    fn the_bitcode_has_the_forms_that_llvm_writes() {
        let mut m = Module::new();
        let int = m.int(32);
        let (one, two) = (m.int_const(32, 1), m.int_const(32, 2));
        let ty = m.add_type(Ty::Array(3, int));
        let init = m.add_const(Const::Aggregate(ty, list![one, two, one]));
        let ptr = m.ptr(ty, 0);
        m.vars.push(Var {
            name: "table".into(),
            ty,
            ptr,
            space: 0,
            constant: true,
            init: Some(init),
            linkage: INTERNAL,
            align: 3,
            unnamed_addr: true,
        });
        let all = records(&m);
        let has = |block: u32, code: u32| all.iter().any(|(b, c, _)| (*b, *c) == (block, code));
        // The type `metadata` is there without any metadata.
        assert!(has(block::TYPES, 16), "{all:?}");
        // The table holds its numbers itself, and no constant of its own stands for each.
        assert!(
            all.contains(&(block::CONSTANTS, 22, list![1, 2, 1])),
            "{all:?}"
        );
        assert!(
            !has(block::CONSTANTS, 7) && !has(block::CONSTANTS, 4),
            "{all:?}"
        );
    }
}
