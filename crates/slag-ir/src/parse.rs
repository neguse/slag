//! Reads the text form that [`crate::print`] writes.
//!
//! Tests of passes, emitters and the interpreter start from this form, so they need neither the front end nor the core library.
//! A user can also give such a text, so nothing in it may lead to a panic here.
//! Whether the program has a meaning is for [`crate::verify`] to say, which relies on what is checked here: ids exist, and no struct contains itself.

use crate::body::*;
use crate::coop::{MatrixUse, TENSOR_DIMS, TensorClamp};
use crate::module::*;
use crate::native::Header;
use crate::nodes::*;
use crate::note::*;
use crate::op::*;
use crate::print::NAMELESS;
use crate::setup::*;
use crate::types::*;
use slag_base::{Id, List, Loc, Map, Name, Names, Shared, Span, Table, Text, text};

#[derive(Clone, PartialEq, Debug)]
enum Tok {
    Word(Text),
    Str(Text),
    /// Punctuation. `->` is stored as `>` after a `-` has been consumed.
    P(char),
    Arrow,
    End,
}

fn lex(s: &str) -> Result<List<(Tok, u32)>, Unread> {
    let mut out = List::new();
    let mut line = 1;
    let b = s.as_bytes();
    let mut i = 0;
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'$' || c >= 0x80;
    while i < b.len() {
        let c = b[i];
        match c {
            b'\n' => {
                line += 1;
                i += 1;
            }
            b' ' | b'\t' | b'\r' => i += 1,
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'"' => {
                let mut t = Text::new();
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    let c = s[i..].chars().next().unwrap_or(' ');
                    i += c.len_utf8();
                    line += u32::from(c == '\n');
                    if c != '\\' {
                        t.push(c);
                        continue;
                    }
                    let e = s[i..].chars().next().unwrap_or(' ');
                    i += e.len_utf8();
                    match e {
                        'n' => t.push('\n'),
                        't' => t.push('\t'),
                        'r' => t.push('\r'),
                        '0' => t.push('\0'),
                        'u' => {
                            let digits = s[i..].strip_prefix('{').and_then(|s| s.split_once('}'));
                            let c = digits.and_then(|(digits, _)| {
                                char::from_u32(u32::from_str_radix(digits, 16).ok()?)
                            });
                            let (Some((digits, _)), Some(c)) = (digits, c) else {
                                let what = "expected the number of a character, such as '\\u{7f}'";
                                return Err(Unread {
                                    line,
                                    what: what.into(),
                                });
                            };
                            t.push(c);
                            i += digits.len() + 2;
                        }
                        e => t.push(e),
                    }
                }
                i += 1;
                out.push((Tok::Str(t), line));
            }
            b'-' if b.get(i + 1) == Some(&b'>') => {
                out.push((Tok::Arrow, line));
                i += 2;
            }
            c if word(c) || (c == b'-' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) => {
                let start = i;
                i += 1;
                let number = c.is_ascii_digit() || c == b'-';
                // The name of a global or of a value may be a path, such as `@input.color`.
                let path = start > 0 && matches!(b[start - 1], b'@' | b'/');
                while i < b.len() {
                    let c = b[i];
                    // Numbers such as 1.5e-7 are one word, but `field.1` is three.
                    let more = word(c)
                        || (c == b'#' && b.get(i + 1).is_some_and(u8::is_ascii_digit))
                        || ((number || path) && c == b'.')
                        || (number && c == b'-' && matches!(b[i - 1], b'e' | b'E'));
                    if !more {
                        break;
                    }
                    i += 1;
                }
                out.push((Tok::Word(Text::from(&s[start..i])), line));
            }
            _ => {
                out.push((Tok::P(c as char), line));
                i += 1;
            }
        }
    }
    out.push((Tok::End, line));
    Ok(out)
}

type R<T> = Result<T, Text>;

/// Why a text is no module.
#[derive(Clone, PartialEq, Debug)]
pub struct Unread {
    /// The line where the reader has stopped, from 1 on.
    pub line: u32,
    pub what: Text,
}

impl core::fmt::Display for Unread {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "line {}: {}", self.line, self.what)
    }
}

/// How deep types, constants and regions may contain each other, because reading them takes that much of the stack.
/// The syntax of the source allows fewer levels, but a loop makes several regions of one.
const MAX_DEPTH: u32 = 800;

/// How many arrays and structs may be inside of each other in memory. Reading them takes no stack, but some passes follow them.
const MAX_LEVELS: u32 = 8000;

/// What refers to an item: its name, and the number behind it that tells it apart from others with the same name.
type Label = (Text, Option<u32>);

/// Reads a name without quotes, and the number behind it.
fn label_of(word: &str) -> Label {
    let (name, number) = match word.split_once('#') {
        Some((name, n)) => (name, n.parse().ok()),
        None => (word, None),
    };
    let name = if name == NAMELESS { "" } else { name };
    (name.into(), number)
}

struct Parser<'a, P: Expanded> {
    toks: List<(Tok, u32)>,
    at: usize,
    names: &'a mut Names,
    m: Module<P>,
    structs: Map<Label, StructId>,
    funcs: Map<Label, FuncId>,
    globals: Map<Label, GlobalId>,
    values: Map<Text, Val>,
    targets: Map<Text, InstId>,
    /// How many types, constants and regions around the next word are open.
    depth: u32,
}

/// Reads a module. The error names the line and what was expected there.
pub fn parse<P: Expanded>(source: &str, names: &mut Names) -> Result<Module<P>, Unread> {
    let mut p = Parser {
        toks: lex(source)?,
        at: 0,
        names,
        m: Module::new(),
        structs: Map::new(),
        funcs: Map::new(),
        globals: Map::new(),
        values: Map::new(),
        targets: Map::new(),
        depth: 0,
    };
    match p.module() {
        Ok(()) => Ok(p.m),
        Err(what) => Err(Unread {
            line: p.toks[p.at].1,
            what,
        }),
    }
}

