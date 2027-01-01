//! Words before a declaration that mean nothing there, say the same twice, or contradict each other.

use crate::check::Fx;
use crate::world::*;
use slag_base::{Code, Diag, List, Map, Name, Range, Severity, Span, Text, text};
use slag_ir::{Sym, TermId};
use slag_syntax::{About, Ast, DeclId, DeclKind, ModId, ModKind, Modifier, Word, WordPlace};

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
            ModKind::Word(w) | ModKind::Idle(w) => w,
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
    pub(crate) fn check_words(&mut self, unit: UnitId, ast: &Ast, d: DeclId) {
        let mods = ast.mods(d);
        if mods.is_empty() {
            return;
        }
        let place = WordPlace::of(ast, d, self.units[unit].options.glsl);
        let mut seen: Map<Group, Modifier> = Map::new();
        for m in mods {
            if let ModKind::Word(w) | ModKind::Idle(w) = m.kind
                && !place.allows(w)
            {
                let is_idle = m.kind == ModKind::Idle(w) && place.overlooks(w, true);
                self.misplaced_word(w.text(), w, m.span, place, is_idle);
                if !is_idle {
                    continue;
                }
            }
            if place.text().is_none() || is_about_this(ast, d, m) {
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
        if place.allows(Word::GroupShared) {
            self.check_shared_value(ast, d);
        }
        self.check_static_buffer(ast, d);
        // `const __ref` is the old way to write `__ref_readonly`, so this says twice how the parameter is passed.
        if ast.decls[d].kind == DeclKind::Param {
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
    ///
    /// Upstream overlooks it where the value says the type, and every thread writes it then.
    fn check_shared_value(&mut self, ast: &Ast, d: DeclId) {
        let decl = &ast.decls[d];
        if decl.init.is_none() || decl.kind == DeclKind::Param || !ast.has(d, Word::GroupShared) {
            return;
        }
        let name = self.name(decl.name);
        let help = "remove the value, and let one thread write it before 'GroupMemoryBarrierWithGroupSync()'";
        let d = match ast.is_inferred(d) {
            false => {
                let what = text!("'{name}' is 'groupshared', so it cannot have an initial value");
                Diag::error(30623, decl.name_span, what)
            }
            true => {
                let what = text!(
                    "'{name}' is 'groupshared', so each thread writes its initial value again when it starts"
                );
                Diag::warning(30623, decl.name_span, what)
            }
        };
        self.diags.push(d.help(help));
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
        let decl = &ast.decls[d];
        if !matches!(decl.kind, DeclKind::Var | DeclKind::Let | DeclKind::Func) {
            return;
        }
        // To upstream the word is a part of the type only where the type follows it.
        let severity = match decl.is_modern {
            true => Severity::Warning,
            false => Severity::Error,
        };
        for m in ast.mods(d) {
            self.check_matrix_word(cx, m, ty, severity);
        }
    }
    pub(crate) fn check_matrix_word(
        &mut self,
        cx: GenericsId,
        m: &Modifier,
        ty: TermId,
        severity: Severity,
    ) {
        let ModKind::Word(w @ (Word::RowMajor | Word::ColumnMajor)) = m.kind else {
            return;
        };
        let mut elem = self.plain_type(ty);
        while let Some((e, _)) = self.as_array(elem) {
            elem = self.plain_type(e);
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
        let d = Diag::new(severity, Code::upstream(39026), m.span, what);
        self.diags.push(d.help(help).fix(m.span, ""));
    }
    /// Reports a word that means nothing before a declaration, as a warning if upstream lets it through.
    ///
    /// `w` is the word, or one that is about the same.
    pub(crate) fn misplaced_word(
        &mut self,
        written: &str,
        w: Word,
        at: Span,
        place: WordPlace,
        is_idle: bool,
    ) {
        let (severity, is) = match is_idle {
            true => (Severity::Warning, "does nothing"),
            false => (Severity::Error, "is not allowed"),
        };
        let about = About::of(w).map_or("is about declarations", About::text);
        let what = place.text().unwrap_or("this declaration");
        let what = text!("'{written}' {about}, so it {is} at {what}");
        let d = Diag::new(severity, Code::upstream(31201), at, what);
        self.diags.push(d.help(place.help(w)).fix(at, ""));
    }
    /// Warns about a word before something that is no declaration, where it can mean nothing.
    pub(crate) fn idle_word(&mut self, m: &Modifier, what: &str) {
        let (name, about) = match m.kind {
            ModKind::Word(Word::NoDiff) => (text!("no_diff"), "is about values"),
            ModKind::Word(w) | ModKind::Idle(w) => (
                text!("{}", w.text()),
                About::of(w).map_or("is about declarations", About::text),
            ),
            _ => (text!("{}", self.name(m.name)), "is about declarations"),
        };
        let what = text!("'{name}' {about}, so it does nothing at {what}");
        let d = Diag::warning(31201, m.span, what).help("remove it");
        // The others have brackets around them or behind them, which the place does not contain.
        self.diags.push(match m.kind {
            ModKind::Word(_) | ModKind::Idle(_) => d.fix(m.span, ""),
            _ => d,
        });
    }
    /// Reports that two words, of which `last` comes later, cannot stand together.
    pub(crate) fn report_both(&mut self, first: &Modifier, last: &Modifier) {
        let name = |m: &Modifier| match m.kind {
            ModKind::Attribute | ModKind::Unread => text!("'[{}]'", self.name(m.name)),
            ModKind::Word(w) | ModKind::Idle(w) => text!("'{}'", w.text()),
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
                && About::of(w) == Some(About::Passing)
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
            if !is_part && About::of(w) != Some(About::Passing) {
                self.refuse_at_type(&m, w);
            }
        }
    }
    fn refuse_at_type(&mut self, m: &Modifier, w: Word) {
        let what = text!(
            "'{}' belongs to a declaration, so it cannot be a part of a type",
            w.text()
        );
        let help = match About::of(w) {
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
