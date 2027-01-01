//! What the words before a declaration are about, and before which declarations they mean something.
//!
//! This is the only place that knows it. The parser takes the meaning from words that upstream overlooks, and the checks report the others.

use crate::ast::*;

/// What a word is about, which decides where it may stand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum About {
    /// How a function takes a parameter. A shader can also exchange global variables like that.
    Passing,
    /// The same for the words that only parameters can have.
    Reference,
    /// Values between stages.
    Stages,
    Host,
    Group,
    /// Memory that threads see at the same time.
    Memory,
    /// The same for the words that parts of such memory can have as well.
    Coherence,
    /// Variables that the stages of ray tracing exchange.
    Rays,
    Functions,
    Methods,
    Globals,
    Variables,
    /// Variables and functions.
    Values,
    /// Interfaces, and variables whose type is one.
    Interfaces,
    Imports,
}

impl About {
    /// `None` for words that are checked where more is known, or that may stand before everything that has a name.
    pub fn of(w: Word) -> Option<About> {
        use Word::*;
        Some(match w {
            In | Out | InOut | Ref | Borrow | ConstRef => About::Passing,
            RefReadOnly | RefWriteOnly => About::Reference,
            NoInterpolation | NoPerspective | Linear | Sample | Centroid | PerVertex => {
                About::Stages
            }
            Uniform | DynamicUniform => About::Host,
            GroupShared => About::Group,
            Volatile | Restrict | ReadOnly | WriteOnly => About::Memory,
            Coherent | GloballyCoherent => About::Coherence,
            HitAttribute => About::Rays,
            Inline | Prefix | Postfix => About::Functions,
            Override => About::Methods,
            Global => About::Globals,
            RowMajor | ColumnMajor | Shared => About::Variables,
            Const | ConstExpr | Static | Precise | HighP | MediumP | LowP => About::Values,
            Dyn => About::Interfaces,
            Exported => About::Imports,
            _ => return None,
        })
    }
    /// What a message says after the word.
    pub fn text(self) -> &'static str {
        match self {
            About::Passing | About::Reference => "says how a function takes a parameter",
            About::Stages => "says how a value gets from one stage to the next",
            About::Host => "says that the host sets a value",
            About::Group => "is about global variables, which the threads of a group can share",
            About::Memory | About::Coherence => {
                "is about memory that other threads see at the same time"
            }
            About::Rays => "is about 'static' variables, which the stages of ray tracing exchange",
            About::Functions => "is about functions",
            About::Methods => "is about methods of types",
            About::Globals => "is about variables outside of functions and types",
            About::Variables => "is about variables",
            About::Values => "is about variables and functions",
            About::Interfaces => "is about interfaces and variables whose type is one",
            About::Imports => "is about 'import'",
        }
    }
}

/// The attributes that upstream ignores as a whole unless they have as many arguments, with the fewest and the most. Of the others, it reads the first ones.
///
/// Where the fewest are none, leaving them out is an error of its own.
const EXACT: [(&str, usize, usize); 8] = [
    ("OverloadRank", 1, 1),
    ("__GLSLRequireShaderInputParameter", 0, 1),
    ("anyValueSize", 0, 1),
    ("vk::binding", 0, 2),
    ("vk::index", 0, 1),
    ("vk::input_attachment_index", 0, 1),
    ("vk::location", 0, 1),
    ("vk::offset", 0, 1),
];

/// The attributes that name a function. Upstream ignores them when a size such as `sizeof(int)` stands there, but no other number.
const NAMING: [&str; 3] = [
    "BackwardDerivative",
    "ForwardDerivative",
    "PrimalSubstitute",
];

