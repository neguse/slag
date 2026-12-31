//! What the module tells about its source: files, lines, and what the source calls functions, variables and types.

use super::asm::push_string;
use super::emit::{Emitter, buffer_name, scope_number};
use super::func::Body;
use super::names::{debug, op, storage_class};
use super::separate::NOTHING;
use slag_base::*;
use slag_ir::*;

/// How much the module tells about its source.
#[derive(Clone, Copy, Default)]
pub enum Debug<'a> {
    #[default]
    None,
    /// The file, the line and the column of each instruction, with `OpLine`.
    Lines(&'a Sources),
    /// Also the texts of the files, the functions, the variables and their types, with `NonSemantic.Shader.DebugInfo.100`.
    Full(&'a Sources),
}

impl<'a> Debug<'a> {
    fn sources(self) -> Option<&'a Sources> {
        match self {
            Debug::None => None,
            Debug::Lines(s) | Debug::Full(s) => Some(s),
        }
    }
}

pub const SET: &str = "NonSemantic.Shader.DebugInfo.100";

/// Whether an instruction of the set is about the code next to it, and stands in a function for that.
pub fn is_about_code(number: u32) -> bool {
    matches!(
        number,
        debug::DebugScope
            | debug::DebugNoScope
            | debug::DebugDeclare
            | debug::DebugValue
            | debug::DebugLine
            | debug::DebugNoLine
            | debug::DebugFunctionDefinition
    )
}

/// The versions of the set and of DWARF whose rules the descriptions follow.
const SET_VERSION: u32 = 100;
const DWARF_VERSION: u32 = 5;
/// The number of the language in `OpSource` and `DebugCompilationUnit`.
const SLANG: u32 = 11;
/// The flag of types whose place in memory may differ from what is described.
const UNKNOWN_LAYOUT: u32 = 1 << 17;
/// The bytes of text that every reader of a module takes in one instruction.
const LONGEST_TEXT: usize = 0xffff;

/// A position as the module tells it.
#[derive(Clone, Copy, PartialEq, Default)]
struct Told {
    /// The id of the file.
    file: u32,
    line: u32,
    column: u32,
    /// The next column, or the same one at the end of a line, because validators compare it with the text.
    end: u32,
}

/// A described type: its id, its size in bytes and its alignment.
type Described = (u32, u32, u32);

#[derive(Default)]
pub struct Descriptions {
    /// The files by the path that is shown: an `OpString` for lines alone, otherwise a `DebugSource`.
    files: Map<Text, u32>,
    unit: Option<u32>,
    types: Map<TypeId, Described>,
    funcs: Map<FuncId, u32>,
}

/// How the variables of one function are described.
#[derive(Default)]
pub struct Scope {
    /// The description of the function. 0 when nothing but lines is told.
    func: u32,
    /// The current block has told the scope of its instructions.
    entered: bool,
    /// What the module has told last. It holds only up to the end of a block.
    at: Told,
    /// The addresses of whole variables. Any other one can only lead to a part, which a description cannot name.
    pub whole: Set<ValueId>,
}

