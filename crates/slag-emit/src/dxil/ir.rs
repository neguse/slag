//! The part of LLVM 3.7's IR that DXIL uses.
//!
//! The writer, the reader and the printer share it, so what the printer shows is what the bitcode holds.

use slag_base::{List, Map, Set, Table, Text, id, list};

id!(TyId, ConstId, VarId, FnId, BlockId, InstId, MdId);

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Ty {
    Void,
    Half,
    Float,
    Double,
    Label,
    Metadata,
    Int(u32),
    /// To what, and in which address space.
    Ptr(TyId, u32),
    Array(u64, TyId),
    Vector(u32, TyId),
    /// The name is empty for a type without one.
    Struct {
        name: Text,
        fields: List<TyId>,
        packed: bool,
    },
    /// A named type without a body.
    Opaque(Text),
    Func {
        ret: TyId,
        params: List<TyId>,
        varargs: bool,
    },
}

/// The address space of `groupshared` memory.
pub const SHARED: u32 = 3;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Value {
    Const(ConstId),
    Var(VarId),
    Func(FnId),
    /// A parameter of the function that uses it.
    Arg(u32),
    Inst(InstId),
    Block(BlockId),
    /// Metadata as an argument of a call.
    Md(MdId),
    /// An entry of `Function::local` as an argument of a call.
    Local(u32),
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Const {
    Null(TyId),
    Undef(TyId),
    /// An integer in the low bits. The bits above its width are zero.
    Int(TyId, u64),
    /// The bits of a `half`, `float` or `double`.
    Float(TyId, u64),
    Aggregate(TyId, List<Value>),
    Cast(TyId, Cast, Value),
    /// `getelementptr`: the type of the constant, the type that it steps through, and the operands.
    Gep {
        ty: TyId,
        source: TyId,
        inbounds: bool,
        args: List<Value>,
    },
}

macro_rules! codes {
    ($(#[$m:meta])* $name:ident { $($id:ident = $code:literal $text:literal,)* }) => {
        $(#[$m])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum $name { $($id = $code),* }
        impl $name {
            pub fn from_code(code: u64) -> Option<$name> {
                match code { $($code => Some($name::$id),)* _ => None }
            }
            pub fn name(self) -> &'static str {
                match self { $($name::$id => $text),* }
            }
        }
    };
}

codes! {
    /// With the numbers of the bitcode. Division and remainder have one number for signed integers and floats.
    Binary {
        Add = 0 "add",
        Sub = 1 "sub",
        Mul = 2 "mul",
        UDiv = 3 "udiv",
        Div = 4 "sdiv",
        URem = 5 "urem",
        Rem = 6 "srem",
        Shl = 7 "shl",
        LShr = 8 "lshr",
        AShr = 9 "ashr",
        And = 10 "and",
        Or = 11 "or",
        Xor = 12 "xor",
    }
}
codes! {
    Cast {
        Trunc = 0 "trunc",
        ZExt = 1 "zext",
        SExt = 2 "sext",
        FpToUi = 3 "fptoui",
        FpToSi = 4 "fptosi",
        UiToFp = 5 "uitofp",
        SiToFp = 6 "sitofp",
        FpTrunc = 7 "fptrunc",
        FpExt = 8 "fpext",
        PtrToInt = 9 "ptrtoint",
        IntToPtr = 10 "inttoptr",
        Bitcast = 11 "bitcast",
        AddrSpaceCast = 12 "addrspacecast",
    }
}
codes! {
    Pred {
        False = 0 "false",
        Oeq = 1 "oeq",
        Ogt = 2 "ogt",
        Oge = 3 "oge",
        Olt = 4 "olt",
        Ole = 5 "ole",
        One = 6 "one",
        Ord = 7 "ord",
        Uno = 8 "uno",
        Ueq = 9 "ueq",
        FUgt = 10 "ugt",
        FUge = 11 "uge",
        FUlt = 12 "ult",
        FUle = 13 "ule",
        Une = 14 "une",
        True = 15 "true",
        Eq = 32 "eq",
        Ne = 33 "ne",
        Ugt = 34 "ugt",
        Uge = 35 "uge",
        Ult = 36 "ult",
        Ule = 37 "ule",
        Sgt = 38 "sgt",
        Sge = 39 "sge",
        Slt = 40 "slt",
        Sle = 41 "sle",
    }
}
codes! {
    /// The operation of `atomicrmw`.
    Rmw {
        Xchg = 0 "xchg",
        Add = 1 "add",
        Sub = 2 "sub",
        And = 3 "and",
        Nand = 4 "nand",
        Or = 5 "or",
        Xor = 6 "xor",
        Max = 7 "max",
        Min = 8 "min",
        UMax = 9 "umax",
        UMin = 10 "umin",
    }
}

/// What an instruction does. Its operands are in `Inst::args`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Op {
    Binary(Binary),
    Cast(Cast),
    Cmp(Pred),
    /// Condition, value if true, value if false.
    Select,
    /// Pairs of a value and the block that it comes from.
    Phi,
    /// One constant: the number of elements.
    Alloca,
    Load,
    /// Pointer, value.
    Store,
    /// Pointer and indices.
    Gep,
    /// The field to take.
    ExtractValue(u32),
    /// Vector, index.
    ExtractElement,
    /// Vector, element, index.
    InsertElement,
    /// Two vectors and a constant vector of indices.
    ShuffleVector,
    /// The arguments. The callee is always a function of the module.
    Call(FnId),
    /// Pointer, value.
    Rmw(Rmw),
    /// Pointer, value to compare with, new value. The result has the old value and whether it was equal.
    CmpXchg,
    /// One block, or the block if true, the block if false and the condition.
    Br,
    /// Condition, default block, and pairs of a constant and a block.
    Switch,
    /// Nothing or a value.
    Ret,
    Unreachable,
}

/// Bits of `Inst::flags`, as the bitcode has them.
pub mod flag {
    /// `nuw` of integers.
    pub const NUW: u8 = 1;
    /// `nsw` of integers.
    pub const NSW: u8 = 2;
    /// `exact` of divisions and shifts.
    pub const EXACT: u8 = 1;
    /// All flags of `fast` arithmetic. The first says that any algebra is fine and stands for the others.
    pub const FAST: u8 = 0x1f;
    /// `volatile` of memory accesses.
    pub const VOLATILE: u8 = 1;
    /// `inbounds` of `getelementptr`.
    pub const INBOUNDS: u8 = 1;
    /// `tail` of calls.
    pub const TAIL: u8 = 1;
}

#[derive(Clone, Debug)]
pub struct Inst {
    pub op: Op,
    /// The type of the result: `void` if there is none.
    pub ty: TyId,
    /// Where the operands start in `Function::args`, and how many there are.
    pub args: (u32, u32),
    pub flags: u8,
    /// The base-2 logarithm of the alignment plus one, or zero.
    pub align: u8,
    /// The type that `alloca` reserves or `getelementptr` steps through.
    pub inner: Option<TyId>,
    /// Where the instruction comes from.
    pub loc: Option<Loc>,
}

/// A place in the source, with nodes of debug information.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Loc {
    pub line: u32,
    pub column: u32,
    pub scope: Option<MdId>,
    pub inlined_at: Option<MdId>,
}

