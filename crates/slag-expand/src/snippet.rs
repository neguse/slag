//! SPIR-V before a declaration, as in `__target_intrinsic(spirv, "OpFAdd resultType resultId _0 _1")`.
//!
//! It is an older language than that of `spirv_asm`: `_0` is the first argument, and a word chooses between the instructions for several types.
//! It becomes the same [`Block`], so that nobody after this has to know it.

use slag_base::{Diag, List, Set, Span, Text, text};
use slag_ir::spirv::grammar::kind;
use slag_ir::spirv::{self, Block, Line, Opcode, Part, Target, Walk};
use slag_ir::{Pass, Scalar, Term, TermId, Val};
use slag_lower::GenericParam;
use slag_sema::World;

/// As many parts can a constant have.
const MOST_PARTS: usize = 4;

/// What keeps a text from being code.
enum Fault {
    Syntax,
    /// Nothing defines the id.
    Undefined(Text),
    /// The language has no such operand.
    Unknown(Text),
}

type R<T> = Result<T, Fault>;

#[derive(Clone, Debug)]
enum Item {
    ResultType,
    ResultId,
    Glsl450,
    Param(u32),
    Id(Text),
    Number(u32),
    Type(TermId),
    Constant(TermId),
    /// The name of an instruction of `GLSL.std.450`.
    Name(Text),
}

pub(crate) struct Snippet {
    pub block: Block,
    /// Types and constants, which follow the arguments of the function as operands.
    pub more: List<Val>,
}

struct Reader<'a> {
    w: &'a mut World,
    params: &'a [GenericParam],
    result: TermId,
    rest: &'a str,
    more: List<Val>,
    ids: Set<Text>,
}

/// Reads the text before a function. A mistake is reported at the name of the function, because the text has no places of its own.
pub(crate) fn read(
    w: &mut World,
    text: &str,
    params: &[GenericParam],
    result: TermId,
    at: Span,
) -> Option<Snippet> {
    let mut r = Reader {
        w,
        params,
        result,
        rest: text,
        more: List::new(),
        ids: Set::new(),
    };
    let block = match r.block() {
        Ok(block) => block,
        Err(fault) => {
            let help = "write instructions such as \"OpFAdd resultType resultId _0 _1\", with a ';' between them";
            let d = match fault {
                Fault::Syntax => {
                    Diag::error(29000, at, text!("this is no code for SPIR-V: {text}")).help(help)
                }
                Fault::Undefined(id) => {
                    let what = text!("nothing defines '%{id}' in this code for SPIR-V: {text}");
                    Diag::error(29001, at, what).help(text!(
                        "write '%{id} =' before the instruction that gives it"
                    ))
                }
                Fault::Unknown(word) => {
                    let what = text!("'{word}' means nothing in this code for SPIR-V: {text}");
                    Diag::error(29002, at, what)
                        .help("an operand is 'resultType', 'resultId', an argument such as '_0', a number, or a constant such as 'const(int, 1)'")
                }
            };
            r.w.diags.push(d);
            return None;
        }
    };
    let more = r.more;
    Some(Snippet { block, more })
}

/// Which of the words in `fi(a, b)` and `fus(a, b, c)` a type takes.
fn choice(word: &str, scalar: Option<Scalar>) -> Option<(usize, usize)> {
    let is_float = scalar.is_none_or(Scalar::is_float);
    let is_signed = scalar.is_some_and(Scalar::is_signed);
    match word {
        "fi" => Some((2, !is_float as usize)),
        "fus" if is_float => Some((3, 0)),
        "fus" => Some((3, 1 + is_signed as usize)),
        _ => None,
    }
}

