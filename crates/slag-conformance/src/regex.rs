//! A small regular expression engine for the `{{...}}` parts of FileCheck rules.
//!
//! The syntax is POSIX ERE as LLVM's `FileCheck` uses it: a backslash inside brackets is literal, and neither `.` nor a negated class crosses a line.
//! `\b` is the one extension, because some upstream rules rely on its usual meaning.
//! The leftmost match wins, and the longest one among those, as POSIX requires.

/// A set of bytes, one bit each.
type ByteSet = [u64; 4];

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Byte(u8),
    Set(ByteSet),
    Cat(Vec<Node>),
    Alt(Vec<Node>),
    Repeat(Box<Node>, u32, Option<u32>),
    /// Stores the matched text in the capture slot.
    Capture(usize, Box<Node>),
    /// Matches the text that the capture slot holds.
    Backref(usize),
    LineStart,
    LineEnd,
    WordBoundary,
    /// Holds where neither a letter, nor a digit, nor a fraction follows. No expression writes it.
    NumberEnd,
    /// Holds where no letter or digit stands on both sides, so that nothing has to keep two words apart. No expression writes it.
    Seam,
}

impl Node {
    /// Returns true if a set contains the byte.
    pub fn accepts(&self, byte: u8) -> bool {
        matches!(self, Node::Set(set) if contains(set, byte))
    }
}

/// Matches the text exactly.
pub fn literal(text: &str) -> Node {
    Node::Cat(text.bytes().map(Node::Byte).collect())
}

fn set_of(ranges: &[(u8, u8)]) -> ByteSet {
    let mut set = [0; 4];
    for &(low, high) in ranges {
        for byte in low..=high {
            set[byte as usize / 64] |= 1 << (byte % 64);
        }
    }
    set
}

fn contains(set: &ByteSet, byte: u8) -> bool {
    set[byte as usize / 64] >> (byte % 64) & 1 == 1
}

fn named_class(name: &[u8]) -> Option<&'static [(u8, u8)]> {
    Some(match name {
        b"alpha" => &[(b'a', b'z'), (b'A', b'Z')],
        b"digit" => &[(b'0', b'9')],
        b"alnum" => &[(b'a', b'z'), (b'A', b'Z'), (b'0', b'9')],
        b"xdigit" => &[(b'0', b'9'), (b'a', b'f'), (b'A', b'F')],
        b"space" => &[(b' ', b' '), (b'\t', b'\r')],
        b"blank" => &[(b' ', b' '), (b'\t', b'\t')],
        b"upper" => &[(b'A', b'Z')],
        b"lower" => &[(b'a', b'z')],
        b"punct" => &[(b'!', b'/'), (b':', b'@'), (b'[', b'`'), (b'{', b'~')],
        _ => return None,
    })
}

/// Parses one expression.
pub fn parse(text: &str) -> Result<Node, String> {
    let mut parser = Parser {
        text: text.as_bytes(),
        at: 0,
    };
    let node = parser.alternation()?;
    match parser.peek() {
        None => Ok(node),
        Some(_) => Err(format!("unbalanced `)` in the expression `{text}`")),
    }
}