/// One attribute of a function or parameter.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Attribute {
    /// The number that the bitcode has for it.
    Kind(u32),
    /// The same with a value, such as an alignment.
    Number(u32, u64),
    /// Two texts, of which the second may be empty.
    Text(Text, Text),
}

/// The numbers of the attributes that DXIL uses.
pub mod attribute {
    pub const ARG_MEM_ONLY: u32 = 45;
    pub const DEREFERENCEABLE: u32 = 41;
    pub const NO_ALIAS: u32 = 9;
    pub const NO_CAPTURE: u32 = 11;
    pub const NO_DUPLICATE: u32 = 12;
    pub const NO_RETURN: u32 = 17;
    pub const NO_UNWIND: u32 = 18;
    pub const READ_NONE: u32 = 20;
    pub const READ_ONLY: u32 = 21;
    pub const S_EXT: u32 = 24;
    pub const STRUCT_RET: u32 = 29;
    pub const Z_EXT: u32 = 34;
}

/// The attributes of a function (index `0xffff_ffff`), its result (0) and its parameters (from 1).
pub type Attributes = List<(u32, List<Attribute>)>;

#[derive(Clone, Debug)]
pub struct Function {
    pub name: Text,
    /// A `Ty::Func`.
    pub ty: TyId,
    /// The type of the function's address.
    pub ptr: TyId,
    /// Zero for none, else one more than the index in `Module::attributes`.
    pub attributes: u32,
    pub linkage: u32,
    pub calling: u32,
    pub unnamed_addr: bool,
    /// Without blocks the function is only declared.
    pub blocks: Table<BlockId, List<InstId>>,
    pub insts: Table<InstId, Inst>,
    pub args: List<Value>,
    /// Names of parameters, instructions and blocks.
    pub names: Map<Value, Text>,
    /// Metadata of instructions: the instruction, the kind and the node.
    pub attached: List<(InstId, u32, MdId)>,
    /// Metadata of the function itself.
    pub own: List<(u32, MdId)>,
    /// Values of the function that debug information speaks of, with their types.
    pub local: List<(TyId, Value)>,
}