impl<P: Expanded> Parser<'_, P> {
    fn module(&mut self) -> R<()> {
        self.declare()?;
        while self.peek() != &Tok::End {
            self.item()?;
        }
        self.connect()
    }
    /// Looks at what can only be judged when all items are known.
    fn connect(&mut self) -> R<()> {
        let entries = self.m.entries.len();
        for (_, g) in self.m.globals.iter() {
            if let Some(e) = g.entry.filter(|e| e.index() >= entries) {
                let name = self.names.get(g.name);
                return Err(text!(
                    "the global '{name}' belongs to entry point {}, but there are only {entries}",
                    e.0
                ));
            }
        }
        // How many structs are inside of each other from this one on. `None` while they are being counted.
        let mut levels: Map<StructId, Option<u32>> = Map::new();
        for id in self.m.structs.ids() {
            let mut open = List::from([id]);
            while let Some(&s) = open.last() {
                let fields = self.m.structs[s].fields.iter();
                let inner: List<_> = fields.filter_map(|f| self.held(f.ty)).collect();
                if !levels.contains_key(&s) {
                    levels.insert(s, None);
                    let unknown = |s: &StructId| !levels.contains_key(s);
                    open.extend(inner.iter().map(|i| i.0).filter(unknown));
                    if inner.iter().any(|i| levels.get(&i.0) == Some(&None)) {
                        let name = self.names.get(self.m.structs[s].name);
                        return Err(text!("the struct '{name}' contains itself"));
                    }
                    continue;
                }
                open.pop();
                let below = |i: &(StructId, u32)| Some((*levels.get(&i.0)?)? + i.1);
                let most = inner.iter().filter_map(below).max().unwrap_or(0) + 1;
                if most > MAX_LEVELS {
                    return Err(text!(
                        "more than {MAX_LEVELS} structs and arrays are inside of each other"
                    ));
                }
                levels.insert(s, Some(most));
            }
        }
        Ok(())
    }
    /// The struct that a value of the type has inside, and how many arrays are around it. A pointer only leads to one.
    fn held(&self, mut ty: TypeId) -> Option<(StructId, u32)> {
        for around in 0.. {
            ty = match self.m.types.get(ty) {
                Type::Struct(s) => return Some((s, around)),
                Type::Array { elem, .. }
                | Type::LateArray { elem, .. }
                | Type::RuntimeArray { elem, .. }
                | Type::ConstantBuffer { elem, .. }
                | Type::ParameterBlock { elem, .. } => elem,
                _ => return None,
            };
        }
        None
    }
    fn peek(&self) -> &Tok {
        &self.toks[self.at].0
    }
    fn next(&mut self) -> Tok {
        let t = self.toks[self.at].0.clone();
        if self.at + 1 < self.toks.len() {
            self.at += 1;
        }
        t
    }
    fn fail<T>(&self, want: &str) -> R<T> {
        let found = match self.peek() {
            Tok::Word(w) => text!("'{w}'"),
            Tok::Str(s) => text!("{s:?}"),
            Tok::P(c) => text!("'{c}'"),
            Tok::Arrow => text!("'->'"),
            Tok::End => text!("the end of the text"),
        };
        Err(text!("expected {want}, found {found}"))
    }
    /// The same for a word that has been taken already.
    fn fail_back<T>(&mut self, want: &str) -> R<T> {
        self.at = self.at.saturating_sub(1);
        self.fail(want)
    }
    /// Reads something that can contain more of its kind.
    fn inside<T>(&mut self, read: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(text!("this is inside of more than {MAX_DEPTH} others"));
        }
        let read = read(self);
        self.depth -= 1;
        read
    }
    fn is(&self, c: char) -> bool {
        self.peek() == &Tok::P(c)
    }
    fn eat(&mut self, c: char) -> bool {
        let y = self.is(c);
        if y {
            self.next();
        }
        y
    }
    fn expect(&mut self, c: char) -> R<()> {
        if self.eat(c) {
            Ok(())
        } else {
            self.fail(&text!("'{c}'"))
        }
    }
    fn is_word(&self, w: &str) -> bool {
        matches!(self.peek(), Tok::Word(t) if &**t == w)
    }
    fn eat_word(&mut self, w: &str) -> bool {
        let y = self.is_word(w);
        if y {
            self.next();
        }
        y
    }
    fn word(&mut self) -> R<Text> {
        match self.peek().clone() {
            Tok::Word(w) => {
                self.next();
                Ok(w)
            }
            _ => self.fail("a word"),
        }
    }
    /// A word that has a meaning.
    fn named<T>(&mut self, want: &str, find: impl FnOnce(&str) -> Option<T>) -> R<T> {
        let w = self.word()?;
        match find(&w) {
            Some(found) => Ok(found),
            None => self.fail_back(want),
        }
    }
    /// A number with 32 bits. A negative one stands for the same bits.
    fn num(&mut self) -> R<u32> {
        self.named("a number with 32 bits", |w| {
            let n = w.parse::<i64>().ok()?;
            u32::try_from(n)
                .ok()
                .or(i32::try_from(n).ok().map(|n| n as u32))
        })
    }
    fn small<T: TryFrom<u32>>(&mut self) -> R<T> {
        self.named("a smaller number", |w| T::try_from(w.parse().ok()?).ok())
    }
    fn string(&mut self) -> R<Text> {
        match self.next() {
            Tok::Str(s) => Ok(s),
            _ => self.fail_back("a string"),
        }
    }
    /// A name in quotes or without them, and the number that made it unique.
    fn label(&mut self) -> R<Label> {
        match self.next() {
            Tok::Word(w) => Ok(label_of(&w)),
            Tok::Str(s) => {
                let number = self.eat('#').then(|| self.num()).transpose()?;
                Ok((s, number))
            }
            _ => self.fail_back("a name"),
        }
    }
    /// A name that nothing refers to, so it has no number.
    fn name(&mut self) -> R<Name> {
        let (name, _) = self.label()?;
        Ok(self.names.add(&name))
    }
    /// Gives ids to all items first, because they may refer to later ones.
    fn declare(&mut self) -> R<()> {
        let mut depth = 0;
        for i in 0..self.toks.len() {
            self.at = i + 1;
            let is_new = match &self.toks[i].0 {
                Tok::P('{') => {
                    depth += 1;
                    true
                }
                Tok::P('}') => {
                    depth -= 1;
                    true
                }
                Tok::Word(w) if depth == 0 && &**w == "struct" => {
                    let label = self.label()?;
                    let id = self.m.structs.push(StructDef {
                        name: self.names.add(&label.0),
                        fields: List::new(),
                        memory: None,
                        outside: None,
                        keeps: false,
                        declared: None,
                        note: None,
                        span: Span::NONE,
                    });
                    self.structs.insert(label, id).is_none()
                }
                Tok::Word(w) if depth == 0 && &**w == "fn" => {
                    let id = FuncId::new(self.funcs.len());
                    let label = self.label()?;
                    self.funcs.insert(label, id).is_none()
                }
                // A type can name a constant whose value is the length of an array, and types come first.
                Tok::P('@') if depth == 0 && self.is_item(i) => {
                    let id = GlobalId::new(self.globals.len());
                    let label = self.label()?;
                    self.globals.insert(label, id).is_none()
                }
                _ => true,
            };
            if !is_new {
                self.at = i + 1;
                return self.fail("a name that no other item of its kind has");
            }
        }
        self.at = 0;
        Ok(())
    }
    /// Whether the `@` at this place starts the name of a new global.
    fn is_item(&self, at: usize) -> bool {
        const KINDS: [&str; 7] = [
            "param", "static", "shared", "const", "input", "output", "heap",
        ];
        let word = |back: usize| match at.checked_sub(back).map(|k| &self.toks[k].0) {
            Some(Tok::Word(w)) => &**w,
            _ => "",
        };
        KINDS.contains(&word(1)) || word(2) == "spec"
    }
    fn item(&mut self) -> R<()> {
        let w = self.word()?;
        match &*w {
            "types" => {
                self.ty()?;
                while self.eat(',') {
                    self.ty()?;
                }
                Ok(())
            }
            "struct" => self.struct_item(),
            "fn" => self.func(),
            "entry" => self.entry(),
            "param" => self.global(GlobalKind::Param, Space::Handle),
            "static" => self.global(GlobalKind::Static, Space::Private),
            "shared" => self.global(GlobalKind::Shared, Space::Shared),
            "const" => self.global(GlobalKind::Const, Space::Private),
            "spec" => {
                let n = self.num()?;
                self.global(GlobalKind::Specialization(n), Space::Private)
            }
            "input" => self.global(GlobalKind::Input, Space::Input),
            "output" => self.global(GlobalKind::Output, Space::Output),
            "heap" => self.global(GlobalKind::Heap, Space::Handle),
            "hashed" => {
                let s = self.string()?;
                let s = self.names.add(&s);
                self.m.hashed.push(s);
                Ok(())
            }
            _ => self.fail_back("an item"),
        }
    }
    fn struct_item(&mut self) -> R<()> {
        let label = self.label()?;
        let Some(&id) = self.structs.get(&label) else {
            return self.fail("a struct");
        };
        let declared = self.declaration(id)?;
        let note = self.note()?;
        let keeps = self.eat_word("keeps");
        let mut memory = None;
        if self.eat('[') {
            let rules = self.rules_name()?;
            self.word()?;
            let size = self.num()?;
            self.word()?;
            let align = self.num()?;
            let differs = self.eat_word("differs");
            self.expect(']')?;
            memory = Some(Memory {
                rules,
                size,
                align,
                differs,
            });
        }
        let mut outside = Outside::default();
        while let Tok::Word(w) = self.peek().clone() {
            self.next();
            let text = self.string()?;
            let text = self.names.add(&text);
            match Header::from_name(&w) {
                Some(h) => outside.headers.push((h, text)),
                None if &*w == "native" => outside.name = Some(text),
                None => return self.fail_back("'native' or something that a file needs"),
            }
        }
        self.expect('{')?;
        let mut fields = List::new();
        while !self.eat('}') {
            let name = self.name()?;
            self.expect(':')?;
            let mut f = Field::new(name, self.ty()?);
            if self.eat('@') {
                f.offset = Some(self.num()?);
            }
            f.io = self.io()?;
            f.format = self.format()?;
            f.coherent = self.eat_word("coherent");
            f.memory_words = self.memory_words();
            let [read, write] = [self.stages_of("read")?, self.stages_of("write")?];
            if read.is_some() || write.is_some() {
                f.access = Some(crate::PayloadAccess { read, write });
            }
            if self.eat_word("native") {
                let name = self.string()?;
                f.native = Some(self.names.add(&name));
            }
            f.made = self.eat_word("made") || declared.is_none();
            f.note = self.note()?;
            fields.push(f);
            self.eat(',');
        }
        self.m.structs[id].fields = fields;
        self.m.structs[id].memory = memory;
        self.m.structs[id].keeps = keeps;
        self.m.structs[id].declared = declared;
        self.m.structs[id].note = note;
        self.m.structs[id].outside = (outside != Outside::default()).then(|| Shared::new(outside));
        Ok(())
    }
    /// The declaration behind a struct: `made` for none, `of` for that of a struct from before, and otherwise one of its own.
    fn declaration(&mut self, id: StructId) -> R<Option<DeclId>> {
        if self.eat_word("made") {
            return Ok(None);
        }
        if !self.eat_word("of") {
            return Ok(Some(DeclId(id.0)));
        }
        let label = self.label()?;
        let first = self.structs.get(&label).filter(|first| **first < id);
        match first.and_then(|&first| self.m.structs[first].declared) {
            Some(d) => Ok(Some(d)),
            None => self.fail_back("a struct from before that the program declares"),
        }
    }
    /// `read(caller, anyhit)`: a set of stages that use a field of a payload.
    fn stages_of(&mut self, word: &str) -> R<Option<u8>> {
        if !self.eat_word(word) {
            return Ok(None);
        }
        self.expect('(')?;
        let mut set = 0;
        while !self.eat(')') {
            set |= self.named("a stage of a payload", crate::PayloadAccess::bit)?;
            self.eat(',');
        }
        Ok(Some(set))
    }
    fn note(&mut self) -> R<Option<NoteId>> {
        if !self.eat_word("note") {
            return Ok(None);
        }
        self.expect('(')?;
        let mut n = Note::default();
        while !self.eat(')') {
            let w = self.word()?;
            let at = match &*w {
                "name" => {
                    let s = self.string()?;
                    n.name = Some(self.names.add(&s));
                    continue;
                }
                "enum" => {
                    let s = self.string()?;
                    n.origin = Origin::Enum(self.names.add(&s));
                    continue;
                }
                "attr" => {
                    let a = self.attr()?;
                    n.attrs.push(a);
                    continue;
                }
                "default" => {
                    n.default = Some(self.constant()?);
                    continue;
                }
                "choices" => {
                    self.expect('(')?;
                    let mut choices = List::new();
                    while !self.eat(')') {
                        let number = self.num()?;
                        let name = self.string()?;
                        let ty = self.ty()?;
                        choices.push(Choice {
                            name: self.names.add(&name),
                            number,
                            ty,
                        });
                        self.eat(',');
                    }
                    n.choices = Some(choices);
                    continue;
                }
                "shared" => {
                    n.shared = true;
                    continue;
                }
                "implicit" => {
                    n.implicit = true;
                    continue;
                }
                "push" => At::PushConstant,
                "record" => At::ShaderRecord,
                "overlap" => At::Shared,
                "register" => {
                    self.expect('(')?;
                    let word = self.string()?;
                    let space = match self.is(')') {
                        true => Text::new(),
                        false => self.string()?,
                    };
                    self.expect(')')?;
                    At::Register {
                        word: self.names.add(&word),
                        space: self.names.add(&space),
                    }
                }
                "binding" | "attachment" | "location" | "index" | "offset" | "byte" => {
                    self.expect('(')?;
                    let index = self.num()?;
                    let at = match &*w {
                        "binding" => At::Binding {
                            index,
                            set: self.num()?,
                        },
                        "attachment" => At::InputAttachment(index),
                        "location" => At::Location(index),
                        "index" => At::Index(index),
                        "byte" => At::Byte(index),
                        _ => At::Offset(index),
                    };
                    self.expect(')')?;
                    at
                }
                w => match Origin::WORDS.iter().find(|o| o.0 == w) {
                    Some(o) => {
                        n.origin = o.1;
                        continue;
                    }
                    None => return self.fail_back("a remark"),
                },
            };
            n.places.push(Place {
                at,
                span: Span::NONE,
                word: Span::NONE,
            });
        }
        Ok(Some(self.m.notes.push(n)))
    }
    fn attr(&mut self) -> R<Attr> {
        let name = self.string()?;
        let mut args = List::new();
        self.expect('(')?;
        while !self.eat(')') {
            args.push(match self.next() {
                Tok::Str(s) => AttrArg::String(self.names.add(&s)),
                Tok::Word(w) if &*w == "other" => AttrArg::Other,
                Tok::Word(w) if matches!(&*w, "int" | "float") => {
                    self.named("a number", |n| match &*w {
                        "int" => n.parse().ok().map(AttrArg::Int),
                        _ => n.parse().ok().map(AttrArg::Float),
                    })?
                }
                _ => return self.fail_back("an attribute argument"),
            });
            self.eat(',');
        }
        Ok(Attr {
            name: self.names.add(&name),
            args,
        })
    }
    fn io(&mut self) -> R<Option<Io>> {
        let system = self.is_word("sys");
        if !system && !self.is_word("io") {
            return Ok(None);
        }
        self.next();
        self.expect('(')?;
        let (name, _) = self.label()?;
        let mut io = Io {
            semantic: self.names.add(&name),
            index: self.num()?,
            ..Io::default()
        };
        if system {
            io.system = System::from_name(&name);
            if io.system.is_none() {
                return Err(text!("there is no system value '{name}'"));
            }
            if self.eat_word("as") {
                io.semantic = self.name()?;
            }
        }
        while !self.eat(')') {
            let w = self.word()?;
            match &*w {
                "loc" => io.location = Some(self.num()?),
                "second" => io.second = true,
                "invariant" => io.invariant = true,
                "flat" => io.interp.flat = true,
                "noperspective" => io.interp.no_perspective = true,
                "centroid" => io.interp.centroid = true,
                "sample" => io.interp.sample = true,
                "pervertex" => io.interp.per_vertex = true,
                "perpatch" => io.interp.per_patch = true,
                "perprimitive" => io.interp.per_primitive = true,
                _ => return self.fail_back("an interpolation mode"),
            }
        }
        Ok(Some(io))
    }
    fn format(&mut self) -> R<Format> {
        if !self.eat_word("format") {
            return Ok(Format::UNKNOWN);
        }
        self.expect('(')?;
        let f = self.named("an image format", Format::from_name)?;
        self.expect(')')?;
        Ok(f)
    }
    fn memory_words(&mut self) -> MemoryWords {
        MemoryWords::from_flags(MemoryWords::NAMES.map(|w| self.eat_word(w)))
    }
    fn global(&mut self, kind: GlobalKind, space: Space) -> R<()> {
        self.expect('@')?;
        let name = self.name()?;
        self.expect(':')?;
        let ty = self.ty()?;
        let mut g = Global {
            format: Format::UNKNOWN,
            coherent: false,
            memory_words: MemoryWords::default(),
            exchange: None,
            is_kept: false,
            called: None,
            semantic: None,
            name,
            ty,
            kind,
            space,
            init: None,
            bindings: List::new(),
            io: None,
            entry: None,
            made: false,
            note: None,
            span: Span::NONE,
        };
        if kind == GlobalKind::Param && !self.m.has_resource(ty) {
            g.space = Space::Uniform;
        }
        if self.eat_word("in") {
            g.space = self.space()?;
        }
        if self.eat('=') {
            g.init = Some(self.constant()?);
        }
        while self.eat_word("bind") {
            self.expect('(')?;
            let all = BindClass::ALL.into_iter();
            let class = self.named("a binding class", |c| all.clone().find(|x| x.name() == c))?;
            let (set, index) = (self.num()?, self.num()?);
            self.expect(')')?;
            g.bindings.push(Binding {
                class,
                set,
                index,
                is_open: false,
            });
        }
        g.io = self.io()?;
        g.format = self.format()?;
        g.coherent = self.eat_word("coherent");
        g.memory_words = self.memory_words();
        if self.eat_word("exchanged") {
            g.exchange = Some(match self.eat_word("in") {
                true => Mode::In,
                false if self.eat_word("out") => Mode::Out,
                false => return self.fail("'in' or 'out'"),
            });
        }
        g.is_kept = self.eat_word("kept");
        if self.eat_word("called") {
            let text = self.string()?;
            g.called = Some(self.names.add(&text));
        }
        if self.eat_word("semantic") {
            let text = self.string()?;
            g.semantic = Some(self.names.add(&text));
        }
        if self.eat_word("entry") {
            g.entry = Some(EntryId(self.num()?));
        }
        g.made = self.eat_word("made");
        g.note = self.note()?;
        self.m.globals.push(g);
        Ok(())
    }
    fn space(&mut self) -> R<Space> {
        self.named("an address space", Space::from_name)
    }
    fn access(&mut self) -> Option<Access> {
        let a = Access::ALL.into_iter().find(|a| self.is_word(a.name()));
        if a.is_some() {
            self.next();
        }
        a
    }
    fn rules(&mut self) -> R<Rules> {
        if !self.eat(',') {
            return Ok(Rules::Target);
        }
        self.rules_name()
    }
    fn rules_name(&mut self) -> R<Rules> {
        let mut all = Rules::ALL.into_iter();
        self.named("layout rules", |w| all.find(|r| r.name() == w))
    }
    fn ty(&mut self) -> R<TypeId> {
        self.inside(Self::whole_type)
    }
    fn whole_type(&mut self) -> R<TypeId> {
        let w = self.word()?;
        let mut t = match &*w {
            "void" => self.m.types.add(Type::Void),
            "string" => self.m.types.add(Type::String),
            "sampler" => self.m.types.add(Type::Sampler { compare: false }),
            "sampler_cmp" => self.m.types.add(Type::Sampler { compare: true }),
            "accel" => self.m.types.add(Type::AccelerationStructure),
            "untyped" => self.m.types.add(Type::Untyped { sampler: false }),
            "untyped_sampler" => self.m.types.add(Type::Untyped { sampler: true }),
            "ptr" => {
                self.expect('<')?;
                let space = self.space()?;
                self.expect(',')?;
                let to = self.ty()?;
                self.expect('>')?;
                self.m.types.ptr(to, space)
            }
            "structured" | "storage" => {
                self.expect('<')?;
                let elem = self.ty()?;
                let mut access = Access::Read;
                if self.eat(',') {
                    match self.access() {
                        Some(a) => access = a,
                        None => return self.fail("an access"),
                    }
                }
                let rules = self.rules()?;
                self.expect('>')?;
                self.m.types.add(Type::StructuredBuffer {
                    elem,
                    access,
                    rules,
                    single: &*w == "storage",
                })
            }
            "bytes" => {
                self.expect('<')?;
                let access = self.access().unwrap_or(Access::Read);
                self.expect('>')?;
                self.m.types.add(Type::ByteBuffer { access })
            }
            "cbuffer" | "block" => {
                self.expect('<')?;
                let elem = self.ty()?;
                let rules = self.rules()?;
                self.expect('>')?;
                self.m.types.add(if &*w == "block" {
                    Type::ParameterBlock { elem, rules }
                } else {
                    Type::ConstantBuffer { elem, rules }
                })
            }
            "coopvec" => {
                self.expect('<')?;
                let elem = self.ty()?;
                let Type::Scalar(scalar) = self.m.types.get(elem) else {
                    return self.fail("a scalar type");
                };
                self.expect(',')?;
                let len = self.num()?;
                self.expect('>')?;
                self.m.types.add(Type::CoopVec { scalar, len })
            }
            "coopmat" => {
                self.expect('<')?;
                let elem = self.ty()?;
                let Type::Scalar(scalar) = self.m.types.get(elem) else {
                    return self.fail("a scalar type");
                };
                self.expect(',')?;
                let rows = self.num()?;
                self.expect(',')?;
                let cols = self.num()?;
                self.expect(',')?;
                let usage = self.named("the use of a matrix", MatrixUse::from_name)?;
                self.expect(',')?;
                let scope = self.named("a scope", Scope::from_name)?;
                self.expect('>')?;
                self.m.types.add(Type::CoopMat {
                    scalar,
                    rows,
                    cols,
                    usage,
                    scope,
                })
            }
            "tensor_layout" => {
                self.expect('<')?;
                let dims = self.small()?;
                self.expect(',')?;
                let clamp = self.named("a clamp mode", TensorClamp::from_name)?;
                self.expect('>')?;
                self.m.types.add(Type::TensorLayout { dims, clamp })
            }
            "tensor_view" => {
                self.expect('<')?;
                let dims = self.small()?;
                let mut order = [0; TENSOR_DIMS];
                for d in order.iter_mut().take(dims as usize) {
                    self.expect(',')?;
                    *d = self.small()?;
                }
                let sized = self.eat(',') && self.eat_word("sized");
                self.expect('>')?;
                self.m.types.add(Type::TensorView { dims, sized, order })
            }
            "outlet" => {
                self.expect('<')?;
                let kind = self.named("what an outlet is for", Outlet::from_name)?;
                self.expect(',')?;
                let of = self.ty()?;
                self.expect('>')?;
                self.m.types.add(Type::Outlet { of, kind })
            }
            "node" => {
                self.expect('<')?;
                let kind = self.named("a kind of records or nodes", NodeKind::from_name)?;
                self.expect(',')?;
                let of = self.ty()?;
                self.expect('>')?;
                self.m.types.add(Type::Node { of, kind })
            }
            "hitobject" => self.m.types.add(Type::HitObject),
            "rayquery" => {
                self.expect('<')?;
                let flags = self.num()?;
                self.expect('>')?;
                self.m.types.add(Type::RayQuery { flags })
            }
            "tex" => {
                self.expect('<')?;
                let mut all = TexShape::ALL.into_iter();
                let shape = self.named("a texture shape", |s| all.find(|x| x.name() == s))?;
                self.expect(',')?;
                let mut t = Texture {
                    shape,
                    array: false,
                    multisample: false,
                    samples: 0,
                    depth: false,
                    combined: false,
                    access: Access::Read,
                    elem: self.ty()?,
                    format: Format::UNKNOWN,
                    norm: None,
                };
                while self.eat(',') {
                    if let Some(a) = self.access() {
                        t.access = a;
                        continue;
                    }
                    let w = self.word()?;
                    if let Some(n) = Norm::ALL.into_iter().find(|n| n.name() == &*w) {
                        t.norm = Some(n);
                        continue;
                    }
                    match &*w {
                        "array" => t.array = true,
                        "ms" => t.multisample = true,
                        "samples" => t.samples = self.small()?,
                        "depth" => t.depth = true,
                        "combined" => t.combined = true,
                        "format" => {
                            t.format = self.named("an image format", Format::from_name)?;
                        }
                        _ => return self.fail_back("a texture property"),
                    }
                }
                self.expect('>')?;
                self.m.types.add(Type::Texture(t))
            }
            s if s.starts_with('$') => {
                let label = match &s[1..] {
                    "" => self.label()?,
                    word => label_of(word),
                };
                match self.structs.get(&label) {
                    Some(&id) => self.m.types.add(Type::Struct(id)),
                    None => return self.fail_back("a struct"),
                }
            }
            s => match numeric(s) {
                Some(t) => self.m.types.add(t),
                None => return self.fail_back("a type"),
            },
        };
        let mut arrays = 0;
        while self.eat('[') {
            arrays += 1;
            if arrays > MAX_LEVELS {
                return Err(text!("an array has more than {MAX_LEVELS} others inside"));
            }
            let late = match self.is_const() {
                true => Some(self.constant()?),
                false => None,
            };
            let len = match late.is_some() || self.is(']') || self.is_word("by") {
                true => None,
                false => Some(self.num()?),
            };
            let stride = if self.eat_word("by") { self.num()? } else { 0 };
            self.expect(']')?;
            t = self.m.types.add(match (len, late) {
                (Some(len), _) => Type::Array {
                    elem: t,
                    len,
                    stride,
                },
                (None, Some(len)) => Type::LateArray {
                    elem: t,
                    len,
                    stride,
                },
                (None, None) => Type::RuntimeArray { elem: t, stride },
            });
        }
        Ok(t)
    }
    fn is_const(&self) -> bool {
        match self.peek() {
            Tok::P('@') | Tok::Str(_) => true,
            Tok::Word(w) => {
                matches!(&**w, "true" | "false" | "zero" | "undef" | "const" | "calc")
                    || matches!(numeric(w), Some(Type::Scalar(_)))
            }
            _ => false,
        }
    }
    /// Constants up to the closing brace.
    fn constants(&mut self) -> R<List<ConstId>> {
        let mut items = List::new();
        while !self.eat('}') {
            items.push(self.constant()?);
            self.eat(',');
        }
        Ok(items)
    }
    fn constant(&mut self) -> R<ConstId> {
        self.inside(Self::whole_constant)
    }
    fn whole_constant(&mut self) -> R<ConstId> {
        let c = match self.next() {
            Tok::P('@') => Const::Global(self.known_global()?),
            Tok::Str(s) => Const::String(self.names.add(&s)),
            Tok::Word(w) => match &*w {
                "true" => Const::Scalar(Scalar::Bool, 1),
                "false" => Const::Scalar(Scalar::Bool, 0),
                "zero" | "undef" | "const" | "calc" => {
                    self.expect('<')?;
                    let t = self.ty()?;
                    self.expect('>')?;
                    match &*w {
                        "zero" => Const::Zero(t),
                        "undef" => Const::Undef(t),
                        "calc" => {
                            self.expect('{')?;
                            let op = self.named("what calculates with constants", |name| {
                                parse_op(name).filter(|(_, data)| *data == 0)
                            })?;
                            let args = self.constants()?;
                            Const::Calc {
                                op: op.0,
                                ty: t,
                                args,
                            }
                        }
                        _ => {
                            self.expect('{')?;
                            Const::Composite(t, self.constants()?)
                        }
                    }
                }
                w => {
                    let Some(Type::Scalar(s)) = numeric(w) else {
                        return self.fail_back("a constant");
                    };
                    self.expect('(')?;
                    let want = text!("a number for '{w}'");
                    let bits = self.named(&want, |n| scalar_bits(s, n))?;
                    self.expect(')')?;
                    Const::Scalar(s, bits)
                }
            },
            _ => return self.fail_back("a constant"),
        };
        Ok(self.m.consts.add(c))
    }
    fn val(&mut self) -> R<Val> {
        if self.is_const() {
            return Ok(Val::constant(self.constant()?));
        }
        self.expect('%')?;
        let w = self.word()?;
        match self.values.get(&w) {
            Some(&v) => Ok(v),
            None => self.fail_back("a value from before"),
        }
    }
    /// Operands start on the line of the instruction. A `%` on the next line defines something else.
    fn vals(&mut self) -> R<List<Val>> {
        let mut out = List::new();
        if self.toks[self.at].1 != self.toks[self.at - 1].1 {
            return Ok(out);
        }
        while self.is('%') || self.is_const() {
            out.push(self.val()?);
            if !self.eat(',') {
                break;
            }
        }
        Ok(out)
    }
    /// The place where a value is defined: its number and perhaps its name.
    fn define(&mut self) -> R<(Text, Name)> {
        self.expect('%')?;
        let w = self.word()?;
        let name = match self.eat('/') {
            true => self.name()?,
            false => Name::NONE,
        };
        Ok((w, name))
    }
    fn bind(&mut self, b: &mut Builder<P>, (w, name): (Text, Name), v: Val) {
        b.name(v, name);
        self.values.insert(w, v);
    }
    fn patch(&mut self) -> R<Option<Patch>> {
        if !self.eat_word("patch") {
            return Ok(None);
        }
        self.named("'received' or 'made'", Patch::from_name)
            .map(Some)
    }
    /// The global that a parameter names behind this word.
    fn global_behind(&mut self, word: &str) -> R<Option<GlobalId>> {
        if !self.eat_word(word) {
            return Ok(None);
        }
        self.expect('@')?;
        self.known_global().map(Some)
    }
    fn func(&mut self) -> R<()> {
        let name = self.name()?;
        self.expect('(')?;
        let (mut defs, mut tys, mut params) = (List::new(), List::new(), List::new());
        while !self.eat(')') {
            let d = self.define()?;
            self.expect(':')?;
            let mode = if self.eat_word("out") {
                Mode::Out
            } else if self.eat_word("inout") {
                Mode::InOut
            } else if self.eat_word("ref") {
                Mode::Ref
            } else {
                Mode::In
            };
            tys.push(self.ty()?);
            let name = match self.eat_word("named") {
                true => self.name()?,
                false => d.1,
            };
            params.push(Param {
                name,
                loc: Loc::NONE,
                mode,
                patch: self.patch()?,
                port: self.port()?,
                io: self.io()?,
                note: self.note()?,
                variable: self.global_behind("of")?,
                holds: self.global_behind("holds")?,
            });
            defs.push(d);
            self.eat(',');
        }
        if self.next() != Tok::Arrow {
            return self.fail_back("'->'");
        }
        let result = self.ty()?;
        let result_io = self.io()?;
        let inline = if self.eat_word("inline") {
            Inline::Always
        } else if self.eat_word("noinline") {
            Inline::Never
        } else if self.eat_word("small") {
            Inline::Small
        } else if self.eat_word("export") {
            Inline::Exported(self.num()?)
        } else {
            Inline::Free
        };
        let library = self.eat_word("library");
        self.values.clear();
        self.targets.clear();
        let mut b = Builder::new(&tys);
        for (i, d) in defs.into_iter().enumerate() {
            let v = b.param(i);
            self.bind(&mut b, d, v);
        }
        self.expect('{')?;
        self.insts(&mut b)?;
        self.m.funcs.push(Func {
            name,
            params,
            result,
            result_io,
            body: b.finish(),
            inline,
            library,
            span: Span::NONE,
        });
        Ok(())
    }
    /// Reads instructions up to the closing brace.
    fn insts(&mut self, b: &mut Builder<P>) -> R<()> {
        while !self.eat('}') {
            b.loc = Loc::NONE;
            self.inst(b)?;
            self.eat(';');
        }
        Ok(())
    }
    fn result_types(&mut self) -> R<List<TypeId>> {
        let mut out = List::new();
        if self.eat(':') {
            loop {
                out.push(self.ty()?);
                if !self.eat(',') {
                    break;
                }
            }
        }
        Ok(out)
    }
    fn data_words(&mut self) -> R<List<Text>> {
        let mut out = List::new();
        while self.eat('.') {
            out.push(self.word()?);
        }
        Ok(out)
    }
    fn flags(&mut self) -> R<u16> {
        Ok(if self.eat('!') { self.small()? } else { 0 })
    }
    fn inst(&mut self, b: &mut Builder<P>) -> R<()> {
        let mut defs = List::new();
        while self.is('%') {
            defs.push(self.define()?);
            if !self.eat(',') {
                self.expect('=')?;
            }
        }
        let op = self.named("an instruction", Op::from_name)?;
        let id = if op.has_regions() {
            self.inside(|p| p.structured(b, op))?
        } else {
            let mut data = 0;
            match op {
                Op::Break | Op::Continue | Op::Next => {
                    self.expect('^')?;
                    let t = self.word()?;
                    match self.targets.get(&t) {
                        Some(t) => data = t.0,
                        None => return self.fail_back("an instruction around this one"),
                    }
                }
                op if op.names_function() => data = self.known_func()?.0,
                Op::Var | Op::Shown | Op::Asm | Op::Native | Op::NativeRead => {
                    if let Tok::Str(s) = self.peek().clone() {
                        self.next();
                        data = self.names.add(&s).0;
                    }
                }
                _ => {
                    let words = self.data_words()?;
                    match data_bits(op, &words) {
                        Some(d) => data = d,
                        None => {
                            let words = Text::joined(words.iter().map(|w| &**w), ".");
                            return Err(text!("'{}' cannot have '{words}'", op.name()));
                        }
                    }
                }
            }
            let flags = self.flags()?;
            let args = if op.names_function() {
                self.expect('(')?;
                let a = self.vals()?;
                self.expect(')')?;
                a
            } else {
                self.vals()?
            };
            let tys = self.result_types()?;
            b.flags = flags;
            let id = b.emit(op, data, &args, &tys);
            b.flags = 0;
            id
        };
        if defs.len() != b.results(id).len() {
            return self.fail(&text!("{} results", defs.len()));
        }
        for (i, d) in defs.into_iter().enumerate() {
            let v = b.result(id, i);
            self.bind(b, d, v);
        }
        Ok(())
    }
    fn structured(&mut self, b: &mut Builder<P>, op: Op) -> R<InstId> {
        let data = match self.eat('.') {
            true => self.num()?,
            false => 0,
        };
        self.expect('^')?;
        let target = self.word()?;
        let flags = self.flags()?;
        let mut params = List::new();
        let mut args = List::new();
        if op == Op::Loop {
            self.expect('(')?;
            while !self.eat(')') {
                let d = self.define()?;
                self.expect(':')?;
                let t = self.ty()?;
                self.expect('=')?;
                args.push(self.val()?);
                params.push((d, t));
                self.eat(',');
            }
        } else {
            args = self.vals()?;
        }
        let tys = self.result_types()?;
        self.expect('{')?;
        let id;
        if op == Op::Switch {
            // The cases have to be known before the first region starts, so look ahead for them.
            let start = self.at;
            let mut cases = List::new();
            while !self.eat('}') {
                if !self.eat_word("case") {
                    return self.fail("a case");
                }
                let values = self.vals()?;
                let default = self.eat_word("default");
                cases.push((values, default));
                self.expect('{')?;
                let mut depth = 1;
                while depth > 0 {
                    match self.next() {
                        Tok::P('{') => depth += 1,
                        Tok::P('}') => depth -= 1,
                        Tok::End => return self.fail("'}'"),
                        _ => {}
                    }
                }
            }
            self.at = start;
            let [value] = args[..] else {
                return Err(text!("a 'switch' needs one value"));
            };
            let refs: List<(&[Val], bool)> = cases.iter().map(|(v, d)| (&v[..], *d)).collect();
            id = b.begin_switch(value, &refs, &tys);
            self.targets.insert(target, id);
            for i in 0..cases.len() {
                while !self.eat('{') {
                    self.next();
                }
                b.open(id, i, &[]);
                self.insts(b)?;
                b.close();
            }
            self.expect('}')?;
        } else {
            let regions = if matches!(op, Op::If | Op::Loop) {
                2
            } else {
                1
            };
            id = b.begin(op, data, &args, regions, &tys);
            self.targets.insert(target, id);
            let ptys: List<TypeId> = params.iter().map(|(_, t)| *t).collect();
            let vs = b.open(id, 0, &ptys);
            for ((d, _), v) in params.into_iter().zip(vs.iter()) {
                self.bind(b, d, Val::value(v));
            }
            self.insts(b)?;
            b.close();
            if op == Op::If {
                if !self.eat_word("else") {
                    return self.fail("else");
                }
                self.expect('{')?;
                b.open(id, 1, &[]);
                self.insts(b)?;
                b.close();
            }
            if op == Op::Loop {
                if !self.eat_word("step") {
                    return self.fail("step");
                }
                self.expect('(')?;
                let (mut defs, mut tys) = (List::new(), List::new());
                while !self.eat(')') {
                    defs.push(self.define()?);
                    self.expect(':')?;
                    tys.push(self.ty()?);
                    self.eat(',');
                }
                self.expect('{')?;
                let vs = b.open(id, 1, &tys);
                for (d, v) in defs.into_iter().zip(vs.iter()) {
                    self.bind(b, d, Val::value(v));
                }
                self.insts(b)?;
                b.close();
            }
        }
        b.set_flags(id, flags);
        Ok(id)
    }
    fn entry(&mut self) -> R<()> {
        let stage = self.named("a stage", Stage::from_name)?;
        let name = self.string()?;
        let name = self.names.add(&name);
        let func = self.known_func()?;
        let mut threads = [Count::default(); 3];
        if self.eat_word("threads") {
            for t in &mut threads {
                *t = if self.eat('@') {
                    Count::Constant(self.known_global()?, Span::NONE)
                } else {
                    Count::Known(self.num()?)
                };
            }
        }
        let early_depth = self.eat_word("early_depth");
        let wide_indices = self.eat_word("wide_indices");
        let setup = match self.eat_word("setup") {
            true => self.setup()?,
            false => Setup::default(),
        };
        let mut params = List::new();
        if self.eat_word("params") {
            self.expect('(')?;
            while !self.eat(')') {
                params.push(if self.eat('@') {
                    EntryParam::Uniform(self.known_global()?)
                } else {
                    EntryParam::Varying(self.num()?)
                });
                self.eat(',');
            }
        }
        let note = self.note()?;
        self.m.entries.push(EntryPoint {
            func,
            stage,
            name,
            threads,
            early_depth,
            wide_indices,
            setup,
            params,
            note,
        });
        Ok(())
    }
    /// A global that has been declared, after the `@`.
    fn known_global(&mut self) -> R<GlobalId> {
        let label = self.label()?;
        match self.globals.get(&label) {
            Some(&g) => Ok(g),
            None => self.fail_back("a global variable"),
        }
    }
    fn known_func(&mut self) -> R<FuncId> {
        let label = self.label()?;
        match self.funcs.get(&label) {
            Some(&f) => Ok(f),
            None => self.fail_back("a function"),
        }
    }
    /// One thing that a node says about itself, after `node` and its launch mode.
    fn node(&mut self, node: Option<&mut Node>) -> R<()> {
        let Some(node) = node else {
            return self.fail("'node' first");
        };
        let what = self.word()?;
        match &*what {
            "program_entry" => node.is_program_entry = true,
            "id" => node.id = Some(self.node_id()?),
            "records" => node.max_records = Some(self.num()?),
            _ => {
                node.grid = Some(Grid {
                    size: [self.num()?, self.num()?, self.num()?],
                    is_limit: &*what == "largest",
                })
            }
        }
        Ok(())
    }
    fn node_id(&mut self) -> R<NodeId> {
        let name = self.string()?;
        Ok(NodeId {
            name: self.names.add(&name),
            index: self.num()?,
        })
    }
    fn port(&mut self) -> R<Option<Port>> {
        if !self.eat_word("port") {
            return Ok(None);
        }
        self.expect('(')?;
        let mut p = Port::default();
        while !self.eat(')') {
            let what = self.word()?;
            match &*what {
                "records" => p.max_records = Some(self.num()?),
                "id" => p.id = Some(self.node_id()?),
                "array" => p.array_size = Some(self.num()?),
                "sparse" => p.is_sparse = true,
                _ => return self.fail_back("what a parameter of a node says"),
            }
            self.eat(',');
        }
        Ok(Some(p))
    }
    fn setup(&mut self) -> R<Setup> {
        self.expect('(')?;
        let mut s = Setup::default();
        while !self.eat(')') {
            let what = self.word()?;
            match &*what {
                "vertices" => s.vertices = self.num()?,
                "primitives" => s.primitives = self.num()?,
                "instances" => s.instances = self.num()?,
                "lanes" => {
                    let fewest = self.num()?;
                    s.lanes = match self.eat_word("to") {
                        true => {
                            let most = self.num()?;
                            let best = self.eat_word("best").then(|| self.num()).transpose()?;
                            Lanes::Within(fewest, most, best)
                        }
                        false => Lanes::Exactly(fewest),
                    };
                }
                "post_depth" => s.post_depth = true,
                "full_quads" => s.full_quads = true,
                "quad_slopes" => s.quad_slopes = true,
                "reconverges" => s.reconverges = true,
                "program_entry" | "largest" | "grid" | "id" | "records" => {
                    self.at -= 1;
                    self.node(s.node.as_mut())?;
                }
                "patch" => s.patch = Some(self.known_func()?),
                _ => {
                    let w = self.word()?;
                    let known = match &*what {
                        "takes" => {
                            s.takes = Primitive::from_name(&w);
                            s.takes.is_some()
                        }
                        "gives" => {
                            s.gives = Primitive::from_name(&w);
                            s.gives.is_some()
                        }
                        "domain" => {
                            s.domain = Domain::from_name(&w);
                            s.domain.is_some()
                        }
                        "partitioning" => {
                            s.partitioning = Partitioning::from_name(&w);
                            s.partitioning.is_some()
                        }
                        "node" => {
                            s.node = Launch::from_name(&w).map(|launch| Node {
                                launch,
                                grid: None,
                                id: None,
                                is_program_entry: false,
                                max_records: None,
                            });
                            s.node.is_some()
                        }
                        "fours" => {
                            let fours = Divided::from_name(&w);
                            s.fours = fours.unwrap_or_default();
                            fours.is_some()
                        }
                        "max_factor" => {
                            s.max_factor = w.parse().ok();
                            s.max_factor.is_some()
                        }
                        _ => false,
                    };
                    if !known {
                        return self.fail_back(&text!("what '{what}' can be"));
                    }
                }
            }
            self.eat(',');
        }
        Ok(s)
    }
}

