//! Leaves out everything that no entry point uses.

use slag_base::{List, Set, Table};
use slag_ir::*;

/// Copies the functions in this order, with the globals, structs, types and constants that they need.
///
/// The globals keep their order among themselves. Notes are for layout and reflection, which have run before, so they stay behind.
pub fn compact<P: Expanded, Q: Expanded>(m: &Module<P>, order: &[FuncId]) -> Module<Q> {
    let mut c = Compactor {
        old: m,
        new: Module::new(),
        types: Table::new(),
        consts: Table::new(),
        structs: Table::new(),
        globals: Table::new(),
        funcs: Table::new(),
    };
    c.types.resize(m.types.len(), None);
    c.consts.resize(m.consts.len(), None);
    c.structs.resize(m.structs.len(), None);
    c.globals.resize(m.globals.len(), None);
    c.funcs.resize(m.funcs.len(), None);
    for (k, &f) in order.iter().enumerate() {
        c.funcs[f] = Some(FuncId(k as u32));
    }
    c.globals(order);
    for &f in order {
        let f = &m.funcs[f];
        let body = Copier::run(&f.body, &mut c);
        let result = c.ty(f.result);
        let params = f.params.iter().map(|p| Param {
            note: None,
            ..p.clone()
        });
        c.new.funcs.push(Func {
            name: f.name,
            params: params.collect(),
            result,
            result_io: f.result_io,
            body,
            inline: f.inline,
            span: f.span,
        });
    }
    for (_, e) in m.entries.iter() {
        let e = EntryPoint {
            func: c.callee(e.func),
            threads: e.threads.map(|t| match t {
                Count::Constant(g, at) => Count::Constant(c.global(g), at),
                t => t,
            }),
            setup: Setup {
                patch: e.setup.patch.map(|f| c.callee(f)),
                ..e.setup
            },
            params: List::new(),
            note: None,
            ..e.clone()
        };
        c.new.entries.push(e);
    }
    c.new
}

struct Compactor<'a, P: Expanded, Q: Expanded> {
    old: &'a Module<P>,
    new: Module<Q>,
    types: Table<TypeId, Option<TypeId>>,
    consts: Table<ConstId, Option<ConstId>>,
    structs: Table<StructId, Option<StructId>>,
    globals: Table<GlobalId, Option<GlobalId>>,
    funcs: Table<FuncId, Option<FuncId>>,
}

impl<P: Expanded, Q: Expanded> Compactor<'_, P, Q> {
    /// Copies the globals before the functions, so that their order does not depend on who uses them first.
    fn globals(&mut self, order: &[FuncId]) {
        let m = self.old;
        let mut used: Table<GlobalId, bool> = Table::new();
        used.resize(m.globals.len(), false);
        for (id, g) in m.globals.iter() {
            used[id] = g.space.is_received();
        }
        for &f in order {
            for v in m.funcs[f].body.args.as_slice() {
                if let Some(c) = v.as_const::<ConstId>()
                    && let Const::Global(g) = m.consts.get(c)
                {
                    used[*g] = true;
                }
            }
        }
        // The struct of an argument buffer has numbers and resources, and an emitter learns about its members from the numbers.
        // So these stay if anything else in the buffer is used.
        let mut around: Set<&[Binding]> = Set::new();
        for (id, g) in m.globals.iter() {
            if used[id] && g.bindings.iter().all(|b| b.class == BindClass::MetalBuffer) {
                for n in 1..g.bindings.len() {
                    around.insert(&g.bindings[..n]);
                }
            }
        }
        for (id, g) in m.globals.iter() {
            if let Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } =
                m.types.get(g.ty)
                && !m.has_resource(elem)
            {
                used[id] |= around.contains(&g.bindings[..]);
            }
        }
        for id in m.globals.ids() {
            if used[id] {
                self.global(id);
            }
        }
    }
    /// The copy of a global. Only specialization constants are first asked for by other constants.
    fn global(&mut self, id: GlobalId) -> GlobalId {
        if let Some(g) = self.globals[id] {
            return g;
        }
        let mut g = self.old.globals[id].clone();
        g.ty = self.ty(g.ty);
        g.init = g.init.map(|c| self.moved(c));
        g.note = None;
        let new = self.new.globals.push(g);
        self.globals[id] = Some(new);
        new
    }
    fn moved(&mut self, c: ConstId) -> ConstId {
        if let Some(c) = self.consts[c] {
            return c;
        }
        let m = self.old;
        let new = match m.consts.get(c) {
            Const::Scalar(s, n) => Const::Scalar(*s, *n),
            Const::Composite(t, parts) => {
                let parts: List<ConstId> = parts.iter().map(|p| self.moved(*p)).collect();
                Const::Composite(self.ty(*t), parts)
            }
            Const::Zero(t) => Const::Zero(self.ty(*t)),
            Const::Undef(t) => Const::Undef(self.ty(*t)),
            Const::Global(g) => Const::Global(self.global(*g)),
            Const::Calc { op, ty, args } => Const::Calc {
                op: *op,
                ty: self.ty(*ty),
                args: args.iter().map(|a| self.moved(*a)).collect(),
            },
            Const::String(n) => Const::String(*n),
        };
        let new = self.new.consts.add(new);
        self.consts[c] = Some(new);
        new
    }
}

impl<P: Expanded, Q: Expanded> Edit<P, Q> for Compactor<'_, P, Q> {
    fn ty(&mut self, id: TypeId) -> TypeId {
        if let Some(t) = self.types[id] {
            return t;
        }
        let mut t = self.old.types.get(id);
        match &mut t {
            Type::Array { elem, .. }
            | Type::RuntimeArray { elem, .. }
            | Type::Ptr { to: elem, .. }
            | Type::StructuredBuffer { elem, .. }
            | Type::ConstantBuffer { elem, .. }
            | Type::ParameterBlock { elem, .. }
            | Type::Outlet { of: elem, .. }
            | Type::Texture(Texture { elem, .. }) => *elem = self.ty(*elem),
            Type::Struct(s) => {
                *s = match self.structs[*s] {
                    Some(new) => new,
                    None => {
                        // The struct has its place before its fields, because a pointer in it may lead back to it.
                        let old = *s;
                        let def = &self.old.structs[old];
                        let new = self.new.structs.push(StructDef {
                            fields: List::new(),
                            note: None,
                            ..def.clone()
                        });
                        self.structs[old] = Some(new);
                        for f in &def.fields {
                            let mut f = f.clone();
                            (f.ty, f.note) = (self.ty(f.ty), None);
                            self.new.structs[new].fields.push(f);
                        }
                        new
                    }
                }
            }
            _ => {}
        }
        let new = self.new.types.add(t);
        self.types[id] = Some(new);
        new
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(self.moved(c))
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        self.funcs[f].expect("a called function is among those to copy")
    }
    fn inst(&mut self, _: &mut Copier<'_, P, Q>, _: InstId) -> bool {
        false
    }
}
