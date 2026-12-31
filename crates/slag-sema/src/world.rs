//! Everything a session knows about declarations.
//!
//! A fact about a declaration is calculated when somebody asks for it, and then kept.
//! There is no order in which declarations are checked, so a program may use a name before its declaration.
//! A question that leads back to itself is an error of the program, and the fact that is being calculated says so.

pub use crate::bits::{Bits, Packing};
use crate::disputed::Disputed;
use crate::storage::Storage;
use slag_base::{
    Diag, Diags, List, Map, Meter, Name, Names, Set, Shared, Sources, Span, Stop, Table, bytes_in,
    id, text,
};
use slag_ir::{Need, Op, Scalar, Sym, TermId, Terms};
use slag_syntax::{Ast, DeclId, DeclKind, Expr, ModKind, Options, Tokens, WhereKind, Word};

id!(
    /// A syntax tree and the tokens behind it.
    UnitId,
    ModuleId,
    GenericsId,
    SigId,
    /// What a declaration needs from the target. Number 0 stands for nothing.
    NeedId
);

/// What went wrong is in the diagnostics, or the calculation has to wait.
pub type Res<T> = Result<T, Stop>;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Module,
    Namespace,
    Struct,
    Class,
    Interface,
    Enum,
    /// A case of an enum.
    Case,
    Extension,
    Alias,
    /// An associated type: a type that an interface asks for.
    Assoc,
    Func,
    Ctor,
    Subscript,
    Property,
    Get,
    Set,
    /// An accessor that gives a reference to the place itself.
    RefGet,
    /// A variable outside of functions and types, or a `static` one.
    Global,
    Field,
    /// A field that is only some bits of a field in memory.
    Bits,
    /// One entry after the colon of a type, which claims that the type conforms or inherits. Also a constraint of an associated type.
    Base,
    /// A constraint that an interface has besides those: `__constraint A : B;`, or `where` after an associated type.
    Constraint,
    /// `cbuffer`, `tbuffer` and the blocks of GLSL: a variable whose members are visible without its name.
    Block,
    /// A declaration that only matters while names are being collected.
    Other,
}

impl Kind {
    pub fn is_type(self) -> bool {
        matches!(
            self,
            Kind::Struct | Kind::Class | Kind::Interface | Kind::Enum | Kind::Alias | Kind::Assoc
        )
    }
    /// Whether the declaration is a variable, no matter where it is.
    pub fn is_variable(self) -> bool {
        matches!(self, Kind::Global | Kind::Field | Kind::Bits)
    }
    /// Whether functions inside of the declaration can belong to a value of it.
    pub fn has_members(self) -> bool {
        matches!(
            self,
            Kind::Struct
                | Kind::Class
                | Kind::Interface
                | Kind::Enum
                | Kind::Extension
                | Kind::Block
        )
    }
    /// Whether declarations of this kind can share a name, because the arguments say which one is meant.
    pub fn is_overloadable(self) -> bool {
        matches!(self, Kind::Func | Kind::Ctor | Kind::Subscript)
    }
    pub fn is_callable(self) -> bool {
        matches!(
            self,
            Kind::Func
                | Kind::Ctor
                | Kind::Subscript
                | Kind::Property
                | Kind::Get
                | Kind::Set
                | Kind::RefGet
        )
    }
    pub fn is_accessor(self) -> bool {
        matches!(self, Kind::Get | Kind::Set | Kind::RefGet)
    }
    /// Whether the declaration adds a level with `This` and the proof that it conforms.
    pub fn is_interface(self) -> bool {
        self == Kind::Interface
    }
}

/// Properties that are asked for often, collected when the declaration is entered.
pub mod flag {
    pub const STATIC: u32 = 1;
    pub const LIBRARY: u32 = 1 << 1;
    pub const EXTERN: u32 = 1 << 2;
    pub const EXPORT: u32 = 1 << 3;
    pub const MUTATING: u32 = 1 << 4;
    pub const NONMUTATING: u32 = 1 << 5;
    pub const PRIVATE: u32 = 1 << 6;
    pub const INTERNAL: u32 = 1 << 7;
    pub const CONST: u32 = 1 << 8;
    pub const PREFIX: u32 = 1 << 9;
    pub const POSTFIX: u32 = 1 << 10;
    pub const LET: u32 = 1 << 11;
    pub const HAS_GENERICS: u32 = 1 << 12;
    pub const OVERRIDE: u32 = 1 << 13;
    pub const SHARED: u32 = 1 << 14;
    pub const UNIFORM: u32 = 1 << 15;
    /// The function was made by the checker and has no source of its own.
    pub const MADE: u32 = 1 << 16;
    pub const LOCAL: u32 = 1 << 17;
    pub const CONST_REF: u32 = 1 << 18;
    pub const PUBLIC: u32 = 1 << 19;
    pub const BY_REF: u32 = 1 << 20;
    pub const PRECISE: u32 = 1 << 21;
}

#[derive(Clone, Copy, Debug)]
pub struct SymData {
    pub kind: Kind,
    pub name: Name,
    pub parent: Sym,
    pub unit: UnitId,
    pub decl: DeclId,
    /// The position of a field among the fields, of a case among the cases, or of a base in its list.
    pub index: u32,
    pub span: Span,
    pub flags: u32,
}

#[derive(Clone, Debug)]
pub struct Unit {
    pub module: ModuleId,
    pub ast: Shared<Ast>,
    pub tokens: Shared<Tokens>,
    pub options: Options,
}

/// The declarations inside of the body of a function.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Inside {
    /// They have a unit of their own, because their numbers count the declarations in the body.
    pub unit: UnitId,
    /// How many symbols there were before the first of them.
    pub first: usize,
}

/// A file that has been read, on its way into a module.
#[derive(Clone, Debug)]
pub struct File {
    pub ast: Ast,
    pub tokens: Tokens,
    pub options: Options,
}

impl File {
    pub fn bytes(&self) -> usize {
        let File {
            ast,
            tokens,
            options: _,
        } = self;
        ast.bytes() + tokens.bytes()
    }
}

/// Where a module stands in the order in which the modules of a program are found.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Debug)]
pub(crate) struct Turn {
    /// The request does not name it.
    pub is_imported: bool,
    pub at: u32,
}

#[derive(Clone, Debug)]
pub struct Module {
    pub name: Name,
    pub root: Sym,
    /// `public module` makes everything visible that does not say otherwise.
    pub is_public: bool,
    pub imports: List<ModuleId>,
    pub(crate) turn: Turn,
    /// Only what such a module says about types has to be hidden from others.
    pub(crate) has_extensions: bool,
    /// Some of the extensions have generic parameters, so they may be for many types.
    pub(crate) has_general: bool,
    /// Those of the imports that a module importing this one sees as well.
    pub exports: List<ModuleId>,
    pub library: bool,
    /// The operators on vectors and matrices mean what they mean in GLSL.
    ///
    /// Like upstream, this also holds for a Slang file that imports the module with the names of GLSL.
    pub glsl_operators: bool,
    /// Where the declarations come from that nobody has asked for yet, with the number of the module there.
    pub image: Option<(slag_image::Image, usize)>,
}

/// How a module sees the extensions of a program.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub(crate) struct Sight {
    /// The modules whose extensions it does not see.
    pub hidden: List<ModuleId>,
    /// The modules with extensions, when it looks at them in another order than the program.
    pub order: List<ModuleId>,
}

/// A question that others can wait for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ask {
    Type(Sym),
    Value(Sym),
    Elements(Sym),
    Sig(Sym),
    Meaning(Sym),
    /// What a constraint of an interface says.
    Claim(Sym),
}

impl Ask {
    pub(crate) fn about(self) -> Sym {
        let (Ask::Type(s)
        | Ask::Value(s)
        | Ask::Elements(s)
        | Ask::Sig(s)
        | Ask::Meaning(s)
        | Ask::Claim(s)) = self;
        s
    }
}

