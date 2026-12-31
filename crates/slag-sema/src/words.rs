//! Words before a declaration that mean nothing there, say the same twice, or contradict each other.

use crate::check::Fx;
use crate::world::*;
use slag_base::{Diag, List, Map, Name, Range, Span, Text, text};
use slag_ir::{Sym, TermId};
use slag_syntax::{Ast, DeclId, DeclKind, ModId, ModKind, Modifier, Word};

/// What a word is about, which decides where it may stand.
#[derive(Clone, Copy, PartialEq, Eq)]
enum About {
    /// How a function takes a parameter. A shader can also exchange global variables like that.
    Passing,
    /// The same for the words that only parameters can have.
    Reference,
    /// Values between stages.
    Stages,
    Host,
    Group,
    Functions,
    Methods,
    Variables,
    /// Variables and functions.
    Values,
    Imports,
}

fn about(w: Word) -> Option<About> {
    use Word::*;
    Some(match w {
        In | Out | InOut | Ref | Borrow | ConstRef => About::Passing,
        RefReadOnly | RefWriteOnly => About::Reference,
        NoInterpolation | NoPerspective | Linear | Sample | Centroid | PerVertex => About::Stages,
        Uniform | DynamicUniform => About::Host,
        GroupShared => About::Group,
        Inline | Prefix | Postfix => About::Functions,
        Override => About::Methods,
        Global | RowMajor | ColumnMajor | Shared => About::Variables,
        Const | ConstExpr | Static | Precise | HighP | MediumP | LowP => About::Values,
        Exported => About::Imports,
        // Others are checked where more is known, or may stand before everything that has a name.
        _ => return None,
    })
}

impl About {
    /// What a message says after the word.
    fn text(self) -> &'static str {
        match self {
            About::Passing | About::Reference => "says how a function takes a parameter",
            About::Stages => "says how a value gets from one stage to the next",
            About::Host => "says that the host sets a value",
            About::Group => "is about global variables, which the threads of a group can share",
            About::Functions => "is about functions",
            About::Methods => "is about methods of types",
            About::Variables => "is about variables",
            About::Values => "is about variables and functions",
            About::Imports => "is about 'import'",
        }
    }
}

/// A declaration and what it stands in.
#[derive(Clone, Copy)]
struct Place {
    kind: DeclKind,
    around: Kind,
    is_static: bool,
}

impl Place {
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
        matches!(self.around, Kind::Module | Kind::Namespace)
    }
    fn is_in_type(self) -> bool {
        self.around.has_members()
    }
    /// Whether a word that has no meaning here is let through, because programs that upstream compiles have it.
    fn ignores(self, w: Word) -> bool {
        use DeclKind::*;
        matches!(w, Word::RowMajor | Word::ColumnMajor)
            && matches!(self.kind, Struct | Class | Enum)
    }
    fn allows(self, about: About) -> bool {
        let is_param = self.kind == DeclKind::Param;
        let is_global = self.is_variable() && self.is_global();
        let is_field = self.is_variable() && matches!(self.around, Kind::Struct | Kind::Block);
        match about {
            About::Passing => is_param || is_global,
            About::Reference => is_param,
            About::Stages | About::Host => is_param || is_global || is_field,
            // An interface asks for a value, and the type that has it says where it is.
            About::Group => {
                let is_shared = self.is_static && self.around != Kind::Interface;
                is_param || is_global || self.is_variable() && is_shared
            }
            About::Functions => self.is_function(),
            About::Methods => {
                self.is_function() && self.is_in_type() && self.kind != DeclKind::Subscript
            }
            About::Variables => self.is_variable(),
            About::Values => self.is_variable() || self.is_function(),
            About::Imports => false,
        }
    }
    /// What the declaration is, or `None` when it has no words that this file knows about.
    fn text(self) -> Option<&'static str> {
        use DeclKind::*;
        Some(match self.kind {
            Var | Let if self.is_global() => "a global variable",
            Var | Let if self.around == Kind::Interface => "a member of an interface",
            Var | Let if self.is_in_type() || self.around == Kind::Block => "a field",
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
    fn help(self, w: Word, about: About) -> &'static str {
        let is_local = matches!(self.kind, DeclKind::Var | DeclKind::Let)
            && !self.is_global()
            && !self.is_in_type();
        match about {
            About::Passing | About::Reference
                if w != Word::In && self.is_in_type() && self.is_variable() =>
            {
                "a pointer such as 'T*' can refer to a value that is somewhere else"
            }
            About::Group | About::Host if is_local => "declare it outside of the function",
            _ => "remove it",
        }
    }
}

