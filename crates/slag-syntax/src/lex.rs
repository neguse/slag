//! Text to tokens.

use crate::Context;
use crate::token::{Kind, Token, Tokens, flags};
use slag_base::{Diag, List, Loc, Name, Names, Severity, SourceId, Span, Text, text};

/// Reads all tokens of a file. Directives are not interpreted here; they are ordinary tokens with [`crate::token::flags::LINE_START`].
pub fn lex(source: SourceId, cx: &mut Context) -> Tokens {
    let lexed = read(source, cx);
    for (_, d) in lexed.problems {
        cx.diags.push(d);
    }
    lexed.tokens
}

/// The tokens of a file, and what is wrong with them.
///
/// The problems are kept apart because text that `#if` leaves out may contain anything.
pub(crate) struct Lexed {
    pub tokens: Tokens,
    /// Each with the index of the token at which it was found, in ascending order.
    pub problems: List<(u32, Diag)>,
}

pub(crate) fn read(source: SourceId, cx: &mut Context) -> Lexed {
    let base = cx.sources.start_of(source);
    let text = &*cx.sources.get(source).text;
    cx.meter.work(text.len() / 4);
    // While a list grows, the old one is still there, which has half as many.
    let most = cx.meter.left() / (3 * size_of::<Token>() as u64);
    let most = usize::try_from(most).unwrap_or(usize::MAX);
    let lexed = read_text(text, base, cx.names, most);
    if lexed.tokens.len() > most {
        cx.meter.overflow();
    }
    lexed
}

/// Reads text until there are more than `most` tokens.
fn read_text(text: &str, base: Loc, names: &mut Names, most: usize) -> Lexed {
    let mut l = Lexer {
        text,
        at: 0,
        base,
        names,
        spliced: false,
        tokens: Tokens::new(),
        problems: List::new(),
        scratch: Text::new(),
    };
    // Editors put a byte order mark at the start of a file, where it means nothing.
    if text.starts_with('\u{feff}') {
        l.at = 3;
    }
    while l.token() {
        if l.tokens.len() >= most {
            // Then the next token is the end.
            l.text = text.get(..l.at).unwrap_or_default();
        }
    }
    Lexed {
        tokens: l.tokens,
        problems: l.problems,
    }
}

/// Text that is not a shader at all, such as an image, would otherwise give a message for every byte.
const MAX_PROBLEMS: usize = 100;

/// Stands for the end of the text. No byte of UTF-8 has this value.
const END: u8 = 0xff;

struct Lexer<'a> {
    text: &'a str,
    at: usize,
    base: Loc,
    names: &'a mut Names,
    /// The current token contains a line continuation, so its spelling differs from the text.
    spliced: bool,
    tokens: Tokens,
    problems: List<(u32, Diag)>,
    scratch: Text,
}

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

