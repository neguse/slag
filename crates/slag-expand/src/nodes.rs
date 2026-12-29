//! Work graphs: what a node says about itself and its records, and the rules of Direct3D for both.

use crate::Expansion;
use crate::func::{Copying, Replace};
use slag_base::{Code, Diag, List, Loc, Map, Severity, Span, Text, text};
use slag_ir::nodes::{memory, waits};
use slag_ir::*;
use slag_sema::{Res, Sig, World};

/// Direct3D has no such node.
const NO_NODE: Code = Code::own(803);

/// The largest number of groups in one direction, and in all three together.
const MOST_GROUPS: (u32, u32) = (0xffff, 0xff_ffff);

/// The semantic of the field by which a record says how many groups it starts.
const GRID: &str = "SV_DispatchGrid";

/// What a type brings into the records that contain it.
#[derive(Clone, Copy, Default)]
struct Content {
    has_numbers: bool,
    /// How many fields say how many groups a record starts. Direct3D does not look for them in arrays.
    grids: u32,
}

/// Why no node can send or receive records of a type, and a way out.
struct Misfit(&'static str, &'static str);

const NO_STRUCT: Misfit = Misfit(
    "are no struct of numbers",
    "write a struct whose fields are all numbers, vectors, matrices, arrays or structs of these",
);

fn refuse(w: &mut World, at: Span, what: Text, help: &str) {
    w.diags
        .push(Diag::new(Severity::Error, NO_NODE, at, what).help(help));
}

fn is_grid(w: &World, f: &Field) -> bool {
    f.io.is_some_and(|io| w.name(io.semantic).eq_ignore_ascii_case(GRID))
}

