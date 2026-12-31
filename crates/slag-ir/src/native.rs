//! Text in the language of the target that a program gives for a call, as [`Op::Native`](crate::Op::Native) carries it.
//!
//! The text names what the call has: `$0` is the first argument, `$T0` its type, `$TR` the type of the result.
//! What each of them becomes depends on the types of the arguments, so an emitter writes them, and everyone before it only counts.

use crate::Inst;
use crate::op::names;
use slag_base::{Diag, Loc, Name, Names, Span, Text, text};

/// What `data` of an instruction names.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Native<'a> {
    /// The function whose calls the text replaces, for messages.
    pub name: &'a str,
    /// A letter for each argument of the function, which are the first operands: `a` for the place of an atomic number, and `v` for everything else.
    pub params: &'a str,
    /// A letter for each operand that follows, because the program wrote it after the text: `v` for a value and `t` for a type, for which the undefined value of the type stands.
    pub extras: &'a str,
    pub text: &'a str,
}

impl<'a> Native<'a> {
    /// The text of an instruction. The data of one that is no text means something else, so it is never read as a name.
    pub fn of(names: &'a Names, i: &Inst) -> Option<Native<'a>> {
        match i.op.is_native() {
            true => Native::read(names.get(Name(i.data))),
            false => None,
        }
    }
    pub fn read(data: &'a str) -> Option<Native<'a>> {
        let (head, text) = data.split_once('\n')?;
        let (operands, name) = head.split_once(' ')?;
        let (params, extras) = operands.split_once('+')?;
        Some(Native {
            name,
            params,
            extras,
            text,
        })
    }
    pub fn write(&self) -> Text {
        let Native {
            name,
            params,
            extras,
            text,
        } = self;
        text!("{params}+{extras} {name}\n{text}")
    }
    /// How many arguments the function has.
    pub fn count(&self) -> u32 {
        self.params.len() as u32
    }
    fn letter(&self, n: u32) -> Option<u8> {
        let mut all = self.params.bytes().chain(self.extras.bytes());
        all.nth(n as usize)
    }
    /// Whether an operand stands for its type.
    pub fn is_type(&self, n: u32) -> bool {
        self.letter(n) == Some(b't')
    }
    /// Whether an operand is a place where an atomic number is.
    pub fn is_atomic(&self, n: u32) -> bool {
        self.letter(n) == Some(b'a')
    }
    /// How the text stands for a call.
    pub fn form(&self) -> Form<'a> {
        if self.text == ".operator[]" {
            return Form::Element;
        }
        match self.text.strip_prefix('.') {
            Some(name) if is_name(name) => Form::Method(name),
            None if is_name(self.text) => Form::Function(self.text),
            _ => Form::Text(Pieces(self.text)),
        }
    }
    /// Stands in the place of a text whose derivative is wanted.
    /// Only what is left when all branches are decided shows whether that matters, so it is reported after that.
    pub const UNDERIVED: &'static str = "<no derivative>";
    /// The same for a `spirv_asm` block that has the address of a variable.
    /// Nobody knows what the block does to the variable, and so not what happens to the derivative beside it.
    pub const UNDERIVED_BLOCK: &'static str = "<no derivative of a block>";

    /// What to report about an instruction in the place of something without a derivative.
    pub fn lack_of_derivative(&self, at: Loc) -> Option<Diag> {
        if self.text == Self::UNDERIVED_BLOCK {
            let at = Span::at(at, "spirv_asm".len());
            let what = "a 'spirv_asm' block that has the address of a variable has no derivative";
            let help = "let the block give a value with 'result', or call a function with this block as 'no_diff'";
            return Some(Diag::error(41901, at, what).help(help));
        }
        if self.text != Self::UNDERIVED {
            return None;
        }
        let name = self.name;
        let what = text!("the derivative of the code that '{name}' has for a target");
        let help = text!(
            "give '{name}' a derivative with '[ForwardDerivative(...)]' or '[BackwardDerivative(...)]'"
        );
        Some(Diag::unsupported(Span::at(at, 1), what, help))
    }

    /// Whether the text only says that the target cannot do this, as upstream's own library writes it.
    pub fn is_refusal(&self) -> bool {
        self.text.starts_with("<invalid intrinsic")
            || ["invalid texture shape", "<Not supported>"].contains(&self.text)
    }
    /// How often the text writes operand `n` as a value.
    pub fn uses(&self, n: u32) -> u32 {
        let pieces = match self.form() {
            Form::Text(pieces) => pieces,
            _ => return (n < self.count()) as u32,
        };
        // Behind this piece a number may mean the operand after it. Only the types tell, so both count.
        let mut skips = false;
        let count = pieces.map(|p| match p {
            Piece::Arg(k) | Piece::Padded(k) | Piece::Literal(k) => {
                k == n || skips && k > 0 && k.checked_add(1) == Some(n)
            }
            Piece::Args(first) => (first..self.count()).contains(&n),
            Piece::Extra(k) => self.count().checked_add(k) == Some(n),
            Piece::Sampled => n < 2,
            Piece::SkipSampler => {
                skips = true;
                false
            }
            _ => false,
        });
        count.map(u32::from).sum()
    }
    /// Whether the text writes something that follows from the type of operand `n`.
    pub fn names_type(&self, n: u32) -> bool {
        let Form::Text(mut pieces) = self.form() else {
            return false;
        };
        pieces.any(|p| match p {
            Piece::Type(k) | Piece::Scalar(k) | Piece::Count(k) | Piece::First(k) => k == n,
            Piece::Last(k) => k == n,
            // These are about the texture that comes first.
            Piece::Cast | Piece::Width | Piece::SkipSampler => n == 0,
            _ => false,
        })
    }
}

/// Whether a text is a name, perhaps with the namespace that it is in. Such a text gets the arguments of the call behind it.
fn is_name(text: &str) -> bool {
    let is_word = |w: &str| w.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    !text.is_empty()
        && !text.starts_with(|c: char| c.is_ascii_digit())
        && text.split("::").all(is_word)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form<'a> {
    /// `name(a, b)`
    Function(&'a str),
    /// `a.name(b)`
    Method(&'a str),
    /// `a[b]`, or `a[b] = c` when there is a third argument.
    Element,
    Text(Pieces<'a>),
}

/// The parts of a text from left to right.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pieces<'a>(&'a str);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece<'a> {
    Text(&'a str),
    /// `$2`: the argument in parentheses.
    Arg(u32),
    /// `$*2`: this argument and all after it, with commas between them.
    Args(u32),
    /// `$!2`: an argument that has to be constant, as it is written. A text stands without its quotes.
    Literal(u32),
    /// `$T2`: the type of an argument, for a texture that of its elements.
    Type(u32),
    /// `$TR`
    ResultType,
    /// `$S2`: the type of one component.
    Scalar(u32),
    /// `$N2`: the number of components.
    Count(u32),
    /// `$V2`: the argument as a vector of four, with zeros behind it.
    Padded(u32),
    /// `$[2]`: a value or type that the program wrote after the text.
    Extra(u32),
    /// `$w2b`: the letters of all components but the last.
    First(u32),
    /// `$w2e`: the letter of the last component.
    Last(u32),
    /// `$p`: the texture and the sampler as the one value that GLSL wants. After a texture that brings its own sampler, the numbers count one more than there are arguments.
    Sampled,
    /// `$q`: what follows does not count the sampler that a texture brought with it.
    SkipSampler,
    /// `$c`: a cast to the elements of the texture when they are halves, up to the end of the text.
    Cast,
    /// `$z`: the letters of the components that the elements of the texture have.
    Width,
    /// `$C`: a part of a name that only CUDA has.
    Nothing,
    /// Whatever else begins with `$`.
    Unknown(&'a str),
}

impl<'a> Iterator for Pieces<'a> {
    type Item = Piece<'a>;
    fn next(&mut self) -> Option<Piece<'a>> {
        let Some(rest) = self.0.strip_prefix('$') else {
            let end = self.0.find('$').unwrap_or(self.0.len());
            let (text, rest) = self.0.split_at(end);
            self.0 = rest;
            return (!text.is_empty()).then_some(Piece::Text(text));
        };
        let whole = self.0;
        let known = placeholder(rest);
        let (piece, rest) = known.unwrap_or_else(|| {
            let len = rest.chars().next().map_or(0, char::len_utf8);
            let digits = rest[len..].bytes().take_while(u8::is_ascii_digit);
            let len = len + digits.count();
            (Piece::Unknown(&whole[..1 + len]), &rest[len..])
        });
        self.0 = rest;
        Some(piece)
    }
}

/// Reads what stands behind a `$`, and gives the text after it.
fn placeholder(text: &str) -> Option<(Piece<'_>, &str)> {
    let first = text.chars().next()?;
    let rest = &text[first.len_utf8()..];
    let simple = match first {
        'p' => Some(Piece::Sampled),
        'q' => Some(Piece::SkipSampler),
        'c' => Some(Piece::Cast),
        'z' => Some(Piece::Width),
        'C' => Some(Piece::Nothing),
        _ => None,
    };
    if let Some(piece) = simple {
        return Some((piece, rest));
    }
    if first.is_ascii_digit() {
        let (n, rest) = number(text)?;
        return Some((Piece::Arg(n), rest));
    }
    if let (Some(rest), 'T') = (rest.strip_prefix('R'), first) {
        return Some((Piece::ResultType, rest));
    }
    let (n, rest) = number(rest)?;
    Some(match first {
        '*' => (Piece::Args(n), rest),
        '!' => (Piece::Literal(n), rest),
        'T' => (Piece::Type(n), rest),
        'S' => (Piece::Scalar(n), rest),
        'N' => (Piece::Count(n), rest),
        'V' => (Piece::Padded(n), rest),
        '[' => (Piece::Extra(n), rest.strip_prefix(']')?),
        'w' => match rest.strip_prefix('b') {
            Some(rest) => (Piece::First(n), rest),
            None => (Piece::Last(n), rest.strip_prefix('e')?),
        },
        _ => return None,
    })
}

fn number(text: &str) -> Option<(u32, &str)> {
    let end = text.find(|c: char| !c.is_ascii_digit());
    let (digits, rest) = text.split_at(end.unwrap_or(text.len()));
    Some((digits.parse().ok()?, rest))
}

names! {
    /// What a file needs before its code because of something in it. `data` of [`Op::Header`](crate::Op::Header).
    Header {
        /// Text that stands before all declarations.
        Prelude "prelude",
        /// The name of an extension of GLSL.
        GlslExtension "glsl_extension",
        /// The number of a version of GLSL.
        GlslVersion "glsl_version",
        /// The name of an extension of WGSL.
        WgslExtension "wgsl_extension",
        /// The number of a version of SPIR-V, such as `1.4`.
        SpirvVersion "spirv_version",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slag_base::List;

    fn native(text: &str) -> Native<'_> {
        Native {
            name: "f",
            params: "va",
            extras: "v",
            text,
        }
    }

    #[test]
    fn a_text_survives_being_written() {
        for (name, extras, text) in [("f", "vt", "a\nb $0"), ("operator +", "tv", "")] {
            let old = Native {
                name,
                extras,
                ..native(text)
            };
            assert_eq!(Native::read(&old.write()), Some(old));
        }
        assert_eq!(Native::read("f"), None);
    }

    #[test]
    fn placeholders_are_found_between_other_text() {
        let Form::Text(pieces) = native("a($12, $T0)$z + $[0]$TR$w1b$w1e$*1$!0$").form() else {
            panic!("this is no name");
        };
        let found: List<Piece> = pieces.collect();
        let wanted = [
            Piece::Text("a("),
            Piece::Arg(12),
            Piece::Text(", "),
            Piece::Type(0),
            Piece::Text(")"),
            Piece::Width,
            Piece::Text(" + "),
            Piece::Extra(0),
            Piece::ResultType,
            Piece::First(1),
            Piece::Last(1),
            Piece::Args(1),
            Piece::Literal(0),
            Piece::Unknown("$"),
        ];
        assert_eq!(&found[..], wanted);
    }

    #[test]
    fn what_is_no_placeholder_is_reported_with_its_letter() {
        for text in [
            "$$",
            "$Q",
            "$T",
            "$[x]",
            "$[1",
            "$w0",
            "$99999999999",
            "$G0",
            "$é",
        ] {
            let Form::Text(mut pieces) = native(text).form() else {
                panic!("this is no name");
            };
            assert!(matches!(pieces.next(), Some(Piece::Unknown(_))), "{text}");
        }
    }

    #[test]
    fn names_are_called_and_texts_are_filled_in() {
        assert_eq!(native("metal::max").form(), Form::Function("metal::max"));
        assert_eq!(native(".sample").form(), Form::Method("sample"));
        assert_eq!(native(".operator[]").form(), Form::Element);
        for text in ["", "a.b", "a:b", "2x", ".", "max($0)"] {
            assert!(matches!(native(text).form(), Form::Text(_)), "{text}");
        }
    }

    #[test]
    fn uses_are_counted_for_every_kind_of_operand() {
        let n = native("max($0, $0) + $*0 + $V1 + $[0] + $T1");
        assert_eq!([0, 1, 2].map(|k| n.uses(k)), [3, 2, 1]);
        assert_eq!([0, 1, 2].map(|k| native("max").uses(k)), [1, 1, 0]);
    }
}