/// Reads `float`, `float3`, `float3x4` and `float3x4c`.
fn numeric(w: &str) -> Option<Type> {
    let s = Scalar::ALL
        .into_iter()
        .chain(Scalar::STORED)
        .filter(|s| w.starts_with(s.name()))
        .max_by_key(|s| s.name().len())?;
    let rest = &w[s.name().len()..];
    let digit = |i: usize| {
        let c = rest.as_bytes().get(i).copied()?;
        (b'1'..=b'4').contains(&c).then(|| c - b'0')
    };
    match rest.len() {
        0 => Some(Type::Scalar(s)),
        1 => Some(Type::Vector(s, digit(0)?)),
        3 | 4 if rest.as_bytes()[1] == b'x' => Some(Type::Matrix {
            scalar: s,
            rows: digit(0)?,
            cols: digit(2)?,
            major: match rest.as_bytes().get(3) {
                None => Major::Row,
                Some(b'c') => Major::Column,
                _ => return None,
            },
        }),
        _ => None,
    }
}

fn scalar_bits(s: Scalar, n: &str) -> Option<u64> {
    if let Some(h) = n.strip_prefix("0x") {
        return u64::from_str_radix(h, 16).ok();
    }
    Some(match s {
        // Read as `f32`, so that the text is rounded once.
        Scalar::F32 => n.parse::<f32>().ok()?.to_bits() as u64,
        s if s.is_float() => s.float_bits(n.parse::<f64>().ok()?),
        Scalar::U64 => n.parse::<u64>().ok()?,
        _ => n.parse::<i64>().ok()? as u64,
    })
}

