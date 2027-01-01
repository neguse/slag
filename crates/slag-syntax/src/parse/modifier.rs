//! Modifiers, attributes, `layout(...)`, and what follows the `:` after a declarator.

use super::decl::Head;
use super::words::{Key, Term};
use super::{Parser, Until};
use crate::about::reads_attribute;
use crate::ast::*;
use crate::literal;
use crate::token::Kind;
use slag_base::{Diag, Name, Range, Span, Text, text};

const VK_INVARIANT: &str = "vk::invariant";

/// Whose modifiers are read.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Owner {
    /// The words of the parameters of a function keep their meaning, even when the user has declared them.
    Param,
    Other,
}

/// Attributes with more than one name, and the name that the rest of the compiler knows.
/// `vk_` at the start means the same as `vk::`.
pub const SPELLINGS: &[(&str, &str)] = &[
    ("NumThreads", "numthreads"),
    ("Shader", "shader"),
    ("OutputTopology", "outputtopology"),
    ("Differentiable", "BackwardDifferentiable"),
    ("gl::binding", "vk::binding"),
    ("gl_binding", "vk::binding"),
    ("push_constant", "vk::push_constant"),
    ("shader_record", "vk::shader_record"),
    ("SpecializationConstant", "vk::specialization_constant"),
    ("format", "vk::image_format"),
];

/// Attributes whose classes in upstream's compiler are called like them, with `Attribute` behind the name.
///
/// `attribute_syntax [Mine] : NoDiscardAttribute` gives such a class another spelling. No other class has a meaning here.
const CLASSES: &str = "AutoPyBindCUDA BackwardDerivative BackwardDerivativeOf BackwardDifferentiable CudaDeviceExport CudaHost \
CudaKernel DerivativeGroupLinear DerivativeGroupQuad DerivativeMember DllExport DllImport ForceInline ForceUnroll \
ForwardDerivative ForwardDerivativeOf ForwardDifferentiable MaxIters MaximallyReconverges MaybeDifferentiable NoDiffThis \
NoDiscard OverloadRank PreferCheckpoint PrimalSubstitute PrimalSubstituteOf PyExport QuadDerivatives RemovedSince \
RequireFullQuads TorchEntryPoint TreatAsDifferentiable UnscopedEnum ValueTypeOnly WaveSize allow anyValueSize branch call \
constref deprecated domain earlydepthstencil fastopt flatten forcecase instance loop maxtessfactor maxvertexcount mutating \
noinline nonmutating numthreads open outputcontrolpoints outputtopology partitioning patchconstantfunc postdepthcoverage \
raypayload sealed unroll";

/// The attribute that a class of upstream's compiler belongs to.
pub(super) fn attribute_of_class(class: &str) -> Option<&'static str> {
    let name = class.strip_suffix("Attribute")?;
    CLASSES
        .split_ascii_whitespace()
        .find(|c| c.eq_ignore_ascii_case(name))
}

/// The name under which the rest of the compiler knows an attribute.
pub fn attribute_name(written: &str) -> Text {
    if let Some((_, known)) = SPELLINGS.iter().find(|(s, _)| *s == written) {
        return Text::from(*known);
    }
    match written.strip_prefix("vk_") {
        Some(rest) => text!("vk::{rest}"),
        None => Text::from(written),
    }
}

/// What only GLSL says before a declaration, and what to do about it.
///
/// Such a word would look like the type of a variable whose name is the next word, and nobody could guess the mistake from that.
const OF_GLSL: [(&str, &str); 19] = [
    ("attachmentEXT", ""),
    ("devicecoherent", COHERENT),
    ("nonprivate", COHERENT),
    (
        "nonuniformEXT",
        "remove it, and write 'nonuniformEXT(...)' around the index that uses the value",
    ),
    (
        "patch",
        "put the value into the struct that the function for the whole patch returns",
    ),
    ("perprimitiveEXT", PRIMITIVE),
    ("perprimitiveNV", PRIMITIVE),
    ("pervertexEXT", CORNERS),
    ("pervertexNV", CORNERS),
    ("perviewNV", ""),
    ("queuefamilycoherent", COHERENT),
    ("shadercallcoherent", COHERENT),
    ("subgroupcoherent", COHERENT),
    ("subroutine", "use an interface for functions that change"),
    ("superp", ""),
    ("taskNV", ""),
    ("tileImageEXT", ""),
    ("workgroupcoherent", COHERENT),
    ("__explicitInterpAMD", ""),
];
const COHERENT: &str = "write 'coherent', which promises more";
const CORNERS: &str = "write 'pervertex' without the length of an array, and read the values with 'GetAttributeAtVertex(value, 0)'";
const PRIMITIVE: &str = "in a mesh shader, put the value into the struct of its parameter 'out primitives T primitives[1]'";

