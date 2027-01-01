//! The syntax tree.
//!
//! Nodes live in tables and refer to each other by number.
//! The tree says only what was written: names are not resolved, and types and values look the same.
//!
//! The body of a function is not part of the tree of its module. It stays a run of tokens until the function is checked.
//! By then all names of the module are known, which settles whether `a < b` compares or starts a list of generic arguments.
//! Every body gets a tree of its own, which can be thrown away as soon as the body has been turned into IR.
//!
//! How deeply the source nests is limited, but three kinds of chains can be as long as the source and need a loop instead of recursion:
//! the `left` of binary operators, the base of members, calls and indexes, and the `no` of `else if`.
//! The variables of one declaration share the node of their type, so a node can have more than one parent.

use crate::asm::{AsmId, AsmTables};
use crate::token::TokenRange;
use slag_base::{List, Loc, Name, Range, Span, Table, Text, id, text};

id!(
    ExprId, StmtId, DeclId, ArgId, MemberId, ItemId, CaseId, ModId, WhereId
);

#[derive(Clone, Default, Debug)]
pub struct Ast {
    pub exprs: Table<ExprId, Expr>,
    pub expr_spans: Table<ExprId, Span>,
    /// The token that stands for an expression in messages for programs: its operator, the bracket before its arguments, the name of a member, or its first token.
    pub expr_tokens: Table<ExprId, Span>,
    /// Runs of expressions: arguments, elements of lists, base types.
    pub args: Table<ArgId, ExprId>,
    pub stmts: Table<StmtId, Stmt>,
    pub stmt_spans: Table<StmtId, Span>,
    /// Runs of statements.
    pub items: Table<ItemId, StmtId>,
    pub cases: Table<CaseId, SwitchCase>,
    pub decls: Table<DeclId, Decl>,
    /// Runs of declarations: members, parameters, the variables of one statement.
    pub members: Table<MemberId, DeclId>,
    pub mods: Table<ModId, Modifier>,
    pub wheres: Table<WhereId, Where>,
    pub asm: AsmTables,
    /// What each statement of a module makes, in order. Empty for the tree of a body.
    pub parts: List<ModulePart>,
    /// The declaration that contains all others. It is a [`DeclKind::Module`], or in the tree of a body a [`DeclKind::Scope`].
    pub root: Option<DeclId>,
    /// Bodies whose `}` is missing, up to where the parser went on. The declarations have no body, and the mistake is reported.
    pub open_bodies: List<(DeclId, TokenRange)>,
    /// The language version of the module. A module of version 2018 that uses `public`, `module` or `__include` becomes one of 2025.
    /// Bodies have to be read with this version.
    pub version: u32,
}

