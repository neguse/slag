//! Work graphs, which only HLSL has.

use super::expr::Expr;
use super::*;
use slag_ir::nodes::{memory, waits};

/// A text of HLSL. What the language could misread is written as a number.
fn quoted(text: &str) -> Text {
    let mut t = Text::from("\"");
    for b in text.bytes() {
        match b {
            b'"' => t.push_str("\\\""),
            b'\\' => t.push_str("\\\\"),
            b' '..=b'~' => t.push(b as char),
            _ => t.push_str(&text!("\\{b:03o}")),
        }
    }
    t.push('"');
    t
}

/// Flags by their names in HLSL. None of them is the number zero.
fn flags(bits: u32, all: Option<&str>, names: &[(u32, &str)]) -> Text {
    if let Some(all) = all.filter(|_| names.iter().all(|(b, _)| bits & b != 0)) {
        return all.into();
    }
    let mut t = Text::new();
    for (_, name) in names.iter().filter(|(b, _)| bits & b != 0) {
        if !t.is_empty() {
            t.push_str(" | ");
        }
        t.push_str(name);
    }
    if t.is_empty() { "0U".into() } else { t }
}

/// The structs that are records or parts of them.
pub fn records(m: &Module<Target>) -> Set<StructId> {
    let mut found = Set::new();
    let of = m.types.iter().filter_map(|(_, t)| match t {
        Type::Node { of, .. } => Some(of),
        _ => None,
    });
    let mut open: List<TypeId> = of.collect();
    while let Some(t) = open.pop() {
        match m.ty(t) {
            Type::Struct(s) if found.insert(s) => {
                open.extend(m.structs[s].fields.iter().map(|f| f.ty));
            }
            Type::Array { elem, .. } => open.push(elem),
            _ => {}
        }
    }
    found
}

impl Emitter<'_> {
    fn node_id(&self, id: NodeId) -> Text {
        text!("NodeID({}, {})", quoted(self.names.get(id.name)), id.index)
    }
    /// What the function of a node says about itself, in front of the size of its groups.
    pub fn node_attributes(&self, node: &Node, lines: &mut List<Text>) {
        lines.push(text!("NodeLaunch(\"{}\")", node.launch.name()));
        if let Some(Grid { size, is_limit }) = node.grid {
            let word = match is_limit {
                true => "NodeMaxDispatchGrid",
                false => "NodeDispatchGrid",
            };
            let [x, y, z] = size;
            lines.push(text!("{word}({x}, {y}, {z})"));
        }
        lines.extend(node.id.map(|id| self.node_id(id)));
        if node.is_program_entry {
            lines.push("NodeIsProgramEntry".into());
        }
    }
    /// A parameter that stands for records or for a node that gets some.
    ///
    /// Compilers of HLSL take the name of the parameter for a missing name of a node, so the name of the source is always written.
    pub fn node_param(&mut self, p: &Param, ty: TypeId, name: &str) -> Option<Text> {
        let Type::Node { kind, .. } = self.m.ty(ty) else {
            return None;
        };
        let port = p.port.unwrap_or_default();
        let mut t = Text::new();
        if let Some(n) = port.max_records {
            t.push_str(&text!("[MaxRecords({n})] "));
        }
        if !kind.is_input() {
            let id = port.id.unwrap_or(NodeId {
                name: p.name,
                index: 0,
            });
            t.push_str(&text!("[{}] ", self.node_id(id)));
        }
        if let Some(n) = port.array_size {
            t.push_str(&text!("[NodeArraySize({n})] "));
        }
        if port.is_sparse {
            t.push_str("[AllowSparseNodes] ");
        }
        t.push_str(&self.declare(ty, name, Stored::default()));
        Some(t)
    }
    pub fn node_type(&mut self, of: TypeId, kind: NodeKind) -> Text {
        if self.lang != Lang::Hlsl {
            self.unsupported(format_args!("work graphs in {}", self.lang.name()));
        }
        match kind.is_empty() {
            true => kind.name().into(),
            false => text!("{}<{}>", kind.name(), self.type_name(of)),
        }
    }
    pub fn node_op(&mut self, i: InstId, args: &[Expr]) -> Expr {
        let body = self.body();
        let inst = &body.insts[i];
        if self.lang != Lang::Hlsl {
            self.lacks_operation(inst.op.name());
            return Expr::atom("0");
        }
        if inst.op == Op::MemoryBarrier {
            let bits = |k: usize| match body.args(i)[k].as_const().map(|c| self.m.consts.get(c)) {
                Some(&Const::Scalar(_, n)) => n as u32,
                _ => 0,
            };
            let memory = flags(bits(0), Some("ALL_MEMORY"), &memory::NAMES);
            let until = flags(bits(1), None, &waits::NAMES);
            return Expr::atom(text!("Barrier(({memory}), ({until}))"));
        }
        let Some((node, rest)) = args.split_first() else {
            return Expr::atom("0");
        };
        let is_group = match body.result(i).map(|v| self.m.ty(body.values[v])) {
            Some(Type::Node { kind, .. }) => kind == NodeKind::GroupOutputs,
            _ => inst.data == 1,
        };
        let method = match inst.op {
            Op::NodeElem => return node.index(&rest[0].text),
            Op::NodeRecord => {
                // This input is a single record, and its method takes no number.
                let is_single = matches!(
                    self.val_type(body, body.args(i)[0]),
                    Type::Node {
                        kind: NodeKind::DispatchInput | NodeKind::ThreadInput,
                        ..
                    }
                );
                if is_single {
                    return node.member(self.lang, "Get()");
                }
                "Get"
            }
            Op::NodeCount => "Count",
            Op::NodeIsValid => "IsValid",
            Op::NodeAllocate if is_group => "GetGroupNodeOutputRecords",
            Op::NodeAllocate => "GetThreadNodeOutputRecords",
            Op::NodeIncrement if is_group => "GroupIncrementOutputCount",
            Op::NodeIncrement => "ThreadIncrementOutputCount",
            _ => "OutputComplete",
        };
        let rest: List<Text> = rest.iter().map(|a| a.arg(self.lang)).collect();
        node.member(self.lang, &Expr::call(method, &rest).text)
    }
}