/// Whether upstream reads an attribute with these arguments.
pub(crate) fn reads_attribute(ast: &Ast, name: &str, args: &[ExprId]) -> bool {
    let is_size = args.first().is_some_and(|&e| {
        use Special::{AlignOf, CountOf, SizeOf};
        let what = match ast.exprs[e] {
            Expr::Special { what, .. } => Some(what),
            _ => None,
        };
        matches!(what, Some(SizeOf | AlignOf | CountOf))
    });
    let exact = EXACT.iter().find(|a| a.0 == name);
    exact.is_none_or(|&(_, least, most)| (least..=most).contains(&args.len()))
        && !(is_size && NAMING.contains(&name))
}

/// A declaration and what it stands in.
#[derive(Clone, Copy, Debug)]
pub struct WordPlace {
    kind: DeclKind,
    around: DeclKind,
    is_static: bool,
    has_value: bool,
    /// GLSL lets more declarations say something about memory.
    is_glsl: bool,
    /// What it stands in is a struct inside of a block.
    is_deep: bool,
}

impl WordPlace {
    pub fn of(ast: &Ast, d: DeclId, is_glsl: bool) -> WordPlace {
        let around = |d: DeclId| ast.decls[d].parent;
        let kind = |d: Option<DeclId>| d.map_or(DeclKind::Module, |d| ast.decls[d].kind);
        let parent = around(d);
        WordPlace {
            kind: ast.decls[d].kind,
            around: kind(parent),
            is_static: ast.has(d, Word::Static),
            has_value: ast.decls[d].init.is_some(),
            is_glsl,
            is_deep: is_block(kind(parent.and_then(around))),
        }
    }
    fn is_plain_variable(self) -> bool {
        matches!(self.kind, DeclKind::Var | DeclKind::Let)
    }
    fn is_variable(self) -> bool {
        use DeclKind::*;
        matches!(self.kind, Var | Let | Param | CBuffer | TBuffer)
    }
    fn is_function(self) -> bool {
        use DeclKind::*;
        matches!(
            self.kind,
            Func | Ctor | Deinit | Subscript | Get | Set | Ref
        )
    }
    fn is_global(self) -> bool {
        matches!(self.around, DeclKind::Module | DeclKind::Namespace)
    }
    fn is_in_type(self) -> bool {
        use DeclKind::*;
        matches!(self.around, Struct | Class | Interface | Enum | Extension)
            || is_block(self.around)
    }
    /// Whether it is a variable of a function, also a `static` one.
    pub fn is_local(self) -> bool {
        self.is_plain_variable() && !self.is_global() && !self.is_in_type()
    }
    /// Whether a word means something here.
    pub fn allows(self, w: Word) -> bool {
        let Some(about) = About::of(w) else {
            return true;
        };
        let is_param = self.kind == DeclKind::Param;
        let is_global = self.is_variable() && !is_param && self.is_global();
        let is_field =
            self.is_variable() && (self.around == DeclKind::Struct || is_block(self.around));
        let is_known = self.text().is_some();
        match about {
            About::Memory | About::Coherence if self.is_glsl => {
                !self.is_plain_variable() || !self.is_local() && !self.is_deep
            }
            // Which parameters are images, the only ones that can have the words, is not known yet.
            About::Memory => is_block(self.kind) || is_global || is_param && w != Word::Volatile,
            About::Coherence => is_block(self.kind) || self.is_plain_variable() && !self.is_local(),
            About::Interfaces => self.kind == DeclKind::Interface || self.is_variable(),
            // Elsewhere the host provides what is not `static`. In GLSL such a word is enough.
            About::Rays => {
                let is_own = self.is_static || self.is_glsl && self.is_global();
                self.is_plain_variable() && is_own || !is_known
            }
            _ if !is_known => true,
            About::Passing => is_param || is_global,
            About::Reference => is_param,
            About::Stages | About::Host => is_param || is_global || is_field,
            // An interface asks for a value, and the type that has it says where it is.
            About::Group => {
                let is_shared = self.is_static && self.around != DeclKind::Interface;
                is_param || is_global || self.is_variable() && is_shared
            }
            About::Functions => self.is_function(),
            About::Methods => {
                self.is_function() && self.is_in_type() && self.kind != DeclKind::Subscript
            }
            About::Globals => self.is_plain_variable() && self.is_global(),
            About::Variables => self.is_variable(),
            About::Values => self.is_variable() || self.is_function(),
            About::Imports => false,
        }
    }
    /// Whether upstream lets a word through that means nothing here. `is_shared` says that it stands before several declarations at once.
    ///
    /// Upstream asks what a word is about only when it stands before one declaration.
    pub fn overlooks(self, w: Word, is_shared: bool) -> bool {
        use DeclKind::*;
        match w {
            Word::RowMajor | Word::ColumnMajor if matches!(self.kind, Struct | Class | Enum) => {
                true
            }
            // Upstream reads it like an attribute without a place of its own.
            Word::HitAttribute => true,
            Word::Global if self.is_variable() => true,
            // Other checks find the word in spite of that, among the members of a type and at a value.
            Word::Override if self.is_in_type() => false,
            Word::GroupShared if self.has_value => false,
            _ => is_shared,
        }
    }
    /// What the declaration is, or `None` when only a few words are wrong before it.
    pub fn text(self) -> Option<&'static str> {
        use DeclKind::*;
        Some(match self.kind {
            Var | Let if self.is_global() => "a global variable",
            Var | Let if self.around == Interface => "a member of an interface",
            Var | Let if self.is_in_type() => "a field",
            Var | Let => "a variable of a function",
            Param => "a parameter",
            CBuffer | TBuffer => "a constant buffer",
            Func if self.is_in_type() => "a method",
            Func => "a function",
            Ctor => "a constructor",
            Deinit => "a destructor",
            Subscript => "a subscript",
            Property => "a property",
            Get | Set | Ref => "an accessor",
            Struct => "a struct",
            Class => "a class",
            Interface => "an interface",
            Enum => "an enum",
            Extension => "an extension",
            TypeAlias => "a name for a type",
            AssocType => "an associated type",
            Namespace => "a namespace",
            _ => return None,
        })
    }
    /// How to get what a word that means nothing here was written for.
    pub fn help(self, w: Word) -> &'static str {
        use DeclKind::*;
        match About::of(w) {
            Some(About::Passing | About::Reference)
                if w != Word::In && self.is_in_type() && self.is_variable() =>
            {
                "a pointer such as 'T*' can refer to a value that is somewhere else"
            }
            Some(About::Group | About::Host) if self.is_local() => {
                "declare it outside of the function"
            }
            Some(About::Memory | About::Coherence) if self.kind == Param => {
                "write it at the declaration of the resource that is passed"
            }
            Some(About::Memory | About::Coherence) if self.is_variable() && self.is_in_type() => {
                "write it at a resource outside of the type"
            }
            Some(About::Rays) if self.is_plain_variable() && self.is_global() => {
                "write 'static' as well, or remove it if the host sets the variable"
            }
            Some(About::Interfaces) => {
                "write it before an interface or before the type of a variable"
            }
            Some(About::Variables)
                if matches!(w, Word::RowMajor | Word::ColumnMajor)
                    && matches!(self.kind, Struct | Class | Enum) =>
            {
                "write it before the matrices that it is about"
            }
            _ => "remove it",
        }
    }
}

impl Ast {
    /// Takes the meaning from those of the first `count` modifiers of a declaration that upstream overlooks there.
    pub(crate) fn overlook_words(
        &mut self,
        d: DeclId,
        count: usize,
        is_shared: bool,
        is_glsl: bool,
    ) {
        let place = WordPlace::of(self, d, is_glsl);
        for m in self.decls[d].mods.iter().take(count) {
            let m = &mut self.mods[m];
            if let ModKind::Word(w) = m.kind
                && !place.allows(w)
                && place.overlooks(w, is_shared)
            {
                m.kind = ModKind::Idle(w);
            }
        }
    }
}

fn is_block(kind: DeclKind) -> bool {
    matches!(
        kind,
        DeclKind::CBuffer | DeclKind::TBuffer | DeclKind::Block
    )
}