impl Ast {
    pub fn members(&self, r: Range<MemberId>) -> &[DeclId] {
        self.members.slice(r)
    }
    pub fn args(&self, r: Range<ArgId>) -> &[ExprId] {
        self.args.slice(r)
    }
    /// What [`Expr::parts`] says about an expression, one after the other.
    pub fn parts(&self, e: ExprId) -> impl Iterator<Item = ExprId> + '_ {
        let (parts, args) = self.exprs[e].parts();
        let args = self.args(args).iter().copied();
        parts.into_iter().flatten().chain(args)
    }
    /// An expression and everything inside of it.
    pub fn parts_of(&self, e: ExprId) -> impl Iterator<Item = ExprId> + '_ {
        let mut todo = List::from([e]);
        core::iter::from_fn(move || {
            let e = todo.pop()?;
            todo.extend(self.parts(e));
            Some(e)
        })
    }
    pub fn items(&self, r: Range<ItemId>) -> &[StmtId] {
        self.items.slice(r)
    }
    pub fn mods(&self, d: DeclId) -> &[Modifier] {
        self.mods.slice(self.decls[d].mods)
    }
    pub fn has(&self, d: DeclId, w: Word) -> bool {
        self.mods(d).iter().any(|m| m.kind == ModKind::Word(w))
    }
    /// Whether the value of a variable also says its type, as in `let x = 1`.
    pub fn is_inferred(&self, d: DeclId) -> bool {
        let ty = self.decls[d].ty;
        ty.is_none_or(|e| self.exprs[e] == Expr::InferredType)
    }
    /// The attribute with this name.
    pub fn attr(&self, d: DeclId, name: Name) -> Option<&Modifier> {
        self.mods(d)
            .iter()
            .find(|m| m.kind == ModKind::Attribute && m.name == name)
    }
    pub fn bytes(&self) -> usize {
        let Ast {
            exprs,
            expr_spans,
            expr_tokens,
            args,
            stmts,
            stmt_spans,
            items,
            cases,
            decls,
            members,
            mods,
            wheres,
            asm,
            parts,
            root: _,
            open_bodies,
            version: _,
        } = self;
        exprs.bytes()
            + expr_spans.bytes()
            + expr_tokens.bytes()
            + args.bytes()
            + stmts.bytes()
            + stmt_spans.bytes()
            + items.bytes()
            + cases.bytes()
            + decls.bytes()
            + members.bytes()
            + mods.bytes()
            + wheres.bytes()
            + asm.bytes()
            + parts.bytes()
            + open_bodies.bytes()
    }
}

/// A statement directly in a module, such as `int a, b;`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ModulePart {
    pub tokens: TokenRange,
    /// How many of the members of the module it declares. They follow those of the part before it.
    pub members: u32,
}

/// How a member was selected.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Via {
    /// `a.b`
    Dot,
    /// `a->b`
    Arrow,
    /// `a::b`
    Scope,
}

/// The type that the suffix of an integer literal asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IntSuffix {
    None,
    U,
    L,
    UL,
    LL,
    ULL,
    /// `z`, the size of a pointer.
    Z,
    UZ,
}

/// How an integer literal was written, which decides the types that it can have.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Radix {
    /// The type is signed unless the suffix says otherwise.
    Decimal,
    /// Hexadecimal, octal or binary. A value that does not fit a signed type gets the unsigned type of the same size.
    Other,
    /// A character stands for its number.
    Character,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FloatSuffix {
    None,
    /// `h`
    Half,
    /// `f`
    Float,
    /// `l` or `lf`
    Double,
}

macro_rules! operators {
    ($(#[$m:meta])* $ty:ident { $($id:ident $name:literal),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        #[repr(u8)]
        pub enum $ty { $($id),* }
        impl $ty {
            pub const ALL: &'static [$ty] = &[$($ty::$id),*];
            /// The operator as written, which is also the name of the function that defines it.
            pub fn text(self) -> &'static str {
                match self { $($ty::$id => $name),* }
            }
        }
    };
}

operators! {
    UnaryOp {
        Plus "+", Neg "-", Not "!", BitNot "~",
        PreInc "++", PreDec "--",
        PostInc "++", PostDec "--",
        Deref "*", AddressOf "&",
    }
}

operators! {
    BinaryOp {
        Add "+", Sub "-", Mul "*", Div "/", Rem "%",
        Shl "<<", Shr ">>", BitAnd "&", BitOr "|", BitXor "^",
        Lt "<", Le "<=", Gt ">", Ge ">=", Eq "==", Ne "!=",
        And "&&", Or "||", Comma ",",
    }
}

