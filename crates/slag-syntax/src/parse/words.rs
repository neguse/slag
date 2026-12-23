//! The words that mean something to the parser.
//!
//! None of them is reserved. Upstream declares most of them like any other name, in a scope around all modules.
//! A user's declaration with the same name hides that meaning, which [`Key::can_be_hidden`] tells apart.
//! The parser compares the others by their text, whatever the user has declared.

use crate::ast::{Special, Word};

/// Words that start a declaration.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Start {
    Typedef,
    AssocType,
    Constraint,
    AssocFunc,
    TypeParam,
    CBuffer,
    TBuffer,
    Generic,
    Extension,
    FuncExtension,
    Init,
    Deinit,
    Subscript,
    Property,
    Semantic,
    Interface,
    Syntax,
    AttributeSyntax,
    Import,
    Include,
    Module,
    Implementing,
    Let,
    Var,
    Func,
    TypeAlias,
    ValueParam,
    Namespace,
    Using,
    IgnoredBlock,
    TransparentBlock,
    FileDecl,
    RequireCapability,
}

/// Words that are expressions, or start one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Term {
    This,
    True,
    False,
    ReturnVal,
    NullPtr,
    None,
    Try,
    NoDiff,
    Special(Special),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Key {
    None,
    Modifier(Word),
    /// A modifier with arguments that only the core library uses.
    Library,
    Layout,
    Start(Start),
    Term(Term),

    Struct,
    Class,
    Enum,
    FuncType,
    Expand,
    Each,
    New,
    SpirvAsm,
    ThisType,
    Is,
    As,
    Operator,
    Where,
    Throws,
    Optional,
    NonEmpty,
    HasDiffInfo,
    Implicit,
    TypeName,
    Register,
    PackOffset,
    Read,
    Write,
    Get,
    Set,
    Ref,
    Flat,
    Buffer,
    Precision,
    Unsigned,
    Signed,

    If,
    Else,
    For,
    While,
    Do,
    Catch,
    Break,
    Continue,
    Return,
    Discard,
    Switch,
    Case,
    Default,
    Defer,
    Throw,
    TargetSwitch,
    StageSwitch,
    IntrinsicAsm,
    NeedsCapability,
    GpuForeach,
}

impl Key {
    pub(super) fn can_be_hidden(self) -> bool {
        matches!(
            self,
            Key::Modifier(_) | Key::Library | Key::Layout | Key::Start(_) | Key::Term(_)
        )
    }

    /// Words that begin a statement, and therefore never continue an expression at the start of a line.
    pub(super) fn starts_statement(self) -> bool {
        matches!(
            self,
            Key::If
                | Key::Else
                | Key::For
                | Key::While
                | Key::Do
                | Key::Break
                | Key::Continue
                | Key::Return
                | Key::Discard
                | Key::Switch
                | Key::Case
                | Key::Default
                | Key::Defer
                | Key::Throw
        )
    }

    pub(super) fn find(text: &str) -> Key {
        let mut at = hash(text.as_bytes());
        loop {
            match SLOTS[at] {
                0 => return Key::None,
                i if WORDS[i as usize - 1].0 == text => return WORDS[i as usize - 1].1,
                _ => at = (at + 1) % SLOTS.len(),
            }
        }
    }
}

const fn hash(text: &[u8]) -> usize {
    let mut h = text.len() as u32;
    let mut i = 0;
    while i < text.len() {
        h = h.wrapping_mul(31).wrapping_add(text[i] as u32);
        i += 1;
    }
    (h ^ h >> 11) as usize % 1024
}

/// Open addressing, computed by the compiler. An entry is one more than an index into [`WORDS`].
static SLOTS: [u8; 1024] = {
    assert!(WORDS.len() < 256);
    let mut slots = [0; 1024];
    let mut i = 0;
    while i < WORDS.len() {
        let mut at = hash(WORDS[i].0.as_bytes());
        while slots[at] != 0 {
            at = (at + 1) % slots.len();
        }
        slots[at] = i as u8 + 1;
        i += 1;
    }
    slots
};

const fn word(w: Word) -> (&'static str, Key) {
    (w.text(), Key::Modifier(w))
}
const fn special(text: &'static str, s: Special) -> (&'static str, Key) {
    (text, Key::Term(Term::Special(s)))
}

