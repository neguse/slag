//! Writes a module as text. [`crate::parse`] reads the same form.
//!
//! ```text
//! struct Light { pos: float3, power: float }
//! param @lights: structured<$Light, ro> in handle bind(descriptor 0 1)
//! fn shade(%0/uv: float2) -> float4 {
//!   %1 = buf_ptr @lights, uint(0) : ptr<storage, $Light>   // the operand is a pointer, so it is loaded first
//!   return zero<float4>
//! }
//! entry compute "main" shade threads 8 8 1
//! ```
//!
//! What follows the name of an instruction after a dot is its `data`, and what follows `!` are its flags.
//! `^1` names an instruction with regions, so that jumps can refer to it.
//! An instruction ends with its line or with a semicolon.
//!
//! A name stands as it is when it is a word, and in quotes when it is anything else, such as `$"Pair<int>"` or `%3/"a b"`.
//! `_` is the lack of a name, so a name that is only this sign has quotes, too.
//! Items of a kind that have the same name, or none, are told apart by their number: `read#4`.
//!
//! `types` lists all types in the order of their numbers, because passes ask which types there are, and go through them in this order.
//! Without the list, a type gets its number where it is first mentioned.
//!
//! What only a declaration in the source could tell has words of its own.
//! `made` stands behind a struct, a field or a global that the program does not declare, and `of` before the struct that comes from the same declaration.
//! `library` stands behind a function that comes with the compiler.
//! These words and `types` are only in the text of [`print_all`].

use crate::body::*;
use crate::module::*;
use crate::nodes::*;
use crate::note::*;
use crate::op::*;
use crate::setup::*;
use crate::types::*;
use core::fmt::{self, Display, Write};
use slag_base::{Id, List, Map, Name, Names, Table, Text, text};

/// Stands for the lack of a name, because the text form needs a word there.
pub(crate) const NAMELESS: &str = "_";

pub struct Printer<'a, P: Expanded> {
    pub module: &'a Module<P>,
    pub names: &'a Names,
    out: Text,
    /// Also writes what nobody looks for who reads a module: the numbers of the types, which things the program does not declare itself, names of parameters that the body does not have, and other names of system values.
    tells_all: bool,
    /// Numbers given to values in the order in which they are printed.
    numbers: Table<ValueId, u32>,
    next: u32,
    struct_names: List<Text>,
    func_names: List<Text>,
    global_names: List<Text>,
}

/// Prints a whole module for somebody who reads it.
pub fn print<P: Expanded>(module: &Module<P>, names: &Names) -> Text {
    let mut p = Printer::new(module, names);
    p.module();
    p.out
}

/// Prints a module so that [`crate::parse`] gives back everything that decides about the output, apart from places in the source.
pub fn print_all<P: Expanded>(module: &Module<P>, names: &Names) -> Text {
    let mut p = Printer::new(module, names);
    p.tells_all = true;
    p.module();
    p.out
}

/// The words that never stand for a name without quotes. The reader looks for the last three to find the items before it reads any.
const RESERVED: [&str; 4] = [NAMELESS, "struct", "fn", "spec"];

/// Writes a name so that [`crate::parse`] reads the same one. `also` is a character that it may contain besides letters without quotes.
fn spelled(name: &str, also: char) -> Text {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$' || c == also;
    match name {
        "" => NAMELESS.into(),
        // What starts with a digit would be read as a number, which goes on where a word ends.
        _ if name.chars().all(is_plain)
            && !name.starts_with(|c: char| c.is_ascii_digit())
            && !RESERVED.contains(&name) =>
        {
            name.into()
        }
        _ => text!("{name:?}"),
    }
}

/// Gives every item a name that no other item of its kind has. `also` is a character that names may contain besides letters.
fn unique(names: &Names, also: char, items: impl Iterator<Item = Name>) -> List<Text> {
    let items: List<Name> = items.collect();
    let mut count: Map<Name, u32> = Map::new();
    for &n in &items {
        *count.get_or_insert_with(n, || 0) += 1;
    }
    items
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let s = spelled(names.get(*n), also);
            match count[n] > 1 || n.is_none() {
                true => text!("{s}#{i}"),
                false => s,
            }
        })
        .collect()
}

