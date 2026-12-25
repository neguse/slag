//! Tokens, as the preprocessor hands them to the parser.

use slag_base::{Loc, Name, Names, Range, Span, Table, Text, id};

id!(TokenId);

macro_rules! tokens {
    ($($(#[$m:meta])* $id:ident $text:literal),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        #[repr(u8)]
        pub enum Kind { $($(#[$m])* $id),* }
        impl Kind {
            pub const ALL: &'static [Kind] = &[$(Kind::$id),*];
            /// The characters of punctuation, or a description of the other kinds.
            pub fn text(self) -> &'static str {
                match self { $(Kind::$id => $text),* }
            }
        }
    };
}

tokens! {
    /// After the last token. Also stands for a token that is missing.
    End "end of file",
    /// A character that starts no token. It has been reported.
    Invalid "invalid character",
    /// Keywords are identifiers too, because a user may declare most of them.
    Ident "identifier",
    Int "integer literal",
    Float "floating-point literal",
    Str "string literal",
    Char "character literal",
    LParen "(",
    RParen ")",
    LBracket "[",
    RBracket "]",
    LBrace "{",
    RBrace "}",
    Semi ";",
    Comma ",",
    Dot ".",
    DotDot "..",
    Ellipsis "...",
    Colon ":",
    Scope "::",
    Question "?",
    Arrow "->",
    FatArrow "=>",
    At "@",
    Dollar "$",
    DollarDollar "$$",
    Hash "#",
    HashHash "##",
    Backslash "\\",
    Assign "=",
    Plus "+",
    Minus "-",
    Star "*",
    Slash "/",
    Percent "%",
    Amp "&",
    Pipe "|",
    Caret "^",
    Tilde "~",
    Bang "!",
    Less "<",
    Greater ">",
    LessEq "<=",
    GreaterEq ">=",
    EqEq "==",
    BangEq "!=",
    AmpAmp "&&",
    PipePipe "||",
    Shl "<<",
    /// The parser splits `>>` when it closes two lists of generic arguments.
    Shr ">>",
    PlusPlus "++",
    MinusMinus "--",
    PlusEq "+=",
    MinusEq "-=",
    StarEq "*=",
    SlashEq "/=",
    PercentEq "%=",
    AmpEq "&=",
    PipeEq "|=",
    CaretEq "^=",
    ShlEq "<<=",
    ShrEq ">>=",
}

/// What stood before a token.
pub mod flags {
    /// The token is the first of its line.
    pub const LINE_START: u8 = 1;
    /// White space or a comment stands before the token.
    pub const SPACE: u8 = 2;
    /// A macro of this name was already being expanded, so the identifier is not expanded again.
    pub const NO_EXPAND: u8 = 4;
    /// The call of the macro that made the token is never closed, so text behind the call would only become a part of it.
    pub const CUT_OFF: u8 = 8;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Token {
    pub kind: Kind,
    pub flags: u8,
    /// Length in bytes, or the largest value for longer tokens.
    pub len: u16,
    /// The text of an identifier. The spelling of a literal, with its quotes and its suffix. Empty for punctuation.
    pub text: Name,
    pub loc: Loc,
}

impl Token {
    pub fn span(&self) -> Span {
        Span::at(self.loc, self.len as usize)
    }
}

/// The tokens of one translation unit, after preprocessing. The last one is [`Kind::End`].
pub type Tokens = Table<TokenId, Token>;

/// One line with the text of all tokens, each with a space behind it, as the preprocessor of `slangc` prints them.
pub fn spelled(tokens: &Tokens, names: &Names) -> Text {
    let mut out = Text::new();
    for (_, t) in tokens.iter().filter(|(_, t)| t.kind != Kind::End) {
        match t.kind {
            Kind::Ident | Kind::Int | Kind::Float | Kind::Str | Kind::Char | Kind::Invalid => {
                out.push_str(names.get(t.text));
            }
            k => out.push_str(k.text()),
        }
        out.push(' ');
    }
    out.push('\n');
    out
}

pub type TokenRange = Range<TokenId>;