#[rustfmt::skip]
static WORDS: &[(&str, Key)] = &[
    ("typedef", Key::Start(Start::Typedef)),
    ("associatedtype", Key::Start(Start::AssocType)),
    ("__constraint", Key::Start(Start::Constraint)),
    ("__associatedfunc", Key::Start(Start::AssocFunc)),
    ("type_param", Key::Start(Start::TypeParam)),
    ("cbuffer", Key::Start(Start::CBuffer)),
    ("tbuffer", Key::Start(Start::TBuffer)),
    ("__generic", Key::Start(Start::Generic)),
    ("__extension", Key::Start(Start::Extension)),
    ("extension", Key::Start(Start::Extension)),
    ("__func_extension", Key::Start(Start::FuncExtension)),
    ("__init", Key::Start(Start::Init)),
    ("__deinit", Key::Start(Start::Deinit)),
    ("__subscript", Key::Start(Start::Subscript)),
    ("property", Key::Start(Start::Property)),
    ("semantic", Key::Start(Start::Semantic)),
    ("interface", Key::Start(Start::Interface)),
    ("syntax", Key::Start(Start::Syntax)),
    ("attribute_syntax", Key::Start(Start::AttributeSyntax)),
    ("__import", Key::Start(Start::Import)),
    ("import", Key::Start(Start::Import)),
    ("__include", Key::Start(Start::Include)),
    ("module", Key::Start(Start::Module)),
    ("implementing", Key::Start(Start::Implementing)),
    ("let", Key::Start(Start::Let)),
    ("var", Key::Start(Start::Var)),
    ("func", Key::Start(Start::Func)),
    ("typealias", Key::Start(Start::TypeAlias)),
    ("__generic_value_param", Key::Start(Start::ValueParam)),
    ("namespace", Key::Start(Start::Namespace)),
    ("using", Key::Start(Start::Using)),
    ("__ignored_block", Key::Start(Start::IgnoredBlock)),
    ("__transparent_block", Key::Start(Start::TransparentBlock)),
    ("__file_decl", Key::Start(Start::FileDecl)),
    ("__require_capability", Key::Start(Start::RequireCapability)),

    word(Word::In), word(Word::Out), word(Word::InOut),
    word(Word::Ref), word(Word::RefReadOnly), word(Word::RefWriteOnly),
    word(Word::Borrow), word(Word::ConstRef),
    word(Word::Const), word(Word::Static), word(Word::Uniform), word(Word::GroupShared),
    word(Word::DynamicUniform), word(Word::Global),
    word(Word::Extern), word(Word::Export), word(Word::Exported), word(Word::ExternCpp),
    word(Word::Public), word(Word::Private), word(Word::Internal),
    word(Word::Inline), word(Word::Override), word(Word::Require), word(Word::Param), word(Word::Dyn),
    word(Word::Builtin), word(Word::Prefix), word(Word::Postfix),
    word(Word::RowMajor), word(Word::ColumnMajor),
    word(Word::NoInterpolation), word(Word::NoPerspective), word(Word::Linear),
    word(Word::Sample), word(Word::Centroid), word(Word::PerVertex),
    word(Word::Precise), word(Word::ConstExpr),
    word(Word::HighP), word(Word::LowP), word(Word::MediumP),
    word(Word::Shared), word(Word::Volatile), word(Word::Coherent), word(Word::GloballyCoherent),
    word(Word::Restrict), word(Word::ReadOnly), word(Word::WriteOnly),
    word(Word::Unorm), word(Word::Snorm),
    word(Word::Point), word(Word::Line), word(Word::Triangle), word(Word::LineAdj), word(Word::TriangleAdj),
    word(Word::Vertices), word(Word::Indices), word(Word::Primitives), word(Word::Payload),
    word(Word::HitAttribute), word(Word::ImplicitConversion),

    ("layout", Key::Layout),
    ("__intrinsic_op", Key::Library),
    ("__target_intrinsic", Key::Library),
    ("__specialized_for_target", Key::Library),
    ("__glsl_extension", Key::Library),
    ("__glsl_version", Key::Library),
    ("__spirv_version", Key::Library),
    ("__wgsl_extension", Key::Library),
    ("__cuda_sm_version", Key::Library),
    ("__builtin_type", Key::Library),
    ("__builtin_requirement", Key::Library),
    ("__magic_type", Key::Library),
    ("__magic_enum", Key::Library),
    ("__intrinsic_type", Key::Library),
    ("__attributeTarget", Key::Library),

    ("this", Key::Term(Term::This)),
    ("true", Key::Term(Term::True)),
    ("false", Key::Term(Term::False)),
    ("__return_val", Key::Term(Term::ReturnVal)),
    ("nullptr", Key::Term(Term::NullPtr)),
    ("none", Key::Term(Term::None)),
    ("try", Key::Term(Term::Try)),
    ("no_diff", Key::Term(Term::NoDiff)),
    special("__fwd_diff", Special::FwdDiff),
    special("fwd_diff", Special::FwdDiff),
    special("__bwd_diff", Special::BwdDiff),
    special("bwd_diff", Special::BwdDiff),
    special("__apply", Special::ApplyForBwd),
    special("__func_as_type", Special::FuncAsType),
    special("__dispatch_kernel", Special::DispatchKernel),
    special("sizeof", Special::SizeOf),
    special("alignof", Special::AlignOf),
    special("countof", Special::CountOf),
    special("__first", Special::First),
    special("__last", Special::Last),
    special("__trimFirst", Special::TrimFirst),
    special("__trimLast", Special::TrimLast),
    special("__shapeConcat", Special::ShapeConcat),
    special("__shapePermute", Special::ShapePermute),
    special("__shapeSwap", Special::ShapeSwap),
    special("__shapeReduce", Special::ShapeReduce),
    special("__packBranch", Special::PackBranch),
    special("__getAddress", Special::AddressOf),
    special("__floatAsInt", Special::FloatAsInt),

    ("struct", Key::Struct),
    ("class", Key::Class),
    ("enum", Key::Enum),
    ("functype", Key::FuncType),
    ("expand", Key::Expand),
    ("each", Key::Each),
    ("new", Key::New),
    ("spirv_asm", Key::SpirvAsm),
    ("This", Key::ThisType),
    ("is", Key::Is),
    ("as", Key::As),
    ("operator", Key::Operator),
    ("where", Key::Where),
    ("throws", Key::Throws),
    ("optional", Key::Optional),
    ("nonempty", Key::NonEmpty),
    ("__hasDiffTypeInfo", Key::HasDiffInfo),
    ("implicit", Key::Implicit),
    ("typename", Key::TypeName),
    ("register", Key::Register),
    ("packoffset", Key::PackOffset),
    ("read", Key::Read),
    ("write", Key::Write),
    ("get", Key::Get),
    ("set", Key::Set),
    ("ref", Key::Ref),
    ("flat", Key::Flat),
    ("buffer", Key::Buffer),
    ("precision", Key::Precision),
    ("unsigned", Key::Unsigned),
    ("signed", Key::Signed),

    ("if", Key::If),
    ("else", Key::Else),
    ("for", Key::For),
    ("while", Key::While),
    ("do", Key::Do),
    ("catch", Key::Catch),
    ("break", Key::Break),
    ("continue", Key::Continue),
    ("return", Key::Return),
    ("discard", Key::Discard),
    ("switch", Key::Switch),
    ("case", Key::Case),
    ("default", Key::Default),
    ("defer", Key::Defer),
    ("throw", Key::Throw),
    ("__target_switch", Key::TargetSwitch),
    ("__stage_switch", Key::StageSwitch),
    ("__intrinsic_asm", Key::IntrinsicAsm),
    ("__requireCapability", Key::NeedsCapability),
    ("__GPU_FOREACH", Key::GpuForeach),
];