impl<'a, P: Expanded> Printer<'a, P> {
    pub fn new(module: &'a Module<P>, names: &'a Names) -> Self {
        Printer {
            module,
            names,
            out: Text::new(),
            tells_all: false,
            numbers: Table::new(),
            next: 0,
            struct_names: unique(names, '_', module.structs.iter().map(|(_, s)| s.name)),
            func_names: unique(names, '_', module.funcs.iter().map(|(_, f)| f.name)),
            global_names: unique(names, '.', module.globals.iter().map(|(_, g)| g.name)),
        }
    }
    fn put(&mut self, x: impl Display) {
        let _ = write!(self.out, "{x}");
    }
    pub fn type_text(&self, t: TypeId) -> Text {
        let list = |t: TypeId| self.type_text(t);
        match self.module.types.get(t) {
            Type::Void => text!("void"),
            Type::Scalar(s) => text!("{}", s.name()),
            Type::Vector(s, n) => text!("{}{n}", s.name()),
            Type::Matrix {
                scalar,
                rows,
                cols,
                major,
            } => {
                let m = if major == Major::Column { "c" } else { "" };
                text!("{}{rows}x{cols}{m}", scalar.name())
            }
            Type::CoopVec { scalar, len } => text!("coopvec<{}, {len}>", scalar.name()),
            Type::CoopMat {
                scalar,
                rows,
                cols,
                usage,
                scope,
            } => text!(
                "coopmat<{}, {rows}, {cols}, {}, {}>",
                scalar.name(),
                usage.name(),
                scope.name()
            ),
            Type::TensorLayout { dims, clamp } => text!("tensor_layout<{dims}, {}>", clamp.name()),
            Type::TensorView { dims, sized, order } => {
                let mut s = text!("tensor_view<{dims}");
                for d in &order[..(dims as usize).min(order.len())] {
                    let _ = write!(s, ", {d}");
                }
                s.push_str(if sized { ", sized>" } else { ">" });
                s
            }
            Type::Array { elem, len, stride } => match stride {
                0 => text!("{}[{len}]", list(elem)),
                _ => text!("{}[{len} by {stride}]", list(elem)),
            },
            Type::LateArray { elem, len, stride } => {
                let len = self.const_text(len);
                match stride {
                    0 => text!("{}[{len}]", list(elem)),
                    _ => text!("{}[{len} by {stride}]", list(elem)),
                }
            }
            Type::RuntimeArray { elem, stride } => match stride {
                0 => text!("{}[]", list(elem)),
                _ => text!("{}[by {stride}]", list(elem)),
            },
            Type::Struct(s) => text!("${}", self.struct_names[s.index()]),
            Type::Ptr { to, space } => text!("ptr<{}, {}>", space.name(), list(to)),
            Type::Texture(t) => {
                let mut s = text!("tex<{}, {}", t.shape.name(), list(t.elem));
                let flags = [
                    (t.array, "array"),
                    (t.multisample, "ms"),
                    (t.depth, "depth"),
                    (t.combined, "combined"),
                ];
                for (_, f) in flags.iter().filter(|(on, _)| *on) {
                    let _ = write!(s, ", {f}");
                }
                if t.samples != 0 {
                    let _ = write!(s, ", samples {}", t.samples);
                }
                if t.access != Access::Read {
                    let _ = write!(s, ", {}", t.access.name());
                }
                if let Some(n) = t.norm {
                    let _ = write!(s, ", {}", n.name());
                }
                if t.format != Format::UNKNOWN {
                    let _ = write!(s, ", format {}", t.format.name());
                }
                s.push('>');
                s
            }
            Type::Sampler { compare: false } => text!("sampler"),
            Type::Sampler { compare: true } => text!("sampler_cmp"),
            Type::StructuredBuffer {
                elem,
                access,
                rules,
                single,
            } => text!(
                "{}<{}, {}, {}>",
                if single { "storage" } else { "structured" },
                list(elem),
                access.name(),
                rules.name()
            ),
            Type::ByteBuffer { access } => text!("bytes<{}>", access.name()),
            Type::ConstantBuffer { elem, rules } => {
                text!("cbuffer<{}, {}>", list(elem), rules.name())
            }
            Type::ParameterBlock { elem, rules } => {
                text!("block<{}, {}>", list(elem), rules.name())
            }
            Type::AccelerationStructure => text!("accel"),
            Type::Untyped { sampler: false } => text!("untyped"),
            Type::Untyped { sampler: true } => text!("untyped_sampler"),
            Type::Outlet { of, kind } => text!("outlet<{}, {}>", kind.name(), self.type_text(of)),
            Type::Node { of, kind } => text!("node<{}, {}>", kind.name(), self.type_text(of)),
            Type::HitObject => Text::from("hitobject"),
            Type::RayQuery { flags } => text!("rayquery<{flags}>"),
            Type::String => text!("string"),
        }
    }
    fn ty(&mut self, t: TypeId) {
        let t = self.type_text(t);
        self.put(t);
    }
    fn name(&mut self, n: Name) {
        let n = spelled(self.names.get(n), '_');
        self.put(n);
    }
    fn types(&mut self, ts: impl Iterator<Item = TypeId>) {
        for (i, t) in ts.enumerate() {
            self.put(if i == 0 { " : " } else { ", " });
            self.ty(t);
        }
    }
    pub fn const_text(&self, c: ConstId) -> Text {
        match self.module.consts.get(c) {
            Const::Scalar(s, bits) => scalar_text(*s, *bits),
            Const::Composite(t, items) => {
                let mut s = text!("const<{}>{{", self.type_text(*t));
                for (i, &c) in items.iter().enumerate() {
                    if i > 0 {
                        s.push_str(", ");
                    }
                    s.push_str(&self.const_text(c));
                }
                s.push('}');
                s
            }
            Const::Zero(t) => text!("zero<{}>", self.type_text(*t)),
            Const::Undef(t) => text!("undef<{}>", self.type_text(*t)),
            Const::Global(g) => text!("@{}", self.global_names[g.index()]),
            Const::Calc { op, ty, args } => {
                let mut s = text!("calc<{}>{{{}", self.type_text(*ty), op.name());
                for (i, &a) in args.iter().enumerate() {
                    s.push_str(if i == 0 { " " } else { ", " });
                    s.push_str(&self.const_text(a));
                }
                s.push('}');
                s
            }
            Const::String(n) => text!("{:?}", self.names.get(*n)),
        }
    }
    fn module(&mut self) {
        let m = self.module;
        if self.tells_all && !m.types.is_empty() {
            self.put("types");
            for (id, _) in m.types.iter() {
                self.put(if id.0 == 0 { " " } else { ", " });
                self.ty(id);
            }
            self.put("\n");
        }
        // The first struct of each declaration.
        // The others name it.
        let mut firsts: Map<DeclId, StructId> = Map::new();
        for (id, s) in m.structs.iter() {
            let name = self.struct_names[id.index()].clone();
            self.put(format_args!("struct {name} "));
            match s.declared.map(|d| *firsts.get_or_insert_with(d, || id)) {
                _ if !self.tells_all => {}
                None => self.put("made "),
                Some(first) if first != id => {
                    let first = self.struct_names[first.index()].clone();
                    self.put(format_args!("of {first} "));
                }
                Some(_) => {}
            }
            if s.note.is_some() {
                self.note(s.note);
                self.put(" ");
            }
            self.put(if s.keeps { "keeps " } else { "" });
            if let Some(m) = s.memory {
                self.put(format_args!(
                    "[{} size {} align {}{}] ",
                    m.rules.name(),
                    m.size,
                    m.align,
                    if m.differs { " differs" } else { "" }
                ));
            }
            if let Some(o) = &s.outside {
                if let Some(n) = o.name {
                    self.put(format_args!("native {:?} ", self.names.get(n)));
                }
                for &(h, n) in &o.headers {
                    self.put(format_args!("{} {:?} ", h.name(), self.names.get(n)));
                }
            }
            self.put("{");
            for (i, f) in s.fields.iter().enumerate() {
                self.put(if i == 0 { " " } else { ", " });
                self.name(f.name);
                self.put(": ");
                self.ty(f.ty);
                if let Some(o) = f.offset {
                    self.put(format_args!(" @{o}"));
                }
                self.io(f.io);
                self.format(f.format);
                self.put(if f.coherent { " coherent" } else { "" });
                self.memory_words(f.memory_words);
                if let Some(a) = f.access {
                    for (word, set) in [("read", a.read), ("write", a.write)] {
                        let Some(set) = set else { continue };
                        self.put(format_args!(" {word}("));
                        for (k, name) in crate::PayloadAccess::names(set).enumerate() {
                            self.put(if k > 0 { ", " } else { "" });
                            self.put(name);
                        }
                        self.put(")");
                    }
                }
                if let Some(n) = f.native {
                    self.put(format_args!(" native {:?}", self.names.get(n)));
                }
                // All fields of a struct that the compiler made are like that.
                let is_told = self.tells_all && f.made && s.declared.is_some();
                self.put(if is_told { " made" } else { "" });
                self.note(f.note);
            }
            self.put(" }\n");
        }
        for (id, g) in m.globals.iter() {
            let kind = match g.kind {
                GlobalKind::Param => text!("param"),
                GlobalKind::Static => text!("static"),
                GlobalKind::Shared => text!("shared"),
                GlobalKind::Const => text!("const"),
                GlobalKind::Specialization(n) => text!("spec {n}"),
                GlobalKind::Input => text!("input"),
                GlobalKind::Output => text!("output"),
                GlobalKind::Heap => text!("heap"),
            };
            let name = self.global_names[id.index()].clone();
            self.put(format_args!("{kind} @{name}: "));
            self.ty(g.ty);
            self.put(format_args!(" in {}", g.space.name()));
            if let Some(c) = g.init {
                let c = self.const_text(c);
                self.put(format_args!(" = {c}"));
            }
            for b in &g.bindings {
                self.put(format_args!(
                    " bind({} {} {})",
                    b.class.name(),
                    b.set,
                    b.index
                ));
            }
            self.io(g.io);
            self.format(g.format);
            self.put(if g.coherent { " coherent" } else { "" });
            self.memory_words(g.memory_words);
            self.put(match g.exchange {
                Some(Mode::In) => " exchanged in",
                Some(_) => " exchanged out",
                None => "",
            });
            self.put(if g.is_kept { " kept" } else { "" });
            if let Some(n) = g.called {
                self.put(format_args!(" called {:?}", self.names.get(n)));
            }
            if let Some(n) = g.semantic {
                self.put(format_args!(" semantic {:?}", self.names.get(n)));
            }
            if let Some(e) = g.entry {
                self.put(format_args!(" entry {}", e.0));
            }
            let is_told = self.tells_all && g.made;
            self.put(if is_told { " made" } else { "" });
            self.note(g.note);
            self.put("\n");
        }
        for (id, f) in m.funcs.iter() {
            self.func(id, f);
        }
        for (_, e) in m.entries.iter() {
            let func = self.func_names[e.func.index()].clone();
            let name = self.names.get(e.name);
            self.put(format_args!("entry {} {name:?} {func}", e.stage.name()));
            if e.threads.iter().any(|t| t.known() != Some(0)) {
                self.put(" threads");
                for t in e.threads {
                    match t {
                        Count::Known(n) => self.put(format_args!(" {n}")),
                        Count::Constant(g, _) => {
                            let g = self.global_names[g.index()].clone();
                            self.put(format_args!(" @{g}"));
                        }
                    }
                }
            }
            if e.early_depth {
                self.put(" early_depth");
            }
            if e.wide_indices {
                self.put(" wide_indices");
            }
            self.setup(&e.setup);
            if !e.params.is_empty() {
                self.put(" params(");
                for (i, p) in e.params.iter().enumerate() {
                    self.put(if i == 0 { "" } else { ", " });
                    match p {
                        EntryParam::Varying(n) => self.put(n),
                        EntryParam::Uniform(g) => {
                            let g = self.global_names[g.index()].clone();
                            self.put(format_args!("@{g}"));
                        }
                    }
                }
                self.put(")");
            }
            self.note(e.note);
            self.put("\n");
        }
        for h in &m.hashed {
            let h = self.names.get(*h);
            self.put(format_args!("hashed {h:?}\n"));
        }
    }
    fn setup(&mut self, s: &Setup) {
        if *s == Setup::default() {
            return;
        }
        let mut parts: List<Text> = List::new();
        let words = [
            ("takes", s.takes.map(Primitive::name)),
            ("gives", s.gives.map(Primitive::name)),
            ("domain", s.domain.map(Domain::name)),
            ("partitioning", s.partitioning.map(Partitioning::name)),
        ];
        for (what, w) in words {
            parts.extend(w.map(|w| text!("{what} {w}")));
        }
        let numbers = [
            ("vertices", s.vertices),
            ("primitives", s.primitives),
            ("instances", s.instances),
        ];
        for (what, n) in numbers.into_iter().filter(|(_, n)| *n != 0) {
            parts.push(text!("{what} {n}"));
        }
        parts.extend(match s.lanes {
            Lanes::Any => None,
            Lanes::Exactly(n) => Some(text!("lanes {n}")),
            Lanes::Within(a, b, None) => Some(text!("lanes {a} to {b}")),
            Lanes::Within(a, b, Some(best)) => Some(text!("lanes {a} to {b} best {best}")),
        });
        parts.extend(s.max_factor.map(|x| text!("max_factor {x:?}")));
        parts.extend(
            s.patch
                .map(|f| text!("patch {}", self.func_names[f.index()])),
        );
        parts.extend(s.fours.map(|f| text!("fours {}", f.name())));
        let words = [
            ("post_depth", s.post_depth),
            ("full_quads", s.full_quads),
            ("quad_slopes", s.quad_slopes),
            ("reconverges", s.reconverges),
        ];
        parts.extend(words.iter().filter(|w| w.1).map(|w| w.0.into()));
        if let Some(n) = &s.node {
            parts.push(text!("node {}", n.launch.name()));
            parts.extend(n.grid.map(|g| {
                let [x, y, z] = g.size;
                text!(
                    "{} {x} {y} {z}",
                    if g.is_limit { "largest" } else { "grid" }
                )
            }));
            parts.extend(n.id.map(|id| self.node_id(id)));
            parts.extend(n.is_program_entry.then(|| text!("program_entry")));
            parts.extend(n.max_records.map(|n| text!("records {n}")));
        }
        self.put(" setup(");
        for (i, p) in parts.iter().enumerate() {
            self.put(if i == 0 { "" } else { ", " });
            self.put(p);
        }
        self.put(")");
    }
    fn node_id(&self, id: NodeId) -> Text {
        text!("id {:?} {}", self.names.get(id.name), id.index)
    }
    fn port(&mut self, p: Port) {
        let parts = [
            p.max_records.map(|n| text!("records {n}")),
            p.id.map(|id| self.node_id(id)),
            p.array_size.map(|n| text!("array {n}")),
            p.is_sparse.then(|| text!("sparse")),
        ];
        self.put(" port(");
        for (i, p) in parts.into_iter().flatten().enumerate() {
            self.put(if i == 0 { "" } else { ", " });
            self.put(p);
        }
        self.put(")");
    }
    fn format(&mut self, f: crate::Format) {
        if f != crate::Format::UNKNOWN {
            self.put(format_args!(" format({})", f.name()));
        }
    }
    fn memory_words(&mut self, words: MemoryWords) {
        for w in words.names() {
            self.put(format_args!(" {w}"));
        }
    }
    fn note(&mut self, id: Option<NoteId>) {
        let Some(id) = id else { return };
        let (module, names) = (self.module, self.names);
        let n = &module.notes[id];
        self.put(if self.out.ends_with(' ') { "" } else { " " });
        self.put("note(");
        let start = self.out.len();
        let mut item = |x: fmt::Arguments| {
            let gap = if self.out.len() == start { "" } else { " " };
            let _ = write!(self.out, "{gap}{x}");
        };
        if let Some(name) = n.name {
            item(format_args!("name {:?}", names.get(name)));
        }
        match n.origin {
            Origin::Same => {}
            Origin::Enum(e) => item(format_args!("enum {:?}", names.get(e))),
            o => item(format_args!("{}", o.word())),
        }
        for p in &n.places {
            match p.at {
                At::Register { word, space } if space.is_none() => {
                    item(format_args!("register({:?})", names.get(word)))
                }
                At::Register { word, space } => item(format_args!(
                    "register({:?} {:?})",
                    names.get(word),
                    names.get(space)
                )),
                At::Binding { index, set } => item(format_args!("binding({index} {set})")),
                At::InputAttachment(n) => item(format_args!("attachment({n})")),
                At::Location(n) => item(format_args!("location({n})")),
                At::Index(n) => item(format_args!("index({n})")),
                At::Offset(n) => item(format_args!("offset({n})")),
                At::Byte(n) => item(format_args!("byte({n})")),
                At::PushConstant => item(format_args!("push")),
                At::ShaderRecord => item(format_args!("record")),
                At::Shared => item(format_args!("overlap")),
            }
        }
        for a in &n.attrs {
            let mut args = Text::new();
            for (i, x) in a.args.iter().enumerate() {
                let gap = if i == 0 { "" } else { ", " };
                let _ = match x {
                    AttrArg::Int(n) => write!(args, "{gap}int {n}"),
                    AttrArg::Float(x) => write!(args, "{gap}float {x:?}"),
                    AttrArg::String(s) => write!(args, "{gap}{:?}", names.get(*s)),
                    AttrArg::Other => write!(args, "{gap}other"),
                };
            }
            item(format_args!("attr {:?}({args})", names.get(a.name)));
        }
        if n.shared {
            item(format_args!("shared"));
        }
        if n.implicit {
            item(format_args!("implicit"));
        }
        if let Some(choices) = &n.choices {
            let gap = if self.out.len() == start { "" } else { " " };
            self.put(format_args!("{gap}choices("));
            for (i, c) in choices.iter().enumerate() {
                let gap = if i == 0 { "" } else { ", " };
                let name = names.get(c.name);
                let ty = self.type_text(c.ty);
                self.put(format_args!("{gap}{} {name:?} {ty}", c.number));
            }
            self.put(")");
        }
        if let Some(c) = n.default {
            let c = self.const_text(c);
            self.put(if self.out.len() == start {
                "default "
            } else {
                " default "
            });
            self.put(c);
        }
        self.put(")");
    }
    fn io(&mut self, io: Option<Io>) {
        let Some(io) = io else { return };
        match io.system {
            Some(s) => self.put(format_args!(" sys({}", s.name())),
            None => {
                self.put(" io(");
                self.name(io.semantic);
            }
        }
        self.put(format_args!(" {}", io.index));
        if self.tells_all
            && let Some(s) = io.system
            && self.names.get(io.semantic) != s.name()
        {
            self.put(" as ");
            self.name(io.semantic);
        }
        if let Some(l) = io.location {
            self.put(format_args!(" loc {l}"));
        }
        let i = io.interp;
        let flags = [
            (io.second, "second"),
            (io.invariant, "invariant"),
            (i.flat, "flat"),
            (i.no_perspective, "noperspective"),
            (i.centroid, "centroid"),
            (i.sample, "sample"),
            (i.per_vertex, "pervertex"),
            (i.per_patch, "perpatch"),
            (i.per_primitive, "perprimitive"),
        ];
        for (_, f) in flags.iter().filter(|(on, _)| *on) {
            self.put(format_args!(" {f}"));
        }
        self.put(")");
    }
    fn func(&mut self, id: FuncId, f: &Func<P>) {
        self.numbers = Table::new();
        self.numbers.resize(f.body.values.len(), u32::MAX);
        self.next = 0;
        let name = self.func_names[id.index()].clone();
        self.put(format_args!("fn {name}("));
        for (i, v) in f.body.params().iter().enumerate() {
            if i > 0 {
                self.put(", ");
            }
            self.define(&f.body, v);
            self.put(": ");
            let p = f.params.get(i).cloned().unwrap_or_default();
            self.put(match p.mode {
                Mode::In => "",
                Mode::Out => "out ",
                Mode::InOut => "inout ",
                Mode::Ref => "ref ",
            });
            self.ty(f.body.values[v]);
            let shown = f.body.names.get(&v).copied().unwrap_or_default();
            if self.tells_all && shown != p.name {
                self.put(" named ");
                self.name(p.name);
            }
            if let Some(p) = p.patch {
                self.put(format_args!(" patch {}", p.name()));
            }
            if let Some(p) = p.port {
                self.port(p);
            }
            self.io(p.io);
            self.note(p.note);
            if let Some(g) = p.variable {
                let g = self.global_names[g.index()].clone();
                self.put(format_args!(" of @{g}"));
            }
            if let Some(g) = p.holds {
                let g = self.global_names[g.index()].clone();
                self.put(format_args!(" holds @{g}"));
            }
        }
        self.put(") -> ");
        self.ty(f.result);
        self.io(f.result_io);
        match f.inline {
            Inline::Free => {}
            Inline::Never => self.put(" noinline"),
            Inline::Small => self.put(" small"),
            Inline::Always => self.put(" inline"),
            Inline::Exported(stages) => self.put(format_args!(" export {stages}")),
        }
        let is_told = self.tells_all && f.library;
        self.put(if is_told { " library" } else { "" });
        self.put(" {\n");
        self.region(&f.body, f.body.root, 1);
        self.put("}\n");
    }
    fn define(&mut self, b: &Body<P>, v: ValueId) {
        let n = self.next;
        self.numbers[v] = n;
        self.put(format_args!("%{n}"));
        self.next += 1;
        if let Some(n) = b.names.get(&v) {
            let n = spelled(self.names.get(*n), '.');
            self.put(format_args!("/{n}"));
        }
    }
    pub fn val(&mut self, v: Val) {
        match v.operand::<ConstId>() {
            Operand::Value(v) => self.put(format_args!("%{}", self.numbers[v] as i32)),
            Operand::Const(c) => {
                let t = self.const_text(c);
                self.put(t);
            }
        }
    }
    fn vals(&mut self, vs: &[Val], first: &str) {
        for (i, &v) in vs.iter().enumerate() {
            self.put(if i == 0 { first } else { ", " });
            self.val(v);
        }
    }
    fn region(&mut self, b: &Body<P>, r: RegionId, depth: usize) {
        for &i in b.insts_of(r) {
            for _ in 0..depth {
                self.put("  ");
            }
            self.inst(b, i, depth);
            self.put("\n");
        }
    }
    fn indent(&mut self, depth: usize) {
        for _ in 0..depth {
            self.put("  ");
        }
    }
    fn inst(&mut self, b: &Body<P>, id: InstId, depth: usize) {
        let i = &b.insts[id];
        for (k, v) in i.results.iter().enumerate() {
            if k > 0 {
                self.put(", ");
            }
            self.define(b, v);
        }
        if !i.results.is_empty() {
            self.put(" = ");
        }
        self.put(i.op.name());
        let results = i.results.iter().map(|v| b.values[v]);
        if i.op.has_regions() {
            if i.op == Op::Loop && i.data != 0 {
                self.put(format_args!(".{}", i.data));
            }
            self.put(format_args!("^{}", id.0));
            if i.flags != 0 {
                self.put(format_args!("!{}", i.flags));
            }
            let args = b.args(id);
            match i.op {
                Op::Loop => {
                    let params = b.regions[i.regions.at(0)].params;
                    self.put(" (");
                    for (k, (v, &a)) in params.iter().zip(args).enumerate() {
                        if k > 0 {
                            self.put(", ");
                        }
                        self.define(b, v);
                        self.put(": ");
                        self.ty(b.values[v]);
                        self.put(" = ");
                        self.val(a);
                    }
                    self.put(")");
                }
                _ => self.vals(args, " "),
            }
            self.types(results);
            self.put(" {\n");
            for (k, r) in i.regions.iter().enumerate() {
                match i.op {
                    Op::Switch => {
                        let c = b.cases_of(id)[k];
                        self.indent(depth + 1);
                        self.put("case ");
                        self.vals(b.args.slice(c.values), "");
                        if c.default {
                            self.put(if c.values.is_empty() {
                                "default"
                            } else {
                                ", default"
                            });
                        }
                        self.put(" {\n");
                        self.region(b, r, depth + 2);
                        self.indent(depth + 1);
                        self.put("}\n");
                        continue;
                    }
                    Op::If if k == 1 => {
                        self.indent(depth);
                        self.put("} else {\n");
                    }
                    Op::Loop if k == 1 => {
                        self.indent(depth);
                        self.put("} step (");
                        for (n, v) in b.regions[r].params.iter().enumerate() {
                            if n > 0 {
                                self.put(", ");
                            }
                            self.define(b, v);
                            self.put(": ");
                            self.ty(b.values[v]);
                        }
                        self.put(") {\n");
                    }
                    _ => {}
                }
                self.region(b, r, depth + 1);
            }
            self.indent(depth);
            self.put("}");
            return;
        }
        let d = i.data;
        match i.op {
            Op::Break | Op::Continue | Op::Next => self.put(format_args!("^{d}")),
            op if op.names_function() => {
                let f = self.func_names[d as usize].clone();
                self.put(format_args!(" {f}"));
            }
            Op::Var | Op::Shown | Op::Asm | Op::Native | Op::NativeRead => {
                let n = self.names.get(Name(d));
                if !n.is_empty() {
                    self.put(format_args!(" {n:?}"));
                }
            }
            op => {
                let t = data_text(op, d);
                self.put(t);
            }
        }
        if i.flags != 0 {
            self.put(format_args!("!{}", i.flags));
        }
        let args = b.args(id);
        if i.op.names_function() {
            self.put("(");
            self.vals(args, "");
            self.put(")");
        } else {
            self.vals(args, " ");
        }
        self.types(results);
    }
}

