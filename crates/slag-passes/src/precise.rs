//! Arithmetic that no compiler may fuse or reorder.
//!
//! The source says it at the place that gets a value, with [`flags::EXACT`] at the store.
//! Targets want it at each instruction that has a part in the value, so this pass follows the values back.

use crate::facts::split;
use slag_base::{Code, Diag, Diags, List, Loc, Map, Set, Severity, Span, Table, text};
use slag_ir::*;

/// Upstream drops the word `invariant` for these languages and does not tell.
const CAN_DIFFER: Code = Code::own(519);

/// Marks all arithmetic of a program with [`flags::PRECISE`].
pub fn mark_all(m: &mut Module<Mono>, platform: &Platform, diags: &mut Diags) {
    warn(Span::NONE, || None, platform.lang, diags);
    let (tables, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        let body = &mut f.body;
        for i in body.insts.ids() {
            if is_marked(&body.values, tables.types, &body.insts[i]) {
                body.insts[i].flags |= flags::PRECISE;
            }
        }
    }
}

/// Marks the arithmetic that leads to a value of a precise place, in all functions that have a part in it.
///
/// More than needed can get the mark, because it only forbids changes: a function that is also called for other values,
/// and everything that is written to a variable that is read on the way.
pub fn mark(m: &mut Module<Mono>, platform: &Platform, diags: &mut Diags) {
    let mut found: List<(FuncId, InstId)> = List::new();
    let mut said: Set<Loc> = Set::new();
    for (f, func) in m.funcs.iter() {
        for &i in func.body.order.as_slice() {
            let inst = &func.body.insts[i];
            if inst.op == Op::Store && inst.flags & flags::EXACT != 0 {
                found.push((f, i));
                if said.insert(inst.loc) {
                    let last = || {
                        let value = func.body.args(i)[1].as_value()?;
                        let made = func.body.definitions()[value]?;
                        Some(func.body.insts[made].loc)
                    };
                    warn(Span::at(inst.loc, 1), last, platform.lang, diags);
                }
            }
        }
    }
    if found.is_empty() {
        return;
    }
    let mut trail = Trail::new(m);
    for &(f, i) in &found {
        trail.value(f, m.funcs[f].body.args(i)[1]);
    }
    let marks = trail.follow();
    set(m, &marks);
    // The bit means something else to who reads the instruction later.
    let (_, funcs) = split(m);
    for (f, i) in found {
        funcs[f].body.insts[i].flags &= !flags::EXACT;
    }
}

fn set(m: &mut Module<Mono>, marks: &[(FuncId, InstId)]) {
    let (_, funcs) = split(m);
    for &(f, i) in marks {
        funcs[f].body.insts[i].flags |= flags::PRECISE;
    }
}

/// Whether a language can say of an `invariant` output that every shader calculates the same value for it.
pub(crate) fn has_word(lang: Lang, io: &Io) -> bool {
    match lang {
        Lang::Hlsl | Lang::Dxil => false,
        Lang::Metal | Lang::Wgsl => io.system == Some(System::Position),
        _ => true,
    }
}

/// Marks the arithmetic that leads to an `invariant` output, for targets that have no word for it.
///
/// All shaders calculate the same value when their compiler may change nothing on the way to it.
/// This wants each output to have a value of its own, because the others would become slower for nothing.
pub fn mark_outputs(m: &mut Module<Mono>, lang: Lang) {
    let is_marked = |io: &Io| io.invariant && !has_word(lang, io);
    let is_same = |io: &Option<Io>| io.as_ref().is_some_and(is_marked);
    let in_struct = |s: &StructDef| s.fields.iter().any(|f| is_same(&f.io));
    let alone = |f: &Func<Mono>| is_same(&f.result_io) || f.params.iter().any(|p| is_same(&p.io));
    if !m.structs.iter().any(|(_, s)| in_struct(s)) && !m.funcs.iter().any(|(_, f)| alone(f)) {
        return;
    }
    let field = |t: TypeId, k: usize| match m.types.get(t) {
        Type::Struct(s) => is_same(&m.structs[s].fields[k].io),
        _ => false,
    };
    let mut trail = Trail::new(m);
    for (f, func) in m.funcs.iter() {
        let body = &func.body;
        for &i in body.order.as_slice() {
            let inst = &body.insts[i];
            let args = body.args(i);
            match inst.op {
                Op::Make => {
                    let made = body.values[inst.results.at(0)];
                    for (k, &a) in args.iter().enumerate() {
                        if field(made, k) {
                            trail.value(f, a);
                        }
                    }
                }
                Op::Store | Op::StoreSwizzle if trail.leads_to(f, args[0], &field, &is_marked) => {
                    trail.value(f, args[1]);
                }
                Op::Return if is_same(&func.result_io) => trail.value(f, args[0]),
                _ => {}
            }
        }
    }
    let marks = trail.follow();
    set(m, &marks);
}