impl<'a> Emitter<'a> {
    /// Says from which language the module comes.
    ///
    /// A text of a file says it as well, and only at the end it is known whether there is one.
    pub fn tell_language(&mut self, is_end: bool) {
        let has_texts = self.options.has_sources && matches!(self.options.debug, Debug::Lines(_));
        if has_texts == is_end && self.told.files.is_empty() {
            self.w.put(|s| &mut s.strings, op::Source, &[SLANG, 1]);
        }
    }
    fn is_full(&self) -> bool {
        matches!(self.options.debug, Debug::Full(_))
    }
    /// Imports a set of instructions that change nothing about what the module does.
    pub fn nonsemantic(&mut self, set: &'static str) -> u32 {
        // With an extension this cannot fail.
        _ = self.w.need_either((1, 6), "SPV_KHR_non_semantic_info");
        self.w.set(set)
    }
    fn words_of(&mut self, what: u32, words: &[u32]) -> List<u32> {
        let mut all = List::from([self.nonsemantic(SET), what]);
        all.extend_from_slice(words);
        all
    }
    /// Describes something outside of functions. Equal descriptions are written once.
    fn describe(&mut self, what: u32, words: &[u32]) -> u32 {
        let all = self.words_of(what, words);
        let void = self.ty(Type::Void);
        self.w.declare(op::ExtInst, Some(void), &all)
    }
    fn file(&mut self, path: &str, text: &str) -> u32 {
        if let Some(&id) = self.told.files.get(path) {
            return id;
        }
        let mut id = self.w.string(path);
        if self.is_full() {
            let mut parts = pieces(text);
            let mut words = List::from([id]);
            if let Some(first) = parts.next() {
                words.push(self.w.string(first));
            }
            id = self.describe(debug::DebugSource, &words);
            for part in parts {
                let part = self.w.string(part);
                // Equal parts of a text must not become one, so this is not for `describe`.
                let all = self.words_of(debug::DebugSourceContinued, &[part]);
                let void = self.ty(Type::Void);
                self.w.declare_new(op::ExtInst, Some(void), &all);
            }
        }
        if !self.is_full() && self.options.has_sources {
            let mut parts = pieces(text);
            let mut words = List::from([SLANG, 1, id]);
            if let Some(first) = parts.next() {
                push_string(&mut words, first);
            }
            self.w.put(|s| &mut s.strings, op::Source, &words);
            for part in parts {
                let mut words = List::new();
                push_string(&mut words, part);
                self.w.put(|s| &mut s.strings, op::SourceContinued, &words);
            }
        }
        self.told.files.insert(Text::from(path), id);
        id
    }
    /// Where the user sees a position.
    fn told_place(&mut self, loc: Loc) -> Option<Told> {
        let sources = self.options.debug.sources()?;
        let place = sources.place(sources.visible(Span::at(loc, 1)).start)?;
        let source = sources.get(place.source);
        let (path, line) = sources.shown(&place);
        // The text of a file whose lines `#line` gives to another file is not the text of that file.
        let text = if *path == *source.path {
            &source.text
        } else {
            ""
        };
        let width = sources.line_text(place.source, place.line).chars().count() as u32;
        let column = sources.character(&place).min(width.max(1));
        Some(Told {
            file: self.file(path, text),
            line,
            column,
            end: (column + 1).min(width.max(1)),
        })
    }
    /// The place for a description. What has no place in the source is at line 0 of the main file.
    fn place_words(&mut self, loc: Loc) -> [u32; 3] {
        let place = self.told_place(loc);
        let at = place.unwrap_or_else(|| Told {
            file: self.main_file(),
            ..Told::default()
        });
        [at.file, self.uint(at.line), self.uint(at.column)]
    }
    /// The first file, which is the one that the host gave.
    fn main_file(&mut self) -> u32 {
        let sources = self.options.debug.sources();
        let first = sources.and_then(|s| {
            let id = s.ids().find(|&id| !s.get(id).path.is_empty())?;
            Some(s.get(id))
        });
        let (path, text) = first.map_or(("", ""), |s| (&*s.path, &*s.text));
        self.file(path, text)
    }
    fn unit(&mut self) -> u32 {
        if let Some(id) = self.told.unit {
            return id;
        }
        let file = self.main_file();
        let [set, dwarf, language] = [SET_VERSION, DWARF_VERSION, SLANG].map(|n| self.uint(n));
        let id = self.describe(debug::DebugCompilationUnit, &[set, dwarf, file, language]);
        self.told.unit = Some(id);
        if self.options.is_separate {
            let name = self.w.string(NOTHING);
            let flags = self.uint(0);
            self.describe(debug::DebugBuildIdentifier, &[name, flags]);
        }
        id
    }

    // Types.

