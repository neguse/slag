//! Prints a module as LLVM 3.7 writes it, with the comments that DXC adds to its operations.

use super::debug;
use super::ir::*;
use super::table::OPS;
use core::fmt::Write;
use slag_base::{List, Map, Set, Table, Text, text};

struct Printer<'a> {
    m: &'a Module,
    out: Text,
    /// The numbers of the nodes of metadata.
    nodes: Set<Node>,
    /// The numbers of the unnamed values of the function that is printed.
    locals: Map<Value, u32>,
}

/// What has a line of its own at the end. Places in the source are nodes, too.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Node {
    Md(MdId),
    Loc {
        line: u32,
        column: u32,
        scope: Option<MdId>,
        inlined_at: Option<MdId>,
    },
}

pub fn print(m: &Module) -> Text {
    let mut p = Printer {
        m,
        out: Text::new(),
        nodes: Set::new(),
        locals: Map::new(),
    };
    p.module();
    p.out
}

macro_rules! put {
    ($p:expr, $($arg:tt)*) => { let _ = write!($p.out, $($arg)*); };
}

/// The names of attributes by their number in the bitcode.
fn attribute_name(k: u32) -> &'static str {
    const NAMES: [&str; 46] = [
        "",
        "align",
        "alwaysinline",
        "byval",
        "inlinehint",
        "inreg",
        "minsize",
        "naked",
        "nest",
        "noalias",
        "nobuiltin",
        "nocapture",
        "noduplicate",
        "noimplicitfloat",
        "noinline",
        "nonlazybind",
        "noredzone",
        "noreturn",
        "nounwind",
        "optsize",
        "readnone",
        "readonly",
        "returned",
        "returns_twice",
        "signext",
        "alignstack",
        "ssp",
        "sspreq",
        "sspstrong",
        "sret",
        "sanitize_address",
        "sanitize_thread",
        "sanitize_memory",
        "uwtable",
        "zeroext",
        "builtin",
        "cold",
        "optnone",
        "inalloca",
        "nonnull",
        "jumptable",
        "dereferenceable",
        "dereferenceable_or_null",
        "convergent",
        "safestack",
        "argmemonly",
    ];
    NAMES.get(k as usize).copied().unwrap_or("")
}

fn linkage(n: u32) -> &'static str {
    match n {
        2 => "appending ",
        3 => "internal ",
        7 => "extern_weak ",
        8 => "common ",
        9 => "private ",
        12 => "available_externally ",
        1 | 16 => "weak ",
        10 | 17 => "weak_odr ",
        4 | 18 => "linkonce ",
        11 | 19 => "linkonce_odr ",
        _ => "",
    }
}

/// Text between quotes. Bytes that are not printable become two digits.
pub fn escaped(s: &str, out: &mut Text) {
    for b in s.bytes() {
        if (0x20..0x7f).contains(&b) && b != b'\\' && b != b'"' {
            out.push(b as char);
        } else {
            let _ = write!(out, "\\{b:02X}");
        }
    }
}

fn name(prefix: &str, s: &str, out: &mut Text) {
    let plain = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.' | b'_' | b'$');
    out.push_str(prefix);
    if s.bytes().all(plain) && !s.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        out.push_str(s);
    } else {
        out.push('"');
        escaped(s, out);
        out.push('"');
    }
}

/// A number with six digits if that gives the value exactly, else its bits as a `double`.
fn float(v: f64, bits: u64, out: &mut Text) {
    if v.is_finite() {
        let mut short = text!("{v:.6e}");
        if short
            .parse::<f64>()
            .is_ok_and(|x| x.to_bits() == v.to_bits())
        {
            // The exponent has a sign and at least two digits.
            if let Some(e) = short.as_str().find('e') {
                let exponent: i32 = short[e + 1..].parse().unwrap_or(0);
                short.truncate(e);
                let sign = if exponent < 0 { '-' } else { '+' };
                let _ = write!(out, "{short}e{sign}{:02}", exponent.unsigned_abs());
                return;
            }
        }
    }
    let _ = write!(out, "0x{bits:016X}");
}