impl Expansion {
    /// Whether a parameter of an entry point stands for records or a node.
    pub(crate) fn is_node(&self, ty: TypeId) -> bool {
        matches!(self.module.types.get(ty), Type::Node { .. })
    }
    /// What a node says about itself. `ports` are what it says about its parameters.
    ///
    /// Compilers for Direct3D refuse a node that breaks one of these rules, and they do not know the source.
    pub(crate) fn node_setup(
        &mut self,
        w: &mut World,
        s: Sym,
        sig: &Sig,
        types: &[TypeId],
        ports: &mut [Option<Port>],
    ) -> Res<Option<Node>> {
        let Some(node) = w.node_of(s)? else {
            return Ok(None);
        };
        let at = w.syms[s].span;
        let name = Text::from(w.sym_name(s));
        let mut inputs = 0;
        let mut takes_grid = false;
        for ((p, &ty), port) in sig.params.iter().zip(types).zip(ports) {
            let Type::Node { of, kind } = self.module.types.get(ty) else {
                continue;
            };
            if matches!(kind, NodeKind::GroupInputs | NodeKind::EmptyInput) {
                // DXC reads the attribute only at the parameter and says nothing about the one at the function.
                let port = port.get_or_insert_default();
                port.max_records = port.max_records.or(node.max_records);
            }
            self.check_port(w, p, kind, of, port.unwrap_or_default(), node.launch);
            if kind.is_input() {
                inputs += 1;
                // What is wrong with the records has been reported.
                takes_grid |= self.record(w, of).map_or(true, |r| r.grids > 0);
                if inputs == 2 {
                    let what = text!("the node '{name}' can only receive one kind of records");
                    let help = "remove the parameter, or send its records to a node of their own";
                    refuse(w, p.span, what, help);
                }
            }
        }
        let Some(grid) = node.grid else {
            if node.launch == Launch::Broadcasting {
                let what = text!(
                    "the broadcasting node '{name}' does not say how many groups a record starts"
                );
                let help = "write '[NodeDispatchGrid(X, Y, Z)]' before it, or '[NodeMaxDispatchGrid(X, Y, Z)]' when each record says that";
                refuse(w, at, what, help);
            }
            return Ok(Some(node));
        };
        let all = grid.size.iter().try_fold(1u32, |n, &k| n.checked_mul(k));
        let fits = grid.size.iter().all(|n| (1..=MOST_GROUPS.0).contains(n));
        if !fits || all.is_none_or(|n| n > MOST_GROUPS.1) {
            let [x, y, z] = grid.size.map(|n| n as i32);
            let (each, most) = MOST_GROUPS;
            let what = text!("the node '{name}' cannot start a grid of {x} x {y} x {z} groups");
            let help = text!("write numbers from 1 to {each} whose product is at most {most}");
            refuse(w, at, what, &help);
        }
        if grid.is_limit && !takes_grid {
            let what = text!("no record says how many groups the node '{name}' starts");
            let help = "add a field such as 'uint3 grid : SV_DispatchGrid' to its records, or write '[NodeDispatchGrid(X, Y, Z)]'";
            refuse(w, at, what, help);
        }
        Ok(Some(node))
    }
    fn check_port(
        &mut self,
        w: &mut World,
        p: &slag_sema::Param,
        kind: NodeKind,
        of: TypeId,
        port: Port,
        launch: Launch,
    ) {
        let (at, name, shown) = (p.span, kind.name(), w.show(p.ty));
        let own = Text::from(w.name(p.name));
        let fits = match kind {
            NodeKind::DispatchInput => launch == Launch::Broadcasting,
            NodeKind::GroupInputs | NodeKind::EmptyInput => launch == Launch::Coalescing,
            NodeKind::ThreadInput => launch == Launch::Thread,
            _ => true,
        };
        if !fits {
            let how = launch.name();
            let what = text!("a {how} node cannot receive its records as '{name}'");
            let help = match launch {
                Launch::Broadcasting => "write 'DispatchNodeInputRecord<T>'",
                Launch::Coalescing => "write 'GroupNodeInputRecords<T>' or 'EmptyNodeInput'",
                Launch::Thread => "write 'ThreadNodeInputRecord<T>'",
            };
            refuse(w, at, what, help);
        }
        if !kind.is_param() {
            let what = text!("a node makes its '{name}' itself, and nobody gives it any");
            let help = "write 'NodeOutput<T>' as the type of the parameter, and call 'GetThreadNodeOutputRecords' or 'GetGroupNodeOutputRecords'";
            refuse(w, at, what, help);
        }
        if p.pass.writes() {
            let what =
                text!("'{own}' stands for records or a node, so nothing can be written to it");
            refuse(w, at, what, "remove 'out' or 'inout'");
        }
        if !kind.is_empty()
            && let Err(Misfit(what, help)) = self.record(w, of)
        {
            refuse(w, at, text!("the records of '{shown}' {what}"), help);
        }
        if kind.is_input() && (port.id.is_some() || port.array_size.is_some()) {
            let what =
                text!("'{name}' is what the node receives, so it does not name another node");
            refuse(w, at, what, "remove '[NodeID]' and '[NodeArraySize]'");
        }
        if port.max_records.is_some()
            && matches!(kind, NodeKind::DispatchInput | NodeKind::ThreadInput)
        {
            let what = text!("'{name}' always holds one record");
            refuse(w, at, what, "remove '[MaxRecords]'");
        }
        if port.array_size.is_some() && !kind.is_input() && kind.elem().is_none() {
            let what = text!("'{name}' is a single node and no array");
            refuse(
                w,
                at,
                what,
                "remove '[NodeArraySize]', or write 'NodeOutputArray<T>' or 'EmptyNodeOutputArray' as the type",
            );
        }
    }
    /// What the records of a node hold.
    fn record(&self, w: &World, ty: TypeId) -> Result<Content, Misfit> {
        if !matches!(self.module.types.get(ty), Type::Struct(_)) {
            return Err(NO_STRUCT);
        }
        let content = self.content(w, ty, &mut Map::new())?;
        if content.grids > 1 {
            let help = "remove 'SV_DispatchGrid' from all fields but one";
            return Err(Misfit("say several times how many groups they start", help));
        }
        if !content.has_numbers {
            let help =
                "write 'EmptyNodeInput', 'EmptyNodeOutput' or 'EmptyNodeOutputArray' as the type";
            return Err(Misfit("have nothing in them", help));
        }
        Ok(content)
    }
    /// `known` has what the structs hold that were met before. One struct can contain another many times on each level.
    fn content(
        &self,
        w: &World,
        ty: TypeId,
        known: &mut Map<StructId, Content>,
    ) -> Result<Content, Misfit> {
        let s = match self.module.types.get(ty) {
            Type::Scalar(_) | Type::Vector(..) | Type::Matrix { .. } => {
                return Ok(Content {
                    has_numbers: true,
                    grids: 0,
                });
            }
            Type::Array { len: 0, .. } => return Ok(Content::default()),
            Type::Array { elem, .. } => {
                let of_one = self.content(w, elem, known)?;
                return Ok(Content { grids: 0, ..of_one });
            }
            Type::Struct(s) => s,
            _ => return Err(NO_STRUCT),
        };
        if let Some(&content) = known.get(&s) {
            return Ok(content);
        }
        let mut all = Content::default();
        for f in self.module.structs[s].fields.iter() {
            let part = self.content(w, f.ty, known)?;
            let own = is_grid(w, f);
            if own && !self.counts_groups(f.ty) {
                return Err(Misfit(
                    "say how many groups they start with something that is no such number",
                    "write 'uint3', 'uint2', 'uint' or one of their kinds with 16 bits as the type of 'SV_DispatchGrid'",
                ));
            }
            all.has_numbers |= part.has_numbers;
            all.grids = all
                .grids
                .saturating_add(part.grids)
                .saturating_add(own as u32);
        }
        known.insert(s, all);
        Ok(all)
    }
    /// Whether a value of this type can be the size of a grid.
    fn counts_groups(&self, ty: TypeId) -> bool {
        let types = &self.module.types;
        let (scalar, len) = match types.get(ty) {
            Type::Scalar(s) => (Some(s), 1),
            Type::Vector(s, n) => (Some(s), n as u32),
            Type::Array { elem, len, .. } => match types.get(elem) {
                Type::Scalar(s) => (Some(s), len),
                _ => (None, len),
            },
            _ => (None, 0),
        };
        matches!(scalar, Some(Scalar::U32 | Scalar::U16)) && (1..=3).contains(&len)
    }
}