/// Words and attributes of which a declaration can have only one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Group {
    /// The group with this word, and the first of its words.
    Word(u8),
    Attribute(Name),
}

/// Attributes that may stand only once, although other ones may be repeated.
const ONCE: [&str; 2] = ["numthreads", "vk::offset"];

impl World {
    fn group_of(&self, m: &Modifier) -> Option<Group> {
        use Word::*;
        let w = match m.kind {
            ModKind::Word(w) => w,
            ModKind::Attribute if m.name == self.attrs.unscoped => EnumClass,
            ModKind::Attribute => {
                let name = self.names.get(m.name);
                return ONCE.contains(&name).then_some(Group::Attribute(m.name));
            }
            _ => return None,
        };
        let first = match w {
            Out | InOut | Ref | RefReadOnly | RefWriteOnly | Borrow | ConstRef => Out,
            Static | Global | Uniform => Static,
            NoInterpolation | NoPerspective | Linear | PerVertex => Linear,
            Sample | Centroid => Sample,
            Prefix | Postfix => Prefix,
            Builtin | Public | Private | Internal => Public,
            HighP | MediumP | LowP => HighP,
            In | Const | ConstExpr | Precise | Inline | Export | Exported | ExternCpp
            | GroupShared | Shared | Volatile | RowMajor | ColumnMajor | EnumClass => w,
            _ => return None,
        };
        Some(Group::Word(first as u8))
    }
    /// Whether a method is marked with `override`. Nothing else can be, which is an error of its own.
    pub(crate) fn is_override(&self, s: Sym) -> bool {
        use Kind::*;
        self.has(s, flag::OVERRIDE) && matches!(self.kind(s), Func | Ctor | Get | Set | RefGet)
    }
    /// Reports words that a declaration cannot have, and those that do not go together.
    ///
    /// `around` is the kind of what the declaration stands in.
    pub(crate) fn check_words(&mut self, ast: &Ast, around: Kind, d: DeclId) {
        let mods = ast.mods(d);
        if mods.is_empty() {
            return;
        }
        let place = Place {
            kind: ast.decls[d].kind,
            around,
            is_static: ast.has(d, Word::Static),
        };
        let Some(what) = place.text() else {
            return;
        };
        let mut seen: Map<Group, Modifier> = Map::new();
        for m in mods {
            if let ModKind::Word(w) = m.kind
                && let Some(about) = about(w)
                && !place.allows(about)
            {
                if is_for_variables(ast, d, m) {
                    continue;
                }
                match place.ignores(w) {
                    true => self.ignore_word(w, m.span, about, what),
                    false => self.refuse_word(w, m.span, about, what, place.help(w, about)),
                }
                continue;
            }
            if is_about_this(ast, d, m) {
                continue;
            }
            if let Some(group) = self.group_of(m)
                && let Some(other) = seen.insert(group, *m)
            {
                match m.kind == ModKind::Word(Word::EnumClass) {
                    // The word is a part of how the enum is written, so the attribute is the one to remove.
                    true => self.report_both(m, &other),
                    false => self.report_both(&other, m),
                }
            }
        }
        if place.allows(About::Group) {
            self.check_shared_value(ast, d);
        }
        self.check_static_buffer(ast, d);
        // `const __ref` is the old way to write `__ref_readonly`, so this says twice how the parameter is passed.
        if place.kind == DeclKind::Param {
            let find = |words: &[Word]| {
                let is_it = |m: &&Modifier| words.iter().any(|&w| m.kind == ModKind::Word(w));
                mods.iter().find(is_it)
            };
            let reference = find(&[Word::RefReadOnly, Word::RefWriteOnly]);
            let constant = find(&[Word::Const]);
            if let (Some(a), Some(b)) = (constant, reference) {
                match a.span.start < b.span.start {
                    true => self.report_both(a, b),
                    false => self.report_both(b, a),
                }
            }
            if let (Some(a), Some(b)) = (constant, find(&[Word::Out, Word::InOut])) {
                let what = "a function writes to this parameter, so it cannot be 'const'";
                let d = Diag::error(31232, a.span, what)
                    .label(b.span, "this says that the function writes to it")
                    .help("remove 'const', or pass the parameter with 'in'");
                self.diags.push(d.fix(a.span, ""));
            }
        }
    }
    /// Reports the words for references that the library has for itself.
    pub(crate) fn check_reference_words(&mut self, unit: UnitId, ast: &Ast, p: DeclId) {
        let options = &self.units[unit].options;
        if options.library || options.experimental {
            return;
        }
        for m in ast.mods(p) {
            let (word, other) = match m.kind {
                ModKind::Word(Word::RefReadOnly) => ("__ref_readonly", "__constref"),
                ModKind::Word(Word::RefWriteOnly) => ("__ref_writeonly", "out"),
                _ => continue,
            };
            let what = text!("'{word}' is for the core library, and it can change");
            let help = text!("write '{other}', or allow it with '-experimental-feature'");
            self.diags.push(
                Diag::error(30133, m.span, what)
                    .help(help)
                    .fix(m.span, other),
            );
        }
    }
    /// Reports a value for memory that all threads of a group share, which none of them could write first.
    fn check_shared_value(&mut self, ast: &Ast, d: DeclId) {
        let decl = &ast.decls[d];
        if decl.init.is_none() || decl.kind == DeclKind::Param || !ast.has(d, Word::GroupShared) {
            return;
        }
        let name = self.name(decl.name);
        let what = text!("'{name}' is 'groupshared', so it cannot have an initial value");
        let help = "remove the value, and let one thread write it before 'GroupMemoryBarrierWithGroupSync()'";
        self.diags
            .push(Diag::error(30623, decl.name_span, what).help(help));
    }
    /// Reports a `cbuffer` that would be a variable, although only the host can say where it is.
    fn check_static_buffer(&mut self, ast: &Ast, d: DeclId) {
        let decl = &ast.decls[d];
        let is_buffer = matches!(decl.kind, DeclKind::CBuffer | DeclKind::TBuffer);
        if !is_buffer || !ast.has(d, Word::Static) {
            return;
        }
        // A constant has no value from the host at all.
        let code = match ast.has(d, Word::Const) {
            true => 31225,
            false => 30076,
        };
        let what = text!(
            "'{}' cannot be 'static', because the host binds the buffer",
            self.name(decl.name)
        );
        let help = "remove 'static', or declare the members as 'static' variables outside of it";
        self.diags
            .push(Diag::error(code, decl.name_span, what).help(help));
    }
    /// Reports `row_major` and `column_major` before a type without matrices.
    pub(crate) fn check_matrix_words(&mut self, cx: GenericsId, ast: &Ast, d: DeclId, ty: TermId) {
        // Other declarations cannot have the words at all.
        if !matches!(ast.decls[d].kind, DeclKind::Var | DeclKind::Func) {
            return;
        }
        for m in ast.mods(d) {
            self.check_matrix_word(cx, m, ty);
        }
    }
    pub(crate) fn check_matrix_word(&mut self, cx: GenericsId, m: &Modifier, ty: TermId) {
        let ModKind::Word(w @ (Word::RowMajor | Word::ColumnMajor)) = m.kind else {
            return;
        };
        let mut elem = ty;
        while let Some((e, _)) = self.as_array(elem) {
            elem = e;
        }
        if elem.is_error() || self.as_matrix(elem).is_some() {
            return;
        }
        let help = match self.shape(elem) {
            Some(_) => "remove it",
            None => "remove it, or write it before the matrices that the type contains",
        };
        let what = text!(
            "'{}' says how a matrix lies in memory, but '{}' is no matrix",
            w.text(),
            self.show_there(cx, elem)
        );
        self.diags
            .push(Diag::error(39026, m.span, what).help(help).fix(m.span, ""));
    }
    fn ignore_word(&mut self, w: Word, at: Span, about: About, what: &str) {
        let what = text!(
            "'{}' {}, so it does nothing at {what}",
            w.text(),
            about.text()
        );
        let d = Diag::warning(31201, at, what);
        self.diags.push(
            d.help("write it before the matrices that it is about")
                .fix(at, ""),
        );
    }
    fn refuse_word(&mut self, w: Word, at: Span, about: About, what: &str, help: &str) {
        let what = text!(
            "'{}' {}, so it is not allowed at {what}",
            w.text(),
            about.text()
        );
        let d = Diag::error(31201, at, what).help(help);
        self.diags.push(d.fix(at, ""));
    }
    /// Reports that two words, of which `last` comes later, cannot stand together.
    pub(crate) fn report_both(&mut self, first: &Modifier, last: &Modifier) {
        let name = |m: &Modifier| match m.kind {
            ModKind::Attribute => text!("'[{}]'", self.name(m.name)),
            ModKind::Word(w) => text!("'{}'", w.text()),
            _ => text!("'{}'", self.name(m.name)),
        };
        let (a, b) = (name(first), name(last));
        let (what, help): (Text, _) = match a == b {
            true => (text!("{a} is written twice"), "remove one of them"),
            false => (
                text!("{a} and {b} say two different things"),
                "keep only one of them",
            ),
        };
        let (a, b) = (self.mark_span(first), self.mark_span(last));
        let d = Diag::error(31202, b, what).label(a, "this is the other one");
        self.diags.push(d.help(help));
    }
}