/// Says what is left to the next compiler, for languages that cannot forbid everything.
///
/// `last` is the operation that gives the value.
fn warn(at: Span, last: impl Fn() -> Option<Loc>, lang: Lang, diags: &mut Diags) {
    let (what, help) = match lang {
        Lang::Metal => (
            "Metal code can only forbid fused arithmetic, so precise values may still be computed in another order",
            "make the library with the math mode 'safe' to forbid that as well",
        ),
        Lang::Wgsl => (
            "WGSL cannot forbid anything here, so precise values may be computed with fused arithmetic",
            "do not rely on two shaders getting exactly the same value",
        ),
        _ => return,
    };
    let mut d = Diag::warning(56005, at, what).help(help);
    if let Some(last) = last().filter(|&last| last != at.start) {
        d = d.label(Span::at(last, 1), "this gives the value");
    }
    diags.push(d);
}

/// Says of an `invariant` output that shaders can get different values for it, when nothing in the language forbids that.
pub(crate) fn warn_output(at: Span, io: &Io, lang: Lang, diags: &mut Diags) {
    let help = match lang {
        _ if has_word(lang, io) => return,
        Lang::Metal => {
            "make the library with the math mode 'safe', so that the same code gives the same value"
        }
        Lang::Wgsl => "do not rely on two shaders getting exactly the same value",
        // Exact arithmetic is enough.
        _ => return,
    };
    let what = text!(
        "{} knows 'invariant' only for the position, so another shader can get a different value here",
        lang.title()
    );
    diags.push(Diag::new(Severity::Warning, CAN_DIFFER, at, what).help(help));
}

fn is_marked(values: &Table<ValueId, TypeId>, types: &Types, i: &Inst) -> bool {
    let is_float = |v: ValueId| types.get(values[v]).is_float();
    i.op.is_arithmetic() && i.results.iter().any(is_float)
}

/// Something that has a part in a precise value.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Item {
    Value(FuncId, ValueId),
    /// What is written to a variable, or to the place that a parameter stands for.
    Local(FuncId, ValueId),
    Global(GlobalId),
    Result(FuncId),
}

/// Where the values of a function come from.
struct Origins {
    /// The instruction that has the value as a result, and its position among them.
    results: Map<ValueId, (InstId, usize)>,
    /// The region that has the value as a parameter, and its position among them.
    params: Map<ValueId, (RegionId, usize)>,
    /// The construct around each region, and the position of the region in it.
    owners: Map<RegionId, (InstId, usize)>,
    /// The jumps that leave or repeat each construct.
    jumps: Map<InstId, List<InstId>>,
    /// What writes through each address. The operand is that with the address.
    writes: Map<ValueId, List<(InstId, usize)>>,
    returns: List<InstId>,
}

struct Trail<'a> {
    m: &'a Module<Mono>,
    origins: Table<FuncId, Origins>,
    /// The calls of each function.
    calls: Table<FuncId, List<(FuncId, InstId)>>,
    /// What writes to each global variable.
    writes: Map<GlobalId, List<(FuncId, InstId, usize)>>,
    seen: Set<Item>,
    open: List<Item>,
    marks: List<(FuncId, InstId)>,
}

enum Root {
    Value(ValueId),
    Global(GlobalId),
}