/// Whether a fact is known.
#[derive(Clone, Copy, Debug)]
pub enum Fact<T> {
    /// The calculation has not been started, or had to wait.
    Open,
    Busy,
    Done(T),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ParamKind {
    Type,
    Value,
    TypePack,
    ValuePack,
    /// The length of an array that a function takes without saying how long it is. Every call finds it, and no program can write it.
    Length,
    /// The function that a parameter takes as its argument. No caller can write it.
    Func,
    /// The type that conforms to the interface around the declaration.
    This,
    /// A proof that `subject` conforms to `ty`.
    Conforms {
        optional: bool,
    },
    /// A proof that `subject` equals `ty`.
    Equal {
        optional: bool,
    },
    /// A proof that a `subject` can be made from a `ty`.
    Convert {
        implicit: bool,
    },
    /// A proof that the pack `subject` has elements.
    NonEmpty,
    /// A proof that the pack `subject` has `ty` elements, which is a number.
    Count,
    /// A proof that `subject` is a function whose derivatives have types.
    Derivable,
}

impl ParamKind {
    pub fn is_proof(self) -> bool {
        matches!(
            self,
            ParamKind::Conforms { .. }
                | ParamKind::Equal { .. }
                | ParamKind::Convert { .. }
                | ParamKind::NonEmpty
                | ParamKind::Count
                | ParamKind::Derivable
        )
    }
    /// Whether all proofs of this kind are [`TermId::REFL`], because it only matters that there is one.
    pub fn is_plain_proof(self) -> bool {
        matches!(
            self,
            ParamKind::Equal { optional: false }
                | ParamKind::Convert { .. }
                | ParamKind::NonEmpty
                | ParamKind::Count
                | ParamKind::Derivable
        )
    }
    pub fn is_pack(self) -> bool {
        matches!(self, ParamKind::TypePack | ParamKind::ValuePack)
    }
}

/// One entry of the flat list of generic parameters that a declaration sees.
#[derive(Clone, Copy, Debug)]
pub struct GenericParam {
    pub kind: ParamKind,
    pub name: Name,
    pub subject: TermId,
    /// The type of a value, or the interface of a proof.
    pub ty: TermId,
    pub default: Option<TermId>,
    pub span: Span,
}

#[derive(Clone, Debug, Default)]
pub struct Generics {
    pub params: List<GenericParam>,
    /// How many entries belong to the declarations around this one.
    pub outer: u32,
    /// How many entries of its own a caller can write: types and values, but no proofs.
    pub own: u32,
    /// The module of the declaration, when there are extensions that it does not see.
    pub(crate) viewer: Option<ModuleId>,
}

#[derive(Clone, Copy, Debug)]
pub struct Param {
    pub name: Name,
    pub ty: TermId,
    pub pass: slag_ir::Pass,
    /// It refers to `groupshared` memory.
    pub is_shared: bool,
    /// It is `constexpr`, so the function may ask for something that only a constant can give.
    pub is_constant: bool,
    pub has_default: bool,
    /// It takes no part in derivatives, although its type could.
    pub no_diff: bool,
    pub span: Span,
    /// The declaration in the syntax tree of the unit. Parameters that the checker adds have none.
    pub decl: Option<DeclId>,
}

/// What a caller has to know about a function.
#[derive(Clone, Debug)]
pub struct Sig {
    pub params: List<Param>,
    pub result: TermId,
    pub throws: TermId,
    /// How `this` is passed, for functions that belong to a value.
    pub this: Option<slag_ir::Pass>,
    pub this_type: TermId,
    pub variadic: bool,
    pub no_diff_result: bool,
    pub no_diff_this: bool,
    /// The result is a place that holds a value of the type `result`.
    pub gives_place: bool,
    /// The program may only read that place.
    pub place_is_fixed: bool,
}

/// One place where the members of a type are found.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Facet {
    /// The type, base, interface or extension that contains the members.
    pub scope: Sym,
    /// The arguments for the parameters that the members see from `scope`.
    pub args: slag_ir::ListId,
    /// The type or interface as a term. For an extension the type that it extends.
    pub term: TermId,
    /// The proof that the type conforms, when `scope` is an interface.
    pub proof: Option<TermId>,
    /// How many times to go to the base struct to reach the members.
    pub up: u32,
}

/// All of them for one type, as they are with this version of what is known around.
#[derive(Clone, Debug)]
pub(crate) struct Facets {
    pub version: u32,
    pub list: Shared<List<Facet>>,
}

/// The places where the members of a type are found, while they are being put together.
#[derive(Clone, Debug)]
pub(crate) struct OpenFacets {
    pub key: (GenericsId, TermId),
    pub facets: List<Facet>,
    /// Where the claim for each interface stands among them. Searching the list for it would take a time that grows with the square of their number.
    pub claims: Map<TermId, usize>,
    /// The extensions that stand among them.
    pub extensions: Set<Sym>,
    /// What each part of the type brings that says something about interfaces.
    pub lines: List<crate::nearest::Line>,
    /// The interfaces in those lines that have been looked at.
    pub seen: Set<TermId>,
    /// Whether one of them stands in two lines.
    pub is_twice: bool,
    /// How often it was read before it was finished. Extensions for everything that fulfils a constraint always do that.
    pub reads: u32,
    /// Whether the extensions of all modules count, also of those that the one who asks has not imported.
    pub sees_all: bool,
    /// Whether an extension was left out that makes the type conform to something.
    pub lacks_claims: bool,
    /// Whether nothing else was unfinished when the search began.
    pub is_first: bool,
    /// Whether the search begins again, so that nothing in it has to be complete.
    pub begins_again: bool,
}

impl OpenFacets {
    pub(crate) fn new(key: (GenericsId, TermId)) -> OpenFacets {
        OpenFacets {
            key,
            facets: List::new(),
            claims: Map::new(),
            extensions: Set::new(),
            lines: List::new(),
            seen: Set::new(),
            is_twice: false,
            reads: 0,
            sees_all: false,
            lacks_claims: false,
            is_first: false,
            begins_again: false,
        }
    }
    pub(crate) fn bytes(&self) -> usize {
        let OpenFacets {
            key: _,
            facets,
            claims,
            extensions,
            lines,
            seen,
            is_twice: _,
            reads: _,
            sees_all: _,
            lacks_claims: _,
            is_first: _,
            begins_again: _,
        } = self;
        let in_lines = bytes_in(lines.iter().map(|l| &l.claims));
        let found_by = claims.bytes() + extensions.bytes();
        facets.bytes() + found_by + lines.bytes() + in_lines + seen.bytes()
    }
}

/// Answers that are unfinished because the constraints of a declaration are still being read, and for no other reason.
///
/// Reading a constraint asks for the same ones very often. Without this, constraints that build on each other would take exponential time.
#[derive(Clone, Default)]
pub(crate) struct Drafts {
    pub facets: Map<(GenericsId, TermId), Shared<List<Facet>>>,
    /// How often an answer built on such constraints. [`World::partial_reads`] counts these too.
    pub reads: u32,
}

/// Why a function exists that nobody wrote.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Made {
    /// Uses whatever the type has under this name, because nothing there is exactly what an interface asks for.
    /// The accessors of a property or subscript that stands for this reason say it, too.
    Forward(TermId, Name),
    /// Gives the value that a function declares for one of its parameters.
    Default(Sym, u32),
    /// Gives the initial value of a variable or field.
    Init(Sym),
    /// Gives what a field without an initial value, or the base of a struct, starts with in a constructor.
    Start(Sym),
    /// Makes a value of this struct, which has no fields, and calls it.
    Call(TermId),
    /// Computes a derivative of this function. Its body is made when the program is expanded.
    Derived(crate::diff::Derived, Sym),
    /// Computes a derivative of the function that this `__func_extension` belongs to, for the arguments that it names.
    Given(crate::diff::Derived, Sym),
    /// Calls whatever a type has for this requirement of an interface.
    /// Only the interface says which derivatives it has, so a derivative of it looks the same for every type.
    Through(Sym),
    /// Gives the zero of the differential type of this type.
    Zero(TermId),
    /// Adds two values of the differential type of this type.
    Sum(TermId),
    /// Whether two values of this struct have identical fields.
    Identical(TermId),
    /// The hash of all fields of this struct.
    Hash(TermId),
}