impl Fx<'_> {
    /// Reports words before a type inside of another type, which are about how a function takes a value.
    pub(crate) fn refuse_passing(&mut self, mods: Range<ModId>) {
        for m in List::from(self.ast.mods.slice(mods)) {
            if let ModKind::Word(w) = m.kind
                && about(w) == Some(About::Passing)
            {
                self.refuse_at_type(&m, w);
            }
        }
    }
    /// Reports other words before a type that are about a declaration. What `const` means there is reported on its own.
    pub(crate) fn refuse_words(&mut self, mods: Range<ModId>) {
        use Word::*;
        for m in List::from(self.ast.mods.slice(mods)) {
            let ModKind::Word(w) = m.kind else {
                continue;
            };
            if w == Volatile {
                // Later versions do not have the word at all, which is reported already.
                if self.ast.version < 2026 {
                    let mut d = Diag::error(20019, m.span, "'volatile' cannot be a part of a type");
                    if let Some(next) = self.w.sources.token_after(m.span) {
                        d = d.label(next, "'volatile' is about this type");
                    }
                    self.report(d.help("use 'Atomic<T>' for a number that several threads change"));
                }
                continue;
            }
            let is_part = matches!(
                w,
                Unorm | Snorm | NoDiff | RowMajor | ColumnMajor | Const | Unsigned | Signed
            );
            if !is_part && about(w) != Some(About::Passing) {
                self.refuse_at_type(&m, w);
            }
        }
    }
    fn refuse_at_type(&mut self, m: &Modifier, w: Word) {
        let what = text!(
            "'{}' belongs to a declaration, so it cannot be a part of a type",
            w.text()
        );
        let help = match about(w) {
            Some(About::Passing) => "remove it, because only a parameter can have it",
            _ => "remove it, and write it before the declaration that needs it",
        };
        self.report(Diag::error(31201, m.span, what).help(help).fix(m.span, ""));
    }
}

/// Whether a word is the `const` after the parameters of a function, which is about `this`. The one before the function is not.
pub(crate) fn is_about_this(ast: &Ast, d: DeclId, m: &Modifier) -> bool {
    let decl = &ast.decls[d];
    let is_variable = matches!(decl.kind, DeclKind::Var | DeclKind::Let | DeclKind::Param);
    m.kind == ModKind::Word(Word::Const)
        && !is_variable
        && m.span.start > decl.name_span.start
        && !decl.name_span.is_unknown()
}

/// Whether a word before a type belongs to the variables after its `}`, as in `static struct S { int x; } a;`.
pub(crate) fn is_for_variables(ast: &Ast, d: DeclId, m: &Modifier) -> bool {
    let is_type = |d: DeclId| {
        use DeclKind::*;
        matches!(ast.decls[d].kind, Struct | Class | Enum)
    };
    is_type(d)
        && ast.decls.ids().any(|other| {
            !is_type(other) && ast.mods(other).iter().any(|o| o.span.start == m.span.start)
        })
}
