//! What the source says about a declaration in the words and attributes around it, for the program that uses it.
//!
//! Each function reads one declaration when somebody asks, and answers in the types of the IR.
//! Expansion never sees the syntax tree, so what a word means is decided only here.
//!
//! Where a function takes `d`, it is the declaration of `s` itself or, for a parameter, that of the parameter of `s`.

use crate::glsl::ray_attribute;
use crate::registers::names_overlap;
use crate::world::*;
use slag_base::{List, Loc, Name, Span, Text, text};
use slag_ir::{At, Format, Inline, Io, MemoryWords, Mode, Note, Place, Primitive, Sym, System};
use slag_syntax::{DeclId, Expr, ModKind, Modifier, Word};

impl World {
    /// Whether the source has a body for a function.
    pub fn has_written_body(&self, s: Sym) -> bool {
        self.decl(s).body.is_some()
    }
    /// Whether the source has a value with which a variable starts.
    pub fn has_written_value(&self, s: Sym) -> bool {
        self.decl(s).init.is_some()
    }
    /// Whether the source says that the host sets a variable or parameter.
    pub fn is_uniform(&self, s: Sym, d: DeclId) -> bool {
        self.ast_of(s).has(d, Word::Uniform)
    }
    /// Whether all threads see what is written to the memory of a declaration, and what else the words before it say about this memory.
    pub fn memory_of(&self, s: Sym, d: DeclId) -> (bool, MemoryWords) {
        let ast = self.ast_of(s);
        let has = |w| ast.has(d, w);
        let words = MemoryWords::from_flags([
            has(Word::Volatile),
            has(Word::Restrict),
            has(Word::ReadOnly),
            has(Word::WriteOnly),
        ]);
        // What may change at any time is changed by other threads.
        let coherent = has(Word::Coherent) || has(Word::GloballyCoherent) || words.is_volatile;
        (coherent, words)
    }
    /// The format that a declaration of an image names.
    /// The checker has reported a name that is no format.
    pub fn named_format(&self, s: Sym, d: DeclId) -> Option<Format> {
        let ast = self.ast_of(s);
        let mut names = ast.mods(d).iter().filter_map(|m| match m.kind {
            ModKind::Attribute if m.name == self.attrs.format => {
                match ast.exprs[*ast.args(m.args).first()?] {
                    Expr::Str(n) => Some(n),
                    _ => None,
                }
            }
            ModKind::Layout => Some(m.name),
            _ => None,
        });
        names.find_map(|n| Format::from_name(self.name(n)))
    }
    /// The word behind the colon of a parameter, as written.
    pub fn semantic_of(&mut self, s: Sym, d: DeclId) -> Option<Name> {
        let ast = self.ast_of(s);
        let mut mods = ast.mods(d).iter();
        let m = mods.find(|m| m.kind == ModKind::Semantic)?;
        let (name, written) = (self.name(m.name), self.sources.text(m.span));
        // A macro that stands there is not the word itself.
        let text = match (written.strip_prefix(name), m.data) {
            (Some(_), _) => Text::from(written),
            (None, 0) => name.into(),
            (None, n) => text!("{name}{n}"),
        };
        Some(self.names.add(&text))
    }
    /// What the words after the colon and before the type say about a value that is exchanged between stages.
    pub fn io_of(&self, s: Sym, d: DeclId) -> Option<Io> {
        let mut io = Io::default();
        let mut found = false;
        for m in self.ast_of(s).mods(d) {
            match m.kind {
                ModKind::Semantic => {
                    io.semantic = m.name;
                    io.index = m.data;
                    io.system = System::from_semantic(self.name(m.name));
                    found = true;
                }
                ModKind::Word(word) => {
                    let i = &mut io.interp;
                    if word == Word::Payload {
                        io.system = Some(System::MeshPayload);
                        found = true;
                    }
                    let flag = match word {
                        Word::NoInterpolation | Word::Flat => &mut i.flat,
                        Word::NoPerspective => &mut i.no_perspective,
                        Word::Centroid => &mut i.centroid,
                        Word::Sample => &mut i.sample,
                        Word::PerVertex => &mut i.per_vertex,
                        _ => continue,
                    };
                    *flag = true;
                    found = true;
                }
                ModKind::Attribute if self.name(m.name) == "vk::invariant" => {
                    io.invariant = true;
                    found = true;
                }
                _ => {}
            }
        }
        found.then_some(io)
    }
    /// How another stage or the hardware exchanges a variable outside of functions, when `in` or `out` stands before it.
    pub fn exchange_of(&self, s: Sym) -> Option<Mode> {
        let (ast, d) = (self.ast_of(s), self.syms[s].decl);
        match (ast.has(d, Word::In), ast.has(d, Word::Out)) {
            (true, false) => Some(Mode::In),
            (false, true) => Some(Mode::Out),
            _ => None,
        }
    }
    /// What the words before a parameter of a geometry shader say about the primitive that it receives.
    pub fn primitive_of(&self, s: Sym, d: DeclId) -> Option<Primitive> {
        let words = [
            (Word::Point, Primitive::Point),
            (Word::Line, Primitive::Line),
            (Word::LineAdj, Primitive::LineAdj),
            (Word::Triangle, Primitive::Triangle),
            (Word::TriangleAdj, Primitive::TriangleAdj),
        ];
        let ast = self.ast_of(s);
        let found = words.into_iter().find(|&(word, _)| ast.has(d, word));
        found.map(|(_, primitive)| primitive)
    }
    /// The number that `layout(location = 1)` gives to a variable.
    ///
    /// GLSL has none without a number.
    /// An attribute of Slang can leave it to the compiler.
    pub fn location_of(&mut self, s: Sym) -> Res<Option<u32>> {
        let ast = self.ast_of(s);
        let mods = ast.mods(self.syms[s].decl);
        if let Some(m) = mods
            .iter()
            .find(|m| ray_attribute(self.name(m.name)).is_some())
        {
            return Ok(self.numbers(s, &ast, m)?.first().copied());
        }
        let mut found = 0;
        for m in mods {
            if m.kind == ModKind::Layout && self.name(m.name) == "location" {
                found = self.numbers(s, &ast, m)?.first().copied().unwrap_or(0);
            }
        }
        Ok(Some(found))
    }
    /// What the source says about a declaration for the host.
    /// The code does not need it.
    ///
    /// What the type was before expansion is not in it.
    pub fn note_of(&mut self, s: Sym, d: DeclId) -> Res<Note> {
        let ast = self.ast_of(s);
        Ok(Note {
            places: self.places_of(s, d)?,
            attrs: self.own_attributes(s, d)?,
            shared: ast.has(d, Word::Shared),
            span: ast.decls[d].name_span,
            ..Note::default()
        })
    }
    /// The places that the source chooses for a parameter or member.
    fn places_of(&mut self, s: Sym, d: DeclId) -> Res<List<Place>> {
        let ast = self.ast_of(s);
        let mut out = List::new();
        // `layout(binding = 1, set = 2)` says one thing in two entries.
        let mut binding: Option<(u32, u32, Span)> = None;
        for m in ast.mods(d) {
            let at = match m.kind {
                ModKind::Register => {
                    let word = match m.data {
                        // The checker has reported it.
                        // Digits that are made up here would give it a place all the same.
                        Modifier::NO_NUMBER => Text::from(self.name(m.name)),
                        n => text!("{}{n}", self.name(m.name)),
                    };
                    let space = match ast.args(m.args).get(1).map(|&e| ast.exprs[e]) {
                        Some(Expr::Name(n)) => n,
                        _ => Name::NONE,
                    };
                    At::Register {
                        word: self.names.add(&word),
                        space,
                    }
                }
                ModKind::PackOffset => At::Offset(m.data * 4),
                ModKind::Layout => {
                    let n = self.numbers(s, &ast, m)?.first().copied().unwrap_or(0);
                    match self.name(m.name) {
                        "binding" => {
                            let b = binding.get_or_insert((n, 0, m.span));
                            b.0 = n;
                            continue;
                        }
                        "set" => {
                            let b = binding.get_or_insert((0, n, m.span));
                            b.1 = n;
                            continue;
                        }
                        "location" => At::Location(n),
                        "index" => At::Index(n),
                        "input_attachment_index" => At::InputAttachment(n),
                        "push_constant" => At::PushConstant,
                        "shaderRecordEXT" | "shaderRecordNV" => At::ShaderRecord,
                        _ => continue,
                    }
                }
                ModKind::Attribute if self.name(m.name) == "allow" => {
                    match ast.args(m.args).first().map(|&e| ast.exprs[e]) {
                        Some(Expr::Str(t)) if names_overlap(self.name(t)) => At::Shared,
                        _ => continue,
                    }
                }
                ModKind::Attribute => {
                    let n = self.numbers(s, &ast, m)?;
                    let first = n.first().copied().unwrap_or(0);
                    match self.name(m.name) {
                        "vk::binding" => At::Binding {
                            index: first,
                            set: n.get(1).copied().unwrap_or(0),
                        },
                        "vk::location" => At::Location(first),
                        "vk::index" => At::Index(first),
                        "vk::offset" => At::Byte(first),
                        "vk::input_attachment_index" => At::InputAttachment(first),
                        "vk::push_constant" => At::PushConstant,
                        "vk::shader_record" => At::ShaderRecord,
                        _ => continue,
                    }
                }
                _ => continue,
            };
            out.push(Place {
                at,
                span: m.span,
                word: self.last_name(m.span),
            });
        }
        if let Some((index, set, span)) = binding {
            out.push(Place {
                at: At::Binding { index, set },
                span,
                word: span,
            });
        }
        Ok(out)
    }
    /// The last word of the name with which an attribute or something like `register(t0)` starts.
    fn last_name(&self, span: Span) -> Span {
        let text = self.sources.text(span);
        let name = text.split('(').next().unwrap_or("");
        let before = name.rfind("::").map_or(0, |at| {
            let rest = &name[at + 2..];
            name.len() - rest.trim_start().len()
        });
        self.sources
            .first_word(Span::new(Loc(span.start.0 + before as u32), span.end))
    }
    /// Whether the body of a function is to take the place of its calls.
    pub fn inline_of(&self, s: Sym) -> Inline {
        let is_library = self.is_library(s);
        // The short ones of the library take the place of a call without the names of their parameters, which nobody would know.
        let asks = self.has_attr(s, self.attrs.force_inline)
            || !is_library && self.has_attr(s, self.attrs.force_inline_early);
        // The value of a default argument is nearly always a constant, and the callee may need to know it.
        if self.gives_default(s) || asks {
            Inline::Always
        } else if self.has_attr(s, self.attrs.noinline) {
            Inline::Never
        } else if is_library {
            Inline::Small
        } else {
            Inline::Free
        }
    }
}