/// Declarations of the core library that the checker knows by name.
#[derive(Clone, Copy, Debug, Default)]
pub struct Known {
    pub vector: Sym,
    pub matrix: Sym,
    pub array: Sym,
    pub coop_vec: Sym,
    pub ptr: Sym,
    pub optional: Sym,
    pub tuple: Sym,
    /// What a function returns that can throw.
    pub result: Sym,
    pub constant_buffer: Sym,
    /// `GLSLShaderStorageBuffer`, which is the type of a `buffer` block.
    pub storage_block: Sym,
    pub texture_buffer: Sym,
    pub parameter_block: Sym,
    pub descriptor_handle: Sym,
    /// The result of a function that gives a place.
    pub reference: Sym,
    pub int_ptr: Sym,
    pub uint_ptr: Sym,
    pub enum_type: Sym,
    pub class_type: Sym,
    /// `IFunc`, to which lambdas conform.
    pub func: Sym,
    pub differentiable: Sym,
    /// `__IHashable`, for the keys of dictionaries.
    pub hashable: Sym,
    pub differentiable_ptr: Sym,
    /// The interface of types whose variables always start with a value.
    pub default_initializable: Sym,
    pub pair: Sym,
    pub ptr_pair: Sym,
    pub context: Sym,
    /// The context of a function that depends on a value of an interface.
    pub context_of: Sym,
    /// The interface of the boxes that keep values whose types depend on a value of an interface.
    pub kept: Sym,
    /// The type that says what the derivative of a value of an interface is.
    pub boxed: Sym,
    pub null_differential: Sym,
    pub derivative_inside: Sym,
    /// The function for the length of an array at the end of a storage block.
    pub open_length: Sym,
    pub matrix_layout: Sym,
    /// The interface of [`slag_ir::Rules`] and the ones without padding.
    pub layout: Sym,
    pub scalar_layout: Sym,
    pub std140_layout: Sym,
    pub std430_layout: Sym,
    /// The rules of a `cbuffer` in a GLSL file.
    pub glsl_layout: Sym,
    pub string: Sym,
    /// What `out vertices`, `out indices` and `out primitives` stand for.
    pub vertices: Sym,
    pub indices: Sym,
    pub primitives: Sym,
    /// The interface that `A & B` stands for, and the extension that says which types fulfil it.
    pub both: Sym,
    pub both_proof: Sym,
    /// The interfaces that only built-in number types fulfil, so that operators on them need no overload resolution.
    pub integer: Sym,
    pub float: Sym,
    pub arithmetic: Sym,
    pub logical: Sym,
    pub builtin: Sym,
    pub scalar: [Sym; Scalar::ALL.len()],
}

#[derive(Clone)]
pub struct World {
    pub names: Names,
    pub sources: Sources,
    pub terms: Terms,
    /// What the current calculation has reported.
    pub diags: Diags,
    /// What finished calculations have reported.
    pub(crate) settled: Diags,
    /// Whether an error came with an answer that is stored. Nobody will say it again.
    pub(crate) has_told: bool,
    /// The first place in a body that the checker has given up. When nothing says why, the output would silently lack it.
    pub given_up: Option<Span>,
    /// The shifts and divisions without a value that have been reported.
    pub(crate) disputed: Set<Disputed>,
    /// How many of them belong to the modules. The others are from the request, and the next one has to hear of them again.
    pub(crate) disputed_in_modules: usize,
    pub meter: Meter,
    pub units: Table<UnitId, Unit>,
    /// How many of them have been searched for `&` before a place, and whether there was one.
    pub(crate) searched: (usize, bool),
    pub modules: Table<ModuleId, Module>,
    /// The parts of the image of the library that are in the tables.
    pub(crate) taken: Set<u32>,
    pub syms: Table<Sym, SymData>,
    /// The declarations directly inside another one, in the order of the source.
    pub children: Map<Sym, List<Sym>>,
    /// The same by name.
    pub named: Map<(Sym, Name), List<Sym>>,
    pub known: Known,
    /// The magic name of library types: what the rest of the compiler knows them by.
    pub magic: Map<Sym, Name>,
    /// What declarations of the library are for shaders that are types.
    pub(crate) roles: Map<Sym, crate::shader_types::Role>,
    /// What the library says about the values of the hardware, by the names of their semantics.
    pub(crate) semantics: Map<Name, (UnitId, DeclId)>,
    /// The names in `invariant gl_Position;`, with the module in which this stands.
    pub(crate) invariant: Set<(Sym, Name)>,
    /// Library functions that are a single instruction.
    pub ops: Map<Sym, (Op, u32)>,
    pub usings: Map<Sym, List<(UnitId, DeclId)>>,
    /// The namespaces that `using` opens in a scope. `None` when the calculation had to stop.
    pub(crate) opened: Map<Sym, Option<List<Sym>>>,
    /// How many expressions, statements and questions the calculation is inside of.
    pub(crate) depth: u32,
    /// The question that has to be answered first, and whether something around it was unfinished.
    pub(crate) waiting: Option<(Ask, bool)>,
    /// The questions that have stopped because of it, from the inside to the outside.
    pub(crate) stopped: List<Ask>,
    /// The questions that are being answered or have stopped, from the outside to the inside.
    pub(crate) asked: List<Ask>,
    /// Whether something was unfinished around the questions that have stopped.
    pub(crate) is_left_open: bool,
    /// Declarations that need themselves. This has been reported, so nothing that follows from it is.
    pub(crate) circles: Set<Sym>,
    /// Whether something has so many bases that not all of them were looked at.
    pub(crate) has_too_many_bases: bool,
    /// Structs and interfaces from which all ways over their bases have been followed, with how many others of their kind stand above them on the longest one.
    pub(crate) followed: Map<Sym, u32>,