/// Says whether a name is one of the numeric types that every module knows: `float`, `uint3`, `half4x4`.
///
/// While the declarations of a module are read, nobody can say what a name stands for.
/// Upstream finds these in its library even then, and `(float) - 1` depends on it.
pub(super) fn is_numeric_type(text: &str) -> bool {
    let base = text.trim_end_matches(|c: char| c == 'x' || c.is_ascii_digit());
    let known = |s: &str| {
        matches!(
            s,
            "bool"
                | "int"
                | "uint"
                | "half"
                | "float"
                | "double"
                | "size_t"
                | "ptrdiff_t"
                | "intptr_t"
                | "uintptr_t"
                | "int8_t"
                | "int16_t"
                | "int32_t"
                | "int64_t"
                | "uint8_t"
                | "uint16_t"
                | "uint32_t"
                | "uint64_t"
                | "float16_t"
                | "float32_t"
                | "float64_t"
                | "min16float"
                | "min10float"
                | "min16int"
                | "min12int"
                | "min16uint"
                | "dword"
        )
    };
    // The digits of `min16float` are inside, and those of `int8_t` are followed by letters.
    // Only the size at the end was cut off.
    known(base)
        && matches!(
            text.as_bytes()[base.len()..],
            [] | [b'1'..=b'4'] | [b'1'..=b'4', b'x', b'1'..=b'4']
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_is_found() {
        for (text, key) in WORDS {
            assert_eq!(Key::find(text), *key);
        }
        for text in ["", "x", "structs", "strucT", "__", "Range"] {
            assert_eq!(Key::find(text), Key::None);
        }
    }

    #[test]
    fn numeric_types_may_have_a_size() {
        for text in [
            "float",
            "uint3",
            "half4x4",
            "int8_t",
            "uint64_t2",
            "min16float3",
        ] {
            assert!(is_numeric_type(text), "{text}");
        }
        for text in ["float5", "float3x", "floatx3", "Float", "x3", "float33"] {
            assert!(!is_numeric_type(text), "{text}");
        }
    }
}