impl Lexer<'_> {
    #[inline]
    fn byte(&self, at: usize) -> u8 {
        self.text.as_bytes().get(at).copied().unwrap_or(END)
    }
    /// The offset after a backslash and a line break, which together count as nothing.
    fn splice(&self, at: usize) -> Option<usize> {
        if self.byte(at) != b'\\' {
            return None;
        }
        match (self.byte(at + 1), self.byte(at + 2)) {
            (b'\r', b'\n') | (b'\n', b'\r') => Some(at + 3),
            (b'\r' | b'\n', _) => Some(at + 2),
            _ => None,
        }
    }
    /// The byte at an offset, past line continuations, and the offset after it.
    #[inline]
    fn look(&self, mut at: usize) -> (u8, usize) {
        while let Some(next) = self.splice(at) {
            at = next;
        }
        (self.byte(at), at + 1)
    }
    #[inline]
    fn peek(&self) -> u8 {
        self.look(self.at).0
    }
    fn peek_second(&self) -> u8 {
        self.look(self.look(self.at).1).0
    }
    #[inline]
    fn bump(&mut self) {
        let (c, next) = self.look(self.at);
        if c != END {
            self.spliced |= next != self.at + 1;
            self.at = next;
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        let found = self.peek() == c;
        if found {
            self.bump();
        }
        found
    }
    fn span(&self, from: usize, to: usize) -> Span {
        Span::at(self.base.offset(from), to - from)
    }
    fn problem(&mut self, d: Diag) {
        if self.problems.len() < MAX_PROBLEMS {
            self.problems.push((self.tokens.len() as u32, d));
        }
    }

    /// Skips what stands between tokens and returns the flags for the token after it.
    fn space(&mut self) -> u8 {
        let mut found = if self.tokens.is_empty() {
            flags::LINE_START | flags::SPACE
        } else {
            0
        };
        loop {
            match self.byte(self.at) {
                b' ' | b'\t' => {
                    self.at += 1;
                    found |= flags::SPACE;
                }
                b'\n' | b'\r' => {
                    self.at += 1;
                    found |= flags::LINE_START | flags::SPACE;
                }
                b'\\' => match self.splice(self.at) {
                    // The end of the file is behind it, and so is the line that it asks for.
                    Some(_) if self.peek() == END => {
                        let d = Diag::error(
                            10011,
                            self.span(self.at, self.at + 1),
                            "the file ends where this '\\' asks for another line",
                        )
                        .help("remove the '\\', or restore the lines that are missing");
                        self.problem(d);
                        self.at = self.text.len();
                    }
                    Some(next) => self.at = next,
                    None => return found,
                },
                b'/' => {
                    match self.peek_second() {
                        b'/' => self.line_comment(),
                        b'*' => self.block_comment(),
                        _ => return found,
                    }
                    found |= flags::SPACE;
                }
                0x80..=0xfe if look_alike(self.wide().0) == Some(' ') => {
                    self.mistaken(' ');
                    found |= flags::SPACE;
                }
                _ => return found,
            }
        }
    }
    fn line_comment(&mut self) {
        loop {
            match self.byte(self.at) {
                END | b'\n' | b'\r' => return,
                b'\\' => self.at = self.splice(self.at).unwrap_or(self.at + 1),
                _ => self.at += 1,
            }
        }
    }
    fn block_comment(&mut self) {
        let start = self.at;
        self.bump();
        self.bump();
        loop {
            let (c, next) = self.look(self.at);
            if c == END {
                // The rest of the file is gone, which upstream accepts without a word.
                let d = Diag::new(
                    Severity::Warning,
                    crate::codes::OPEN_COMMENT,
                    self.span(start, start + 2),
                    "this comment is never closed",
                )
                .here("everything after this is part of the comment")
                .help("add '*/' where the comment should end");
                return self.problem(d);
            }
            self.at = next;
            if c == b'*' && self.peek() == b'/' {
                self.bump();
                return;
            }
        }
    }

    /// Reads one token and adds it. Returns false after the last one.
    fn token(&mut self) -> bool {
        let found = self.space();
        let start = self.at;
        self.spliced = false;
        let c = self.peek();
        let kind = match c {
            END => Kind::End,
            b'R' => {
                self.bump();
                if self.eat(b'"') {
                    self.raw_string(start)
                } else {
                    self.word()
                }
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => self.word(),
            b'0'..=b'9' => self.number(start),
            b'.' if self.peek_second().is_ascii_digit() => {
                self.bump();
                self.fraction(10)
            }
            b'"' | b'\'' => self.quoted(start, c),
            0x80.. => match look_alike(self.wide().0) {
                Some(meant) => {
                    self.mistaken(meant);
                    single(meant as u8).unwrap_or(Kind::Invalid)
                }
                None => {
                    let kind = self.word();
                    // Without a readable character this is no name, and the parser has nothing to add.
                    match self.text[start..self.at].trim_matches('\u{fffd}') {
                        "" => Kind::Invalid,
                        _ => kind,
                    }
                }
            },
            _ => self.punctuation(c),
        };
        let text = match kind {
            Kind::Ident | Kind::Int | Kind::Float | Kind::Str | Kind::Char | Kind::Invalid => {
                self.spelling(start)
            }
            _ => Name::NONE,
        };
        self.tokens.push(Token {
            kind,
            flags: found,
            len: (self.at - start).min(u16::MAX as usize) as u16,
            text,
            loc: self.base.offset(start),
        });
        kind != Kind::End
    }

    fn spelling(&mut self, start: usize) -> Name {
        if !self.spliced {
            return self.names.add(&self.text[start..self.at]);
        }
        self.scratch.clear();
        let (mut from, mut i) = (start, start);
        while i < self.at {
            match self.splice(i) {
                Some(next) => {
                    self.scratch.push_str(&self.text[from..i]);
                    (from, i) = (next, next);
                }
                None => i += 1,
            }
        }
        self.scratch.push_str(&self.text[from..self.at]);
        self.names.add(&self.scratch)
    }

    fn word(&mut self) -> Kind {
        loop {
            while is_word(self.byte(self.at)) {
                self.at += 1;
            }
            match self.peek() {
                0x80..=0xfe => {
                    let c = self.wide().0;
                    if c == '\u{fffd}' {
                        self.not_utf8();
                    } else if look_alike(c).is_some() {
                        return Kind::Ident;
                    }
                    self.wide_bump();
                }
                c if is_word(c) => self.bump(),
                _ => return Kind::Ident,
            }
        }
    }
    /// The character that starts here, past line continuations, and the offset after it.
    fn wide(&self) -> (char, usize) {
        let at = self.look(self.at).1 - 1;
        let c = self.text[at..].chars().next().unwrap_or('\0');
        (c, at + c.len_utf8())
    }
    fn wide_bump(&mut self) {
        let (c, next) = self.wide();
        self.spliced |= next != self.at + c.len_utf8();
        self.at = next;
    }
    fn not_utf8(&mut self) {
        let (c, next) = self.wide();
        let d = Diag::error(
            10006,
            self.span(next - c.len_utf8(), next),
            "the file is not valid UTF-8 here",
        )
        .help("save the file as UTF-8");
        self.problem(d);
    }
    /// Reports a character that only looks like an ASCII one, and goes on as if that one stood there.
    ///
    /// Upstream takes every character outside ASCII as a part of a name.
    /// For these that leads to messages that nobody can follow, because the name on the screen looks right.
    fn mistaken(&mut self, meant: char) {
        let (c, next) = self.wide();
        let span = self.span(next - c.len_utf8(), next);
        let what = if meant == ' ' { "a space" } else { "a sign" };
        let d = Diag::error(
            10000,
            span,
            text!(
                "illegal character U+{:04X}, {what} that is not ASCII",
                c as u32
            ),
        )
        .here(text!("write '{meant}'"))
        .fix(span, text!("{meant}"));
        self.problem(d);
        self.at = next;
    }

    fn punctuation(&mut self, c: u8) -> Kind {
        let start = self.at;
        self.bump();
        let mut pick = |options: &[(u8, Kind)], other: Kind| {
            for &(next, kind) in options {
                if self.eat(next) {
                    return kind;
                }
            }
            other
        };
        match c {
            b'.' => match pick(&[(b'.', Kind::DotDot)], Kind::Dot) {
                Kind::DotDot if self.eat(b'.') => Kind::Ellipsis,
                kind => kind,
            },
            b'+' => pick(&[(b'+', Kind::PlusPlus), (b'=', Kind::PlusEq)], Kind::Plus),
            b'-' => pick(
                &[
                    (b'-', Kind::MinusMinus),
                    (b'=', Kind::MinusEq),
                    (b'>', Kind::Arrow),
                ],
                Kind::Minus,
            ),
            b'*' => pick(&[(b'=', Kind::StarEq)], Kind::Star),
            b'/' => pick(&[(b'=', Kind::SlashEq)], Kind::Slash),
            b'%' => pick(&[(b'=', Kind::PercentEq)], Kind::Percent),
            b'|' => pick(&[(b'|', Kind::PipePipe), (b'=', Kind::PipeEq)], Kind::Pipe),
            b'&' => pick(&[(b'&', Kind::AmpAmp), (b'=', Kind::AmpEq)], Kind::Amp),
            b'^' => pick(&[(b'=', Kind::CaretEq)], Kind::Caret),
            b'>' => match pick(&[(b'>', Kind::Shr), (b'=', Kind::GreaterEq)], Kind::Greater) {
                Kind::Shr if self.eat(b'=') => Kind::ShrEq,
                kind => kind,
            },
            b'<' => match pick(&[(b'<', Kind::Shl), (b'=', Kind::LessEq)], Kind::Less) {
                Kind::Shl if self.eat(b'=') => Kind::ShlEq,
                kind => kind,
            },
            b'=' => pick(&[(b'=', Kind::EqEq), (b'>', Kind::FatArrow)], Kind::Assign),
            b'!' => pick(&[(b'=', Kind::BangEq)], Kind::Bang),
            b'#' => pick(&[(b'#', Kind::HashHash)], Kind::Hash),
            b':' => pick(&[(b':', Kind::Scope)], Kind::Colon),
            b'$' => pick(&[(b'$', Kind::DollarDollar)], Kind::Dollar),
            _ => match single(c) {
                Some(kind) => kind,
                None => {
                    let what = match c {
                        // Between two of its kind nobody could tell it from the quotes.
                        b'`' => text!("illegal character '`'"),
                        _ if c.is_ascii_graphic() => text!("illegal character '{}'", c as char),
                        _ => text!("illegal character 0x{c:02X}"),
                    };
                    let d = Diag::error(10000, self.span(start, self.at), what)
                        .here("this cannot appear outside strings and comments")
                        .help(match c {
                            b'\\' => "a line is continued only if '\\' is its last character",
                            _ => "remove the character",
                        });
                    self.problem(d);
                    Kind::Invalid
                }
            },
        }
    }

    fn number(&mut self, start: usize) -> Kind {
        if self.peek() != b'0' {
            return self.digits_and_more(10);
        }
        self.bump();
        match self.peek() {
            b'x' | b'X' => {
                self.bump();
                self.digits_and_more(16)
            }
            b'b' | b'B' => {
                self.bump();
                self.digits_and_more(2)
            }
            b'0'..=b'9' => {
                let kind = self.digits_and_more(8);
                // A digit that does not exist in base 8 is an error already.
                if !self.text[start..self.at].contains(['8', '9']) {
                    let d = Diag::warning(
                        10002,
                        self.span(start, self.at),
                        "a number that starts with '0' is read in base 8",
                    )
                    .help("remove the leading '0' if you mean a decimal number");
                    self.problem(d);
                }
                kind
            }
            b'.' if !matches!(self.peek_second(), b'x' | b'r') => {
                self.bump();
                self.fraction(10)
            }
            _ => {
                let kind = if self.exponent(10) {
                    Kind::Float
                } else {
                    Kind::Int
                };
                self.suffix();
                kind
            }
        }
    }
    fn digits_and_more(&mut self, base: u8) -> Kind {
        self.digits(base);
        let mut kind = Kind::Int;
        // `1.xxx` and `1.r` select components of a scalar.
        if self.peek() == b'.' && !matches!(self.peek_second(), b'x' | b'r') {
            kind = Kind::Float;
            self.bump();
            self.digits(base);
        }
        if self.exponent(base) {
            kind = Kind::Float;
        }
        self.suffix();
        kind
    }
    fn fraction(&mut self, base: u8) -> Kind {
        self.digits(base);
        self.exponent(base);
        self.suffix();
        Kind::Float
    }
    fn digits(&mut self, base: u8) {
        let mut wrong = None;
        loop {
            let c = self.peek();
            let digit = match c {
                b'0'..=b'9' => c - b'0',
                b'a'..=b'f' if base > 10 => c - b'a' + 10,
                b'A'..=b'F' if base > 10 => c - b'A' + 10,
                _ => break,
            };
            self.bump();
            if digit >= base && wrong.is_none() {
                wrong = Some((c, self.at - 1));
            }
        }
        if let Some((c, at)) = wrong {
            let span = self.span(at, at + 1);
            let d = Diag::error(
                10003,
                span,
                text!("'{}' is not a digit in base {base}", c as char),
            );
            self.problem(match base {
                8 => d.help("remove the leading '0' to write a decimal number"),
                _ => d.help(text!("use only the digits 0 to {}", base - 1)),
            });
        }
    }
    fn exponent(&mut self, base: u8) -> bool {
        match (self.peek(), base) {
            (b'#', _) => {
                // `1.#INF` is how HLSL writes infinity.
                let mut at = self.at;
                for want in *b"#INF" {
                    let (c, next) = self.look(at);
                    if c != want {
                        return false;
                    }
                    at = next;
                }
                self.spliced |= at != self.at + 4;
                self.at = at;
                true
            }
            (b'e' | b'E', 10) | (b'p' | b'P', 16) => {
                self.bump();
                if matches!(self.peek(), b'+' | b'-') {
                    self.bump();
                }
                self.digits(10);
                true
            }
            _ => false,
        }
    }
    /// Takes any word directly after a number. Whether it means something is for the parser to say.
    fn suffix(&mut self) {
        while is_word(self.peek()) {
            self.bump();
        }
    }

    fn quoted(&mut self, start: usize, quote: u8) -> Kind {
        self.bump();
        loop {
            match self.peek() {
                c if c == quote => {
                    self.bump();
                    break;
                }
                c @ (END | b'\n' | b'\r') => {
                    self.open_literal(start, quote, c == END);
                    break;
                }
                b'\\' => {
                    self.bump();
                    if matches!(self.peek(), b'\'' | b'"' | b'\\') {
                        self.bump();
                    }
                }
                c => {
                    self.check_inside(c);
                    self.bump();
                }
            }
        }
        if quote == b'"' { Kind::Str } else { Kind::Char }
    }
    fn open_literal(&mut self, start: usize, quote: u8, at_end: bool) {
        let what = if quote == b'"' { "string" } else { "character" };
        let here = self.span(self.at, self.at);
        let (code, place) = match at_end {
            true => (10004, "file"),
            false => (10005, "line"),
        };
        let d = Diag::error(
            code,
            here,
            text!("the {what} literal is not closed before the end of the {place}"),
        )
        .here(text!("add '{}' here", quote as char))
        .label(self.span(start, start + 1), "it starts here")
        .fix(here, text!("{}", quote as char));
        self.problem(d);
    }
    fn check_inside(&mut self, c: u8) {
        if c == 0 {
            let d = Diag::error(
                10000,
                self.span(self.at, self.at + 1),
                "illegal character 0x00",
            )
            .help("write '\\0' for a zero byte");
            self.problem(d);
        } else if c == 0xef && self.wide().0 == '\u{fffd}' {
            self.not_utf8();
        }
    }
    /// `R"delimiter(text)delimiter"`. Nothing inside has a special meaning, except line continuations as everywhere.
    fn raw_string(&mut self, start: usize) -> Kind {
        let open = self.at;
        let mut delimiter = None;
        loop {
            let c = self.peek();
            match (c, delimiter) {
                (END, _) => {
                    let end = &self.text[open..delimiter.unwrap_or(open)];
                    let end = text!("){end}\"");
                    let mut d = Diag::error(
                        10004,
                        self.span(start, open),
                        "the raw string literal is not closed before the end of the file",
                    )
                    .here(text!("it ends only at '{end}'"));
                    // Nobody knows where the text should end when nothing in it looks like an end.
                    if let Some((from, to)) = delimiter.and_then(|at| self.other_end(at)) {
                        let there = self.span(from, to);
                        d = d
                            .label(there, "this has another word than the start")
                            .fix(there, end);
                    }
                    self.problem(d);
                    return Kind::Str;
                }
                (b'(', None) => delimiter = Some(self.at),
                (b'"', None) => {
                    self.quote_in_delimiter(open);
                    return Kind::Str;
                }
                (b'"', Some(end)) => {
                    let marker = &self.text.as_bytes()[open..end];
                    let before = &self.text.as_bytes()[end + 1..self.at];
                    if before
                        .strip_suffix(marker)
                        .is_some_and(|b| b.last() == Some(&b')'))
                    {
                        self.bump();
                        return Kind::Str;
                    }
                }
                _ => self.check_inside(c),
            }
            self.bump();
        }
    }
    /// The first `)word"` after a place.
    fn other_end(&self, from: usize) -> Option<(usize, usize)> {
        let text = &self.text[from..];
        let quotes = text.match_indices('"').map(|q| q.0);
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let mut ends = quotes.filter_map(|at| {
            let before = text[..at].trim_end_matches(is_word);
            before.ends_with(')').then_some((before.len() - 1, at + 1))
        });
        let (start, end) = ends.next()?;
        Some((from + start, from + end))
    }
    /// Reports a quote between `R"` and `(`, and takes the literal to its likely end so that nothing in it is read as code.
    ///
    /// That is the closing that belongs to the delimiter with its quotes, or else the next quote of the line.
    fn quote_in_delimiter(&mut self, open: usize) {
        let quote = self.at;
        // `R"""` is how other languages start such a text.
        while self.eat(b'"') {}
        // Nobody sees more messages, and looking through one long line for each of them could take forever.
        if self.problems.len() >= MAX_PROBLEMS {
            return;
        }
        let line = self.text[quote..].lines().next().unwrap_or("");
        let next = line[1..].find('"').map(|at| at + 2);
        if let Some(paren) = line.find('(') {
            let closing = text!("){}\"", &self.text[open..quote + paren]);
            let closing = line.find(&*closing).map(|at| at + closing.len());
            // Without a parenthesis in between, the next quote starts another literal.
            let next = next.filter(|&n| paren < n);
            self.at = quote + closing.or(next).unwrap_or(1);
        }
        let d = Diag::error(
            10010,
            self.span(quote, quote + 1),
            "a raw string literal needs '(' before its text",
        )
        .here("a quote cannot be part of the delimiter")
        .token(self.span(quote, quote + next.unwrap_or(1)))
        .help("write 'R\"(text)\"'");
        self.problem(d);
    }
}

/// Punctuation that no other character can follow to form a longer token.
fn single(c: u8) -> Option<Kind> {
    Some(match c {
        b';' => Kind::Semi,
        b',' => Kind::Comma,
        b'{' => Kind::LBrace,
        b'}' => Kind::RBrace,
        b'[' => Kind::LBracket,
        b']' => Kind::RBracket,
        b'(' => Kind::LParen,
        b')' => Kind::RParen,
        b'?' => Kind::Question,
        b'@' => Kind::At,
        b'~' => Kind::Tilde,
        b'.' => Kind::Dot,
        b':' => Kind::Colon,
        b'=' => Kind::Assign,
        b'+' => Kind::Plus,
        b'-' => Kind::Minus,
        b'*' => Kind::Star,
        b'/' => Kind::Slash,
        b'%' => Kind::Percent,
        b'&' => Kind::Amp,
        b'|' => Kind::Pipe,
        b'^' => Kind::Caret,
        b'!' => Kind::Bang,
        b'<' => Kind::Less,
        b'>' => Kind::Greater,
        _ => return None,
    })
}

/// The ASCII character that a full-width sign or an unusual space was meant to be.
fn look_alike(c: char) -> Option<char> {
    match c {
        '\u{a0}'
        | '\u{1680}'
        | '\u{2000}'..='\u{200b}'
        | '\u{2028}'
        | '\u{2029}'
        | '\u{202f}'
        | '\u{205f}'
        | '\u{3000}'
        | '\u{feff}' => Some(' '),
        '\u{ff01}'..='\u{ff5e}' => {
            let c = (c as u32 - 0xfee0) as u8;
            single(c).map(|_| c as char)
        }
        _ => None,
    }
}