    /// Library types that are terms of their own.
    pub(crate) builtin: Map<Sym, TermId>,
    /// `None` when the calculation had to stop.
    pub(crate) generics: Map<Sym, Option<GenericsId>>,
    pub(crate) inner: Map<Sym, GenericsId>,
    /// Declarations whose constraints are being read.
    pub(crate) filling: List<Sym>,
    pub generics_table: Table<GenericsId, Generics>,
    pub(crate) sigs: Map<Sym, Fact<SigId>>,
    pub sig_table: Table<SigId, Sig>,
    /// The type of a field or variable, the target of an alias or extension, the term of a base.
    pub(crate) types: Map<Sym, Fact<TermId>>,
    pub(crate) values: Map<Sym, Fact<Option<TermId>>>,
    pub(crate) elements: Map<Sym, Fact<Option<TermId>>>,
    /// How many types lie in each other in a type. `None` when there are too many or no end, which has been reported.
    pub(crate) nesting: Map<TermId, Option<usize>>,
    /// What the memory for the values of each struct has to be.
    pub(crate) storages: Map<TermId, Storage>,
    pub(crate) facets: Map<(GenericsId, TermId), Facets>,
    pub(crate) open_facets: List<OpenFacets>,
    pub(crate) drafts: Drafts,
    /// How often something was read before it was finished.
    pub(crate) partial_reads: u32,
    /// Whether the search for the members of a type has asked about a type that is made of that one.
    pub(crate) has_grown: bool,
    /// How often the search for the members of a type has gone as deep as it may, since the outermost one began.
    pub(crate) cuts: u32,
    /// How much of this search was done again because something was unfinished.
    pub(crate) again: u32,
    /// How many searches were given up.
    pub(crate) lost: u32,
    /// The extension whose constraints are being looked at.
    pub(crate) trying: Sym,
    /// The declaration that is being checked.
    pub(crate) checked: Sym,
    /// How many constraints of interfaces are being read.
    pub(crate) open_claims: u32,
    /// How many requirements of interfaces are being answered.
    pub(crate) open_answers: u32,
    /// Constraints that could not be read because something that they build on was unfinished.
    pub(crate) unread_claims: List<Sym>,
    /// What [`World::news`] was when each of them was read without success.
    pub(crate) failed_claims: Map<Sym, u32>,
    /// Goes up when something is known now on which such a constraint can have waited.
    pub(crate) news: u32,
    /// How many facets were open when the reading of such a constraint began, for the one with the most since [`World::news`] went up.
    pub(crate) failed_inside: usize,
    pub(crate) norms: Map<TermId, Fact<TermId>>,
    /// The sizes that are being counted with static variables, and how many questions had been asked before each.
    pub(crate) sizing: List<(TermId, usize)>,
    /// Structs with a static variable whose type depends on the size of the struct.
    pub(crate) circular: Set<Sym>,
    /// What [`World::without_proofs`] has made of types.
    pub(crate) bare: Map<TermId, TermId>,
    /// What the constraints of interfaces say.
    pub(crate) claims: Map<Sym, Fact<crate::equal::Claim>>,
    /// How many of them ask for equal types.
    pub(crate) equal_constraints: u32,
    /// Expressions in the body that is being checked after which `<` compares.
    pub(crate) comparisons: List<Span>,
    /// How many of them were known when the body was read. The others have turned up since then.
    pub(crate) reading: u32,
    /// Where the declarations inside of bodies are, by the function and by [`World::reading`].
    pub(crate) inside: Map<(Sym, u32), Inside>,
    pub(crate) syms_inside: Map<(UnitId, DeclId), Sym>,
    /// The block of each declaration inside of a body, and the block around that one, if anything is declared there.
    ///
    /// The first declaration of a block stands for the block.
    /// All declarations are children of the function, so only this says which of two with the same name is meant.
    pub(crate) blocks_inside: Map<Sym, (Sym, Sym)>,
    /// The variables of the function that each of those declarations can name.
    pub(crate) around: Map<Sym, List<crate::around::Seen>>,
    /// For each `static` variable that gets its first value inside of a function, the one that says whether it has it.
    pub(crate) first_runs: Map<Sym, Sym>,
    /// Whether the value of such a variable has to wait for that. Before all bodies are checked, only those are here that wait in any case.
    pub(crate) late_starts: Map<Sym, bool>,
    /// The generic parameters around the declarations of each module.
    pub(crate) roots: Map<ModuleId, GenericsId>,
    /// How a module sees the extensions of the program, for one module of those that see the same.
    pub(crate) sights: Map<ModuleId, Sight>,
    /// The variables about which a warning says that nothing in their module sets them.
    pub never_set: Set<Sym>,
    /// The structs of lambdas. A loop that runs while the program is compiled has several copies of one, which are counted.
    pub(crate) lambdas: Map<(UnitId, DeclId, u32), Sym>,
    /// The number for the name of the next lambda in a declaration.
    pub(crate) lambda_numbers: Map<Sym, usize>,
    /// The bodies of the `operator()` of lambdas. They can only be checked together with the code around them.
    pub(crate) lambda_bodies: Map<Sym, crate::tree::Checked>,
    /// The structs that are made from the values of their fields, each with the first place that does so.
    pub(crate) filled: Map<Sym, Span>,
    /// The functions of [`World::caller`], by the parameters that they see, the struct and the type of the function.
    pub(crate) callers: Map<(GenericsId, TermId, TermId), Sym>,
    /// What each declaration knows about the types that can be named in it.
    pub(crate) knowledge: Map<GenericsId, crate::knowledge::Knowledge>,
    /// How many of them are being extended.
    pub(crate) looking: u32,
    /// How many of them are being used. No constraint is read then.
    pub(crate) in_use: u32,
    /// The packs that are not empty where a term is being read, because the term is only used then. A pack means something for its own parameters only.
    pub(crate) filled_packs: List<(GenericsId, TermId)>,
    pub(crate) answers: Map<(TermId, Sym), Fact<TermId>>,
    /// Functions that the checker makes to fulfil a requirement.
    pub(crate) made: Map<Sym, Made>,
    /// The first declaration of every function whose name occurs more than once in its scope.
    pub(crate) firsts: Map<Sym, Sym>,
    /// What the declarations of a function say about single targets.
    pub(crate) variants: Map<Sym, Option<Shared<crate::targets::Variants>>>,
    /// The functions of [`World::value_function`], by owner and parameter.
    pub(crate) value_functions: Map<(Sym, u32), Sym>,
    /// The declarations that stand for derivatives.
    pub(crate) derived: Map<(crate::diff::Derived, Sym), Sym>,
    pub(crate) given: Map<(crate::diff::Derived, Sym), Sym>,
    pub(crate) through: Map<Sym, Sym>,
    /// For derivatives that are used, the function that the program gives for them if that one says what it needs.
    pub(crate) needy: Map<Sym, Sym>,
    /// Functions that say what other function they belong to, by the name of that other one.
    pub(crate) offers: Map<Name, List<crate::custom::Offer>>,
    /// What was found out about these and about functions that name others.
    pub(crate) customs: Map<(crate::custom::Custom, Sym, slag_syntax::ExprId), Fact<TermId>>,
    /// The extensions by the declaration that they extend. [`Sym::NONE`] has those that extend a parameter.
    pub(crate) extensions: Map<Sym, List<Sym>>,
    /// Extensions whose target has not been looked at.
    pub(crate) new_extensions: List<Sym>,
    /// The extensions of anything that fulfils a constraint, by the interfaces that they ask for. [`Sym::NONE`] has those that ask for none.
    pub(crate) general: Map<Sym, List<Sym>>,
    /// The same extensions by the place of the parameter that they extend.
    pub(crate) extending: Map<Span, Sym>,
    /// Extensions of that kind whose constraints have not been looked at.
    pub(crate) new_general: List<Sym>,
    /// What extensions extend and what the aliases in that stand for, as far as the names say it.
    pub(crate) written: Map<Sym, Fact<TermId>>,
    /// Whether the program declares a class. Programs without one need no search for references to objects.
    pub has_classes: bool,
    pub(crate) kept: crate::promise::Kept,
    /// The program that [`World::in_program`] is about.
    pub(crate) links: crate::link::Links,
    /// Whether questions are answered as this program sees them. What is known about types then is kept apart.
    pub(crate) is_linked: bool,
    /// How many extensions are being sorted right now. What is found out meanwhile may lack what they add.
    pub(crate) unsorted: u32,
    /// The module that is checked. It knows nothing of the modules that import it, which come later.
    pub checking: Option<ModuleId>,
    /// The modules that nobody checks, because it is known what would be found.
    pub left_out: Set<ModuleId>,
    pub attrs: AttrNames,
    /// `None` for a function whose answer has to be found again.
    pub(crate) needs: Map<Sym, Option<NeedId>>,
    pub(crate) need_table: Set<Need>,
    /// What the bodies of functions use, for those outside of the library.
    pub(crate) uses: Map<Sym, Shared<List<crate::uses::Use>>>,
    /// Bodies that were only checked to know what they use. The next one who asks for such a body takes it.
    pub(crate) read_ahead: Map<Sym, Option<crate::tree::Checked>>,
    /// Members with the requirements that they fulfil, whose needs have not been compared.
    pub(crate) fulfilled: List<(Sym, Sym)>,
    pub(crate) overlooked: crate::overlooked::Overlooked,
    /// The members, each with its requirement, that give a place to whoever only knows the interface.
    pub given_by_ref: List<(Sym, Sym)>,
    /// The functions that change something whose derivative their requirements do not know, with one of these.
    pub hidden_changes: Map<Sym, Sym>,
    /// Nothing is said about capabilities, as the host wants it.
    pub ignores_needs: bool,
    /// `&&` and `||` in the sources of the host compute both operands.
    pub evaluates_both: bool,
    /// How fields of some bits share memory.
    pub packing: Packing,
    /// Filled while somebody wants to know what the names in the sources mean.
    pub notes: Option<crate::notes::Notes>,
    /// The fields in memory of the structs that have fields of some bits.
    pub(crate) packed: Map<Sym, List<Sym>>,
    pub(crate) bits: Map<Sym, Bits>,
}