fn data_bits(op: Op, words: &[Text]) -> Option<u32> {
    let first = words.first().map(|w| &**w);
    Some(match op {
        Op::Swizzle | Op::StoreSwizzle | Op::WithSwizzle => {
            let c: Option<List<u32>> = first?
                .chars()
                .map(|c| "xyzw".find(c).map(|i| i as u32))
                .collect();
            Swizzle::new(&c?).0
        }
        Op::Ddx | Op::Ddy | Op::Fwidth => match first {
            None => 0,
            Some("coarse") => 1,
            Some("fine") => 2,
            _ => return None,
        },
        Op::TexSample | Op::TexGather | Op::TexLoad | Op::TexFeedback | Op::TexFootprint => {
            let mut s = Sample::PLAIN;
            for w in words {
                match &**w {
                    "bias" => s.level = Level::Bias,
                    "level" => s.level = Level::Explicit,
                    "grad" => s.level = Level::Gradient,
                    "zero" => s.level = Level::Zero,
                    "compare" => s.compare = true,
                    "offset" => s.offset = true,
                    "offsets" => s.offsets = true,
                    "min" => s.min_level = true,
                    "status" => s.status = true,
                    "red" => s.component = 0,
                    "green" => s.component = 1,
                    "blue" => s.component = 2,
                    "alpha" => s.component = 3,
                    _ => return None,
                }
            }
            s.to_bits()
        }
        Op::Atomic | Op::TexAtomic => {
            let scope = words
                .get(1)
                .map_or(Some(Scope::Device), |w| Scope::from_name(w))?;
            let mut data = crate::Atomic::from_name(first?)? as u32 | (scope as u32) << 8;
            for (k, w) in words.iter().skip(2).take(2).enumerate() {
                data = crate::Atomic::with_order(data, k, crate::Order::from_name(w)?);
            }
            data
        }
        Op::Load
        | Op::Store
        | Op::CoopLoad
        | Op::CoopStore
        | Op::CoopMatLoad
        | Op::CoopMatStore => {
            let mut u = MemoryUse::default();
            for w in words {
                match w.strip_prefix("align") {
                    Some(n) => {
                        u.align = Some(n.parse().ok().filter(|n: &u32| n.is_power_of_two())?)
                    }
                    None => u.scope = Some(Scope::from_name(w)?),
                }
            }
            u.to_bits()
        }
        Op::Barrier => {
            let has = |n: &str| words.iter().any(|w| &**w == n);
            Barrier {
                sync: has("sync"),
                shared: has("shared"),
                buffers: has("buffers"),
                images: has("images"),
                device: has("device"),
                wave: has("wave"),
            }
            .to_bits()
        }
        Op::Wave => Wave::from_name(first?)? as u32,
        Op::CoopMatMulAdd => match words.first() {
            Some(w) if &**w == "saturating" => 1,
            Some(_) => return None,
            None => 0,
        },
        Op::TensorSet => crate::TensorPart::from_name(first?)? as u32,
        Op::Pack | Op::Unpack => Packing::from_name(first?)? as u32,
        Op::SystemValue => System::from_name(first?)? as u32,
        Op::Attribute => crate::Attribute::from_name(first?)? as u32,
        Op::Clock => Scope::from_name(first?)? as u32,
        Op::TessFactors => crate::TessFactors::from_name(first?)? as u32,
        Op::Header => crate::Header::from_name(first?)? as u32,
        Op::RayQuery => crate::RayStep::from_name(first?)? as u32,
        Op::HitObject => crate::HitStep::from_name(first?)? as u32,
        Op::EndHit => crate::HitEnd::from_name(first?)? as u32,
        Op::Exchanged => crate::Space::from_name(first?)? as u32,
        Op::RayGet | Op::HitObjectGet => crate::RayValue::from_name(first?)? as u32,
        Op::RayQueryGet => {
            let of = match words.get(1).map(|w| &**w) {
                None => 0,
                Some("committed") => crate::rays::COMMITTED,
                _ => return None,
            };
            crate::RayValue::from_name(first?)? as u32 | of
        }
        Op::NodeIncrement => match first? {
            "thread" => 0,
            "group" => 1,
            _ => return None,
        },
        Op::Interlock => match first? {
            "begin" => 0,
            "end" => 1,
            _ => return None,
        },
        _ => match first {
            None => 0,
            Some(w) => w.parse::<i32>().ok()? as u32,
        },
    })
}

/// Reads an instruction with its data, such as `tex_sample.level.offset`.
pub fn parse_op(text: &str) -> Option<(Op, u32)> {
    let mut words = text.split('.');
    let op = Op::from_name(words.next()?)?;
    let words: List<Text> = words.map(Text::from).collect();
    Some((op, data_bits(op, &words)?))
}

/// Reads a module and gives up with the message when it is wrong. For tests.
pub fn parse_ok<P: Expanded>(source: &str, names: &mut Names) -> Module<P> {
    match parse(source, names) {
        Ok(m) => m,
        Err(e) => panic!("{e}"),
    }
}

/// Where a type table is needed without a module.
pub type TypeNames = Table<TypeId, Text>;