/// The bits of a `float` as those of a `double` with the same value. The payload of a NaN moves along.
fn widen(bits: u32) -> u64 {
    let sign = u64::from(bits >> 31) << 63;
    let rest = bits & 0x7fff_ffff;
    if rest > 0x7f80_0000 {
        // Widening makes a signaling NaN quiet, as every conversion does.
        return sign | 0x7ff8_0000_0000_0000 | u64::from(rest & 0x7f_ffff) << 29;
    }
    f64::from(f32::from_bits(bits)).to_bits()
}

impl Printer<'_> {
    fn module(&mut self) {
        let m = self.m;
        if !m.layout.is_empty() {
            put!(self, "target datalayout = \"{}\"\n", m.layout);
        }
        if !m.triple.is_empty() {
            put!(self, "target triple = \"{}\"\n", m.triple);
        }
        self.number_nodes();
        let mut first = true;
        for t in m.types.iter() {
            let (n, fields) = match t {
                Ty::Struct {
                    name,
                    fields,
                    packed,
                } if !name.is_empty() => (name, Some((fields, *packed))),
                Ty::Opaque(name) => (name, None),
                _ => continue,
            };
            if core::mem::take(&mut first) {
                self.out.push('\n');
            }
            name("%", n, &mut self.out);
            self.out.push_str(" = type ");
            match fields {
                Some((fields, packed)) => self.fields(fields, packed),
                None => self.out.push_str("opaque"),
            }
            self.out.push('\n');
        }
        if !m.vars.is_empty() {
            self.out.push('\n');
        }
        for (id, g) in m.vars.iter() {
            self.value(Value::Var(id));
            self.out.push_str(" = ");
            let external = g.init.is_none() && g.linkage == EXTERNAL;
            self.out.push_str(if external {
                "external "
            } else {
                linkage(g.linkage)
            });
            if g.unnamed_addr {
                self.out.push_str("unnamed_addr ");
            }
            if g.space != 0 {
                put!(self, "addrspace({}) ", g.space);
            }
            self.out
                .push_str(if g.constant { "constant " } else { "global " });
            self.ty(g.ty);
            if let Some(v) = g.init {
                self.out.push(' ');
                self.value(v);
            }
            self.align(g.align);
            self.out.push('\n');
        }
        for (id, _) in m.funcs.iter() {
            self.function(id);
        }
        // Only sets of functions get a line. Those of parameters are written where they are.
        let mut first = true;
        for (i, set) in m.attributes.iter().enumerate() {
            if let Some((_, list)) = set.iter().find(|s| s.0 == u32::MAX) {
                if core::mem::take(&mut first) {
                    self.out.push('\n');
                }
                put!(self, "attributes #{i} = {{");
                self.attributes(list, true);
                self.out.push_str(" }\n");
            }
        }
        self.metadata();
    }

    fn attributes(&mut self, list: &[Attribute], texts: bool) {
        for a in list {
            match a {
                Attribute::Kind(k) => {
                    put!(self, " {}", attribute_name(*k));
                }
                Attribute::Number(1, n) => {
                    put!(self, " align {n}");
                }
                Attribute::Number(k, n) => {
                    put!(self, " {}({n})", attribute_name(*k));
                }
                Attribute::Text(..) if !texts => {}
                Attribute::Text(k, v) => {
                    self.out.push_str(" \"");
                    escaped(k, &mut self.out);
                    self.out.push('"');
                    if !v.is_empty() {
                        self.out.push_str("=\"");
                        escaped(v, &mut self.out);
                        self.out.push('"');
                    }
                }
            }
        }
    }

    fn fields(&mut self, fields: &[TyId], packed: bool) {
        self.out.push_str(if packed { "<{" } else { "{" });
        for (i, &t) in fields.iter().enumerate() {
            self.out.push_str(if i > 0 { ", " } else { " " });
            self.ty(t);
        }
        self.out.push_str(if fields.is_empty() { "" } else { " " });
        self.out.push_str(if packed { "}>" } else { "}" });
    }

    fn ty(&mut self, t: TyId) {
        // Types only nest as deep as the reader or the emitter built them, one level per call.
        match self.m.ty(t) {
            Ty::Void => self.out.push_str("void"),
            Ty::Half => self.out.push_str("half"),
            Ty::Float => self.out.push_str("float"),
            Ty::Double => self.out.push_str("double"),
            Ty::Label => self.out.push_str("label"),
            Ty::Metadata => self.out.push_str("metadata"),
            Ty::Int(n) => {
                put!(self, "i{n}");
            }
            Ty::Ptr(to, space) => {
                self.ty(*to);
                if *space != 0 {
                    put!(self, " addrspace({space})");
                }
                self.out.push('*');
            }
            Ty::Array(n, t) => {
                put!(self, "[{n} x ");
                self.ty(*t);
                self.out.push(']');
            }
            Ty::Vector(n, t) => {
                put!(self, "<{n} x ");
                self.ty(*t);
                self.out.push('>');
            }
            Ty::Struct {
                name: n,
                fields,
                packed,
            } => {
                if n.is_empty() {
                    self.fields(fields, *packed);
                } else {
                    name("%", n, &mut self.out);
                }
            }
            Ty::Opaque(n) => name("%", n, &mut self.out),
            Ty::Func {
                ret,
                params,
                varargs,
            } => {
                self.ty(*ret);
                self.out.push_str(" (");
                self.types(params);
                if *varargs {
                    self.out
                        .push_str(if params.is_empty() { "..." } else { ", ..." });
                }
                self.out.push(')');
            }
        }
    }

    fn types(&mut self, list: &[TyId]) {
        for (i, &t) in list.iter().enumerate() {
            if i > 0 {
                self.out.push_str(", ");
            }
            self.ty(t);
        }
    }

    fn align(&mut self, align: u8) {
        if align > 0 {
            put!(self, ", align {}", 1u64 << (align - 1).min(63));
        }
    }

    fn value(&mut self, v: Value) {
        match v {
            Value::Const(c) => self.constant(c),
            Value::Var(g) => name("@", &self.m.vars[g].name, &mut self.out),
            Value::Func(f) => name("@", &self.m.funcs[f].name, &mut self.out),
            Value::Arg(_) | Value::Inst(_) | Value::Block(_) => match self.locals.get(&v) {
                Some(n) => {
                    put!(self, "%{n}");
                }
                None => self.out.push_str("<badref>"),
            },
            Value::Md(id) => self.node(Some(id)),
            Value::Local(_) => self.out.push_str("<badref>"),
        }
    }

    fn typed(&mut self, f: &Function, v: Value) {
        match v {
            Value::Block(_) => self.out.push_str("label "),
            Value::Md(_) => self.out.push_str("metadata "),
            Value::Local(i) => {
                self.out.push_str("metadata ");
                let (t, v) = f.local[i as usize];
                self.ty(t);
                self.out.push(' ');
                self.local(f, v);
                return;
            }
            _ => {
                if let Some(t) = self.m.type_in(f, v) {
                    self.ty(t);
                    self.out.push(' ');
                }
            }
        }
        self.local(f, v);
    }

    /// A value of the function, which can have a name.
    fn local(&mut self, f: &Function, v: Value) {
        match f.names.get(&v) {
            Some(n) => name("%", n, &mut self.out),
            None => self.value(v),
        }
    }

    fn constant(&mut self, c: ConstId) {
        let m = self.m;
        match m.constant(c) {
            Const::Null(t) => match m.ty(*t) {
                Ty::Int(1) => self.out.push_str("false"),
                Ty::Int(_) => self.out.push('0'),
                Ty::Half => self.out.push_str("0xH0000"),
                Ty::Float | Ty::Double => self.out.push_str("0.000000e+00"),
                Ty::Ptr(..) => self.out.push_str("null"),
                _ => self.out.push_str("zeroinitializer"),
            },
            Const::Undef(_) => self.out.push_str("undef"),
            Const::Int(t, n) => match m.ty(*t) {
                Ty::Int(1) => self.out.push_str("true"),
                Ty::Int(w) => {
                    let shift = 64 - (*w).clamp(1, 64);
                    put!(self, "{}", ((*n << shift) as i64) >> shift);
                }
                _ => {}
            },
            Const::Float(t, bits) => match m.ty(*t) {
                Ty::Half => {
                    put!(self, "0xH{bits:04X}");
                }
                Ty::Float => {
                    let wide = widen(*bits as u32);
                    float(f64::from_bits(wide), wide, &mut self.out);
                }
                _ => float(f64::from_bits(*bits), *bits, &mut self.out),
            },
            Const::Aggregate(t, items) => {
                let (open, close) = match m.ty(*t) {
                    Ty::Array(..) => ("[", "]"),
                    Ty::Vector(..) => ("<", ">"),
                    Ty::Struct { packed: true, .. } => ("<{ ", " }>"),
                    _ => ("{ ", " }"),
                };
                self.out.push_str(open);
                self.constants(items);
                self.out.push_str(close);
            }
            Const::Cast(t, op, v) => {
                put!(self, "{} (", op.name());
                self.constants(&[*v]);
                self.out.push_str(" to ");
                self.ty(*t);
                self.out.push(')');
            }
            Const::Gep {
                source,
                inbounds,
                args,
                ..
            } => {
                self.out.push_str("getelementptr ");
                self.out
                    .push_str(if *inbounds { "inbounds (" } else { "(" });
                self.ty(*source);
                self.out.push_str(", ");
                self.constants(args);
                self.out.push(')');
            }
        }
    }

    fn constants(&mut self, items: &[Value]) {
        for (i, &v) in items.iter().enumerate() {
            if i > 0 {
                self.out.push_str(", ");
            }
            let t = match v {
                Value::Const(c) => Some(self.m.const_type(c)),
                Value::Var(g) => Some(self.m.vars[g].ptr),
                Value::Func(f) => Some(self.m.funcs[f].ptr),
                _ => None,
            };
            if let Some(t) = t {
                self.ty(t);
                self.out.push(' ');
            }
            self.value(v);
        }
    }

    fn function(&mut self, id: FnId) {
        let f = &self.m.funcs[id];
        let Ty::Func { ret, params, .. } = self.m.ty(f.ty) else {
            return;
        };
        self.out.push('\n');
        let set = f
            .attributes
            .checked_sub(1)
            .and_then(|i| self.m.attributes.get(i as usize));
        let part = |index: u32| {
            set.and_then(|s| s.iter().find(|p| p.0 == index))
                .map(|p| &p.1)
        };
        if let Some(list) = part(u32::MAX)
            && list.iter().any(|a| !matches!(a, Attribute::Text(..)))
        {
            self.out.push_str("; Function Attrs:");
            self.attributes(list, false);
            self.out.push('\n');
        }
        self.locals.clear();
        let mut next = 0;
        let mut number = |v: Value, locals: &mut Map<Value, u32>| {
            if !f.names.contains_key(&v) {
                locals.insert(v, next);
                next += 1;
            }
        };
        for i in 0..params.len() {
            number(Value::Arg(i as u32), &mut self.locals);
        }
        for (b, insts) in f.blocks.iter() {
            number(Value::Block(b), &mut self.locals);
            for &i in insts {
                if *self.m.ty(f.insts[i].ty) != Ty::Void {
                    number(Value::Inst(i), &mut self.locals);
                }
            }
        }
        let declared = f.blocks.is_empty();
        self.out
            .push_str(if declared { "declare " } else { "define " });
        self.out.push_str(linkage(f.linkage));
        if f.calling == 8 {
            self.out.push_str("fastcc ");
        }
        self.ty(*ret);
        self.out.push(' ');
        self.value(Value::Func(id));
        self.out.push('(');
        for (i, &p) in params.iter().enumerate() {
            if i > 0 {
                self.out.push_str(", ");
            }
            self.ty(p);
            if let Some(list) = part(i as u32 + 1) {
                self.attributes(list, true);
            }
            if !declared {
                self.out.push(' ');
                self.local(f, Value::Arg(i as u32));
            }
        }
        self.out.push(')');
        if f.unnamed_addr {
            self.out.push_str(" unnamed_addr");
        }
        if part(u32::MAX).is_some() {
            put!(self, " #{}", f.attributes - 1);
        }
        for &(kind, node) in &f.own {
            self.attachment(" ", kind, Node::Md(node));
        }
        if declared {
            self.out.push('\n');
            return;
        }
        self.out.push_str(" {\n");
        let mut before: Table<BlockId, List<BlockId>> =
            f.blocks.iter().map(|_| List::new()).collect();
        for (b, _) in f.blocks.iter() {
            for to in f.successors(b) {
                before[to].push(b);
            }
        }
        for (b, insts) in f.blocks.iter() {
            self.label(f, b, &before[b]);
            for &i in insts {
                self.inst(f, i);
            }
        }
        self.out.push_str("}\n");
    }

    fn label(&mut self, f: &Function, b: BlockId, before: &[BlockId]) {
        let start = self.out.len() + 1;
        let v = Value::Block(b);
        match (f.names.get(&v), self.locals.get(&v)) {
            (Some(n), _) => {
                self.out.push('\n');
                name("", n, &mut self.out);
                self.out.push(':');
            }
            (None, Some(_)) if before.is_empty() && b.0 == 0 => return,
            (None, Some(n)) => {
                put!(self, "\n; <label>:{n}");
            }
            (None, None) => {}
        }
        if b.0 != 0 {
            let column = self.out.len() - start;
            for _ in column..50 {
                self.out.push(' ');
            }
            self.out.push_str(if before.is_empty() {
                "; No predecessors!"
            } else {
                "; preds = "
            });
            // LLVM keeps the newest use first.
            for (i, &p) in before.iter().rev().enumerate() {
                if i > 0 {
                    self.out.push_str(", ");
                }
                self.local(f, Value::Block(p));
            }
        }
        self.out.push('\n');
    }

    fn attachment(&mut self, before: &str, kind: u32, node: Node) {
        let kind = self.m.kinds.get(kind as usize).map_or("", |k| k.as_str());
        put!(
            self,
            "{before}!{kind} !{}",
            self.nodes.index_of(&node).unwrap_or(0)
        );
    }

    fn list(&mut self, f: &Function, args: &[Value]) {
        for (i, &a) in args.iter().enumerate() {
            if i > 0 {
                self.out.push_str(", ");
            }
            self.typed(f, a);
        }
    }

    fn inst(&mut self, f: &Function, id: InstId) {
        let i = &f.insts[id];
        let args = f.args_of(i);
        self.out.push_str("  ");
        if *self.m.ty(i.ty) != Ty::Void {
            self.local(f, Value::Inst(id));
            self.out.push_str(" = ");
        }
        let is_float = |v: Value| {
            let t = self.m.type_in(f, v).map(|t| self.m.ty(t));
            let t = match t {
                Some(Ty::Vector(_, e)) => Some(self.m.ty(*e)),
                t => t,
            };
            matches!(t, Some(Ty::Half | Ty::Float | Ty::Double))
        };
        let fast = |flags: u8| -> Text {
            if flags & 1 != 0 {
                return "fast ".into();
            }
            let names = [(2, "nnan "), (4, "ninf "), (8, "nsz "), (16, "arcp ")];
            let mut out = Text::new();
            names
                .iter()
                .filter(|n| flags & n.0 != 0)
                .for_each(|n| out.push_str(n.1));
            out
        };
        match i.op {
            Op::Binary(op) => {
                if is_float(args[0]) {
                    let op = match op {
                        Binary::Add => "fadd",
                        Binary::Sub => "fsub",
                        Binary::Mul => "fmul",
                        Binary::Div => "fdiv",
                        _ => "frem",
                    };
                    put!(self, "{op} {}", fast(i.flags));
                } else {
                    put!(self, "{} ", op.name());
                    if matches!(op, Binary::Add | Binary::Sub | Binary::Mul | Binary::Shl) {
                        self.out
                            .push_str(if i.flags & flag::NUW != 0 { "nuw " } else { "" });
                        self.out
                            .push_str(if i.flags & flag::NSW != 0 { "nsw " } else { "" });
                    } else if i.flags & flag::EXACT != 0 {
                        self.out.push_str("exact ");
                    }
                }
                self.typed(f, args[0]);
                self.out.push_str(", ");
                self.local(f, args[1]);
            }
            Op::Cast(op) => {
                put!(self, "{} ", op.name());
                self.typed(f, args[0]);
                self.out.push_str(" to ");
                self.ty(i.ty);
            }
            Op::Cmp(p) => {
                if is_float(args[0]) {
                    put!(self, "fcmp {}{} ", fast(i.flags), p.name());
                } else {
                    put!(self, "icmp {} ", p.name());
                }
                self.typed(f, args[0]);
                self.out.push_str(", ");
                self.local(f, args[1]);
            }
            Op::Select => {
                self.out.push_str("select ");
                self.list(f, args);
            }
            Op::Phi => {
                self.out.push_str("phi ");
                self.ty(i.ty);
                for (n, pair) in args.as_chunks::<2>().0.iter().enumerate() {
                    self.out.push_str(if n > 0 { ", [ " } else { " [ " });
                    self.local(f, pair[0]);
                    self.out.push_str(", ");
                    self.local(f, pair[1]);
                    self.out.push_str(" ]");
                }
            }
            Op::Alloca => {
                self.out.push_str("alloca ");
                if let Some(t) = i.inner {
                    self.ty(t);
                }
                if self.m.as_int(args[0]) != Some(1) {
                    self.out.push_str(", ");
                    self.typed(f, args[0]);
                }
                self.align(i.align);
            }
            Op::Load => {
                self.out.push_str("load ");
                self.out.push_str(if i.flags & flag::VOLATILE != 0 {
                    "volatile "
                } else {
                    ""
                });
                self.ty(i.ty);
                self.out.push_str(", ");
                self.typed(f, args[0]);
                self.align(i.align);
            }
            Op::Store => {
                self.out.push_str("store ");
                self.out.push_str(if i.flags & flag::VOLATILE != 0 {
                    "volatile "
                } else {
                    ""
                });
                self.typed(f, args[1]);
                self.out.push_str(", ");
                self.typed(f, args[0]);
                self.align(i.align);
            }
            Op::Gep => {
                self.out.push_str("getelementptr ");
                self.out.push_str(if i.flags & flag::INBOUNDS != 0 {
                    "inbounds "
                } else {
                    ""
                });
                if let Some(t) = i.inner {
                    self.ty(t);
                    self.out.push_str(", ");
                }
                self.list(f, args);
            }
            Op::ExtractValue(n) => {
                self.out.push_str("extractvalue ");
                self.typed(f, args[0]);
                put!(self, ", {n}");
            }
            Op::ExtractElement => {
                self.out.push_str("extractelement ");
                self.list(f, args);
            }
            Op::InsertElement => {
                self.out.push_str("insertelement ");
                self.list(f, args);
            }
            Op::ShuffleVector => {
                self.out.push_str("shufflevector ");
                self.list(f, args);
            }
            Op::Call(callee) => {
                self.out.push_str(if i.flags & flag::TAIL != 0 {
                    "tail call "
                } else {
                    "call "
                });
                if self.m.funcs[callee].calling == 8 {
                    self.out.push_str("fastcc ");
                }
                self.ty(i.ty);
                self.out.push(' ');
                self.value(Value::Func(callee));
                self.out.push('(');
                self.list(f, args);
                self.out.push(')');
            }
            Op::Rmw(op) => {
                put!(self, "atomicrmw {} ", op.name());
                self.list(f, args);
                self.out.push_str(" seq_cst");
            }
            Op::CmpXchg => {
                self.out.push_str("cmpxchg ");
                self.list(f, args);
                self.out.push_str(" seq_cst seq_cst");
            }
            Op::Br => {
                self.out.push_str("br ");
                if let [yes, no, cond] = *args {
                    self.list(f, &[cond, yes, no]);
                } else {
                    self.list(f, args);
                }
            }
            Op::Switch => {
                self.out.push_str("switch ");
                self.list(f, &args[..2]);
                self.out.push_str(" [\n");
                for pair in args[2..].as_chunks::<2>().0 {
                    self.out.push_str("    ");
                    self.list(f, pair);
                    self.out.push('\n');
                }
                self.out.push_str("  ]");
            }
            Op::Ret if args.is_empty() => self.out.push_str("ret void"),
            Op::Ret => {
                self.out.push_str("ret ");
                self.typed(f, args[0]);
            }
            Op::Unreachable => self.out.push_str("unreachable"),
        }
        if let Some(Loc {
            line,
            column,
            scope,
            inlined_at,
        }) = i.loc
        {
            self.attachment(
                ", ",
                0,
                Node::Loc {
                    line,
                    column,
                    scope,
                    inlined_at,
                },
            );
        }
        for &(_, kind, node) in f.attached.iter().filter(|a| a.0 == id) {
            self.attachment(", ", kind, Node::Md(node));
        }
        if let Some(Loc { line, column, .. }) = i.loc {
            put!(self, " ; line:{line} col:{column}");
        }
        if let Op::Call(callee) = i.op
            && self.m.funcs[callee].name.starts_with("dx.op.")
            && let Some(row) = args
                .first()
                .and_then(|&n| OPS.get(self.m.as_int(n)? as usize))
            && !row.name.is_empty()
        {
            put!(self, "  ; {}({})", row.name, row.params);
        }
        self.out.push('\n');
    }

    /// Gives the nodes their numbers: first what the named lists reach, then what the functions use.
    fn number_nodes(&mut self) {
        let m = self.m;
        for &n in m.named.iter().flat_map(|(_, l)| l) {
            self.number(Node::Md(n));
        }
        for (_, f) in m.funcs.iter() {
            for &(_, n) in &f.own {
                self.number(Node::Md(n));
            }
            for &i in f.blocks.iter().flat_map(|(_, b)| b) {
                for a in f.args(i) {
                    if let Value::Md(n) = *a {
                        self.number(Node::Md(n));
                    }
                }
                if let Some(Loc {
                    line,
                    column,
                    scope,
                    inlined_at,
                }) = f.insts[i].loc
                {
                    self.number(Node::Loc {
                        line,
                        column,
                        scope,
                        inlined_at,
                    });
                }
                for a in f.attached.iter().filter(|a| a.0 == i) {
                    self.number(Node::Md(a.2));
                }
            }
        }
    }

    fn number(&mut self, n: Node) {
        // Nodes can be nested as deep as the debug information of the source, so this keeps its own stack.
        let mut stack = slag_base::list![n];
        while let Some(n) = stack.pop() {
            let below: List<MdId> = match n {
                Node::Md(id) => match self.m.metadata.get(id) {
                    Some(Md::Node { items, .. }) => items.iter().copied().flatten().collect(),
                    Some(Md::Debug { code, fields }) => debug::nodes(*code, fields),
                    _ => continue,
                },
                Node::Loc {
                    scope, inlined_at, ..
                } => scope.into_iter().chain(inlined_at).collect(),
            };
            if self.nodes.insert(n) {
                stack.extend(below.iter().rev().map(|&n| Node::Md(n)));
            }
        }
    }

    /// A reference to metadata: the text or value itself, or the number of a node.
    fn node(&mut self, id: Option<MdId>) {
        let Some(id) = id else {
            self.out.push_str("null");
            return;
        };
        match self.m.metadata.get(id) {
            Some(Md::Text(s)) => {
                self.out.push_str("!\"");
                escaped(s, &mut self.out);
                self.out.push('"');
            }
            Some(Md::Value(t, v)) => {
                self.ty(*t);
                self.out.push(' ');
                self.value(*v);
            }
            Some(_) => {
                put!(self, "!{}", self.nodes.index_of(&Node::Md(id)).unwrap_or(0));
            }
            None => self.out.push_str("<badref>"),
        }
    }

    fn metadata(&mut self) {
        if !self.m.named.is_empty() {
            self.out.push('\n');
        }
        for (n, nodes) in &self.m.named {
            put!(self, "!{n} = !{{");
            for (i, &n) in nodes.iter().enumerate() {
                if i > 0 {
                    self.out.push_str(", ");
                }
                self.node(Some(n));
            }
            self.out.push_str("}\n");
        }
        if !self.nodes.is_empty() {
            self.out.push('\n');
        }
        for i in 0..self.nodes.len() {
            put!(self, "!{i} = ");
            match *self.nodes.at(i) {
                Node::Md(id) => match &self.m.metadata[id] {
                    Md::Node { distinct, items } => {
                        self.out
                            .push_str(if *distinct { "distinct !{" } else { "!{" });
                        for (i, &n) in items.iter().enumerate() {
                            if i > 0 {
                                self.out.push_str(", ");
                            }
                            self.node(n);
                        }
                        self.out.push('}');
                    }
                    Md::Debug { code, fields } => self.debug(*code, fields),
                    _ => {}
                },
                Node::Loc {
                    line,
                    column,
                    scope,
                    inlined_at,
                } => {
                    let node = |n: Option<MdId>| n.map_or(0, |n| u64::from(n.0) + 1);
                    let scope = scope.map_or(u64::from(u32::MAX), |s| s.0.into());
                    let fields = [0, line.into(), column.into(), scope, node(inlined_at)];
                    self.debug(debug::LOCATION, &fields);
                }
            }
            self.out.push('\n');
        }
    }

    fn debug(&mut self, code: u32, fields: &[u64]) {
        if fields.first().is_some_and(|&d| d != 0) {
            self.out.push_str("distinct ");
        }
        let mut first = true;
        for part in debug::parts(code, fields) {
            match part {
                debug::Part::Start(name) => {
                    put!(self, "!{name}(");
                    continue;
                }
                debug::Part::Name(name) => {
                    self.out.push_str(if core::mem::take(&mut first) {
                        ""
                    } else {
                        ", "
                    });
                    if !name.is_empty() {
                        put!(self, "{name}: ");
                    }
                }
                debug::Part::Word(s) => self.out.push_str(&s),
                debug::Part::Node(id) => self.node(Some(id)),
                debug::Part::Text(id) => {
                    if let Some(Md::Text(s)) = self.m.metadata.get(id) {
                        self.out.push('"');
                        escaped(s, &mut self.out);
                        self.out.push('"');
                    }
                }
            }
        }
        self.out.push(')');
    }
}