impl<'a> Trail<'a> {
    fn new(m: &'a Module<Mono>) -> Trail<'a> {
        let mut t = Trail {
            m,
            origins: Table::new(),
            calls: m.funcs.iter().map(|_| List::new()).collect(),
            writes: Map::new(),
            seen: Set::new(),
            open: List::new(),
            marks: List::new(),
        };
        for f in m.funcs.ids() {
            let o = t.origins_of(f);
            t.origins.push(o);
        }
        for f in m.funcs.ids() {
            t.find_writes(f);
        }
        t
    }
    fn origins_of(&mut self, f: FuncId) -> Origins {
        let body = &self.m.funcs[f].body;
        let mut o = Origins {
            results: Map::new(),
            params: Map::new(),
            owners: Map::new(),
            jumps: Map::new(),
            writes: Map::new(),
            returns: List::new(),
        };
        for (r, region) in body.regions.iter() {
            for (k, v) in region.params.iter().enumerate() {
                o.params.insert(v, (r, k));
            }
        }
        for &i in body.order.as_slice() {
            let inst = &body.insts[i];
            for (k, v) in inst.results.iter().enumerate() {
                o.results.insert(v, (i, k));
            }
            for (k, r) in inst.regions.iter().enumerate() {
                o.owners.insert(r, (i, k));
            }
            match inst.op {
                Op::Break | Op::Continue | Op::Next => {
                    let jumps = o.jumps.get_or_insert_with(InstId(inst.data), List::new);
                    jumps.push(i);
                }
                Op::Return => o.returns.push(i),
                Op::Call => self.calls[FuncId(inst.data)].push((f, i)),
                _ => {}
            }
        }
        o
    }
    fn find_writes(&mut self, f: FuncId) {
        let body = &self.m.funcs[f].body;
        for &i in body.order.as_slice() {
            let args = body.args(i);
            let places = match body.insts[i].op {
                Op::Store | Op::StoreSwizzle => 0..1,
                Op::Call => 0..args.len(),
                _ => continue,
            };
            for k in places {
                if !self.is_address(f, args[k]) {
                    continue;
                }
                match self.root(f, args[k]) {
                    Some(Root::Value(v)) => {
                        let writes = &mut self.origins[f].writes;
                        writes.get_or_insert_with(v, List::new).push((i, k));
                    }
                    Some(Root::Global(g)) => {
                        let writes = self.writes.get_or_insert_with(g, List::new);
                        writes.push((f, i, k));
                    }
                    None => {}
                }
            }
        }
    }
    fn is_address(&self, f: FuncId, v: Val) -> bool {
        v.as_value().is_none_or(|v| {
            let t = self.m.funcs[f].body.values[v];
            matches!(self.m.types.get(t), Type::Ptr { .. })
        })
    }
    /// The variable that an address leads into, when only the program writes to it.
    fn root(&self, f: FuncId, mut v: Val) -> Option<Root> {
        let body = &self.m.funcs[f].body;
        loop {
            let Some(at) = v.as_value() else {
                return match self.m.consts.get(v.as_const()?) {
                    Const::Global(g) => Some(Root::Global(*g)),
                    _ => None,
                };
            };
            let Some(&(i, _)) = self.origins[f].results.get(&at) else {
                return Some(Root::Value(at));
            };
            match body.insts[i].op {
                Op::Var => return Some(Root::Value(at)),
                Op::FieldPtr | Op::ElemPtr | Op::PtrCast => v = body.args(i)[0],
                _ => return None,
            }
        }
    }

    /// Whether an address is that of a field or a parameter for which `is_field` or `is_param` holds, or of a part of it.
    fn leads_to(
        &self,
        f: FuncId,
        mut v: Val,
        is_field: &impl Fn(TypeId, usize) -> bool,
        is_param: &impl Fn(&Io) -> bool,
    ) -> bool {
        let func = &self.m.funcs[f];
        let body = &func.body;
        while let Some(&(i, _)) = v.as_value().and_then(|v| self.origins[f].results.get(&v)) {
            let inst = &body.insts[i];
            let from = body.args(i).first().and_then(|a| a.as_value());
            let Some(from) = from else {
                return false;
            };
            if let (Op::FieldPtr, Type::Ptr { to, .. }) =
                (inst.op, self.m.types.get(body.values[from]))
                && is_field(to, inst.data as usize)
            {
                return true;
            }
            v = Val::value(from);
        }
        let at = |v| body.params().iter().position(|p| p == v);
        let param = v.as_value().and_then(at);
        let io = param.and_then(|k| func.params[k].io.as_ref());
        io.is_some_and(is_param)
    }

    fn add(&mut self, item: Item) {
        if self.seen.insert(item) {
            self.open.push(item);
        }
    }
    fn value(&mut self, f: FuncId, v: Val) {
        let Some(v) = v.as_value() else {
            return;
        };
        let types = &self.m.types;
        // A choice between two values changes neither of them.
        if types.get(self.m.funcs[f].body.values[v]).scalar() != Some(Scalar::Bool) {
            self.add(Item::Value(f, v));
        }
    }
    fn place(&mut self, f: FuncId, address: Val) {
        match self.root(f, address) {
            Some(Root::Value(v)) => self.add(Item::Local(f, v)),
            Some(Root::Global(g)) => self.add(Item::Global(g)),
            None => {}
        }
    }
    /// The arithmetic behind everything that was added.
    fn follow(mut self) -> List<(FuncId, InstId)> {
        while let Some(item) = self.open.pop() {
            match item {
                Item::Value(f, v) => self.follow_value(f, v),
                Item::Local(f, v) => {
                    let writes = self.origins[f].writes.get(&v).cloned();
                    for (i, k) in writes.unwrap_or_default() {
                        self.written(f, i, k);
                    }
                    // A parameter that stands for a place of the caller can bring its value.
                    if let Some(&(_, k)) = self.origins[f].params.get(&v) {
                        for (f, i) in self.calls[f].clone() {
                            self.place(f, self.m.funcs[f].body.args(i)[k]);
                        }
                    }
                }
                Item::Global(g) => {
                    let writes = self.writes.get(&g).cloned();
                    for (f, i, k) in writes.unwrap_or_default() {
                        self.written(f, i, k);
                    }
                }
                Item::Result(f) => {
                    let body = &self.m.funcs[f].body;
                    for i in self.origins[f].returns.clone() {
                        if let Some(&v) = body.args(i).first() {
                            self.value(f, v);
                        }
                    }
                }
            }
        }
        self.marks
    }
    /// Follows what instruction `i` writes to the place in operand `k`.
    fn written(&mut self, f: FuncId, i: InstId, k: usize) {
        let body = &self.m.funcs[f].body;
        let inst = &body.insts[i];
        if inst.op != Op::Call {
            self.value(f, body.args(i)[1]);
            return;
        }
        let callee = FuncId(inst.data);
        let param = self.m.funcs[callee].body.params().at(k);
        self.add(Item::Local(callee, param));
    }
    fn follow_value(&mut self, f: FuncId, v: ValueId) {
        let body = &self.m.funcs[f].body;
        if let Some(&(r, k)) = self.origins[f].params.get(&v) {
            let Some(&(i, at)) = self.origins[f].owners.get(&r) else {
                for (f, i) in self.calls[f].clone() {
                    self.value(f, self.m.funcs[f].body.args(i)[k]);
                }
                return;
            };
            if at == 0 {
                self.value(f, body.args(i)[k]);
            }
            let kind = if at == 0 { Op::Next } else { Op::Continue };
            self.jumps(f, i, kind, k);
            return;
        }
        let Some(&(i, k)) = self.origins[f].results.get(&v) else {
            return;
        };
        let inst = &body.insts[i];
        match inst.op {
            Op::Load => self.place(f, body.args(i)[0]),
            Op::Call => self.add(Item::Result(FuncId(inst.data))),
            // The numbers of the result come from the function, which gets those of the matrix and the other operands.
            op if op.names_function() => {
                self.add(Item::Result(FuncId(inst.data)));
                for &a in body.args(i) {
                    self.value(f, a);
                }
            }
            op if op.has_regions() => self.jumps(f, i, Op::Break, k),
            _ => {
                if is_marked(&body.values, &self.m.types, inst) {
                    self.marks.push((f, i));
                }
                for &a in body.args(i) {
                    self.value(f, a);
                }
            }
        }
    }
    /// Follows operand `k` of the jumps of one kind at the construct `i`.
    fn jumps(&mut self, f: FuncId, i: InstId, kind: Op, k: usize) {
        let body = &self.m.funcs[f].body;
        let jumps = self.origins[f].jumps.get(&i).cloned();
        for j in jumps.unwrap_or_default() {
            if body.insts[j].op == kind {
                self.value(f, body.args(j)[k]);
            }
        }
    }
}