macro_rules! attr_names {
    ($($id:ident $text:literal),* $(,)?) => {
        /// Names that the checker compares with.
        #[derive(Clone, Copy, Debug, Default)]
        pub struct AttrNames { $(pub $id: Name),* }
        impl AttrNames {
            fn new(names: &mut Names) -> Self {
                AttrNames { $($id: names.add($text)),* }
            }
        }
    };
}

attr_names! {
    unscoped "UnscopedEnum",
    flags "Flags",
    ctor "$init",
    subscript "$subscript",
    call "()",
    magic "__magic",
    op "__op",
    mutating "mutating",
    nonmutating "nonmutating",
    constref "constref",
    by_ref "__ref",
    rank "OverloadRank",
    deprecated "deprecated",
    removed "RemovedSince",
    shader "shader",
    numthreads "numthreads",
    output_topology "outputtopology",
    patch_constant "patchconstantfunc",
    max_vertices "maxvertexcount",
    instances "instance",
    domain "domain",
    partitioning "partitioning",
    control_points "outputcontrolpoints",
    max_factor "maxtessfactor",
    this "this",
    this_type "This",
    new_value "newValue",
    super_ "$super",
    lane "WaveSize",
    flatten "flatten",
    branch "branch",
    unroll "unroll",
    loop_ "loop",
    force_unroll "ForceUnroll",
    fastopt "fastopt",
    max_iters "MaxIters",
    force_inline "ForceInline",
    force_inline_early "__unsafeForceInlineEarly",
    prelude "RequirePrelude",
    noinline "noinline",
    early_depth "earlydepthstencil",
    post_depth "postdepthcoverage",
    full_quads "RequireFullQuads",
    quad_slopes "QuadDerivatives",
    reconverges "MaximallyReconverges",
    cuda_kernel "CudaKernel",
    slope_quads "DerivativeGroupQuad",
    slope_rows "DerivativeGroupLinear",
    push_constant "vk::push_constant",
    format "vk::image_format",
    glsl_push_constant "push_constant",
    differential "Differential",
    dzero "dzero",
    dadd "dadd",
    result_gradient "resultGradient",
    derivative_member "DerivativeMember",
    prefer_recompute "PreferRecompute",
    no_diff_this "NoDiffThis",
    differentiable "Differentiable",
    forward_differentiable "ForwardDifferentiable",
    backward_differentiable "BackwardDifferentiable",
    maybe_differentiable "MaybeDifferentiable",
    treat_as_differentiable "TreatAsDifferentiable",
    fwd_diff "fwd_diff",
    bwd_diff "bwd_diff",
    has_trivial_forward "HasTrivialForwardDerivative",
    forward_derivative "ForwardDerivative",
    forward_derivative_of "ForwardDerivativeOf",
    backward_derivative "BackwardDerivative",
    backward_derivative_of "BackwardDerivativeOf",
    primal_substitute "PrimalSubstitute",
    primal_substitute_of "PrimalSubstituteOf",
    get "get",
    set "set",
    ref_ "ref",
    enum_tag "__Tag",
    require "require",
    indexing_64 "Shader64BitIndexing",
    value_size "anyValueSize",
    com "COM",
    specialize "Specialize",
    unique "__NonCopyableType",
    no_discard "NoDiscard",
    read_none "__readNone",
    constant_id "vk::constant_id",
    glsl_constant_id "constant_id",
    specialization "vk::specialization_constant",
    instruction "vk::spirv_instruction",
    from_library "DllImport",
    known_builtin "KnownBuiltin",
    sealed "sealed",
    open "open",
    values_only "ValueTypeOnly",
    combine_hash "__combineHash",
}

impl Default for World {
    fn default() -> Self {
        World::new()
    }
}