    fn basic_type(&mut self, name: &str, bits: u32, encoding: u32) -> u32 {
        let name = self.w.string(name);
        let words = [bits, encoding, UNKNOWN_LAYOUT].map(|n| self.uint(n));
        self.describe(debug::DebugTypeBasic, &[name, words[0], words[1], words[2]])
    }
    fn scalar_type(&mut self, s: Scalar) -> u32 {
        const BOOLEAN: u32 = 2;
        const FLOAT: u32 = 3;
        const SIGNED: u32 = 4;
        const UNSIGNED: u32 = 6;
        let (bits, encoding) = match s {
            // A value of the source type has the size of an `int`.
            Scalar::Bool => (32, BOOLEAN),
            s if s.is_float() => (s.bits(), FLOAT),
            s if s.is_signed() => (s.bits(), SIGNED),
            s => (s.bits(), UNSIGNED),
        };
        self.basic_type(s.name(), bits, encoding)
    }
    fn vector_type(&mut self, s: Scalar, n: u32) -> u32 {
        let (s, n) = (self.scalar_type(s), self.uint(n));
        self.describe(debug::DebugTypeVector, &[s, n])
    }
    /// A type of which only the name is known.
    fn opaque_type(&mut self, name: &str) -> u32 {
        const CLASS: u32 = 0;
        let hidden = self.w.string(&text!("@{name}"));
        let name = self.w.string(name);
        let [file, line, column] = self.place_words(Loc::NONE);
        let (tag, unit) = (self.uint(CLASS), self.unit());
        let size = self.describe(debug::DebugInfoNone, &[]);
        let flags = self.uint(UNKNOWN_LAYOUT);
        self.describe(
            debug::DebugTypeComposite,
            &[name, tag, file, line, column, unit, hidden, size, flags],
        )
    }
    fn member(&mut self, name: &str, ty: u32, place: [u32; 3], offset: u32, size: u32) -> u32 {
        let name = self.w.string(name);
        let [file, line, column] = place;
        let [offset, size] = [offset, size].map(|n| self.uint(n.saturating_mul(8)));
        let flags = self.uint(0);
        self.describe(
            debug::DebugTypeMember,
            &[name, ty, file, line, column, offset, size, flags],
        )
    }
    fn composite(&mut self, name: &str, place: [u32; 3], size: u32, members: &[u32]) -> u32 {
        const STRUCTURE: u32 = 1;
        let name = self.w.string(name);
        let [file, line, column] = place;
        let (tag, unit) = (self.uint(STRUCTURE), self.unit());
        let size = self.uint(size.saturating_mul(8));
        let flags = self.uint(UNKNOWN_LAYOUT);
        let mut words = List::from([name, tag, file, line, column, unit, name, size, flags]);
        words.extend_from_slice(members);
        self.describe(debug::DebugTypeComposite, &words)
    }
    /// A buffer as the variable shows it: a struct around the elements.
    fn buffer_type(&mut self, name: &str, elem: u32) -> u32 {
        let place = self.place_words(Loc::NONE);
        let none = self.uint(0);
        let array = self.describe(debug::DebugTypeArray, &[elem, none]);
        let member = self.member("__member0", array, place, 0, 0);
        self.composite(name, place, 0, &[member])
    }
    /// Describes a type that the module has declared, so its depth is bounded.
    fn described(&mut self, t: TypeId) -> Described {
        if let Some(&d) = self.told.types.get(&t) {
            return d;
        }
        const ADDRESS: u32 = 1;
        let m = self.m;
        let bytes = |s: Scalar| (s.bits() / 8).max(1);
        let d = match m.ty(t) {
            Type::Void => (self.ty(Type::Void), 0, 1),
            // A bool of the source is as large as an `int`, wherever it is stored.
            Type::Scalar(Scalar::Bool) => (self.scalar_type(Scalar::Bool), 4, 4),
            Type::Scalar(s) => (self.scalar_type(s), bytes(s), bytes(s)),
            Type::Vector(s, n) => {
                let size = if s == Scalar::Bool { 4 } else { bytes(s) };
                (self.vector_type(s, n as u32), size * n as u32, size)
            }
            Type::Matrix {
                scalar, rows, cols, ..
            } => {
                let row = self.vector_type(scalar, cols as u32);
                let rows = rows as u32;
                let words = [row, self.uint(rows), self.number(Scalar::Bool, 1)];
                let id = self.describe(debug::DebugTypeMatrix, &words);
                (id, bytes(scalar) * rows * cols as u32, bytes(scalar))
            }
            Type::Array { elem, len, stride } => {
                let (of, size, align) = self.described(elem);
                let words = [of, self.uint(len)];
                let id = self.describe(debug::DebugTypeArray, &words);
                (id, stride.max(size).saturating_mul(len), align)
            }
            // Only the device knows how the numbers of such a value lie. The name tells the types apart.
            Type::CoopVec { scalar, len } => {
                let name = text!("CoopVec<{},{len}>", scalar.name());
                (self.opaque_type(&name), 0, 1)
            }
            Type::CoopMat {
                scalar,
                rows,
                cols,
                usage,
                scope,
            } => {
                let name = text!(
                    "CoopMat<{},{},{rows},{cols},{}>",
                    scalar.name(),
                    scope_number(scope),
                    usage as u32
                );
                (self.opaque_type(&name), 0, 1)
            }
            Type::TensorLayout { dims, clamp } => {
                let name = text!("TensorLayout<{dims},{}>", clamp as u32);
                (self.opaque_type(&name), 0, 1)
            }
            Type::TensorView { dims, sized, order } => {
                let mut name = text!("TensorView<{dims},{sized}");
                for (k, &d) in order.iter().enumerate() {
                    let d = if k < dims as usize { d } else { u8::MAX };
                    name.push_str(&text!(",{d}"));
                }
                name.push_str(">");
                (self.opaque_type(&name), 0, 1)
            }
            Type::LateArray { elem, .. } | Type::RuntimeArray { elem, .. } => {
                let (of, _, align) = self.described(elem);
                let words = [of, self.uint(0)];
                (self.describe(debug::DebugTypeArray, &words), 0, align)
            }
            Type::Struct(s) => self.described_struct(s),
            // A struct may contain an address of itself, so what is behind the address is left out.
            Type::Ptr {
                space: Space::Device,
                ..
            } => (self.basic_type("Ptr", 64, ADDRESS), 8, 8),
            Type::Ptr { to, .. } => (self.described(to).0, 0, 1),
            Type::StructuredBuffer {
                elem, single: true, ..
            } => self.described(elem),
            Type::StructuredBuffer { elem, access, .. } => {
                let elem = self.described(elem).0;
                (self.buffer_type(buffer_name(access), elem), 0, 1)
            }
            Type::ByteBuffer { access } => {
                let elem = self.scalar_type(Scalar::U32);
                (self.buffer_type(buffer_name(access), elem), 0, 1)
            }
            Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } => {
                self.described(elem)
            }
            Type::Texture(t) => (self.opaque_type(&texture_name(&t)), 0, 1),
            Type::Sampler { compare: false } => (self.opaque_type("SamplerState"), 0, 1),
            Type::Sampler { compare: true } => (self.opaque_type("SamplerComparisonState"), 0, 1),
            Type::AccelerationStructure
            | Type::Untyped { .. }
            | Type::RayQuery { .. }
            | Type::HitObject
            | Type::Outlet { .. }
            | Type::Node { .. }
            | Type::String => (self.describe(debug::DebugInfoNone, &[]), 0, 1),
        };
        self.told.types.insert(t, d);
        d
    }
    fn described_struct(&mut self, s: StructId) -> Described {
        let def = &self.m.structs[s];
        let place = self.place_words(def.span.start);
        let (mut end, mut align) = (0u32, 1);
        let mut members = List::new();
        for f in &def.fields {
            let (ty, size, a) = self.described(f.ty);
            // A struct that is only a value has no offsets. Its fields follow each other then.
            let packed = end.div_ceil(a).saturating_mul(a);
            let offset = f.offset.unwrap_or(packed);
            let name = self.names.get(f.name);
            let at = self.place_words(f.loc.or(def.span).start);
            members.push(self.member(name, ty, at, offset, size));
            end = end.max(offset.saturating_add(size));
            align = align.max(a);
        }
        let packed = end.div_ceil(align).saturating_mul(align);
        let (size, align) = def.memory.map_or((packed, align), |m| (m.size, m.align));
        let id = self.composite(self.names.get(def.name), place, size, &members);
        (id, size, align)
    }

    // What the source names.

    pub fn describe_global(&mut self, id: GlobalId, variable: u32) {
        if !self.is_full() {
            return;
        }
        let g = &self.m.globals[id];
        let ty = self.described(g.ty).0;
        let name = self.w.string(self.names.get(g.name));
        let [file, line, column] = self.place_words(g.span.start);
        let (unit, flags) = (self.unit(), self.uint(0));
        let words = [name, ty, file, line, column, unit, name, variable, flags];
        self.describe(debug::DebugGlobalVariable, &words);
    }
    /// Describes a function. Gives 0 when only lines are told.
    fn described_function(&mut self, f: FuncId) -> u32 {
        if !self.is_full() {
            return 0;
        }
        let func = &self.m.funcs[f];
        let flags = self.uint(0);
        let mut signature = List::from([flags, self.described(func.result).0]);
        for v in func.body.params().iter() {
            let ty = self.described(func.body.values[v]).0;
            signature.push(ty);
        }
        let ty = self.describe(debug::DebugTypeFunction, &signature);
        let name = self.w.string(self.names.get(func.name));
        let [file, line, column] = self.place_words(func.span.start);
        let unit = self.unit();
        let words = [name, ty, file, line, column, unit, name, flags, line];
        let id = self.describe(debug::DebugFunction, &words);
        self.told.funcs.insert(f, id);
        id
    }
    pub fn describe_entry(&mut self, f: FuncId) {
        if let Some(&func) = self.told.funcs.get(&f) {
            let (unit, by) = (self.unit(), self.w.string("slag"));
            let arguments = self.w.string("");
            self.describe(debug::DebugEntryPoint, &[func, unit, by, arguments]);
        }
    }
}