impl Parser<'_, '_> {
    /// Reads all modifiers and attributes at the cursor to the end of `mods`.
    pub(super) fn modifiers(&mut self, owner: Owner) {
        loop {
            if self.kind == Kind::LBracket {
                self.attributes();
                continue;
            }
            let key = match owner {
                Owner::Param => self.word(),
                Owner::Other => self.keyword(),
            };
            if key.can_be_hidden() && self.is_changed() {
                return;
            }
            match key {
                Key::Layout => self.layout(),
                Key::Library => self.library_modifier(),
                Key::Flat if self.options.glsl => self.word_modifier(Word::Flat),
                Key::None if self.options.glsl => {
                    if !self.qualifier_of_glsl() {
                        return;
                    }
                }
                // Outside of GLSL the word is about effects of Direct3D, and a variable with it belongs to one thread.
                Key::Modifier(Word::Shared) if self.options.glsl => {
                    self.word_modifier(Word::GroupShared)
                }
                Key::Modifier(word) => self.word_modifier(word),
                // As an expression this is a word that the user can hide, and as a modifier it is not.
                _ if self.word() == Key::Term(Term::NoDiff) => self.word_modifier(Word::NoDiff),
                _ => return,
            }
        }
    }

    /// Reads a word that is a qualifier only in GLSL. Nothing else in the language knows it, so it can also be the name of a type.
    fn qualifier_of_glsl(&mut self) -> bool {
        let is_name = |k| k == Kind::Ident;
        let is_before_type = is_name(self.next_kind(1)) && is_name(self.next_kind(2))
            || matches!(
                self.next_word(1),
                Key::Modifier(_) | Key::Layout | Key::Flat
            );
        let (start, word) = (self.place.at, self.cx.names.get(self.name()));
        if word == "invariant" && is_name(self.next_kind(1)) {
            self.advance();
            let name = self.cx.names.add(VK_INVARIANT);
            let at = self.previous().start;
            self.add_modifier(ModKind::Attribute, name, at.0, self.args.len(), start);
            return true;
        }
        if !is_before_type {
            return false;
        }
        // This says what happens anyway.
        if word == "smooth" {
            self.word_modifier(Word::Smooth);
            return true;
        }
        let Some((_, help)) = OF_GLSL.iter().find(|w| w.0 == word) else {
            return false;
        };
        let what = text!("the qualifier '{word}' of GLSL");
        let help = match *help {
            "" => "leave it out",
            help => help,
        };
        self.push(Diag::unsupported(self.span(), what, help));
        self.advance();
        true
    }

    /// Whether nothing but names stands behind words of GLSL that can be said later about a variable.
    pub(super) fn is_said_later(&self, head: Head) -> bool {
        self.kind == Kind::Ident
            && matches!(self.next_kind(1), Kind::Semi | Kind::Comma)
            && self.mods.len() > head.mods
            && self.mods[head.mods..]
                .iter()
                .all(|m| self.is_invariant(m) || m.kind == ModKind::Word(Word::Precise))
    }

    fn is_invariant(&self, m: &Modifier) -> bool {
        m.kind == ModKind::Attribute && self.cx.names.get(m.name) == VK_INVARIANT
    }