fn scalar_text(s: Scalar, bits: u64) -> Text {
    let n = s.name();
    match s {
        Scalar::Bool => text!("{}", bits != 0),
        s if s.is_float() => {
            let v = s.float_value(bits);
            if !v.is_finite() {
                text!("{n}(0x{bits:x})")
            } else if s == Scalar::F32 {
                text!("{n}({:?})", f32::from_bits(bits as u32))
            } else {
                text!("{n}({v:?})")
            }
        }
        _ if s.is_signed() => text!("{n}({})", bits as i64),
        _ => text!("{n}({bits})"),
    }
}

/// The dotted words that stand for the `data` of an instruction.
pub(crate) fn data_text(op: Op, d: u32) -> Text {
    struct Words(Text);
    impl Words {
        fn add(&mut self, on: bool, w: &str) {
            if on {
                let _ = write!(self.0, ".{w}");
            }
        }
    }
    let mut w = Words(Text::new());
    match op {
        Op::Field | Op::FieldPtr | Op::WithField => w.add(true, &text!("{d}")),
        Op::Swizzle | Op::StoreSwizzle | Op::WithSwizzle => {
            let s: Text = Swizzle(d).iter().fold(Text::new(), |mut t, c| {
                t.push(['x', 'y', 'z', 'w'][c as usize]);
                t
            });
            w.add(true, &s);
        }
        Op::Ddx | Op::Ddy | Op::Fwidth => match Precision::from_bits(d) {
            Precision::Any => {}
            Precision::Coarse => w.add(true, "coarse"),
            Precision::Fine => w.add(true, "fine"),
        },
        Op::TexSample | Op::TexGather | Op::TexLoad | Op::TexFeedback | Op::TexFootprint => {
            let s = Sample::from_bits(d);
            let level = match s.level {
                Level::Implicit => "",
                Level::Bias => "bias",
                Level::Explicit => "level",
                Level::Gradient => "grad",
                Level::Zero => "zero",
            };
            w.add(!level.is_empty(), level);
            w.add(s.compare, "compare");
            w.add(s.offset, "offset");
            w.add(s.offsets, "offsets");
            w.add(s.min_level, "min");
            w.add(s.status, "status");
            w.add(
                op == Op::TexGather,
                ["red", "green", "blue", "alpha"][s.component as usize & 3],
            );
        }
        Op::Atomic | Op::TexAtomic => {
            w.add(true, crate::Atomic::from_bits(d).name());
            w.add(true, Scope::from_bits(d >> 8).name());
            let [first, second] = [0, 1].map(|k| crate::Atomic::order(d, k));
            w.add(d >> 16 != 0, first.name());
            w.add(d >> 20 != 0, second.name());
        }
        Op::Load
        | Op::Store
        | Op::CoopLoad
        | Op::CoopStore
        | Op::CoopMatLoad
        | Op::CoopMatStore => {
            let u = MemoryUse::from_bits(d);
            w.add(
                u.align.is_some(),
                &text!("align{}", u.align.unwrap_or_default()),
            );
            w.add(u.scope.is_some(), u.scope.map_or("", Scope::name));
        }
        Op::Barrier => {
            let b = Barrier::from_bits(d);
            w.add(b.sync, "sync");
            w.add(b.shared, "shared");
            w.add(b.buffers, "buffers");
            w.add(b.images, "images");
            w.add(b.device, "device");
            w.add(b.wave, "wave");
        }
        Op::Wave => w.add(true, Wave::from_bits(d).name()),
        Op::CoopMatMulAdd => w.add(d != 0, "saturating"),
        Op::TensorSet => w.add(true, crate::TensorPart::from_bits(d).name()),
        Op::Pack | Op::Unpack => w.add(true, Packing::from_bits(d).name()),
        Op::Attribute => w.add(true, crate::Attribute::from_bits(d).name()),
        Op::Clock => w.add(true, Scope::from_bits(d).name()),
        Op::TessFactors => w.add(true, crate::TessFactors::from_bits(d).name()),
        Op::Header => w.add(true, crate::Header::from_bits(d).name()),
        Op::RayQuery => w.add(true, crate::RayStep::from_bits(d).name()),
        Op::HitObject => w.add(true, crate::HitStep::from_bits(d).name()),
        Op::EndHit => w.add(true, crate::HitEnd::from_bits(d).name()),
        Op::Exchanged => w.add(true, crate::Space::from_bits(d).name()),
        Op::RayGet | Op::HitObjectGet => w.add(true, crate::RayValue::from_bits(d).name()),
        Op::RayQueryGet => {
            w.add(true, crate::RayValue::from_bits(d).name());
            w.add(d & crate::rays::COMMITTED != 0, "committed");
        }
        Op::NodeIncrement => w.add(true, if d == 0 { "thread" } else { "group" }),
        Op::Interlock => w.add(true, if d == 0 { "begin" } else { "end" }),
        Op::SystemValue => w.add(true, System::ALL.get(d as usize).map_or("?", |s| s.name())),
        _ if d != 0 => w.add(true, &text!("{}", d as i32)),
        _ => {}
    }
    w.0
}

impl<P: Expanded> fmt::Debug for Printer<'_, P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.out)
    }
}