impl World {
    pub fn new() -> World {
        World::with_names(Names::new())
    }
    pub(crate) fn with_names(mut names: Names) -> World {
        let attrs = AttrNames::new(&mut names);
        let mut syms = Table::new();
        // Number 0 stands for "no declaration".
        syms.push(SymData {
            kind: Kind::Other,
            name: Name::NONE,
            parent: Sym::NONE,
            unit: UnitId(0),
            decl: DeclId(0),
            index: 0,
            span: Span::NONE,
            flags: 0,
        });
        let mut generics_table = Table::new();
        generics_table.push(Generics::default());
        World {
            names,
            sources: Sources::new(),
            terms: Terms::new(),
            diags: Diags::new(),
            settled: Diags::new(),
            has_told: false,
            given_up: None,
            disputed: Set::new(),
            disputed_in_modules: 0,
            meter: Meter::unlimited(),
            units: Table::new(),
            searched: (0, false),
            modules: Table::new(),
            taken: Set::new(),
            syms,
            children: Map::new(),
            named: Map::new(),
            known: Known::default(),
            magic: Map::new(),
            roles: Map::new(),
            semantics: Map::new(),
            invariant: Set::new(),
            ops: Map::new(),
            usings: Map::new(),
            opened: Map::new(),
            depth: 0,
            waiting: None,
            stopped: List::new(),
            asked: List::new(),
            is_left_open: false,
            circles: Set::new(),
            has_too_many_bases: false,
            followed: Map::new(),
            builtin: Map::new(),
            generics: Map::new(),
            inner: Map::new(),
            filling: List::new(),
            generics_table,
            sigs: Map::new(),
            sig_table: Table::new(),
            types: Map::new(),
            values: Map::new(),
            elements: Map::new(),
            nesting: Map::new(),
            storages: Map::new(),
            facets: Map::new(),
            open_facets: List::new(),
            drafts: Drafts::default(),
            partial_reads: 0,
            has_grown: false,
            cuts: 0,
            again: 0,
            lost: 0,
            trying: Sym::NONE,
            checked: Sym::NONE,
            open_claims: 0,
            open_answers: 0,
            unread_claims: List::new(),
            failed_claims: Map::new(),
            news: 0,
            failed_inside: 0,
            norms: Map::new(),
            sizing: List::new(),
            circular: Set::new(),
            bare: Map::new(),
            claims: Map::new(),
            equal_constraints: 0,
            comparisons: List::new(),
            reading: 0,
            inside: Map::new(),
            syms_inside: Map::new(),
            blocks_inside: Map::new(),
            around: Map::new(),
            first_runs: Map::new(),
            late_starts: Map::new(),
            never_set: Set::new(),
            roots: Map::new(),
            sights: Map::new(),
            lambdas: Map::new(),
            lambda_numbers: Map::new(),
            lambda_bodies: Map::new(),
            filled: Map::new(),
            callers: Map::new(),
            knowledge: Map::new(),
            looking: 0,
            in_use: 0,
            filled_packs: List::new(),
            answers: Map::new(),
            made: Map::new(),
            firsts: Map::new(),
            variants: Map::new(),
            value_functions: Map::new(),
            needs: Map::new(),
            need_table: [Need::default()].into_iter().collect(),
            uses: Map::new(),
            read_ahead: Map::new(),
            fulfilled: List::new(),
            overlooked: Default::default(),
            given_by_ref: List::new(),
            hidden_changes: Map::new(),
            ignores_needs: false,
            evaluates_both: false,
            packing: Packing::default(),
            notes: None,
            packed: Map::new(),
            bits: Map::new(),
            derived: Map::new(),
            given: Map::new(),
            through: Map::new(),
            needy: Map::new(),
            offers: Map::new(),
            customs: Map::new(),
            extensions: Map::new(),
            new_extensions: List::new(),
            general: Map::new(),
            extending: Map::new(),
            new_general: List::new(),
            written: Map::new(),
            has_classes: false,
            kept: Map::new(),
            links: crate::link::Links::default(),
            is_linked: false,
            unsorted: 0,
            checking: None,
            left_out: Set::new(),
            attrs,
        }
    }
    pub fn name(&self, n: Name) -> &str {
        self.names.get(n)
    }
    pub fn sym_name(&self, s: Sym) -> &str {
        self.names.get(self.syms[s].name)
    }
    pub fn kind(&self, s: Sym) -> Kind {
        self.syms[s].kind
    }
    /// The token that upstream names when it talks about a declaration. A subscript has no name, so there it is the bracket after the word.
    pub(crate) fn place_of(&self, s: Sym) -> Span {
        let span = self.syms[s].span;
        if self.kind(s) != Kind::Subscript {
            return span;
        }
        let rest = Span::new(span.end, self.decl(s).span.end.max(span.end));
        match self.sources.text(rest).find('(') {
            Some(i) => Span::at(rest.start.offset(i), 1),
            None => span,
        }
    }
    pub fn has(&self, s: Sym, f: u32) -> bool {
        self.syms[s].flags & f != 0
    }
    pub fn is_library(&self, s: Sym) -> bool {
        self.has(s, flag::LIBRARY)
    }
    /// Whether a declaration belongs to the library or to another module that comes with it.
    pub fn comes_with_compiler(&self, s: Sym) -> bool {
        self.modules[self.module_of(s)].image.is_some()
    }
    /// Whether the checker made the function, so that it has no body in the source.
    pub fn is_made(&self, s: Sym) -> bool {
        self.made.contains_key(&s)
    }
    pub fn ast_of(&self, s: Sym) -> Shared<Ast> {
        self.units[self.syms[s].unit].ast.clone()
    }
    pub fn children_of(&self, s: Sym) -> &[Sym] {
        self.children.get(&s).map_or(&[], |l| l)
    }
    /// The scopes of imported modules that a module or namespace is one with: a namespace goes on in every module that opens it.
    pub fn continued(&mut self, s: Sym) -> List<Sym> {
        let data = self.syms[s];
        match data.kind {
            Kind::Module => {
                let imported = self.imported(self.module_of(s));
                imported.iter().map(|&m| self.modules[m].root).collect()
            }
            Kind::Namespace => {
                let mut out = List::new();
                for p in self.continued(data.parent) {
                    out.extend(self.declared(p, data.name).iter().copied());
                }
                out.retain(|&n| self.kind(n) == Kind::Namespace);
                out
            }
            _ => List::new(),
        }
    }
    /// The declarations directly inside a type or function, or what has been read of a module. [`World::declared`] reads the rest.
    pub fn named_in(&self, s: Sym, name: Name) -> &[Sym] {
        self.named.get(&(s, name)).map_or(&[], |l| l)
    }
    /// The accessor of this kind.
    pub fn accessor(&self, s: Sym, kind: Kind) -> Option<Sym> {
        self.children_of(s)
            .iter()
            .copied()
            .find(|&c| self.kind(c) == kind)
    }
    /// The `get`, `set` and `ref` of a property or subscript.
    pub fn accessors(&self, s: Sym) -> List<Sym> {
        let all = self.children_of(s).iter().copied();
        all.filter(|&c| self.kind(c).is_accessor()).collect()
    }
    pub fn module_of(&self, s: Sym) -> ModuleId {
        self.units[self.syms[s].unit].module
    }
    /// The innermost declaration around `s`, itself included, that fulfils the condition.
    pub fn enclosing(&self, mut s: Sym, f: impl Fn(Kind) -> bool) -> Option<Sym> {
        while !s.is_none() {
            if f(self.kind(s)) {
                return Some(s);
            }
            s = self.syms[s].parent;
        }
        None
    }
    pub fn error(&mut self, code: u32, span: Span, message: impl Into<slag_base::Text>) {
        self.diags.push(slag_base::Diag::error(code, span, message));
    }

    /// Adds a module with all of its files, of which there is at least one. The modules that it imports are there already.
    pub fn add_module(
        &mut self,
        name: Name,
        library: bool,
        files: List<File>,
        imports: List<ModuleId>,
        exports: List<ModuleId>,
    ) -> ModuleId {
        let first = self.units.next_id();
        let root = self.syms.push(SymData {
            kind: Kind::Module,
            name,
            parent: Sym::NONE,
            unit: first,
            decl: DeclId(0),
            index: 0,
            span: Span::NONE,
            flags: 0,
        });
        let is_public = files.iter().any(|f| {
            let first = f
                .ast
                .root
                .and_then(|r| f.ast.members(f.ast.decls[r].members).first());
            first.is_some_and(|&d| {
                f.ast.decls[d].kind == DeclKind::ModuleName && f.ast.has(d, Word::Public)
            })
        });
        let module = self.modules.push(Module {
            name,
            root,
            is_public,
            imports,
            turn: Turn::default(),
            exports,
            library,
            has_extensions: false,
            has_general: false,
            glsl_operators: false,
            image: None,
        });
        let glsl = self.names.lookup("glsl");
        self.modules[module].glsl_operators = self.imported(module).iter().any(|&m| {
            let m = &self.modules[m];
            m.library && Some(m.name) == glsl
        });
        for f in files {
            self.add_file(module, f);
        }
        module
    }
    /// Enters the declarations of a file into its module.
    pub(crate) fn add_file(&mut self, module: ModuleId, f: File) {
        let unit = self.units.push(Unit {
            module,
            ast: Shared::new(f.ast),
            tokens: Shared::new(f.tokens),
            options: f.options,
        });
        self.declare_unit(unit, self.modules[module].root);
    }

    /// Enters a declaration that the source does not contain.
    pub fn add_sym(&mut self, data: SymData) -> Sym {
        let s = self.syms.push(data);
        if self.waits_for_program(s) {
            self.terms.decide_later(s);
        }
        self.children
            .get_or_insert_with(data.parent, List::new)
            .push(s);
        if !self.is_open_block(s) || self.has_block_name(s) {
            self.named
                .get_or_insert_with((data.parent, data.name), List::new)
                .push(s);
        }
        s
    }
    /// Whether this is a block without a name for its variable. Its members are found like declarations beside it.
    ///
    /// Its name is only for the host, unless [`World::has_block_name`] says otherwise. So only other buffers may not have it too.
    pub fn is_open_block(&self, s: Sym) -> bool {
        let d = &self.syms[s];
        d.kind == Kind::Block && self.units[d.unit].ast.decls[d.decl].init.is_none()
    }
    /// Whether programs can use the name of a block that names no variable as if it were the variable.
    pub(crate) fn has_block_name(&self, s: Sym) -> bool {
        self.is_open_block(s) && self.dialect_of(s).named_blocks
    }