impl Body<'_, '_> {
    fn debug(&mut self, what: u32, words: &[u32]) {
        let (void, id) = (self.e.ty(Type::Void), self.e.w.id());
        let mut all = List::from([void, id]);
        all.extend_from_slice(&self.e.words_of(what, words));
        self.stmt(op::ExtInst, &all);
    }
    /// Tells which function this is. Its first block has just begun.
    pub fn introduce(&mut self) {
        let func = self.e.described_function(self.f);
        if func == 0 {
            return;
        }
        self.scope.func = func;
        let id = self.e.funcs[self.f].id;
        self.debug(debug::DebugFunctionDefinition, &[func, id]);
        self.enter_scope();
        if !self.e.m.funcs[self.f].params.is_empty() {
            // Without a line, a debugger shows the parameters at the last line of the function before.
            self.tell_line();
        }
    }
    fn enter_scope(&mut self) {
        if !core::mem::replace(&mut self.scope.entered, true) {
            self.debug(debug::DebugScope, &[self.scope.func]);
        }
    }
    /// The next instructions are in another block, where nothing has been told.
    pub fn leave_scope(&mut self) {
        self.scope.entered = false;
        self.scope.at = Told::default();
    }
    /// Tells where the next instructions come from.
    pub fn tell_line(&mut self) {
        let Some(at) = self.e.told_place(self.e.loc) else {
            return;
        };
        if self.scope.at == at {
            return;
        }
        self.scope.at = at;
        if self.scope.func == 0 {
            self.stmt(op::Line, &[at.file, at.line, at.column]);
            return;
        }
        self.enter_scope();
        let words = [at.line, at.line, at.column, at.end].map(|n| self.e.uint(n));
        self.debug(
            debug::DebugLine,
            &[at.file, words[0], words[1], words[2], words[3]],
        );
    }
    /// Describes the variable of the source that `i` makes or stands for. Gives 0 when only lines are told.
    ///
    /// Equal descriptions are one, so a function that stands in several places has its variables once.
    pub fn described_variable(&mut self, i: &Inst, ty: TypeId) -> u32 {
        if self.scope.func == 0 {
            return 0;
        }
        let name = Name(i.data);
        let params = &self.e.m.funcs[self.f].params;
        // Another variable of the function can have the same name, so without places nobody knows which one is the parameter.
        let is_it = |p: &Param| p.name == name && Span::from(p.loc).is_same(i.loc.into());
        let argument = params.iter().position(is_it);
        let described = self.e.described(ty).0;
        let string = self.e.w.string(self.e.names.get(name));
        let [file, line, column] = self.e.place_words(i.loc);
        let func = self.scope.func;
        let mut words = List::from([string, described, file, line, column, func]);
        words.push(self.e.uint(0));
        if let Some(n) = argument {
            words.push(self.e.uint(n as u32 + 1));
        }
        self.e.describe(debug::DebugLocalVariable, &words)
    }
    /// Says that a variable lies in memory that `var` has made.
    pub fn declare_variable(&mut self, i: &Inst, ty: TypeId, base: u32) {
        let variable = self.described_variable(i, ty);
        if variable != 0 {
            self.tell_variable(debug::DebugDeclare, variable, base, &[]);
        }
    }
    /// Says what a variable, or the part of it to which constants lead, is from now on, or where it lies.
    pub fn tell(&mut self, args: &[Val]) {
        let variable = self.id(args[0]);
        if variable == 0 {
            return;
        }
        let mut way = List::new();
        for &a in &args[2..] {
            // Any integer is allowed here. Signed ones are what readers know from other compilers.
            let k = self.const_int(a).unwrap_or(0);
            way.push(self.e.int(k as i32));
        }
        let is_place =
            matches!(self.type_of(args[1]), Type::Ptr { space, .. } if space != Space::Device);
        if is_place {
            let is_whole = args[1]
                .as_value()
                .is_none_or(|v| self.scope.whole.contains(&v) || self.b.params().contains(v));
            let p = self.place(args[1]);
            // Where a variable is a part of another one, a debugger shows only the other one.
            if is_whole && p.path.is_empty() && is_own_memory(p.class) {
                self.tell_variable(debug::DebugDeclare, variable, p.base, &way);
            }
        } else {
            let v = self.id(args[1]);
            self.tell_variable(debug::DebugValue, variable, v, &way);
        }
    }
    fn tell_variable(&mut self, what: u32, variable: u32, id: u32, way: &[u32]) {
        let whole = self.e.describe(debug::DebugExpression, &[]);
        self.enter_scope();
        let mut words = List::from([variable, id, whole]);
        words.extend_from_slice(way);
        self.debug(what, &words);
    }
}

/// Whether variables of this class hold what the program says, without a struct around it.
fn is_own_memory(class: u32) -> bool {
    matches!(
        class,
        storage_class::Function | storage_class::Private | storage_class::Workgroup
    )
}

/// The text in parts that fit in one instruction each. An empty text has no parts.
fn pieces(mut text: &str) -> impl Iterator<Item = &str> {
    core::iter::from_fn(move || {
        let mut end = text.len().min(LONGEST_TEXT);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        let (part, rest) = text.split_at(end);
        text = rest;
        (!part.is_empty()).then_some(part)
    })
}

fn texture_name(t: &Texture) -> Text {
    let access = match t.access {
        Access::Read => "",
        Access::Ordered => "RasterizerOrdered",
        _ => "RW",
    };
    let shape = match t.shape {
        TexShape::D1 => "Texture1D",
        TexShape::D2 => "Texture2D",
        TexShape::D3 => "Texture3D",
        TexShape::Cube => "TextureCube",
        TexShape::Buffer => "Buffer",
        TexShape::Subpass => "SubpassInput",
    };
    let samples = if t.multisample { "MS" } else { "" };
    let array = if t.array { "Array" } else { "" };
    text!("{access}{shape}{samples}{array}")
}