struct Parser<'a> {
    text: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn eat(&mut self, byte: u8) -> bool {
        let found = self.peek() == Some(byte);
        self.at += found as usize;
        found
    }

    fn alternation(&mut self) -> Result<Node, String> {
        let mut branches = vec![self.sequence()?];
        while self.eat(b'|') {
            branches.push(self.sequence()?);
        }
        Ok(match branches.len() {
            1 => branches.remove(0),
            _ => Node::Alt(branches),
        })
    }

    fn sequence(&mut self) -> Result<Node, String> {
        let mut items = Vec::new();
        while let Some(byte) = self.peek() {
            if byte == b'|' || byte == b')' {
                break;
            }
            let atom = self.atom()?;
            items.push(self.repeated(atom)?);
        }
        Ok(Node::Cat(items))
    }

    fn atom(&mut self) -> Result<Node, String> {
        let byte = self.text[self.at];
        self.at += 1;
        Ok(match byte {
            b'(' => {
                let inner = self.alternation()?;
                if !self.eat(b')') {
                    return Err("missing `)` in an expression".into());
                }
                inner
            }
            b'[' => self.bracket()?,
            b'.' => Node::Set(set_of(&[(0, b'\n' - 1), (b'\n' + 1, 255)])),
            b'^' => Node::LineStart,
            b'$' => Node::LineEnd,
            b'*' | b'+' | b'?' => return Err("a repetition without an operand".into()),
            b'\\' => {
                let escaped = self.peek().ok_or("a trailing backslash")?;
                self.at += 1;
                match escaped {
                    b'b' => Node::WordBoundary,
                    b'1'..=b'9' => return Err("numbered backreferences are not supported".into()),
                    _ => Node::Byte(escaped),
                }
            }
            _ => Node::Byte(byte),
        })
    }

    fn repeated(&mut self, atom: Node) -> Result<Node, String> {
        let (min, max) = match self.peek() {
            Some(b'*') => (0, None),
            Some(b'+') => (1, None),
            Some(b'?') => (0, Some(1)),
            Some(b'{') if self.text.get(self.at + 1).is_some_and(u8::is_ascii_digit) => {
                self.at += 1;
                let min = self.number();
                let max = match self.eat(b',') {
                    false => Some(min),
                    true if self.peek() == Some(b'}') => None,
                    true => Some(self.number()),
                };
                if self.peek() != Some(b'}') {
                    return Err("missing `}` after a repetition count".into());
                }
                (min, max)
            }
            _ => return Ok(atom),
        };
        self.at += 1;
        Ok(Node::Repeat(Box::new(atom), min, max))
    }

    fn number(&mut self) -> u32 {
        let mut value = 0u32;
        while let Some(digit @ b'0'..=b'9') = self.peek() {
            value = value
                .saturating_mul(10)
                .saturating_add((digit - b'0') as u32);
            self.at += 1;
        }
        value
    }

    fn bracket(&mut self) -> Result<Node, String> {
        let negated = self.eat(b'^');
        let mut ranges = Vec::new();
        let first = self.at;
        loop {
            let byte = self.peek().ok_or("missing `]` in an expression")?;
            if byte == b']' && self.at > first {
                self.at += 1;
                break;
            }
            let rest = &self.text[self.at..];
            if rest.starts_with(b"[:")
                && let Some(end) = rest.windows(2).position(|pair| pair == b":]")
                && let Some(class) = named_class(&rest[2..end])
            {
                ranges.extend_from_slice(class);
                self.at += end + 2;
                continue;
            }
            self.at += 1;
            let is_range = self.peek() == Some(b'-')
                && self.text.get(self.at + 1).is_some_and(|&next| next != b']');
            if is_range {
                ranges.push((byte, self.text[self.at + 1]));
                self.at += 2;
            } else {
                ranges.push((byte, byte));
            }
        }
        let mut set = set_of(&ranges);
        if negated {
            set = set.map(|bits| !bits);
            set[b'\n' as usize / 64] &= !(1 << b'\n');
        }
        Ok(Node::Set(set))
    }
}

#[derive(Debug)]
enum Inst {
    Byte(u8),
    Set(ByteSet),
    /// Tries the first target before the second one.
    Split(usize, usize),
    Jump(usize),
    /// Stores the current position in the slot.
    Save(usize),
    Backref(usize),
    LineStart,
    LineEnd,
    WordBoundary,
    NumberEnd,
    Seam,
    Match,
}

/// A compiled pattern.
#[derive(Debug)]
pub struct Program {
    code: Vec<Inst>,
    captures: usize,
    /// Text that every match contains, used to skip lines quickly.
    required: Vec<u8>,
    has_backref: bool,
    /// A class such as `[[:space:]]` can match a line break.
    spans_lines: bool,
}