impl<'a> Reader<'a> {
    fn skip(&mut self) {
        self.rest = self.rest.trim_start();
    }
    fn eat(&mut self, c: char) -> bool {
        self.skip();
        let rest = self.rest.strip_prefix(c);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }
    fn expect(&mut self, c: char) -> R<()> {
        self.eat(c).then_some(()).ok_or(Fault::Syntax)
    }
    fn word(&mut self) -> R<&'a str> {
        self.skip();
        let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let end = self.rest.find(|c| !is_part(c)).unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(end);
        self.rest = rest;
        (!word.is_empty()).then_some(word).ok_or(Fault::Syntax)
    }
    fn number(&mut self) -> R<&'a str> {
        self.skip();
        let is_part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+');
        let end = self.rest.find(|c| !is_part(c)).unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(end);
        self.rest = rest;
        (!word.is_empty()).then_some(word).ok_or(Fault::Syntax)
    }

    fn block(&mut self) -> R<Block> {
        let mut lines: List<Line> = List::new();
        loop {
            self.skip();
            if self.rest.is_empty() {
                break;
            }
            let line = self.line()?;
            lines.push(line);
            if !self.eat(';') {
                self.skip();
                if !self.rest.is_empty() {
                    return Err(Fault::Syntax);
                }
            }
        }
        let has_result = self.result != TermId::VOID;
        let Some(last) = lines.last_mut() else {
            return Err(Fault::Syntax);
        };
        // The value of the whole is what the last instruction gives.
        if has_result != last.target.is_some() {
            return Err(Fault::Syntax);
        }
        if has_result {
            last.target = Some(Target::Result);
        }
        Ok(Block {
            lines,
            assumes_valid: false,
            call: None,
        })
    }
    fn line(&mut self) -> R<Line> {
        let mut name = None;
        if self.eat('%') {
            name = Some(Text::from(self.word()?));
            self.expect('=')?;
        }
        let word = self.word()?;
        let number = match word.parse() {
            Ok(n) => Some(n),
            Err(_) => word
                .strip_prefix("Op")
                .and_then(|w| Some(spirv::op_named(w)?.0)),
        };
        let row = number.and_then(|n| Some((n, spirv::op_row(n)?)));
        let Some((number, row)) = row.filter(|(_, r)| !slag_sema::REFUSED.contains(&r.name)) else {
            return Err(Fault::Syntax);
        };
        let mut items = List::new();
        loop {
            self.skip();
            if self.rest.is_empty() || self.rest.starts_with(';') {
                break;
            }
            items.push(self.item()?);
        }
        let mut parts = List::new();
        let gives = self.fit(row.pattern, items, &mut parts)?;
        let target = match (gives, name) {
            (true, Some(n)) => {
                self.ids.insert(n.clone());
                Some(Target::Id(n))
            }
            // Only the last line can do without a name, and there it is the value of the whole.
            (true, None) => Some(Target::Id(Text::new())),
            (false, Some(_)) => return Err(Fault::Syntax),
            (false, None) => None,
        };
        Ok(Line {
            op: Opcode::Op(number as u16),
            target,
            parts,
        })
    }
    fn item(&mut self) -> R<Item> {
        if self.eat('%') {
            let name = self.word()?;
            return match self.ids.contains(name) {
                true => Ok(Item::Id(Text::from(name))),
                false => Err(Fault::Undefined(Text::from(name))),
            };
        }
        let word = self.word()?;
        if let Ok(n) = word.parse() {
            return Ok(Item::Number(n));
        }
        let param = word.strip_prefix('_').and_then(|n| n.parse().ok());
        if let Some(n) = param.filter(|&n: &u32| (n as usize) < self.params.len()) {
            return Ok(Item::Param(n));
        }
        // The first argument says which types the instruction is for.
        let subject = self.params.first().map_or(self.result, |p| p.ty);
        if let Some((count, taken)) = choice(word, self.w.element(subject).as_scalar()) {
            self.expect('(')?;
            let mut names = List::new();
            for k in 0..count {
                if k > 0 {
                    self.expect(',')?;
                }
                names.push(self.word()?);
            }
            self.expect(')')?;
            return self.named(names[taken]);
        }
        match word {
            "resultType" => Ok(Item::ResultType),
            "resultId" => Ok(Item::ResultId),
            "glsl450" => Ok(Item::Glsl450),
            "_type" => {
                self.expect('(')?;
                let (scalar, width) = self.type_name()?;
                self.expect(')')?;
                Ok(Item::Type(self.type_of(scalar, width)))
            }
            "const" => self.constant(),
            _ => self.named(word),
        }
    }
    fn named(&self, word: &str) -> R<Item> {
        let set = spirv::set_of("GLSL.std.450").flatten();
        match spirv::ext_named(set, word) {
            Some(_) => Ok(Item::Name(Text::from(word))),
            None => Err(Fault::Unknown(Text::from(word))),
        }
    }
    fn type_name(&mut self) -> R<(Scalar, u32)> {
        let word = self.word()?;
        let known = |w: &str| Scalar::ALL.into_iter().find(|s| s.name() == w);
        if let Some(s) = known(word) {
            return Ok((s, 1));
        }
        let (name, width) = word.split_at(word.len() - 1);
        match (known(name), width.parse()) {
            (Some(s), Ok(n @ 2..=4)) => Ok((s, n)),
            _ => Err(Fault::Unknown(Text::from(word))),
        }
    }
    fn type_of(&mut self, s: Scalar, width: u32) -> TermId {
        match width {
            1 => TermId::scalar(s),
            n => self.w.vector_of(s, n),
        }
    }
    /// `const(float2, 0.5, 1)`. Components without a value are zero, as upstream has them.
    fn constant(&mut self) -> R<Item> {
        self.expect('(')?;
        let (scalar, width) = self.type_name()?;
        let ty = TermId::scalar(scalar);
        let mut parts: List<TermId> = List::new();
        while self.eat(',') {
            let text = self.number()?;
            let bits = if scalar.is_float() {
                let value: f64 = text.parse().map_err(|_| Fault::Syntax)?;
                scalar.float_bits(value)
            } else {
                let value: i64 = text.parse().map_err(|_| Fault::Syntax)?;
                scalar.wrap(value as u64)
            };
            if parts.len() == MOST_PARTS {
                return Err(Fault::Syntax);
            }
            parts.push(self.w.terms.value(ty, bits));
        }
        self.expect(')')?;
        if parts.is_empty() || parts.len() > width as usize {
            return Err(Fault::Syntax);
        }
        let zero = self.w.terms.value(ty, 0);
        parts.resize(width as usize, zero);
        if width == 1 {
            return Ok(Item::Constant(parts[0]));
        }
        let ty = self.type_of(scalar, width);
        let items = self.w.terms.add_list(&parts);
        Ok(Item::Constant(
            self.w.terms.add(Term::Composite { ty, items }),
        ))
    }
    fn more(&mut self, t: TermId) -> u32 {
        let v = Val::constant(t);
        let at = self.more.iter().position(|&m| m == v);
        let at = at.unwrap_or_else(|| {
            self.more.push(v);
            self.more.len() - 1
        });
        (self.params.len() + at) as u32
    }
    /// Compares the operands with those that the instruction takes. Tells whether it gives something.
    fn fit(&mut self, pattern: u16, items: List<Item>, parts: &mut List<Part>) -> R<bool> {
        let mut walk = Walk::new(pattern);
        let set = spirv::set_of("GLSL.std.450").flatten();
        let mut gives = false;
        for item in items {
            let wanted = walk.take().ok_or(Fault::Syntax)?;
            let is_id = matches!(
                wanted,
                kind::IdRef | kind::IdScope | kind::IdMemorySemantics
            );
            let part = match item {
                Item::ResultId if wanted == kind::IdResult => {
                    gives = true;
                    continue;
                }
                Item::ResultType if wanted == kind::IdResultType => {
                    let n = self.more(self.result);
                    Part::Type(n)
                }
                Item::Type(t) if wanted == kind::IdResultType || is_id => {
                    let n = self.more(t);
                    Part::Type(n)
                }
                Item::Glsl450 if is_id => Part::Glsl450,
                Item::Param(n) if is_id => match self.params[n as usize].pass {
                    Pass::In => Part::Value(n),
                    _ => Part::Address(n),
                },
                Item::Id(name) if is_id => Part::Id(name),
                Item::Constant(t) if is_id => {
                    let n = self.more(t);
                    Part::Value(n)
                }
                Item::Number(n) if is_id && wanted != kind::IdRef => Part::Constant(n),
                Item::Name(name) if wanted == kind::LiteralExtInstInteger => {
                    let (n, _) = spirv::ext_named(set, &name).ok_or(Fault::Syntax)?;
                    walk.extended(set, n);
                    Part::Number(n)
                }
                Item::Number(n) if wanted == kind::LiteralExtInstInteger => {
                    walk.extended(set, n);
                    Part::Number(n)
                }
                Item::Number(n) if wanted == kind::LiteralInteger => Part::Number(n),
                Item::Number(n) if spirv::is_enum(wanted) && spirv::is_value(wanted, n) => {
                    walk.value(wanted, n);
                    Part::Number(n)
                }
                _ => return Err(Fault::Syntax),
            };
            parts.push(part);
        }
        walk.is_done().then_some(gives).ok_or(Fault::Syntax)
    }
}