/// Built-in functions with a syntax of their own. Their arguments may be types.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Special {
    SizeOf,
    AlignOf,
    CountOf,
    /// `__first`, `__last`, `__trimFirst`, `__trimLast` of a pack.
    First,
    Last,
    TrimFirst,
    TrimLast,
    ShapeConcat,
    ShapePermute,
    ShapeSwap,
    ShapeReduce,
    PackBranch,
    /// `__getAddress`
    AddressOf,
    /// `__floatAsInt`
    FloatAsInt,
    /// `__func_as_type`
    FuncAsType,
    /// `functype(f)`
    FuncTypeOf,
    /// `fwd_diff`, `bwd_diff`, `__apply`
    FwdDiff,
    BwdDiff,
    ApplyForBwd,
    /// `__dispatch_kernel(f, groups, threads)`
    DispatchKernel,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Expr {
    /// Something that could not be read. It has been reported, so it causes no further messages.
    Error,
    Name(Name),
    /// `::name`, looked up in the outermost scope.
    GlobalName(Name),
    /// The value as written. Whether it fits its type is for the checker to say. A character literal is a decimal number with `u`.
    Int(u64, IntSuffix, Radix),
    /// The bits of a `double`, which has already been rounded to the type of the literal.
    Float(u64, FloatSuffix),
    /// The text without quotes and with escapes resolved.
    Str(Name),
    Bool(bool),
    /// `nullptr`
    Null,
    /// `none`
    None,
    This,
    /// `This`
    ThisType,
    /// `__return_val`
    ReturnVal,
    Member {
        base: ExprId,
        name: Name,
        via: Via,
        /// The place of the sign in front of the name.
        at: Loc,
    },
    /// `base[args]`. As a type this is an array, and without arguments an array of unknown length.
    Index {
        base: ExprId,
        args: Range<ArgId>,
    },
    Call {
        func: ExprId,
        args: Range<ArgId>,
    },
    /// `base<args>`
    Generic {
        base: ExprId,
        args: Range<ArgId>,
    },
    Unary {
        op: UnaryOp,
        arg: ExprId,
    },
    /// Between types, `&` stands for a type that conforms to both.
    Binary {
        op: BinaryOp,
        left: ExprId,
        right: ExprId,
    },
    /// `left = right`, or `left op= right`.
    Assign {
        op: Option<BinaryOp>,
        left: ExprId,
        right: ExprId,
    },
    Select {
        cond: ExprId,
        yes: ExprId,
        no: ExprId,
    },
    /// `(ty)value`. Upstream decides from the names and the next token, so `ty` may turn out to be no type.
    Cast {
        ty: ExprId,
        value: ExprId,
    },
    Paren(ExprId),
    /// `(a, b)` where upstream reads a tuple.
    Tuple {
        args: Range<ArgId>,
    },
    /// `{ a, b }`
    List {
        args: Range<ArgId>,
    },
    /// `(int a, int b) => body`. A body that is an expression is stored as a `return` of it.
    Lambda {
        body: StmtId,
        /// The struct that stands for it, whose only member is an `operator()` with the parameters.
        owner: DeclId,
    },
    Special {
        what: Special,
        args: Range<ArgId>,
    },
    /// `value is ty`
    Is {
        value: ExprId,
        ty: ExprId,
    },
    /// `value as ty`
    As {
        value: ExprId,
        ty: ExprId,
    },
    Try(ExprId),
    /// `no_diff value`
    NoDiff(ExprId),
    /// `expand pattern`
    Expand(ExprId),
    /// `each pack`
    Each(ExprId),
    /// `new Type(args)`
    New {
        ty: ExprId,
        args: Range<ArgId>,
    },
    /// `spirv_asm { ... }`. The arguments are all expressions and types that its operands contain.
    SpirvAsm {
        block: AsmId,
        args: Range<ArgId>,
    },
    /// A declaration used as a condition: `if (let x = value)`, and in HLSL `if (int x = value)`.
    /// The first form holds when the optional value has a value. The variable is visible in the statement that follows, and in HLSL also in the `else`.
    Let(DeclId),

    // Forms that only types have.
    /// `ty*`
    PtrType(ExprId),
    /// `functype(params) -> result`
    FuncType {
        params: Range<ArgId>,
        result: ExprId,
    },
    /// A type with modifiers of its own: `unorm float4`, `row_major float4x4`, `out int` in a function type.
    ModType {
        mods: Range<ModId>,
        base: ExprId,
    },
    /// `some IFoo`
    SomeType(ExprId),
    /// `dyn IFoo`
    DynType(ExprId),
    /// The type of a variable declared with `let` or `var` and without a type.
    InferredType,
}