/// The byte range of a match, and the byte range of each capture.
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub start: usize,
    pub end: usize,
    pub captures: Vec<Option<(usize, usize)>>,
}

/// Guards against patterns with backreferences, which cannot use the visited set.
const STEP_LIMIT: usize = 5_000_000;

impl Program {
    /// `captures` is the number of capture slots that `node` uses.
    pub fn new(node: &Node, captures: usize) -> Self {
        let mut program = Program {
            code: Vec::new(),
            captures,
            required: longest_literal(node),
            has_backref: false,
            spans_lines: false,
        };
        program.emit(node);
        let is_break = |inst: &Inst| matches!(inst, Inst::Set(set) if contains(set, b'\n'));
        program.spans_lines = program.code.iter().any(is_break);
        program.code.push(Inst::Match);
        program
    }

    fn emit(&mut self, node: &Node) {
        match node {
            Node::Byte(byte) => self.code.push(Inst::Byte(*byte)),
            Node::Set(set) => self.code.push(Inst::Set(*set)),
            Node::Cat(items) => items.iter().for_each(|item| self.emit(item)),
            Node::Alt(branches) => {
                let mut exits = Vec::new();
                for (index, branch) in branches.iter().enumerate() {
                    if index + 1 == branches.len() {
                        self.emit(branch);
                        break;
                    }
                    let split = self.code.len();
                    self.code.push(Inst::Split(split + 1, 0));
                    self.emit(branch);
                    exits.push(self.code.len());
                    self.code.push(Inst::Jump(0));
                    self.code[split] = Inst::Split(split + 1, self.code.len());
                }
                let end = self.code.len();
                for exit in exits {
                    self.code[exit] = Inst::Jump(end);
                }
            }
            Node::Repeat(inner, min, max) => {
                for _ in 0..*min {
                    self.emit(inner);
                }
                match max {
                    // The visited set stops a loop whose body matched nothing.
                    None => {
                        let split = self.code.len();
                        self.code.push(Inst::Split(split + 1, 0));
                        self.emit(inner);
                        self.code.push(Inst::Jump(split));
                        self.code[split] = Inst::Split(split + 1, self.code.len());
                    }
                    Some(max) => {
                        let mut splits = Vec::new();
                        for _ in *min..*max {
                            splits.push(self.code.len());
                            self.code.push(Inst::Split(0, 0));
                            self.emit(inner);
                        }
                        let end = self.code.len();
                        for split in splits {
                            self.code[split] = Inst::Split(split + 1, end);
                        }
                    }
                }
            }
            Node::Capture(index, inner) => {
                self.code.push(Inst::Save(index * 2));
                self.emit(inner);
                self.code.push(Inst::Save(index * 2 + 1));
            }
            Node::Backref(index) => {
                self.has_backref = true;
                self.code.push(Inst::Backref(*index));
            }
            Node::LineStart => self.code.push(Inst::LineStart),
            Node::LineEnd => self.code.push(Inst::LineEnd),
            Node::WordBoundary => self.code.push(Inst::WordBoundary),
            Node::NumberEnd => self.code.push(Inst::NumberEnd),
            Node::Seam => self.code.push(Inst::Seam),
        }
    }

    /// Finds the leftmost match in `text`.
    ///
    /// The search goes line by line, because few patterns can match a line break.
    /// Both ends of `text` count as line ends, as in FileCheck.
    pub fn find(&self, text: &[u8]) -> Option<Match> {
        if self.spans_lines {
            find_bytes(text, &self.required)?;
            return self.find_within(text);
        }
        let mut line_start = 0;
        loop {
            if !self.required.is_empty() {
                let found = find_bytes(&text[line_start..], &self.required)?;
                line_start += line_begin(&text[line_start..], found);
            }
            let line_end = find_byte(&text[line_start..], b'\n').map(|at| line_start + at);
            let line = &text[line_start..line_end.unwrap_or(text.len())];
            if let Some(mut found) = self.find_within(line) {
                found.start += line_start;
                found.end += line_start;
                for (start, end) in found.captures.iter_mut().flatten() {
                    *start += line_start;
                    *end += line_start;
                }
                return Some(found);
            }
            line_start = line_end? + 1;
        }
    }