/// Where the program reads the number that `v` is, perhaps converted or by way of a variable that is set once.
fn read_at(c: &Copying<'_>, mut v: Val) -> Option<Loc> {
    /// A variable can be set to what it holds, so there need not be an end.
    const MOST_STEPS: u32 = 64;
    let body = c.out.body();
    for _ in 0..MOST_STEPS {
        let inst = &body.insts[c.out.def(v)?];
        let args = body.args(c.out.def(v)?);
        match inst.op {
            Op::Cast => v = args[0],
            Op::Load => {
                let sets = |i: &InstId| {
                    body.insts[*i].op == Op::Store && body.args(*i).first() == args.first()
                };
                let mut all = body.insts.iter().map(|(i, _)| i).filter(sets);
                match (all.next(), all.next()) {
                    (Some(only), None) => v = body.args(only)[1],
                    _ => return Some(inst.loc),
                }
            }
            op if op.effect() == Effect::Reads => return Some(inst.loc),
            _ => return None,
        }
    }
    None
}

impl Replace<'_> {
    /// The flags of `Barrier` as constants. Reports those that say nothing, and gives none when they are not known.
    pub(crate) fn barrier_flags(
        &mut self,
        c: &Copying<'_>,
        args: &[Val],
    ) -> Res<Option<List<Val>>> {
        let flags = [
            (
                31117,
                "the memory of a barrier",
                memory::ALL,
                &memory::NAMES[..],
                false,
            ),
            (
                31116,
                "what a barrier waits for",
                waits::ALL,
                &waits::NAMES[..],
                true,
            ),
        ];
        let mut given = List::new();
        for (&arg, (code, what, all, names, may_be_zero)) in args.iter().zip(flags) {
            let known = self.x.constant_of(self.w, &c.out, arg)?;
            let Some(&Const::Scalar(_, bits)) = known.map(|k| self.x.module.consts.get(k)) else {
                let must = "has to be known when the program is compiled";
                let d = match read_at(c, arg) {
                    Some(loc) => {
                        let at = self.w.sources.token(loc);
                        let d = Diag::error(40012, at, text!("this decides {what}, which {must}"));
                        d.here("only the running program can read this")
                    }
                    None => Diag::error(40013, self.x.at, text!("{what} {must}")),
                };
                let help = "write constants, such as 'BarrierMemoryTypeFlags.UAV_MEMORY' and 'BarrierSemanticFlags.GROUP_SYNC'";
                self.w.diags.push(d.help(help));
                return Ok(None);
            };
            let bits = bits & u64::from(u32::MAX);
            // The parameters of upstream's function are signed.
            let number = self.x.module.consts.add(Const::Scalar(Scalar::U32, bits));
            given.push(Val::constant(number));
            if bits & !u64::from(all) == 0 && (bits != 0 || may_be_zero) {
                continue;
            }
            let mut listed = Text::new();
            for (_, name) in names {
                listed.push_str(if listed.is_empty() { "'" } else { ", '" });
                listed.push_str(name);
                listed.push('\'');
            }
            let mut help = text!("combine some of {listed} with '|'");
            if may_be_zero {
                help.push_str(", or write 'REORDER' alone");
            }
            let what = text!("the value {bits:#x} does not say {what}");
            self.w
                .diags
                .push(Diag::error(code, self.x.at, what).help(help));
        }
        Ok(Some(given))
    }
}
