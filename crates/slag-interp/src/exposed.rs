//! Finds the variables whose addresses go elsewhere.
//!
//! A pointer that is only used to read, to write or to reach a part of the variable never leaves the slots of the interpreter.
//! Every other use makes it a value of the program, and then the variable needs a real address.

use slag_base::{Set, Table};
use slag_ir::*;

/// What has to lie in bytes.
#[derive(Clone, Debug, Default)]
pub(crate) struct Exposed {
    vars: Set<(FuncId, InstId)>,
    globals: Set<GlobalId>,
}

/// Where a pointer comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Root {
    Unknown,
    Var(InstId),
    Param(u32),
    Global(GlobalId),
}

impl Exposed {
    pub fn bytes(&self) -> usize {
        let Exposed { vars, globals } = self;
        vars.bytes() + globals.bytes()
    }
    /// Whether no variable has an address, so that no pointer leads to the memory of the program itself.
    pub fn is_empty(&self) -> bool {
        self.vars.is_empty() && self.globals.is_empty()
    }
    pub fn has_var(&self, f: FuncId, i: InstId) -> bool {
        self.vars.contains(&(f, i))
    }
    pub fn has_global(&self, g: GlobalId) -> bool {
        self.globals.contains(&g)
    }

    pub fn find<P: Expanded>(m: &Module<P>) -> Exposed {
        let mut found = Exposed::default();
        for (_, c) in m.consts.iter() {
            let Const::Composite(_, items) = c else {
                continue;
            };
            for &item in items {
                if let Const::Global(g) = m.consts.get(item) {
                    found.globals.insert(*g);
                }
            }
        }
        let mut params: Set<(FuncId, u32)> = Set::new();
        // A function can give the address of a parameter away, which exposes a variable of its caller, and that can be a parameter again.
        loop {
            let before = params.len();
            for (id, f) in m.funcs.iter() {
                found.look_at(m, id, f, &mut params);
            }
            if params.len() == before {
                return found;
            }
        }
    }

    fn look_at<P: Expanded>(
        &mut self,
        m: &Module<P>,
        id: FuncId,
        f: &Func<P>,
        params: &mut Set<(FuncId, u32)>,
    ) {
        let body = &f.body;
        let mut roots: Table<ValueId, Root> = Table::new();
        roots.resize(body.values.len(), Root::Unknown);
        for (k, v) in body.params().iter().enumerate() {
            roots[v] = Root::Param(k as u32);
        }
        for i in body.walk() {
            let inst = &body.insts[i];
            let args = body.args(i);
            let root_of = |v: Val| match v.operand::<ConstId>() {
                Operand::Value(v) => roots[v],
                Operand::Const(c) => match m.consts.get(c) {
                    Const::Global(g) => Root::Global(*g),
                    _ => Root::Unknown,
                },
            };
            let mut from = Root::Unknown;
            for (k, &a) in args.iter().enumerate() {
                let root = root_of(a);
                let stays = match inst.op {
                    Op::Load
                    | Op::Store
                    | Op::StoreSwizzle
                    | Op::Atomic
                    | Op::RayQuery
                    | Op::RayQueryGet => k == 0,
                    Op::FieldPtr | Op::ElemPtr => {
                        if k == 0 {
                            from = root;
                        }
                        true
                    }
                    Op::Call => !params.contains(&(FuncId(inst.data), k as u32)),
                    _ => false,
                };
                if stays {
                    continue;
                }
                match root {
                    Root::Unknown => {}
                    Root::Var(v) => _ = self.vars.insert((id, v)),
                    Root::Param(p) => _ = params.insert((id, p)),
                    Root::Global(g) => _ = self.globals.insert(g),
                }
            }
            if inst.op == Op::Var {
                from = Root::Var(i);
            }
            if let Some(v) = inst.results.first() {
                roots[v] = from;
            }
        }
    }
}