    fn find_within(&self, text: &[u8]) -> Option<Match> {
        let width = text.len() + 1;
        let mut visited = vec![0u64; (self.code.len() * width).div_ceil(64)];
        let mut steps = 0;
        for start in 0..=text.len() {
            // A state that failed from an earlier start fails again, so `visited` stays across starts.
            let mut best: Option<Match> = None;
            let mut slots = vec![usize::MAX; self.captures * 2];
            let mut stack = vec![Step::Run(0, start)];
            while let Some(step) = stack.pop() {
                let (mut pc, mut at) = match step {
                    Step::Run(pc, at) => (pc, at),
                    Step::Restore(slot, value) => {
                        slots[slot] = value;
                        continue;
                    }
                };
                loop {
                    steps += 1;
                    if self.has_backref {
                        if steps > STEP_LIMIT {
                            return None;
                        }
                    } else {
                        let bit = pc * width + at;
                        if visited[bit / 64] >> (bit % 64) & 1 == 1 {
                            break;
                        }
                        visited[bit / 64] |= 1 << (bit % 64);
                    }
                    let next = text.get(at).copied();
                    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
                    let advance = match &self.code[pc] {
                        Inst::Byte(byte) => (next == Some(*byte)).then_some(1),
                        Inst::Set(set) => next.is_some_and(|b| contains(set, b)).then_some(1),
                        Inst::LineStart => (at == 0 || text[at - 1] == b'\n').then_some(0),
                        Inst::LineEnd => next.is_none_or(|b| b == b'\n').then_some(0),
                        Inst::WordBoundary => {
                            let before = at > 0 && is_word(text[at - 1]);
                            (before != next.is_some_and(is_word)).then_some(0)
                        }
                        Inst::Seam => {
                            let before = at > 0 && is_word(text[at - 1]);
                            (!(before && next.is_some_and(is_word))).then_some(0)
                        }
                        Inst::NumberEnd => {
                            let goes_on = |b: u8| b.is_ascii_alphanumeric() || b"_.".contains(&b);
                            (!next.is_some_and(goes_on)).then_some(0)
                        }
                        Inst::Backref(index) => {
                            let (from, to) = (slots[index * 2], slots[index * 2 + 1]);
                            let known = from != usize::MAX && to != usize::MAX;
                            (known && text[at..].starts_with(&text[from..to])).then(|| to - from)
                        }
                        Inst::Save(slot) => {
                            stack.push(Step::Restore(*slot, slots[*slot]));
                            slots[*slot] = at;
                            Some(0)
                        }
                        Inst::Jump(target) => {
                            pc = *target;
                            continue;
                        }
                        Inst::Split(first, second) => {
                            stack.push(Step::Run(*second, at));
                            pc = *first;
                            continue;
                        }
                        Inst::Match => {
                            if best.as_ref().is_none_or(|best| at > best.end) {
                                let captures = slots
                                    .chunks(2)
                                    .map(|pair| (pair[1] != usize::MAX).then(|| (pair[0], pair[1])))
                                    .collect();
                                best = Some(Match {
                                    start,
                                    end: at,
                                    captures,
                                });
                            }
                            None
                        }
                    };
                    match advance {
                        Some(count) => {
                            at += count;
                            pc += 1;
                        }
                        None => break,
                    }
                }
            }
            if best.is_some() {
                return best;
            }
        }
        None
    }
}

enum Step {
    Run(usize, usize),
    /// Undoes a `Save` when the search backs out of it.
    Restore(usize, usize),
}