impl Function {
    pub fn new(name: Text, ty: TyId, ptr: TyId) -> Function {
        Function {
            name,
            ty,
            ptr,
            attributes: 0,
            linkage: EXTERNAL,
            calling: 0,
            unnamed_addr: false,
            blocks: Table::new(),
            insts: Table::new(),
            args: List::new(),
            names: Map::new(),
            attached: List::new(),
            own: List::new(),
            local: List::new(),
        }
    }
    pub fn args(&self, i: InstId) -> &[Value] {
        self.args_of(&self.insts[i])
    }
    pub fn args_of(&self, i: &Inst) -> &[Value] {
        &self.args[i.args.0 as usize..(i.args.0 + i.args.1) as usize]
    }
    /// The blocks that may run after `b`.
    pub fn successors(&self, b: BlockId) -> List<BlockId> {
        let Some(&last) = self.blocks[b].last() else {
            return List::new();
        };
        if !matches!(self.insts[last].op, Op::Br | Op::Switch) {
            return List::new();
        }
        let mut out = List::new();
        for a in self.args(last) {
            if let Value::Block(b) = *a
                && !out.contains(&b)
            {
                out.push(b);
            }
        }
        out
    }
}

/// Linkage as the bitcode has it.
pub const EXTERNAL: u32 = 0;
pub const INTERNAL: u32 = 3;