    /// Enters all declarations of a unit, so that they can be found by name.
    fn declare_unit(&mut self, unit: UnitId, parent: Sym) {
        let ast = self.units[unit].ast.clone();
        if let Some(root) = ast.root {
            for &d in ast.members(ast.decls[root].members) {
                self.declare(unit, &ast, d, parent);
            }
        }
    }
    fn flags_of(&self, unit: UnitId, ast: &Ast, d: DeclId) -> u32 {
        const RECEIVER: u32 = flag::MUTATING | flag::NONMUTATING | flag::CONST_REF | flag::BY_REF;
        let mut f = 0;
        if self.modules[self.units[unit].module].library {
            f |= flag::LIBRARY;
        }
        for m in ast.mods(d) {
            let word = match m.kind {
                ModKind::Word(w) => match w {
                    // The stages of ray tracing exchange such a variable, so no host provides it.
                    // `__global` says the same outside of types, also where `static` would mean that no other file sees it.
                    Word::Static | Word::HitAttribute | Word::Global => flag::STATIC,
                    Word::Extern => flag::EXTERN,
                    Word::Export => flag::EXPORT,
                    Word::Private => flag::PRIVATE,
                    Word::Internal => flag::INTERNAL,
                    Word::Public => flag::PUBLIC,
                    Word::Const | Word::ConstExpr => flag::CONST,
                    Word::Prefix => flag::PREFIX,
                    Word::Postfix => flag::POSTFIX,
                    Word::Override => flag::OVERRIDE,
                    Word::GroupShared => flag::SHARED,
                    Word::Uniform => flag::UNIFORM,
                    Word::Precise => flag::PRECISE,
                    _ => 0,
                },
                ModKind::Attribute if m.name == self.attrs.mutating => flag::MUTATING,
                ModKind::Attribute if m.name == self.attrs.nonmutating => flag::NONMUTATING,
                ModKind::Attribute if m.name == self.attrs.constref => flag::CONST_REF,
                ModKind::Attribute if m.name == self.attrs.by_ref => flag::BY_REF,
                ModKind::Attribute => match crate::glsl::ray_attribute(self.names.get(m.name)) {
                    Some(_) => flag::STATIC,
                    None => 0,
                },
                ModKind::Layout if m.args.is_empty() => {
                    match crate::glsl::ray_space(self.names.get(m.name)) {
                        Some(_) => flag::STATIC,
                        None => 0,
                    }
                }
                _ => 0,
            };
            // Of several words about `this` the first one counts. The others are reported.
            if word & RECEIVER == 0 || f & RECEIVER == 0 {
                f |= word;
            }
        }
        let decl = &ast.decls[d];
        let options = &self.units[unit].options;
        let is_silent = || {
            f & (RECEIVER | flag::STATIC) == 0
                && !ast
                    .mods(d)
                    .iter()
                    .any(|m| crate::words::is_about_this(ast, d, m))
        };
        if options.dialect.mutating_methods
            && options.hlsl
            && decl.kind == DeclKind::Func
            && is_silent()
        {
            f |= flag::MUTATING;
        }
        if !decl.generics.is_empty() {
            f |= flag::HAS_GENERICS;
        }
        if decl.kind == DeclKind::Let {
            f |= flag::LET;
        }
        f
    }
    /// Makes something also visible around the declaration that contains it.
    fn show_around(&mut self, parent: Sym, s: Sym) {
        let (around, name) = (self.syms[parent].parent, self.syms[s].name);
        self.named
            .get_or_insert_with((around, name), List::new)
            .push(s);
        if self.is_open_block(around) {
            self.show_around(around, s);
        }
    }
    /// Enters one declaration and everything in it.
    pub(crate) fn declare(
        &mut self,
        unit: UnitId,
        ast: &Ast,
        d: DeclId,
        parent: Sym,
    ) -> Option<Sym> {
        self.meter.work(1);
        let decl = ast.decls[d];
        let mut flags = self.flags_of(unit, ast, d);
        let in_type = matches!(
            self.kind(parent),
            Kind::Struct | Kind::Class | Kind::Interface | Kind::Extension | Kind::Block
        );
        if in_type && ast.has(d, Word::ReadOnly) {
            // A member of a block of GLSL that a shader only reads.
            flags |= flag::CONST;
        }
        let (mut name, mut span) = (decl.name, decl.name_span);
        let kind = match decl.kind {
            DeclKind::Module | DeclKind::Scope => Kind::Module,
            DeclKind::Namespace => {
                // All parts of a namespace are one declaration.
                let old = self
                    .named_in(parent, name)
                    .iter()
                    .copied()
                    .find(|&s| self.kind(s) == Kind::Namespace);
                if let Some(s) = old {
                    for &m in ast.members(decl.members) {
                        self.declare(unit, ast, m, s);
                    }
                    return Some(s);
                }
                Kind::Namespace
            }
            DeclKind::Struct => Kind::Struct,
            DeclKind::Class => Kind::Class,
            DeclKind::Interface => Kind::Interface,
            DeclKind::Enum => Kind::Enum,
            DeclKind::EnumCase => Kind::Case,
            DeclKind::Extension => Kind::Extension,
            DeclKind::TypeAlias => Kind::Alias,
            DeclKind::AssocType => Kind::Assoc,
            DeclKind::FuncExtension if !self.allows_extensions(unit) => Kind::Other,
            DeclKind::Func | DeclKind::FuncExtension => Kind::Func,
            DeclKind::Ctor => {
                name = self.attrs.ctor;
                Kind::Ctor
            }
            DeclKind::Deinit => {
                if !self.may_end_objects(unit, d, parent) {
                    return None;
                }
                Kind::Func
            }
            DeclKind::Subscript => {
                name = self.attrs.subscript;
                Kind::Subscript
            }
            DeclKind::Property => Kind::Property,
            DeclKind::Get => Kind::Get,
            DeclKind::Set => Kind::Set,
            DeclKind::Ref => Kind::RefGet,
            DeclKind::Var
                if self.kind(parent) == Kind::Struct
                    && flags & flag::STATIC == 0
                    && ast.mods(d).iter().any(|m| m.kind == ModKind::BitField) =>
            {
                Kind::Bits
            }
            DeclKind::Var | DeclKind::Let if in_type && flags & flag::STATIC == 0 => Kind::Field,
            DeclKind::Var | DeclKind::Let => Kind::Global,
            DeclKind::CBuffer | DeclKind::TBuffer | DeclKind::Block => {
                // `cbuffer Name { ... } variable;`
                (name, span) = crate::blocks::variable_name(ast, d).unwrap_or((name, span));
                Kind::Block
            }
            DeclKind::Using => {
                self.usings
                    .get_or_insert_with(parent, List::new)
                    .push((unit, d));
                return None;
            }
            // The names in a capability requirement are not those of declarations.
            DeclKind::Import
            | DeclKind::Include
            | DeclKind::RequireCapability
            | DeclKind::ModuleName
            | DeclKind::Implementing => {
                return None;
            }
            // Only the library can say what the hardware has.
            DeclKind::Semantic => {
                if flags & flag::LIBRARY != 0 {
                    self.semantics.insert(name, (unit, d));
                }
                return None;
            }
            DeclKind::GlobalTypeParam if self.kind(parent) != Kind::Module => {
                let what = text!(
                    "'type_param {}' has to stand outside of functions and types",
                    self.name(name)
                );
                let help = "move it there, or give the function or type a generic parameter";
                self.diags.push(Diag::error(30305, span, what).help(help));
                return None;
            }
            _ => Kind::Other,
        };
        if self.kind(parent) == Kind::Interface
            && matches!(kind, Kind::Assoc | Kind::Other)
            && decl.kind != DeclKind::FuncExtension
        {
            self.declare_constraints(unit, ast, d, parent, flags);
            // Modifiers in front of nothing still have to be checked.
            if kind == Kind::Other && ast.decls[d].kind != DeclKind::Modifiers {
                return None;
            }
        }
        let index = match kind {
            Kind::Field | Kind::Case => {
                // The one before is near the end, so this does not grow with the type.
                let mut others = self.children_of(parent).iter().rev();
                let before = others.find(|&&c| self.kind(c) == kind);
                before.map_or(0, |&c| self.syms[c].index + 1)
            }
            _ => 0,
        };
        let s = self.add_sym(SymData {
            kind,
            name,
            parent,
            unit,
            decl: d,
            index,
            span,
            flags,
        });
        if self.is_open_block(parent) && !matches!(kind, Kind::Ctor | Kind::Subscript | Kind::Other)
        {
            self.show_around(parent, s);
        }
        self.has_classes |= kind == Kind::Class;
        match kind {
            Kind::Extension => {
                self.new_extensions.push(s);
                let m = self.units[unit].module;
                self.modules[m].has_extensions = true;
                self.modules[m].has_general |= !decl.generics.is_empty();
            }
            // The cases of an enum without a name, or of one that asks for it, are found like variables beside it.
            Kind::Case if self.is_unscoped(parent) => self.show_around(parent, s),
            Kind::Enum | Kind::Class => {
                // Every enum conforms to the library's interface for enums without saying so, and every class to the one for classes.
                self.add_sym(SymData {
                    kind: Kind::Base,
                    name: Name::NONE,
                    parent: s,
                    unit,
                    decl: d,
                    index: u32::MAX,
                    span: decl.name_span,
                    flags: flags | flag::MADE,
                });
            }
            _ => {}
        }
        let comes_with_image = self.modules[self.units[unit].module].image.is_some();
        if flags & flag::LIBRARY == 0 {
            self.node_marks(ast, d, s);
            self.note_number(ast, d, s);
        }
        if flags & flag::LIBRARY != 0 || comes_with_image {
            self.library_marks(ast, d, s);
        }
        self.note_role(ast, d, s);
        if matches!(kind, Kind::Func) {
            self.note_offers(ast, d, s);
        }
        if decl.kind == DeclKind::Modifiers {
            for &e in ast.args(decl.bases) {
                if let Expr::Name(n) = ast.exprs[e] {
                    self.invariant.insert((parent, n));
                }
            }
            return Some(s);
        }
        for (i, &b) in crate::query::bases_in(ast, d).iter().enumerate() {
            self.add_sym(SymData {
                kind: Kind::Base,
                name: Name::NONE,
                parent: s,
                unit,
                decl: d,
                index: i as u32,
                span: ast.expr_spans[b],
                flags: flags & flag::LIBRARY,
            });
        }
        for &m in ast.members(decl.members) {
            self.declare(unit, ast, m, s);
        }
        if matches!(kind, Kind::Property | Kind::Subscript) && self.accessors(s).is_empty() {
            // Without accessors the value can be read.
            self.add_sym(SymData {
                kind: Kind::Get,
                name: Name::NONE,
                parent: s,
                unit,
                decl: d,
                index: 0,
                span: decl.name_span,
                flags,
            });
        }
        Some(s)
    }
    /// The language version of the file that contains a declaration.
    pub fn version_of(&self, s: Sym) -> u32 {
        self.units[self.syms[s].unit].options.version
    }
    /// The rules that the host has asked for in that file.
    pub(crate) fn dialect_of(&self, s: Sym) -> slag_syntax::Dialect {
        self.units[self.syms[s].unit].options.dialect
    }
    pub(crate) fn is_unscoped(&self, s: Sym) -> bool {
        let d = &self.syms[s];
        d.name.is_none()
            || self.units[d.unit]
                .ast
                .attr(d.decl, self.attrs.unscoped)
                .is_some()
    }
    /// Enters the constraints in `where` clauses, which belong to the interface and not to the associated type that they follow.
    fn declare_constraints(&mut self, unit: UnitId, ast: &Ast, d: DeclId, parent: Sym, flags: u32) {
        for (i, (w, _)) in crate::equal::constraints_in(ast, d).iter().enumerate() {
            match w.kind {
                WhereKind::Conforms => {}
                WhereKind::Equal => self.equal_constraints += 1,
                _ => {
                    self.diags.push(slag_base::Diag::unsupported(
                        w.span,
                        "this kind of constraint in an interface",
                        "write the constraint at the functions that need it",
                    ));
                    continue;
                }
            }
            self.add_sym(SymData {
                kind: Kind::Constraint,
                name: Name::NONE,
                parent,
                unit,
                decl: d,
                index: i as u32,
                span: w.span,
                flags: flags & flag::LIBRARY,
            });
        }
    }
    /// Reads the attributes by which the core library names what it is.
    fn library_marks(&mut self, ast: &Ast, d: DeclId, s: Sym) {
        for m in ast.mods(d) {
            if m.kind != ModKind::Attribute {
                continue;
            }
            let text = ast.args(m.args).first().and_then(|&e| match ast.exprs[e] {
                slag_syntax::Expr::Str(n) => Some(n),
                _ => None,
            });
            let Some(text) = text else { continue };
            if m.name == self.attrs.magic {
                // These two are structs like any other, which are only asked for by what they are.
                if !matches!(self.names.get(text), "null_differential" | "boxed") {
                    self.magic.insert(s, text);
                }
                let term = match self.names.get(text) {
                    "void" => Some(TermId::VOID),
                    "string" => Some(TermId::STRING),
                    "none" => Some(TermId::NONE),
                    "null" => Some(TermId::NULL),
                    "intptr_t" => Some(TermId::INT_PTR),
                    "uintptr_t" => Some(TermId::UINT_PTR),
                    n => Scalar::ALL
                        .into_iter()
                        .find(|s| s.name() == n)
                        .map(TermId::scalar),
                };
                if let Some(term) = term {
                    self.builtin.insert(s, term);
                }
                let k = &mut self.known;
                let slot = match self.names.get(text) {
                    "vector" => Some(&mut k.vector),
                    "matrix" => Some(&mut k.matrix),
                    "array" => Some(&mut k.array),
                    "coopvec" => Some(&mut k.coop_vec),
                    "ptr" => Some(&mut k.ptr),
                    "optional" => Some(&mut k.optional),
                    "tuple" => Some(&mut k.tuple),
                    "result" => Some(&mut k.result),
                    "cbuffer" => Some(&mut k.constant_buffer),
                    "storage" => Some(&mut k.storage_block),
                    "tbuffer" => Some(&mut k.texture_buffer),
                    "block" => Some(&mut k.parameter_block),
                    "descriptor" => Some(&mut k.descriptor_handle),
                    "reference" => Some(&mut k.reference),
                    "intptr_t" => Some(&mut k.int_ptr),
                    "uintptr_t" => Some(&mut k.uint_ptr),
                    "enum" => Some(&mut k.enum_type),
                    "class" => Some(&mut k.class_type),
                    "func" => Some(&mut k.func),
                    "differentiable" => Some(&mut k.differentiable),
                    "hashable" => Some(&mut k.hashable),
                    "differentiable_ptr" => Some(&mut k.differentiable_ptr),
                    "default_initializable" => Some(&mut k.default_initializable),
                    "pair" => Some(&mut k.pair),
                    "ptr_pair" => Some(&mut k.ptr_pair),
                    "context" => Some(&mut k.context),
                    "context_of" => Some(&mut k.context_of),
                    "kept" => Some(&mut k.kept),
                    "boxed" => Some(&mut k.boxed),
                    "null_differential" => Some(&mut k.null_differential),
                    "derivative_inside" => Some(&mut k.derivative_inside),
                    "open_length" => Some(&mut k.open_length),
                    "matrix_layout" => Some(&mut k.matrix_layout),
                    "layout" => Some(&mut k.layout),
                    "rules scalar" => Some(&mut k.scalar_layout),
                    "rules std140" => Some(&mut k.std140_layout),
                    "rules std430" => Some(&mut k.std430_layout),
                    "rules glsl" => Some(&mut k.glsl_layout),
                    "string" => Some(&mut k.string),
                    "outlet vertices" => Some(&mut k.vertices),
                    "outlet indices" => Some(&mut k.indices),
                    "outlet primitives" => Some(&mut k.primitives),
                    "both" => Some(&mut k.both),
                    "both_proof" => Some(&mut k.both_proof),
                    "integer" => Some(&mut k.integer),
                    "floating" => Some(&mut k.float),
                    "arithmetic" => Some(&mut k.arithmetic),
                    "logical" => Some(&mut k.logical),
                    "builtin" => Some(&mut k.builtin),
                    n => Scalar::ALL
                        .iter()
                        .position(|s| s.name() == n)
                        .map(|i| &mut k.scalar[i]),
                };
                if let Some(slot) = slot {
                    *slot = s;
                }
            } else if m.name == self.attrs.op {
                match slag_ir::parse::parse_op(self.names.get(text)) {
                    Some(op) => _ = self.ops.insert(s, op),
                    None => self.diags.push(slag_base::Diag::new(
                        slag_base::Severity::Error,
                        slag_base::Code::INTERNAL,
                        m.span,
                        "unknown instruction in the core library",
                    )),
                }
            }
        }
    }
}