/// Returns the longest run of plain bytes that every match of `node` contains.
fn longest_literal(node: &Node) -> Vec<u8> {
    let Node::Cat(items) = node else {
        return match node {
            Node::Byte(byte) => vec![*byte],
            Node::Capture(_, inner) => longest_literal(inner),
            _ => Vec::new(),
        };
    };
    let mut best = Vec::new();
    let mut run = Vec::new();
    for item in items {
        if let Node::Byte(byte) = item {
            run.push(*byte);
            continue;
        }
        for candidate in [std::mem::take(&mut run), longest_literal(item)] {
            if candidate.len() > best.len() {
                best = candidate;
            }
        }
    }
    if run.len() > best.len() { run } else { best }
}

pub fn find_byte(text: &[u8], byte: u8) -> Option<usize> {
    text.iter().position(|&b| b == byte)
}

/// Returns the position of the first occurrence of `needle`.
pub fn find_bytes(text: &[u8], needle: &[u8]) -> Option<usize> {
    let Some((&first, rest)) = needle.split_first() else {
        return Some(0);
    };
    let mut at = 0;
    while let Some(found) = find_byte(&text[at..], first) {
        at += found + 1;
        if text[at..].starts_with(rest) {
            return Some(at - 1);
        }
    }
    None
}

fn line_begin(text: &[u8], at: usize) -> usize {
    text[..at]
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |newline| newline + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(pattern: &str, text: &str) -> Option<String> {
        let program = Program::new(&parse(pattern).unwrap(), 0);
        program
            .find(text.as_bytes())
            .map(|m| text[m.start..m.end].to_string())
    }

    #[test]
    fn finds_the_leftmost_longest_match() {
        assert_eq!(find("a|ab|abc", "xabcd").as_deref(), Some("abc"));
        assert_eq!(find("[0-9]+", "ab 123 4567").as_deref(), Some("123"));
        assert_eq!(find("(ab)*c", "xababc").as_deref(), Some("ababc"));
        assert_eq!(find("x{2,3}", "x xxxx").as_deref(), Some("xxx"));
        assert_eq!(find("a*", "baa").as_deref(), Some(""));
    }

    #[test]
    fn stays_inside_one_line() {
        assert_eq!(find("a.*b", "a1\n2b a3b").as_deref(), Some("a3b"));
        assert_eq!(find("a[^x]*b", "a\nb"), None);
        assert_eq!(find("^b$", "a\nb\nc").as_deref(), Some("b"));
        assert_eq!(find("c$", "a\nb\nc").as_deref(), Some("c"));
    }

    #[test]
    fn reads_brackets_like_posix() {
        assert_eq!(find("[[:alpha:]_]+", "12ab_3").as_deref(), Some("ab_"));
        assert_eq!(find("[]a]+", "x]a]").as_deref(), Some("]a]"));
        assert_eq!(find(r"[\t]+", r"a\tb").as_deref(), Some(r"\t"));
        assert_eq!(find("[a-]+", "x-a-").as_deref(), Some("-a-"));
    }

    #[test]
    fn terminates_on_an_empty_loop_body() {
        assert_eq!(find("(a*)*b", "aaab").as_deref(), Some("aaab"));
        assert_eq!(find("(a*)*b", "aaac"), None);
    }

    #[test]
    fn supports_word_boundaries_and_escapes() {
        assert_eq!(find(r"\bif\b", "elif if(x)").as_deref(), Some("if"));
        assert_eq!(find(r"a\.b\[", "axb a.b[").as_deref(), Some("a.b["));
    }

    #[test]
    fn matches_backreferences_to_captures() {
        let word = parse("[a-z]+").unwrap();
        let node = Node::Cat(vec![
            Node::Capture(0, Box::new(word)),
            Node::Byte(b'='),
            Node::Backref(0),
        ]);
        let found = Program::new(&node, 1).find(b"ab=cd xy=xy").unwrap();
        assert_eq!((found.start, found.end), (6, 11));
        assert_eq!(found.captures, [Some((6, 8))]);
    }

    #[test]
    fn rejects_broken_expressions() {
        for broken in ["(a", "a)", "[a", "*a", "a{2"] {
            assert!(parse(broken).is_err(), "{broken}");
        }
    }
}