/// A global variable.
#[derive(Clone, Debug)]
pub struct Var {
    pub name: Text,
    /// The type of the contents.
    pub ty: TyId,
    /// The type of the variable's address.
    pub ptr: TyId,
    pub space: u32,
    pub constant: bool,
    pub init: Option<Value>,
    pub linkage: u32,
    pub align: u8,
    pub unnamed_addr: bool,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Md {
    Text(Text),
    Value(TyId, Value),
    Node {
        distinct: bool,
        items: List<Option<MdId>>,
    },
    /// A record of debug information as the bitcode has it. `debug.rs` knows the meaning of the fields.
    Debug {
        code: u32,
        fields: List<u64>,
    },
}

#[derive(Clone, Debug)]
pub struct Module {
    pub types: Set<Ty>,
    pub consts: Set<Const>,
    pub triple: Text,
    pub layout: Text,
    pub vars: Table<VarId, Var>,
    pub funcs: Table<FnId, Function>,
    pub attributes: List<Attributes>,
    pub metadata: Table<MdId, Md>,
    /// Equal nodes are stored once. Distinct nodes are not in here.
    found: Map<Md, MdId>,
    pub named: List<(Text, List<MdId>)>,
    /// The names of the kinds of attached metadata, by number.
    pub kinds: List<Text>,
}

impl Module {
    pub fn new() -> Module {
        Module {
            types: Set::new(),
            consts: Set::new(),
            triple: Text::new(),
            layout: Text::new(),
            vars: Table::new(),
            funcs: Table::new(),
            attributes: List::new(),
            metadata: Table::new(),
            found: Map::new(),
            named: List::new(),
            kinds: List::new(),
        }
    }
    pub fn add_type(&mut self, t: Ty) -> TyId {
        TyId(self.types.intern(t) as u32)
    }
    pub fn ty(&self, t: TyId) -> &Ty {
        self.types.at(t.0 as usize)
    }
    pub fn int(&mut self, bits: u32) -> TyId {
        self.add_type(Ty::Int(bits))
    }
    pub fn ptr(&mut self, to: TyId, space: u32) -> TyId {
        self.add_type(Ty::Ptr(to, space))
    }
    pub fn add_const(&mut self, c: Const) -> Value {
        Value::Const(ConstId(self.consts.intern(c) as u32))
    }
    pub fn constant(&self, c: ConstId) -> &Const {
        self.consts.at(c.0 as usize)
    }
    pub fn undef(&mut self, t: TyId) -> Value {
        self.add_const(Const::Undef(t))
    }
    /// The integer constant with the low bits of `n`.
    pub fn int_const(&mut self, bits: u32, n: u64) -> Value {
        let t = self.int(bits);
        let n = if bits >= 64 { n } else { n & ((1 << bits) - 1) };
        self.add_const(if n == 0 {
            Const::Null(t)
        } else {
            Const::Int(t, n)
        })
    }
    /// The bits of an integer constant.
    pub fn as_int(&self, v: Value) -> Option<u64> {
        let Value::Const(c) = v else { return None };
        match *self.constant(c) {
            Const::Int(_, n) => Some(n),
            Const::Null(t) if matches!(self.ty(t), Ty::Int(_)) => Some(0),
            _ => None,
        }
    }
    pub fn const_type(&self, c: ConstId) -> TyId {
        match *self.constant(c) {
            Const::Null(t)
            | Const::Undef(t)
            | Const::Int(t, _)
            | Const::Float(t, _)
            | Const::Aggregate(t, _)
            | Const::Cast(t, ..)
            | Const::Gep { ty: t, .. } => t,
        }
    }
    /// The type of `v` in `f`.
    pub fn type_in(&self, f: &Function, v: Value) -> Option<TyId> {
        Some(match v {
            Value::Const(c) => self.const_type(c),
            Value::Var(g) => self.vars[g].ptr,
            Value::Func(f) => self.funcs[f].ptr,
            Value::Arg(i) => match self.ty(f.ty) {
                Ty::Func { params, .. } => *params.get(i as usize)?,
                _ => return None,
            },
            Value::Inst(i) => f.insts[i].ty,
            Value::Block(_) | Value::Md(_) | Value::Local(_) => return None,
        })
    }
    pub fn add_md(&mut self, m: Md) -> MdId {
        if matches!(m, Md::Node { distinct: true, .. }) {
            return self.metadata.push(m);
        }
        if let Some(&id) = self.found.get(&m) {
            return id;
        }
        let id = self.metadata.push(m.clone());
        self.found.insert(m, id);
        id
    }
    pub fn md_text(&mut self, s: &str) -> MdId {
        self.add_md(Md::Text(s.into()))
    }
    pub fn md_node(&mut self, items: List<Option<MdId>>) -> MdId {
        self.add_md(Md::Node {
            distinct: false,
            items,
        })
    }
    pub fn md_value(&mut self, t: TyId, v: Value) -> MdId {
        self.add_md(Md::Value(t, v))
    }
    pub fn md_int(&mut self, bits: u32, n: u32) -> MdId {
        let t = self.int(bits);
        let v = self.int_const(bits, n as u64);
        self.md_value(t, v)
    }
    pub fn add_named(&mut self, name: &str, node: MdId) {
        match self.named.iter_mut().find(|(n, _)| n.as_str() == name) {
            Some((_, l)) => l.push(node),
            None => self.named.push((name.into(), list![node])),
        }
    }
    /// The number of a kind of attached metadata.
    pub fn kind(&mut self, name: &str) -> u32 {
        let at = self.kinds.iter().position(|k| k.as_str() == name);
        at.unwrap_or_else(|| {
            self.kinds.push(name.into());
            self.kinds.len() - 1
        }) as u32
    }
    /// The number of a set of attributes, as `Function::attributes` has it.
    pub fn attribute_set(&mut self, set: Attributes) -> u32 {
        if set.is_empty() {
            return 0;
        }
        let at = self.attributes.iter().position(|a| *a == set);
        at.unwrap_or_else(|| {
            self.attributes.push(set);
            self.attributes.len() - 1
        }) as u32
            + 1
    }
}

impl Default for Module {
    fn default() -> Self {
        Module::new()
    }
}

/// The kinds of attached metadata that LLVM itself knows. They have the first numbers in every module.
pub const FIXED_KINDS: [&str; 13] = [
    "dbg",
    "tbaa",
    "prof",
    "fpmath",
    "range",
    "tbaa.struct",
    "invariant.load",
    "alias.scope",
    "noalias",
    "nontemporal",
    "mem_parallel_loop_access",
    "nonnull",
    "dereferenceable",
];