impl Expr {
    /// The expressions directly inside of this one. The parameters and the body of a lambda and the variable of a condition are not among them.
    pub fn parts(self) -> ([Option<ExprId>; 3], Range<ArgId>) {
        let (parts, args) = match self {
            Expr::Error
            | Expr::Name(_)
            | Expr::GlobalName(_)
            | Expr::Int(..)
            | Expr::Float(..)
            | Expr::Str(_)
            | Expr::Bool(_)
            | Expr::Null
            | Expr::None
            | Expr::This
            | Expr::ThisType
            | Expr::ReturnVal
            | Expr::InferredType
            | Expr::Let(_)
            | Expr::Lambda { .. } => ([None; 3], Range::EMPTY),
            Expr::Member { base: e, .. }
            | Expr::Unary { arg: e, .. }
            | Expr::Paren(e)
            | Expr::Try(e)
            | Expr::NoDiff(e)
            | Expr::Expand(e)
            | Expr::Each(e)
            | Expr::PtrType(e)
            | Expr::ModType { base: e, .. }
            | Expr::SomeType(e)
            | Expr::DynType(e) => ([Some(e), None, None], Range::EMPTY),
            Expr::Index { base: e, args }
            | Expr::Call { func: e, args }
            | Expr::Generic { base: e, args }
            | Expr::New { ty: e, args }
            | Expr::FuncType {
                params: args,
                result: e,
            } => ([Some(e), None, None], args),
            Expr::Binary { left, right, .. } | Expr::Assign { left, right, .. } => {
                ([Some(left), Some(right), None], Range::EMPTY)
            }
            Expr::Cast { ty, value } | Expr::Is { value, ty } | Expr::As { value, ty } => {
                ([Some(ty), Some(value), None], Range::EMPTY)
            }
            Expr::Select { cond, yes, no } => ([Some(cond), Some(yes), Some(no)], Range::EMPTY),
            Expr::Tuple { args }
            | Expr::List { args }
            | Expr::Special { args, .. }
            | Expr::SpirvAsm { args, .. } => ([None; 3], args),
        };
        (parts, args)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stmt {
    Error,
    Empty,
    /// `{ ... }`, which opens a scope.
    Block(Range<ItemId>),
    Expr(ExprId),
    /// All variables of one declaration statement, or one local declaration of another kind.
    Decl(Range<MemberId>),
    If {
        cond: ExprId,
        yes: StmtId,
        no: Option<StmtId>,
    },
    Switch {
        value: ExprId,
        cases: Range<CaseId>,
    },
    /// The variables of `init` are visible in the whole statement, and in HLSL also after it.
    For {
        init: Option<StmtId>,
        cond: Option<ExprId>,
        step: Option<ExprId>,
        body: StmtId,
    },
    /// `for (var in sequence) body`
    ForIn {
        /// A [`DeclKind::Let`] without a type or a value.
        var: DeclId,
        sequence: ExprId,
        body: StmtId,
    },
    While {
        cond: ExprId,
        body: StmtId,
    },
    DoWhile {
        body: StmtId,
        cond: ExprId,
    },
    /// The label is empty for the innermost loop or `switch`.
    Break(Name),
    Continue,
    Return(Option<ExprId>),
    Discard,
    Defer(StmtId),
    Throw(ExprId),
    /// `do { body } catch (param) { handler }`. Without a parameter it catches everything.
    Catch {
        body: StmtId,
        param: Option<DeclId>,
        handler: StmtId,
    },
    Label {
        name: Name,
        body: StmtId,
    },
    /// `$for (name in Range(first, last)) body`
    CompileTimeFor {
        name: Name,
        first: Option<ExprId>,
        last: ExprId,
        body: StmtId,
    },
    /// `__target_switch { case name: ... }`. The values of the cases are names; none stands for `default`.
    TargetSwitch(Range<CaseId>),
    StageSwitch(Range<CaseId>),
    /// `__GPU_FOREACH(device, dims, LAMBDA(uint3 param) { call; });`
    GpuForeach {
        device: ExprId,
        dims: ExprId,
        param: DeclId,
        call: ExprId,
    },
    /// `__intrinsic_asm "text", args`
    IntrinsicAsm(Range<ArgId>),
    /// `__requireCapability(...)`
    RequireCapability(Range<ArgId>),
    /// A statement with attributes: `[unroll] for ...`
    Attributed {
        mods: Range<ModId>,
        body: StmtId,
    },
}

/// The statements after one or more `case` labels, up to the next label.
///
/// The first one has no label when statements stand before the first label. They are never reached.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SwitchCase {
    /// What stands before the labels, as in `[branch] case 1:`. None of it can mean anything there.
    pub mods: Range<ModId>,
    pub values: Range<ArgId>,
    pub default: bool,
    pub body: Range<ItemId>,
    pub span: Span,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum DeclKind {
    /// A whole translation unit.
    Module,
    /// The outermost scope of a function body.
    Scope,
    Namespace,
    /// `body` is empty for a declaration that ends without braces. `ty` is the type in `struct A = B;`.
    /// Without a name in the source, it gets one that nobody else uses in the same tree.
    Struct,
    Class,
    Interface,
    /// Without a name in the source, it gets a name of its own and the attribute `UnscopedEnum`, so that its cases are visible around it.
    Enum,
    /// `init` is the value.
    EnumCase,
    /// `ty` is the type that is extended.
    Extension,
    /// `ty` is the type that the new name stands for.
    TypeAlias,
    /// `bases` are the interfaces that it has to conform to, `init` is the default type.
    AssocType,
    /// `ty` is the result type. An operator has its characters as its name.
    Func,
    /// `__init`. The name is `$init`, which nobody can write.
    Ctor,
    /// `__deinit`, with the name `$deinit`.
    Deinit,
    /// `ty` is the element type; the members are accessors. The name is `operator[]`, as in `S::__subscript::get`.
    Subscript,
    /// `ty` is the type; the members are accessors.
    Property,
    Get,
    Set,
    Ref,
    /// A variable that can be changed: `var x` or `int x`. Also fields and global parameters.
    Var,
    /// `let x`
    Let,
    /// A parameter of a function.
    Param,
    /// `cbuffer name { ... }`. The members are visible outside, unless an instance has a name.
    /// That name is `init`, which is an [`Expr::Name`], or in GLSL an [`Expr::Index`] of it.
    CBuffer,
    TBuffer,
    /// `uniform name { ... } instance;` in GLSL, with `in`, `out`, `uniform` or `buffer` among its modifiers. `init` is as for `CBuffer`.
    Block,
    // Generic parameters.
    TypeParam,
    /// `ty` is the type of the value, `init` the default.
    ValueParam,
    TypePackParam,
    ValuePackParam,
    /// `type_param T : I`, a type that the host provides.
    GlobalTypeParam,
    /// `__generic_value_param`
    GlobalValueParam,
    /// `import a.b`. `name` is the module name as the host sees it: `a/b`.
    Import,
    /// `__include a`
    Include,
    /// `module a`
    ModuleName,
    /// `implementing a`
    Implementing,
    /// `using ns`. `ty` is what is used.
    Using,
    /// `__require_capability a + b, c;`. `bases` are the names.
    RequireCapability,
    /// `syntax name : Class = keyword`, for the core library. `ty` names the class and `init` the keyword.
    Syntax,
    /// `attribute_syntax [name(params)] : Class`, for the core library. `ty` names the class.
    Attribute,
    /// `__func_extension target(params) -> ty`, for the core library. `init` is the target, such as `__fwd_diff(f)`.
    FuncExtension,
    /// `semantic name { get : A; set : B; }`, for the core library. The members have the types.
    Semantic,
    /// Modifiers for the whole module: `layout(local_size_x = 8) in;` in GLSL.
    /// With `bases`, they are about the variables with these names: `invariant gl_Position;`.
    Modifiers,
    /// `__constraint` with one entry in `wheres`, and `__associatedfunc` with the type of the function in `ty`.
    Other,
    Error,
}

/// A declaration. Which fields are used depends on the kind.
#[derive(Clone, Copy, Debug)]
pub struct Decl {
    pub kind: DeclKind,
    pub name: Name,
    pub name_span: Span,
    /// From the first modifier to the end.
    pub span: Span,
    pub parent: Option<DeclId>,
    pub mods: Range<ModId>,
    /// Generic parameters, which are declarations themselves. `bases` of a type parameter are its constraints.
    pub generics: Range<MemberId>,
    pub wheres: Range<WhereId>,
    pub params: Range<MemberId>,
    /// `...` at the end of the parameters.
    pub variadic: bool,
    /// The type comes after the name: `x: int`. Such a parameter cannot be changed.
    pub is_modern: bool,
    /// The type of the variable is declared in front of it, with the same modifiers: `struct S { int x; } a;`.
    pub is_behind_type: bool,
    pub ty: Option<ExprId>,
    /// The type after `throws`.
    pub throws: Option<ExprId>,
    /// An initial value, a default value, or the default of a generic parameter.
    pub init: Option<ExprId>,
    /// The types after the colon of a type declaration.
    pub bases: Range<ArgId>,
    pub members: Range<MemberId>,
    /// The tokens of the body, with its braces. Members of a type are read, and the body of a function is not.
    pub body: Option<TokenRange>,
}

impl Decl {
    pub fn new(kind: DeclKind, name: Name, name_span: Span) -> Decl {
        Decl {
            kind,
            name,
            name_span,
            span: name_span,
            parent: None,
            mods: Range::EMPTY,
            generics: Range::EMPTY,
            wheres: Range::EMPTY,
            params: Range::EMPTY,
            variadic: false,
            is_modern: false,
            is_behind_type: false,
            ty: None,
            throws: None,
            init: None,
            bases: Range::EMPTY,
            members: Range::EMPTY,
            body: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum WhereKind {
    /// `T : I`. `right` lists the interfaces.
    Conforms,
    /// `T == U`
    Equal,
    /// `T(U)`: a `T` can be made from a `U`.
    Convert,
    /// `T(U) implicit`
    ConvertImplicit,
    /// `nonempty(T)`
    NonEmpty,
    /// `countof(T) == countof(U)`. `left` is the pack `T`, and `right` is the number, which can be any expression.
    SameCount,
    /// `__hasDiffTypeInfo(T)`
    HasDiffInfo,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Where {
    pub kind: WhereKind,
    /// `where optional T : I`
    pub optional: bool,
    pub left: ExprId,
    pub right: Range<ArgId>,
    pub span: Span,
    /// What makes it a constraint: the `:`, the `==`, the type that a conversion starts from, or the first word.
    pub token: Span,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ModKind {
    /// Only `__implicit_conversion(cost, kind)` has arguments.
    Word(Word),
    /// A word that means nothing before this declaration, although upstream lets it through. Nothing else may take it for a [`ModKind::Word`].
    Idle(Word),
    /// `[name(args)]`. A name with a scope is stored as `scope::name`, and `data` is the [`Loc`] of its last word.
    Attribute,
    /// The same with arguments for which upstream ignores it as a whole. Nothing else may take it for a [`ModKind::Attribute`].
    Unread,
    /// `: NAME`. `data` is the number at the end of the name, which `name` does not contain.
    Semantic,
    /// `: register(t3, space1)`. `name` is the letter, and `data` the number or [`Modifier::NO_NUMBER`].
    /// The arguments are the register as it is written and the space, if there is one. A component mask, as in `register(c3.x)`, follows as an [`Expr::Member`].
    Register,
    /// `: packoffset(c1.y)`. `data` is the offset in units of four bytes.
    PackOffset,
    /// `: 3`, the number of bits of a field, which is `data`.
    BitField,
    /// `: read(caller, anyhit)` and `: write(...)`. The arguments are the names of the stages.
    PayloadRead,
    PayloadWrite,
    /// One entry of GLSL's `layout(name = value)`. A word such as `rayPayloadEXT` after it is an entry of its own.
    Layout,
    /// `__intrinsic_op(name)` and other core library modifiers with arguments, named by their keyword.
    Library,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Modifier {
    pub kind: ModKind,
    pub name: Name,
    pub data: u32,
    pub args: Range<ArgId>,
    pub span: Span,
}

/// The name of the declaration of an attribute. No other declaration can have or hide it.
pub fn attribute_key(name: &str) -> Text {
    text!("[{name}]")
}

impl Modifier {
    /// The `data` of a register without a number.
    pub const NO_NUMBER: u32 = u32::MAX;
}

macro_rules! words {
    ($($id:ident $name:literal),* $(,)?) => {
        /// Modifiers that are a single word.
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        #[repr(u8)]
        pub enum Word { $($id),* }
        impl Word {
            pub const ALL: &'static [Word] = &[$(Word::$id),*];
            pub const fn text(self) -> &'static str {
                match self { $(Word::$id => $name),* }
            }
            pub fn from_text(s: &str) -> Option<Word> {
                match s { $($name => Some(Word::$id),)* _ => None }
            }
        }
    };
}

words! {
    In "in", Out "out", InOut "inout",
    Ref "__ref", RefReadOnly "__ref_readonly", RefWriteOnly "__ref_writeonly",
    Borrow "__borrow", ConstRef "__constref",
    Const "const", Static "static", Uniform "uniform", GroupShared "groupshared",
    DynamicUniform "dynamic_uniform", Global "__global",
    Extern "extern", Export "export", Exported "__exported",
    ExternCpp "__extern_cpp",
    Public "public", Private "private", Internal "internal",
    Inline "inline", Override "override", Require "require", Param "param", Dyn "dyn",
    Builtin "__builtin", Prefix "__prefix", Postfix "__postfix",
    RowMajor "row_major", ColumnMajor "column_major",
    NoInterpolation "nointerpolation", NoPerspective "noperspective", Linear "linear",
    Sample "sample", Centroid "centroid", Flat "flat", Smooth "smooth", PerVertex "pervertex",
    Precise "precise", ConstExpr "constexpr",
    HighP "highp", LowP "lowp", MediumP "mediump",
    Shared "shared", Volatile "volatile", Coherent "coherent", GloballyCoherent "globallycoherent", Restrict "restrict",
    ReadOnly "readonly", WriteOnly "writeonly",
    Unorm "unorm", Snorm "snorm", Unsigned "unsigned", Signed "signed",
    Point "point", Line "line", Triangle "triangle",
    LineAdj "lineadj", TriangleAdj "triangleadj",
    Vertices "vertices", Indices "indices", Primitives "primitives", Payload "payload",
    NoDiff "no_diff",
    ImplicitConversion "__implicit_conversion",
    HitAttribute "hitAttributeEXT", Buffer "buffer",
    // `enum class`. No single word has this text.
    EnumClass "enum class",
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nodes_stay_small() {
        // A module can have hundreds of thousands of these.
        assert!(size_of::<Expr>() <= 16);
        assert!(size_of::<Stmt>() <= 32);
    }

    #[test]
    fn words_are_found_by_their_text() {
        for &w in Word::ALL {
            assert_eq!(Word::from_text(w.text()), Some(w));
        }
    }
}