    /// Reads `invariant gl_Position, color;`, which is about variables that are declared elsewhere.
    pub(super) fn said_later(&mut self, head: Head) {
        for i in head.mods..self.mods.len() {
            let m = self.mods[i];
            self.refuse_precise(&m);
        }
        let id = self.begin(head, DeclKind::Modifiers, Name::NONE, self.span());
        let from = self.args.len();
        loop {
            let name = self.plain_name("the name of a variable");
            self.args.push(name);
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        self.ast.decls[id].bases = self.take_args(from);
        self.expect(Kind::Semi);
        self.end(head, id);
    }

    /// `precise` is about how a value is calculated, so it has to be known where that happens.
    fn refuse_precise(&mut self, m: &Modifier) {
        if m.kind == ModKind::Word(Word::Precise) {
            let what = "'precise' for a variable that is declared elsewhere";
            let help = "write it where the variable is declared, or give the value to a 'precise' variable first";
            self.push(Diag::unsupported(m.span, what, help));
        }
    }

    /// Keeps what the members of a block say about built-in variables.
    pub(super) fn said_in_block(&mut self, head: Head, block: DeclId) {
        let from = self.args.len();
        let mut said = None;
        for m in self.ast.decls[block].members.iter() {
            let d = self.ast.decls[self.ast.members[m]];
            for m in d.mods.iter() {
                let m = self.ast.mods[m];
                if self.is_invariant(&m) {
                    let name = self.add(Expr::Name(d.name), d.name_span, d.name_span);
                    self.args.push(name);
                    said = Some(m);
                }
                self.refuse_precise(&m);
            }
        }
        if let Some(m) = said {
            let id = self.begin(head, DeclKind::Modifiers, Name::NONE, m.span);
            self.ast.decls[id].bases = self.take_args(from);
            self.mods.push(m);
            self.end(head, id);
        }
    }

    /// Whether the name at the cursor is that of a variable, as in `point.x = 1`, although `point` is also a modifier.
    /// If nobody has declared it, that is the mistake to report.
    fn is_changed(&self) -> bool {
        matches!(
            self.next_kind(1),
            Kind::Dot
                | Kind::Assign
                | Kind::PlusEq
                | Kind::MinusEq
                | Kind::StarEq
                | Kind::SlashEq
                | Kind::PercentEq
                | Kind::ShlEq
                | Kind::ShrEq
                | Kind::AmpEq
                | Kind::PipeEq
                | Kind::CaretEq
                | Kind::PlusPlus
                | Kind::MinusMinus
        )
    }

    fn add_modifier(&mut self, kind: ModKind, name: Name, data: u32, args: usize, start: usize) {
        let args = self.take_args(args);
        let span = self.span_from(start);
        self.mods.push(Modifier {
            kind,
            name,
            data,
            args,
            span,
        });
    }

    fn word_modifier(&mut self, word: Word) {
        let (start, name, args) = (self.place.at, self.name(), self.args.len());
        match word {
            Word::Public | Word::Private | Word::Internal => self.becomes_module_of_2025(),
            _ => {}
        }
        self.advance();
        if word == Word::Volatile && !self.options.glsl && self.options.version >= 2025 {
            self.old_volatile(self.span_from(start));
        }
        if word == Word::ImplicitConversion && self.kind == Kind::LParen {
            self.modifier_args();
        }
        self.add_modifier(ModKind::Word(word), name, 0, args, start);
    }

    /// A module that says who may use its declarations is written for a version that knows about that.
    pub(super) fn becomes_module_of_2025(&mut self) {
        if self.options.version < 2025 {
            self.options.version = 2025;
        }
    }

    /// Reports the word `at`, after which the cursor stands. What it is about is clear, so the parser goes on.
    fn old_volatile(&mut self, at: Span) {
        let d = match self.options.version >= 2026 {
            true => Diag::error(31230, at, "'volatile' is no longer part of the language"),
            false => Diag::warning(
                31231,
                at,
                "'volatile' is deprecated and does not exist from version 2026 on",
            ),
        };
        self.push(
            d.label(self.span(), "'volatile' is about this type")
                .help("use 'Atomic<T>' for a number that several threads change, and 'globallycoherent' for a resource"),
        );
    }

    fn library_modifier(&mut self) {
        let (start, name, args) = (self.place.at, self.name(), self.args.len());
        self.advance();
        let word = Text::from(self.cx.names.get(name));
        if !self.target_arguments(&word) && self.kind == Kind::LParen {
            self.modifier_args();
        }
        self.add_modifier(ModKind::Library, name, 0, args, start);
    }

    /// The arguments of modifiers that only the core library has. They follow no common grammar.
    fn modifier_args(&mut self) {
        let open = self.place.at;
        self.advance();
        while !matches!(self.kind, Kind::RParen | Kind::End) {
            let start = self.place.at;
            let arg = match self.kind {
                // The digits matter in a version such as `1.10`.
                Kind::Float => {
                    let text = self.name();
                    self.advance();
                    self.add_from(start, Expr::Str(text))
                }
                // `constraint+` is one word that happens to end with a sign.
                Kind::Ident if self.next_kind(1) == Kind::Plus => {
                    let text = text!("{}+", self.cx.names.get(self.name()));
                    let name = self.cx.names.add(&text);
                    self.advance();
                    self.advance();
                    self.add_from(start, Expr::Name(name))
                }
                _ => self.argument(),
            };
            self.args.push(arg);
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        self.close(open);
    }

    fn attribute_name(&mut self, written: Name) -> Name {
        if let Some((_, known)) = self.respelled.iter().find(|(own, _)| *own == written) {
            return *known;
        }
        let known = attribute_name(self.cx.names.get(written));
        self.cx.names.add(&known)
    }

    /// `[a, b::c(1)]` or `[[a]]`.
    fn attributes(&mut self) {
        let open = self.place.at;
        self.advance();
        let double = self.eat(Kind::LBracket);
        loop {
            let (start, args) = (self.place.at, self.args.len());
            let Some(name) = self.path_name("::", "the name of an attribute") else {
                break;
            };
            let word = self.previous().start;
            if self.kind == Kind::LParen {
                self.arguments();
            }
            let name = self.attribute_name(name);
            let is_read = reads_attribute(&self.ast, self.cx.names.get(name), &self.args[args..]);
            let kind = match is_read {
                true => ModKind::Attribute,
                false => ModKind::Unread,
            };
            self.add_modifier(kind, name, word.0, args, start);
            self.eat(Kind::Comma);
            if matches!(self.kind, Kind::RBracket | Kind::End) {
                break;
            }
        }
        if self.stopped.is_some() {
            self.resume(open + 1, Until::Item);
            if self.kind != Kind::RBracket {
                return;
            }
        }
        self.close(open);
        if double {
            self.close(open + 1);
        }
    }

    /// `a::b::c` as one name, whose parts are joined by `between`.
    pub(super) fn path_name(&mut self, between: &str, what: &str) -> Option<Name> {
        let mut path = Text::new();
        if self.kind == Kind::Scope {
            path.push_str(between);
            self.advance();
        }
        let first = self.name();
        if !self.expect_name(what) {
            return None;
        }
        if self.kind != Kind::Scope && path.is_empty() {
            return Some(first);
        }
        path.push_str(self.cx.names.get(first));
        while self.eat(Kind::Scope) {
            let part = self.name();
            if !self.expect_name(what) {
                return None;
            }
            path.push_str(between);
            path.push_str(self.cx.names.get(part));
        }
        Some(self.cx.names.add(&path))
    }

    /// Reads an identifier, whatever it means elsewhere.
    pub(super) fn expect_name(&mut self, what: &str) -> bool {
        if !self.eat(Kind::Ident) {
            self.unexpected(20001, what);
            return false;
        }
        true
    }

    /// `layout(binding = 2, std430)` of GLSL. Every entry becomes a modifier.
    fn layout(&mut self) {
        self.advance();
        let open = self.place.at;
        if self.kind != Kind::LParen {
            return self.unexpected(20001, "'(' after 'layout'");
        }
        self.advance();
        while !matches!(self.kind, Kind::RParen | Kind::End) {
            let (start, name, args) = (self.place.at, self.name(), self.args.len());
            if !self.expect_name("the name of a layout qualifier") {
                break;
            }
            if self.eat(Kind::Assign) {
                let value = self.argument();
                self.args.push(value);
            } else if self.kind == Kind::Int {
                self.unexpected(20001, "'=' before the number");
                break;
            }
            self.add_modifier(ModKind::Layout, name, 0, args, start);
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        if self.stopped.is_some() {
            self.resume(open + 1, Until::Item);
        }
        self.close(open);
        // These words are modifiers only here, because the location in the parentheses belongs to them.
        let (start, name) = (self.place.at, self.name());
        if self.kind == Kind::Ident
            && matches!(
                self.cx.names.get(name),
                "rayPayloadEXT"
                    | "rayPayloadNV"
                    | "rayPayloadInEXT"
                    | "rayPayloadInNV"
                    | "hitObjectAttributeNV"
                    | "callableDataEXT"
                    | "callableDataInEXT"
            )
        {
            self.advance();
            self.add_modifier(ModKind::Layout, name, 0, self.args.len(), start);
        }
    }

    /// `: SV_Target0 : register(t0)`, or nothing.
    pub(super) fn semantics(&mut self) {
        while self.eat(Kind::Colon) {
            self.semantic();
            if self.kind == Kind::Less {
                // Annotations of old effect files, which mean nothing to a compiler.
                while !matches!(self.kind, Kind::Greater | Kind::End) {
                    self.advance();
                }
                if !self.eat(Kind::Greater) {
                    self.unexpected(20001, "'>' after the annotations");
                }
            }
        }
    }

    /// Reports `<string name = "a"; int order = 3;>` after the name of a variable, which looks like generic parameters.
    pub(super) fn skip_annotations(&mut self) {
        let mut semi = None;
        for n in 1.. {
            match self.next_kind(n) {
                Kind::Semi => semi = semi.or(Some(n)),
                Kind::Greater if semi.is_some() => break,
                Kind::Ident | Kind::Assign | Kind::Str | Kind::Int | Kind::Float | Kind::Minus => {}
                _ => return,
            }
        }
        let start = self.place.at;
        let semi = semi.and_then(|n| self.next(n)).map(|t| t.span());
        while !self.eat(Kind::Greater) {
            self.advance();
        }
        self.complain(|p| {
            let span = p.span_from(start);
            Diag::error(20001, span, "no target reads annotations like these")
                .token(semi.unwrap_or(span))
                .help("remove them, or skip all of them with -enable-effect-annotations")
                .fix(span, "")
        });
    }

    fn semantic(&mut self) {
        let (start, name, args) = (self.place.at, self.name(), self.args.len());
        let call = self.next_kind(1) == Kind::LParen;
        match self.word() {
            Key::Register => {
                self.advance();
                self.register(start);
            }
            Key::PackOffset => {
                self.advance();
                self.pack_offset(start);
            }
            key @ (Key::Read | Key::Write) if call => {
                self.advance();
                let open = self.place.at;
                self.advance();
                while !matches!(self.kind, Kind::RParen | Kind::End) {
                    let (at, stage) = (self.place.at, self.name());
                    if !self.expect_name("the name of a ray tracing stage") {
                        break;
                    }
                    let stage = self.add_from(at, Expr::Name(stage));
                    self.args.push(stage);
                    if !self.eat(Kind::Comma) {
                        break;
                    }
                }
                self.close(open);
                let kind = match key {
                    Key::Read => ModKind::PayloadRead,
                    _ => ModKind::PayloadWrite,
                };
                self.add_modifier(kind, name, 0, args, start);
            }
            _ if self.kind == Kind::Ident => {
                self.advance();
                let (name, number) = self.split_number(name);
                self.add_modifier(ModKind::Semantic, name, number.unwrap_or(0), args, start);
            }
            _ if self.kind == Kind::Int => {
                let width = literal::int(self.cx.names.get(name)).value;
                self.advance();
                let width = u32::try_from(width).unwrap_or(u32::MAX);
                self.add_modifier(ModKind::BitField, Name::NONE, width, args, start);
            }
            _ => self.unexpected(20001, "a semantic, such as 'TEXCOORD0' or 'register(t0)'"),
        }
    }

    /// Takes the number off the end of `TEXCOORD3`.
    fn split_number(&mut self, name: Name) -> (Name, Option<u32>) {
        let text = self.cx.names.get(name);
        let letters = text.trim_end_matches(|c: char| c.is_ascii_digit());
        if letters.is_empty() || letters.len() == text.len() {
            return (name, None);
        }
        let Ok(number) = text[letters.len()..].parse() else {
            return (name, None);
        };
        let letters = Text::from(letters);
        (self.cx.names.add(&letters), Some(number))
    }

    /// The inside of `register(...)` and `packoffset(...)`: a name and a component mask.
    fn register_name(&mut self, what: &str) -> Option<(Name, Option<(Name, Span)>)> {
        if self.kind != Kind::LParen {
            self.unexpected(20001, "'('");
            return None;
        }
        self.advance();
        let name = self.name();
        if !self.expect_name(what) {
            return None;
        }
        let mut mask = None;
        if self.eat(Kind::Dot) {
            mask = Some((self.name(), self.span()));
            if !self.expect_name("components, such as 'x'") {
                return None;
            }
        }
        Some((name, mask))
    }

    fn register(&mut self, start: usize) {
        let (open, args) = (self.place.at, self.args.len());
        let at = open + 1;
        let Some((name, mask)) = self.register_name("a register, such as 't0'") else {
            return;
        };
        let register = self.span_from(at);
        let base = self.add(Expr::Name(name), register, register);
        self.args.push(base);
        if self.eat(Kind::Comma) {
            let (at, space) = (self.place.at, self.name());
            if !self.expect_name("a register space, such as 'space1'") {
                return;
            }
            let space = self.add_from(at, Expr::Name(space));
            self.args.push(space);
        }
        if let Some((mask, _)) = mask {
            let member = self.add(
                Expr::Member {
                    base,
                    name: mask,
                    via: Via::Dot,
                    at: register.start,
                },
                register,
                register,
            );
            self.args.push(member);
        }
        self.close(open);
        let (letter, number) = self.split_number(name);
        let number = number.unwrap_or(Modifier::NO_NUMBER);
        self.add_modifier(ModKind::Register, letter, number, args, start);
    }

    fn pack_offset(&mut self, start: usize) {
        let (word, open) = (self.previous(), self.place.at);
        let Some((name, mask)) = self.register_name("a constant register, such as 'c0'") else {
            return;
        };
        let register = self.span_from(open + 1);
        self.close(open);
        let (letter, number) = self.split_number(name);
        let component = match mask {
            None => Some(0),
            Some((mask, _)) => match self.cx.names.get(mask).as_bytes() {
                [b'x' | b'r', ..] => Some(0),
                [b'y' | b'g', ..] => Some(1),
                [b'z' | b'b', ..] => Some(2),
                [b'w' | b'a', ..] => Some(3),
                _ => None,
            },
        };
        // `c` alone is the first register, for the compiler of HLSL too.
        let number = match self.cx.names.get(letter) {
            "c" => number.unwrap_or(0).checked_mul(4),
            _ => None,
        };
        let (Some(number), Some(component)) = (number, component) else {
            let d = match number {
                Some(_) => {
                    Diag::error(39011, register, "a constant register has no such component")
                        .token(word)
                }
                None => Diag::error(39007, register, "this is not a constant register").token(word),
            };
            return self.push(
                d.help("write 'c' and a number, and optionally a component: 'packoffset(c1.y)'"),
            );
        };
        let name = self.cx.names.add("packoffset");
        self.add_modifier(
            ModKind::PackOffset,
            name,
            number + component,
            self.args.len(),
            start,
        );
    }

    /// Moves the modifiers that belong to a type from `mods[from..]` onto it: `row_major float4x4 m`.
    pub(super) fn move_to_type(&mut self, from: usize, ty: ExprId) -> ExprId {
        let of_type = |m: &Modifier| {
            matches!(
                m.kind,
                ModKind::Word(
                    Word::Unorm | Word::Snorm | Word::RowMajor | Word::ColumnMajor | Word::NoDiff
                )
            )
        };
        if !self.mods[from..].iter().any(of_type) {
            return ty;
        }
        let mods = &self.mods[from..];
        let moved = self.ast.mods.extend(mods.iter().copied().filter(of_type));
        let mut at = 0;
        self.mods.retain(|m| {
            at += 1;
            at <= from || !of_type(m)
        });
        self.modified_type(moved, ty)
    }

    pub(super) fn modified_type(&mut self, mods: Range<ModId>, base: ExprId) -> ExprId {
        let span = self
            .ast
            .mods
            .slice(mods)
            .first()
            .map_or(Span::NONE, |m| m.span);
        let span = span.to(self.span_of(base));
        let token = self.ast.expr_tokens[base];
        self.add(Expr::ModType { mods, base }, span, token)
    }
}
