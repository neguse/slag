//! `spirv_asm`: instructions that the program itself writes.
//!
//! The checker has looked at the operands, so only what depends on types and on the rest of the module can still be wrong here.

use super::emit::{Emitter, FuncInfo, Slot};
use super::fit::{self, Given, Kit, Shape, declared, shape_of, spell};
use super::func::{Body, Place, Value};
use super::names::{capability, memory_access, op, storage_class};
use super::rules::{AGAINST_VULKAN, ELSEWHERE, MISFIT, Mode};
use super::system::{BuiltInKey, Words};
use super::types::vector;
use slag_base::*;
use slag_ir::spirv::grammar::kind;
use slag_ir::spirv::{self, Block, Line, Location, Need, Opcode, Part, Target, Walk};
use slag_ir::*;

/// Where an instruction belongs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Home {
    Code,
    Capability,
    Extension,
    Import,
    Name,
    Annotation,
    Text,
    /// The same words mean the same thing, and may stand in the module only once.
    Declaration,
    /// Decorations can make two of them different, so every place in the source has its own.
    Own,
    Mode,
}

fn home(l: &Line) -> Home {
    let name = l.op.name();
    match name {
        "Capability" => Home::Capability,
        "Extension" => Home::Extension,
        "ExtInstImport" => Home::Import,
        "Name" | "MemberName" => Home::Name,
        "String" => Home::Text,
        "ExecutionMode" | "ExecutionModeId" => Home::Mode,
        "Undef" => Home::Declaration,
        "DecorationGroup" => Home::Annotation,
        "TypeStruct" | "TypeArray" | "TypeRuntimeArray" | "TypeForwardPointer" => Home::Own,
        // The first operand is the type.
        "Variable" if l.parts.get(1) != Some(&Part::Number(storage_class::Function)) => Home::Own,
        _ if name.contains("Decorate") => Home::Annotation,
        _ if name.starts_with("Type") || name.starts_with("Constant") => Home::Declaration,
        _ if name.starts_with("SpecConstant") => Home::Own,
        _ => Home::Code,
    }
}

/// Whether nothing of the block can run after it.
fn is_end(o: Opcode) -> bool {
    let name = o.name();
    matches!(
        name,
        "Kill"
            | "Unreachable"
            | "TerminateInvocation"
            | "TerminateRayKHR"
            | "IgnoreIntersectionKHR"
            | "EmitMeshTasksEXT"
            | "AbortKHR"
    )
}

/// Whether an instruction compares neighbouring threads, which only some stages have.
fn crosses(o: Opcode) -> bool {
    let name = o.name();
    name.contains("ImplicitLod")
        || name.starts_with("DPd")
        || name.starts_with("Fwidth")
        || name == "ImageQueryLod"
}

/// The class of the memory in a space, where it does not depend on the variable.
fn class_of(space: Space) -> Option<u32> {
    match space {
        Space::Local => Some(storage_class::Function),
        Space::Private => Some(storage_class::Private),
        Space::Shared => Some(storage_class::Workgroup),
        _ => None,
    }
}

fn is_aggregate(t: Type) -> bool {
    matches!(
        t,
        Type::Struct(_) | Type::Array { .. } | Type::RuntimeArray { .. }
    )
}

/// What a line has to be told about the block around it.
struct Around<'b> {
    args: &'b [Val],
    ids: Map<Text, u32>,
    /// The bits of the numeric types that the block itself declares, and whether they have a sign.
    numbers: Map<u32, (u32, bool)>,
    code: Name,
    /// The results that stand outside of functions, so that a constant may name them.
    fixed: Set<u32>,
    /// The class of the variable that the current instruction hands to other shaders.
    payload: Option<u32>,
    /// The types of pointers into the memory of the device, and the results that have one.
    devices: Set<u32>,
    /// What is known of the types that the block names, and of its results.
    types: Map<u32, Shape>,
    values: Map<u32, Shape>,
}

/// Whether no shader can change the memory of a class.
fn is_constant(class: u32) -> bool {
    let all = [
        storage_class::Input,
        storage_class::Uniform,
        storage_class::UniformConstant,
        storage_class::PushConstant,
    ];
    all.contains(&class)
}

/// Tells an access how the memory is aligned, if it does not say so itself.
fn add_alignment(words: &mut List<u32>, bytes: u32) {
    if words.len() == 2 {
        words.push(0);
    }
    // The number belongs directly behind the bits, whatever else they announce.
    if words[2] & memory_access::Aligned == 0 {
        words[2] |= memory_access::Aligned;
        words.insert(3, bytes);
    }
}

/// The class of the memory in which an instruction gives data to the shaders that it runs.
fn payload_of(o: Opcode) -> Option<u32> {
    let name = o.name();
    let runs_hits = ["TraceRay", "ExecuteShader", "TraceReorderExecute"];
    if name.contains("ExecuteCallable") {
        Some(storage_class::CallableDataKHR)
    } else if runs_hits.iter().any(|n| name.contains(n)) {
        Some(storage_class::RayPayloadKHR)
    } else {
        None
    }
}

/// What asks for capabilities, extensions or a version, and where it stands.
pub struct Asked {
    pub loc: Loc,
    pub need: Need,
    pub what: Text,
}

/// The operands of an instruction as the rules about types want them.
struct Shapes {
    name: &'static str,
    is_extended: bool,
    values: List<Shape>,
    numbers: List<u32>,
    image: Option<(u32, usize)>,
    /// `debugPrintf`, which takes a text.
    prints: bool,
}

impl Shapes {
    fn new(l: &Line) -> Shapes {
        Shapes {
            name: l.op.name(),
            is_extended: false,
            values: List::new(),
            numbers: List::new(),
            image: None,
            prints: false,
        }
    }
    fn add(&mut self, k: u8, word: u32, shape: Shape) {
        match k {
            kind::LiteralExtInstInteger => {
                let kit = self.values.pop();
                let glsl = spirv::set_of("GLSL.std.450");
                let set = glsl.filter(|_| kit == Some(Shape::Set(Kit::Glsl)));
                let row = set.and_then(|s| spirv::ext_row(s, word));
                (self.name, self.is_extended) = (row.map_or("", |r| r.name), true);
                self.prints = kit == Some(Shape::Set(Kit::Print));
            }
            kind::LiteralSpecConstantOpInteger => {
                self.name = spirv::op_row(word).map_or("", |r| r.name);
            }
            kind::LiteralInteger => self.numbers.push(word),
            kind::ImageOperands => self.image = Some((word, self.values.len())),
            kind::IdRef => self.values.push(shape),
            _ => {}
        }
    }
    fn check(&self, body: &mut Body, result: Shape) {
        if self.prints {
            let format = self.values.first().copied().unwrap_or(Shape::Unknown);
            if result != Shape::Void && result != Shape::Unknown {
                let what = text!("debugPrintf cannot give {}", spell(result));
                body.misfit(what, "write '$$void' as the type of its result");
            } else if format != Shape::Text {
                let what = text!("debugPrintf cannot take {} as its format", spell(format));
                body.misfit(what, "give the format a name with OpString first");
            }
            return;
        }
        let given = Given {
            name: self.name,
            is_extended: self.is_extended,
            result,
            values: &self.values,
            numbers: &self.numbers,
            image: self.image,
        };
        if let Some(w) = given.check(body.e.m) {
            body.misfit(w.what, &w.help);
        }
    }
}

impl Emitter<'_> {
    /// Reads the block of an instruction, and notes what the module has to declare because of it.
    pub fn survey_block(&mut self, i: &Inst, info: &mut FuncInfo) {
        let code = Name(i.data);
        let block = match self.blocks.get(&code) {
            Some(b) => b.clone(),
            None => {
                let Some(b) = Block::read(self.names.get(code)) else {
                    self.internal(text!("the code of a block cannot be read"));
                    return;
                };
                let b = Shared::new(b);
                self.blocks.insert(code, b.clone());
                b
            }
        };
        for l in &block.lines {
            if crosses(l.op) {
                info.crosses.get_or_insert(i.loc);
            }
            self.survey_line(i.loc, l);
        }
    }
    fn survey_line(&mut self, loc: Loc, l: &Line) {
        let Opcode::Op(number) = l.op else { return };
        let mut ask = |need: Option<Need>, what: Text| {
            let is_empty = |n: &Need| {
                n.capabilities.is_empty() && n.extension.is_empty() && n.version.is_none()
            };
            if let Some(need) = need.filter(|n| !is_empty(n)) {
                self.asked.push(Asked { loc, need, what });
            }
        };
        ask(spirv::op_need(number as u32), text!("Op{}", l.op.name()));
        for (k, p) in kinds(l) {
            let n = match (k, p) {
                // The emitter asks for what a capability needs when it declares it.
                (kind::Capability, _) => continue,
                (k, &(Part::Number(n) | Part::Constant(n))) => (spirv::kind_of_constant(k), n),
                (_, &Part::BuiltIn(n, _)) => (kind::BuiltIn, n),
                _ => continue,
            };
            let (k, n) = n;
            if !spirv::is_enum(k) {
                continue;
            }
            let bits = (0..32).map(|b| 1 << b).filter(|b| n & b != 0);
            let values: List<u32> = match spirv::is_mask(k) {
                true => bits.collect(),
                false => List::from([n]),
            };
            for v in values {
                let name = spirv::enum_row(k, v).map_or("", |r| r.name);
                // Vulkan has no such memory and ignores the word, but would refuse the capability.
                if name == "AtomicCounterMemory" {
                    continue;
                }
                ask(spirv::enum_need(k, v), Text::from(name));
            }
        }
    }
    /// Whether some block can only work in the memory model of Vulkan.
    pub fn blocks_want_vulkan_memory(&self) -> bool {
        let model = capability::VulkanMemoryModel;
        let is_model = |p: &Part| *p == Part::Number(model);
        let declares = |l: &Line| l.op.name() == "Capability" && l.parts.iter().any(is_model);
        self.blocks.values().any(|b| b.lines.iter().any(declares))
            || self
                .asked
                .iter()
                .any(|a| a.need.capabilities == [model as u16])
    }
    /// Declares what blocks use, unless they or the rest of the module have done it.
    ///
    /// All functions have to be written before, because one of several capabilities may be enough.
    pub fn settle_asked(&mut self) {
        for a in core::mem::take(&mut self.asked) {
            self.loc = a.loc;
            let has = self.provided();
            let all = a.need.capabilities;
            if !all.is_empty() && !all.iter().any(|&c| has.contains(&(c as u32))) {
                let named = |c: u16| spirv::enum_row(kind::Capability, c as u32);
                let is_usual = |&c: &u16| named(c).is_some_and(|r| !ELSEWHERE.contains(&r.name));
                match all.iter().copied().find(is_usual) {
                    Some(c) => self.capability(c as u32),
                    None => {
                        let needed = named(all[0]).map_or("", |r| r.name);
                        let what = text!(
                            "{} needs the capability '{needed}', which no device with Vulkan has",
                            a.what
                        );
                        let d = Diag::new(Severity::Error, AGAINST_VULKAN, self.block_span(), what);
                        self.report(d.help("Vulkan runs shaders, and this is a word of OpenCL"));
                    }
                }
            }
            let Some(version) = a.need.version else {
                if !a.need.extension.is_empty() {
                    self.w.extension(a.need.extension);
                }
                continue;
            };
            if self.w.need(version).is_err() {
                match a.need.extension {
                    "" => _ = self.need(version, &a.what),
                    e => self.w.extension(e),
                }
            }
        }
    }
    /// The declared capabilities and all that they bring with them.
    fn provided(&self) -> Set<u32> {
        let mut open = List::from(self.w.capabilities());
        let mut all = Set::new();
        while let Some(c) = open.pop() {
            if all.insert(c)
                && let Some(n) = spirv::enum_need(kind::Capability, c)
            {
                open.extend(n.capabilities.iter().map(|&c| c as u32));
            }
        }
        all
    }
}

/// The operands with their kinds. The result is no operand here.
fn kinds(l: &Line) -> List<(u8, &Part)> {
    let Opcode::Op(number) = l.op else {
        return List::new();
    };
    let pattern = spirv::op_row(number as u32).map_or(0, |r| r.pattern);
    let mut walk = Walk::new(pattern);
    let mut set = None;
    let mut out = List::new();
    for p in &l.parts {
        let mut k = walk.take();
        if k == Some(kind::IdResult) {
            k = walk.take();
        }
        // Behind a number that only the program knows, everything that follows is written as it is.
        let k = k.unwrap_or(kind::IdRef);
        match (k, p) {
            (kind::LiteralExtInstInteger, &Part::Number(n)) => {
                if let Some(s) = set {
                    walk.extended(s, n);
                }
            }
            (kind::LiteralSpecConstantOpInteger, &Part::Number(n)) => walk.computed(n),
            (k, &Part::Number(n)) => walk.value(k, n),
            (_, Part::Glsl450) => set = spirv::set_of("GLSL.std.450"),
            (_, Part::DebugPrintf) => set = spirv::set_of("NonSemantic.DebugPrintf"),
            _ => {}
        }
        out.push((k, p));
    }
    out
}

impl Body<'_, '_> {
    /// Writes the instructions of a block. What declares something goes to its section.
    pub fn asm(&mut self, i: &Inst, args: &[Val]) {
        let code = Name(i.data);
        let Some(block) = self.e.blocks.get(&code).cloned() else {
            return;
        };
        let mut a = Around {
            args,
            ids: Map::new(),
            numbers: Map::new(),
            code,
            fixed: Set::new(),
            payload: None,
            devices: Set::new(),
            types: Map::new(),
            values: Map::new(),
        };
        for (n, l) in block.lines.iter().enumerate() {
            let home = home(l);
            // Nothing in the code can follow a jump, but what is said about the module still holds.
            if self.block == 0 && home == Home::Code {
                continue;
            }
            let Some(id) = self.asm_line(&mut a, l, n, home) else {
                continue;
            };
            match &l.target {
                Some(Target::Result) => self.set_made(i, id),
                Some(Target::Id(name)) => {
                    self.e.w.name(id, name);
                    if !matches!(home, Home::Code | Home::Annotation) {
                        a.fixed.insert(id);
                    }
                    a.ids.insert(name.clone(), id);
                }
                None => {}
            }
        }
    }
    /// Sets the value of the whole block.
    fn set_made(&mut self, i: &Inst, id: u32) {
        let Some(v) = i.results.first() else { return };
        self.values[v] = match self.e.m.ty(self.b.values[v]) {
            Type::Ptr { to, space } if space != Space::Device => Value::Place(Place {
                base: id,
                class: class_of(space).unwrap_or(storage_class::Function),
                to,
                path: List::new(),
                nonuniform: false,
            }),
            _ => Value::Id(id),
        };
    }
    /// Writes one instruction, and gives the id of its result.
    fn asm_line(&mut self, a: &mut Around, l: &Line, line: usize, home: Home) -> Option<u32> {
        let Opcode::Op(number) = l.op else {
            return self.asm_truncate(a, l);
        };
        match (home, l.parts.first()) {
            (Home::Capability, Some(&Part::Number(c))) => {
                self.e.check_capability(c);
                self.e.capability(c);
                return None;
            }
            (Home::Extension, Some(Part::Str(s))) => {
                self.e.w.extension(s);
                return None;
            }
            (Home::Import, Some(Part::Str(s))) => {
                if s.starts_with("NonSemantic.") {
                    self.non_semantic();
                }
                let id = self.e.w.set(s);
                let kit = match &**s {
                    "GLSL.std.450" => Kit::Glsl,
                    "NonSemantic.DebugPrintf" => Kit::Print,
                    _ => Kit::Other,
                };
                a.values.insert(id, Shape::Set(kit));
                return Some(id);
            }
            (Home::Text, Some(Part::Str(s))) => {
                let id = self.e.w.string(s);
                a.values.insert(id, Shape::Text);
                return Some(id);
            }
            _ => {}
        }
        let mut words = List::new();
        let mut class = None;
        a.payload = payload_of(l.op);
        let operands = kinds(l);
        self.e.check_rules(l, &operands);
        let mut shapes = Shapes::new(l);
        for (at, (k, p)) in operands.into_iter().enumerate() {
            // An operand can be missing only when the code that gives it cannot be reached.
            let word = self.asm_operand(a, &mut words, k, p)?;
            if matches!(home, Home::Declaration | Home::Own) && !self.is_fixed(a, p, word) {
                let what = text!(
                    "Op{} stands outside of functions, and can use only constants",
                    l.op.name()
                );
                let help =
                    "compute the value with OpCompositeConstruct or another instruction that runs";
                self.misfit(what, help);
            }
            if matches!(k, kind::IdScope | kind::IdMemorySemantics) && !self.is_fixed(a, p, word) {
                let what = text!(
                    "Op{} needs a constant for {}",
                    l.op.name(),
                    spirv::kind_name(spirv::kind_of_constant(k))
                );
                self.misfit(what, "write its name or its number");
            }
            let shape = self.shape(a, p, word);
            shapes.add(k, word, shape);
            if at == (l.op.name() == "Load") as usize {
                class = self.class_of_address(a, p).map(|c| (c, word));
            }
        }
        let name = l.op.name();
        if let Some((class, _)) = class
            && (name == "Store" || name.starts_with("Atomic") && name != "AtomicLoad")
            && is_constant(class)
        {
            let what = text!("Op{name} writes to memory that shaders can only read");
            self.misfit(what, "write to a variable, or to a buffer of the kind 'RW'");
        }
        if let "ImageRead" | "ImageSparseRead" | "ImageWrite" = name {
            self.asm_format(a, l);
        }
        match (name, class) {
            ("Load" | "Store", Some((class, pointer))) => {
                self.asm_access(a, l, &mut words, class, pointer)?;
            }
            ("Load" | "Store", None) | ("CopyMemory", _) => {
                self.asm_far_access(a, name, &mut words);
            }
            _ => {}
        }
        let outline = spirv::outline(spirv::op_row(number as u32)?.pattern);
        let ty = outline.has_type.then(|| words[0]);
        let result = ty.and_then(|t| a.types.get(&t).copied());
        let result = result.unwrap_or(Shape::Unknown);
        let is_far = ty.is_some_and(|t| a.devices.contains(&t));
        // What has been said about an access to memory is not said again.
        if !matches!((name, class), ("Load" | "Store", Some(_))) {
            shapes.check(self, result);
        }
        let rest = &words[ty.is_some() as usize..];
        match home {
            Home::Declaration if outline.result.is_some() => {
                let id = self.e.w.declare(number, ty, rest);
                self.note_type(a, name, rest, id);
                a.values.insert(id, result);
                if let ("TypeInt" | "TypeFloat", Some(&bits)) = (name, rest.first()) {
                    a.numbers.insert(id, (bits, rest.get(1) == Some(&1)));
                }
                return Some(id);
            }
            Home::Own if outline.result.is_some() => {
                let mut key = List::from([a.code.0, line as u32, ty.unwrap_or(0)]);
                key.extend_from_slice(rest);
                let id = match self.e.own.get(&key) {
                    Some(&id) => id,
                    None => {
                        let id = self.e.w.declare_new(number, ty, rest);
                        self.e.own.insert(key, id);
                        id
                    }
                };
                if name == "Variable" {
                    self.touch(id, rest[0]);
                }
                a.values.insert(id, result);
                return Some(id);
            }
            _ => {}
        }
        let id = outline.result.map(|_| self.e.w.id());
        if let Some(id) = id {
            words.insert(ty.is_some() as usize, id);
            a.values.insert(id, result);
            if is_far {
                a.devices.insert(id);
            }
        }
        match home {
            Home::Name => self.e.w.put(|s| &mut s.names, number, &words),
            Home::Annotation => {
                self.e.w.has_twins = true;
                self.e.w.put(|s| &mut s.annotations, number, &words);
            }
            Home::Mode => {
                let mode = Mode {
                    op: number,
                    words,
                    loc: self.e.loc,
                };
                self.e.funcs[self.f].modes.push(mode);
            }
            Home::Own | Home::Declaration => {
                self.e.w.put(|s| &mut s.declarations, number, &words);
            }
            // All variables of a function have to stand at its beginning.
            _ if name == "Variable" => self.declare_local(&words),
            _ => {
                if is_end(l.op) && self.is_step() {
                    self.e
                        .unsupported(text!("Op{name} in the code that repeats a loop"));
                }
                self.stmt(number, &words);
                if is_end(l.op) {
                    self.block = 0;
                }
            }
        }
        id
    }
    /// Notes what a type is that the block declares, and asks for what its numbers need.
    fn note_type(&mut self, a: &mut Around, name: &str, words: &[u32], id: u32) {
        if !name.starts_with("Type") {
            return;
        }
        let of = |id: u32| a.types.get(&id).copied().unwrap_or(Shape::Unknown);
        if let Some(w) = fit::wrong_type(name, words, of) {
            self.misfit(w.what, &w.help);
            return;
        }
        let shape = declared(name, words, of);
        a.types.insert(id, shape);
        if name == "TypePointer" && words[0] == storage_class::PhysicalStorageBuffer {
            a.devices.insert(id);
        }
        let needed = match (name, words.first()) {
            ("TypeInt", Some(8)) => capability::Int8,
            ("TypeInt", Some(16)) => capability::Int16,
            ("TypeInt", Some(64)) => capability::Int64,
            ("TypeFloat", Some(16)) if words.len() == 1 => capability::Float16,
            ("TypeFloat", Some(64)) => capability::Float64,
            _ => return,
        };
        self.e.capability(needed);
    }
    /// What is known of an operand. That of a type is remembered for the results that have it.
    fn shape(&mut self, a: &mut Around, p: &Part, word: u32) -> Shape {
        let m = self.e.m;
        let of = |s: &Self, n: u32| shape_of(m, s.type_of(a.args[n as usize]));
        let ty = match *p {
            Part::Id(_) => return a.values.get(&word).copied().unwrap_or(Shape::Unknown),
            Part::Constant(_) => return shape_of(m, Type::Scalar(Scalar::U32)),
            Part::Value(n) => {
                if let Type::Ptr {
                    space: Space::Device,
                    ..
                } = self.type_of(a.args[n as usize])
                {
                    a.devices.insert(word);
                }
                return of(self, n);
            }
            Part::Address(n) => match of(self, n) {
                p @ Shape::Pointer(_) => return p,
                _ => return Shape::Unknown,
            },
            Part::Texel(n) => return shape_of(m, self.four_of(a.args[n as usize])),
            Part::BuiltIn(_, n) => {
                return match of(self, n) {
                    Shape::Number(b, n) if b != fit::Base::Bool => Shape::Pointer(Some((b, n))),
                    _ => Shape::Pointer(None),
                };
            }
            Part::Location(..) => return Shape::Pointer(None),
            Part::Glsl450 => return Shape::Set(Kit::Glsl),
            Part::DebugPrintf => return Shape::Set(Kit::Print),
            Part::Type(n) => {
                if let Type::Ptr {
                    space: Space::Device,
                    ..
                } = self.type_of(a.args[n as usize])
                {
                    a.devices.insert(word);
                }
                of(self, n)
            }
            Part::SampledType(n) => shape_of(m, self.four_of(a.args[n as usize])),
            Part::ImageType(n) | Part::SampledImageType(n) => match of(self, n) {
                Shape::Image { of, coords, .. } => Shape::Image {
                    of,
                    coords,
                    has_sampler: matches!(p, Part::SampledImageType(_)),
                },
                s => s,
            },
            _ => return Shape::Unknown,
        };
        a.types.insert(word, ty);
        Shape::Type
    }
    fn non_semantic(&mut self) {
        if self.e.w.version() < (1, 6) {
            self.e.w.extension("SPV_KHR_non_semantic_info");
        }
    }
    /// Appends the words of an operand, and gives the first of them. `None` when it has no value.
    fn asm_operand(&mut self, a: &Around, words: &mut List<u32>, k: u8, p: &Part) -> Option<u32> {
        let word = match *p {
            Part::Id(ref name) => *a.ids.get(name)?,
            Part::Value(n) => self.asm_value(a.args[n as usize]),
            Part::Address(n) => match a.payload {
                Some(class) => self.asm_payload(a.args[n as usize], class),
                None => self.asm_address(a.args[n as usize]),
            },
            Part::Type(n) => self.asm_type(self.type_of(a.args[n as usize])),
            Part::SampledType(n) => {
                let t = self.four_of(a.args[n as usize]);
                self.e.ty(t)
            }
            Part::ImageType(n) | Part::SampledImageType(n) => {
                let Type::Texture(t) = self.type_of(a.args[n as usize]) else {
                    self.e
                        .unsupported("'__imageType' of something that is no texture");
                    return Some(0);
                };
                let image = self.e.image_type(&t, None);
                match p {
                    Part::ImageType(_) => image,
                    _ => self.e.w.declare(op::TypeSampledImage, None, &[image]),
                }
            }
            Part::Texel(n) => {
                let v = a.args[n as usize];
                let from = self.type_of(v);
                let id = self.id(v);
                let to = self.four_of(v);
                let v = self.resize(id, from, 4);
                let whole = from.scalar().map_or(to, |s| vector(s, 4));
                self.convert(v, whole, to)
            }
            Part::Constant(n) => self.e.uint(n),
            Part::Glsl450 => self.e.w.set("GLSL.std.450"),
            Part::DebugPrintf => {
                self.non_semantic();
                self.e.w.set("NonSemantic.DebugPrintf")
            }
            Part::BuiltIn(number, ty) => self.asm_built_in(number, a.args[ty as usize]),
            Part::Location(what, n) => self.asm_location(what, a.args[n as usize]),
            Part::EntryPoint => self.e.funcs[self.f].id,
            Part::Str(ref s) => {
                let start = words.len();
                super::asm::push_string(words, s);
                return Some(words[start]);
            }
            Part::Number(_) | Part::Immediate(_) => return self.asm_number(a, words, k, p),
        };
        words.push(word);
        Some(word)
    }
    /// A number inside of the instruction. That of a constant has as many words as its type asks for.
    fn asm_number(&mut self, a: &Around, words: &mut List<u32>, k: u8, p: &Part) -> Option<u32> {
        let bits = match *p {
            Part::Number(n) => n as u64,
            Part::Immediate(n) => match self.const_of(a.args[n as usize]) {
                Some(Const::Scalar(s, bits)) => {
                    // The bits above those of the type say nothing.
                    let shift = 64 - s.bits().clamp(1, 64);
                    bits << shift >> shift
                }
                Some(Const::Zero(_)) => 0,
                _ => {
                    self.e
                        .unsupported("a value that is not known here behind '!' in 'spirv_asm'");
                    0
                }
            },
            _ => 0,
        };
        let is_of_type = k == kind::LiteralContextDependentNumber;
        let own = words.first().and_then(|t| a.numbers.get(t).copied());
        let (width, is_signed) = match own.filter(|_| is_of_type) {
            Some(n) => n,
            None if is_of_type => self.numbers_of(a, words.first().copied()),
            None => (32, false),
        };
        let start = words.len();
        if width < 64 && bits >> width != 0 {
            self.e.unsupported(text!(
                "the number {bits} in {width} bits, where 'spirv_asm' has no room for it"
            ));
        }
        match width {
            64 => words.extend([bits as u32, (bits >> 32) as u32]),
            1..32 if is_signed => {
                // Small signed numbers fill the word with copies of their sign.
                let shift = 32 - width;
                words.push((((bits as u32) << shift) as i32 >> shift) as u32);
            }
            _ => words.push(bits as u32),
        }
        Some(words[start])
    }
    /// The bits of the type with this id, and whether it has a sign.
    fn numbers_of(&mut self, a: &Around, id: Option<u32>) -> (u32, bool) {
        for &v in a.args {
            if let Type::Scalar(s) = self.type_of(v)
                && Some(self.e.scalar(s)) == id
            {
                return (s.bits(), s.is_int() && s.is_signed());
            }
        }
        (32, false)
    }
    /// The type of the four numbers that image instructions give for elements of this type.
    fn four_of(&mut self, v: Val) -> Type {
        let s = self.type_of(v).scalar().unwrap_or(Scalar::F32);
        let s = match s {
            Scalar::F16 => Scalar::F32,
            Scalar::I8 | Scalar::I16 => Scalar::I32,
            Scalar::U8 | Scalar::U16 => Scalar::U32,
            s => s,
        };
        vector(s, 4)
    }
    fn asm_type(&mut self, t: Type) -> u32 {
        if let Type::Ptr { to, space } = t
            && let Some(class) = class_of(space)
        {
            let to = self.e.type_id(to);
            return self.e.pointer(class, to);
        }
        let is_buffer = matches!(
            t,
            Type::StructuredBuffer { .. }
                | Type::ByteBuffer { .. }
                | Type::ConstantBuffer { .. }
                | Type::ParameterBlock { .. }
                | Type::String
                | Type::Outlet { .. }
        );
        if is_buffer || matches!(t, Type::Ptr { space, .. } if space != Space::Device) {
            self.e
                .unsupported("this type in 'spirv_asm', which has none in SPIR-V,");
            return 0;
        }
        self.e.ty(t)
    }
    fn asm_value(&mut self, v: Val) -> u32 {
        match self.type_of(v) {
            Type::Void => {
                self.e
                    .unsupported("a value without content as an operand in 'spirv_asm'");
                0
            }
            Type::Texture(_) | Type::Sampler { .. } | Type::AccelerationStructure => self.bound(v),
            t if t.is_resource() => self.asm_buffer(v),
            Type::Ptr { space, .. } if space != Space::Device => self.asm_address(v),
            Type::String => {
                self.e.unsupported("a text as a value in 'spirv_asm'");
                0
            }
            _ => self.id(v),
        }
    }
    /// The variable of a buffer, which has no value of its own.
    fn asm_buffer(&mut self, v: Val) -> u32 {
        let Some(h) = self.handle(v) else { return 0 };
        match self.variable_of(h.global) {
            Some((id, class)) => {
                let ty = self.e.bound_type(h.global);
                self.chain(id, class, ty, &h.path, h.nonuniform)
            }
            None => 0,
        }
    }
    /// The address of a hit, or of what other shaders get.
    fn asm_payload(&mut self, v: Val, class: u32) -> u32 {
        match self.type_of(v) {
            // Nothing is left of an empty struct, but the instruction still wants a variable.
            Type::Void => {
                let key = List::from([class]);
                let id = match self.e.own.get(&key) {
                    Some(&id) => id,
                    None => {
                        let uint = self.e.scalar(Scalar::U32);
                        let ty = self.e.w.declare(op::TypeStruct, None, &[uint]);
                        let id = self.e.new_variable(class, ty, None, "empty");
                        self.e.own.insert(key, id);
                        id
                    }
                };
                self.touch(id, class);
                return id;
            }
            Type::Ptr { to, .. }
                if self.place(v).class == storage_class::Function
                    && !matches!(self.e.m.ty(to), Type::HitObject | Type::RayQuery { .. }) =>
            {
                let what = "a local variable as the payload of an instruction in 'spirv_asm'";
                self.e.unsupported(what);
            }
            _ => {}
        }
        self.asm_address(v)
    }
    fn asm_address(&mut self, v: Val) -> u32 {
        let t = self.type_of(v);
        if t == Type::Void {
            self.e
                .unsupported("the address of a variable without content in 'spirv_asm'");
            return 0;
        }
        if !matches!(t, Type::Ptr { .. }) {
            let what = "this has no address that SPIR-V could use";
            let d = Diag::error(29103, self.e.span(), what);
            self.e
                .report(d.help("write '$' for the value, or store it in a variable first"));
            return 0;
        }
        let p = self.place(v);
        self.pointer(&p)
    }
    /// The class of the memory that an operand points to, if it is one that slag knows.
    fn class_of_address(&mut self, a: &Around, p: &Part) -> Option<u32> {
        let n = match *p {
            Part::Address(n) | Part::Value(n) => n,
            Part::BuiltIn(..) => return Some(storage_class::Input),
            _ => return None,
        };
        let v = a.args[n as usize];
        match self.type_of(v) {
            Type::Ptr {
                space: Space::Device,
                ..
            } => Some(storage_class::PhysicalStorageBuffer),
            Type::Ptr { .. } => Some(self.place(v).class),
            _ => None,
        }
    }
    fn misfit(&mut self, what: Text, help: &str) {
        let d = Diag::new(Severity::Error, MISFIT, self.e.block_span(), what);
        self.e.report(d.help(help));
    }
    /// Whether an operand is known before a function runs.
    fn is_fixed(&self, a: &Around, p: &Part, word: u32) -> bool {
        match *p {
            Part::Id(_) => a.fixed.contains(&word),
            Part::Value(n) => {
                // Specialization constants are variables until their value is asked for.
                let is_constant = |s: &Slot| matches!(s, Slot::Constant(id) if *id == word);
                a.args[n as usize].is_const() || self.e.slots.values().any(is_constant)
            }
            Part::Address(_) | Part::Texel(_) | Part::BuiltIn(..) | Part::Location(..) => false,
            _ => true,
        }
    }
    /// Asks for what a storage texture without a format needs.
    fn asm_format(&mut self, a: &Around, l: &Line) {
        let mut values = l.parts.iter().filter_map(|p| match *p {
            Part::Value(n) => Some(a.args[n as usize]),
            _ => None,
        });
        if let Some(v) = values.next()
            && let Type::Texture(t) = self.type_of(v)
            && t.is_storage()
            && !self.has_format(v, &t)
        {
            self.e.capability(match l.op.name() {
                "ImageWrite" => capability::StorageImageWriteWithoutFormat,
                _ => capability::StorageImageReadWithoutFormat,
            });
        }
    }
    /// Completes what a load or a store says about memory.
    fn asm_access(
        &mut self,
        a: &Around,
        l: &Line,
        words: &mut List<u32>,
        class: u32,
        pointer: u32,
    ) -> Option<()> {
        let value_of = |p: Option<&Part>| match p {
            Some(&(Part::Address(n) | Part::Value(n) | Part::Type(n))) => {
                Some(self.type_of(a.args[n as usize]))
            }
            _ => None,
        };
        let is_load = l.op.name() == "Load";
        let at = is_load as usize;
        let (memory, value) = (value_of(l.parts.get(at)), value_of(l.parts.get(1 - at)));
        let Some(Type::Ptr { to, .. }) = memory else {
            return Some(());
        };
        let memory = self.e.m.ty(to);
        // What another instruction gives has no type here, but a shape.
        let value = value.unwrap_or(match l.parts.get(1 - at) {
            Some(Part::Id(_)) => {
                let shape = words.get(1 - at).and_then(|v| match is_load {
                    true => a.types.get(v),
                    false => a.values.get(v),
                });
                let want = shape_of(self.e.m, memory);
                match shape.copied().unwrap_or(Shape::Unknown) {
                    s if s == want || s == Shape::Unknown || want == Shape::Unknown => memory,
                    _ => Type::Void,
                }
            }
            _ => memory,
        });
        let is_bool = value.scalar() == Some(Scalar::Bool);
        if memory != value && (is_aggregate(memory) || is_aggregate(value) || is_bool) {
            let what = "a type in 'spirv_asm' that has another form in this memory than as a value";
            self.e.unsupported(what);
        } else if memory != value {
            let what = text!(
                "the value and the memory of Op{} have different types",
                l.op.name()
            );
            self.misfit(
                what,
                "convert the value outside of the block, or with OpBitcast",
            );
        }
        if class == storage_class::PhysicalStorageBuffer {
            let align = self.e.scalar_align(to);
            add_alignment(words, align);
        } else if words.len() > 2 {
            return Some(());
        } else if is_load && self.e.volatile.contains(&pointer) {
            words.push(memory_access::Volatile);
        }
        Some(())
    }
    /// The same for an address that the block has computed, of which only the shape is known.
    fn asm_far_access(&mut self, a: &Around, name: &str, words: &mut List<u32>) {
        let pointer = words[(name == "Load") as usize];
        let is_far = |id: &u32| a.devices.contains(id);
        match name {
            "Load" | "Store" if is_far(&pointer) => {
                let bits = match a.values.get(&pointer) {
                    Some(Shape::Pointer(Some((b, _)))) => fit::bits_of(*b),
                    _ => None,
                };
                if let Some(bits) = bits {
                    add_alignment(words, bits / 8);
                    return;
                }
                if words
                    .get(2)
                    .is_some_and(|m| m & memory_access::Aligned != 0)
                {
                    return;
                }
            }
            "CopyMemory" if words[..2].iter().any(is_far) => {
                if words
                    .get(2)
                    .is_some_and(|m| m & memory_access::Aligned != 0)
                {
                    return;
                }
            }
            _ => return,
        }
        let what = text!("Op{name} has to say how the memory behind this address is aligned");
        self.misfit(
            what,
            "add 'Aligned' and the number of bytes, such as 'Aligned 4'",
        );
    }
    fn asm_built_in(&mut self, number: u32, ty: Val) -> u32 {
        let t = self.type_of(ty);
        let id = self.asm_type(t);
        let words = Words {
            flat: t.scalar().is_some_and(|s| s.is_int() || s == Scalar::F64)
                && self.e.funcs[self.f].stages >> Stage::Fragment as u32 & 1 != 0,
            ..Words::default()
        };
        let class = storage_class::Input;
        let has_other = |&(n, c, t, w): &BuiltInKey| {
            n == number && c == class && w.flat == words.flat && t != id
        };
        if self.e.built_ins.keys().any(has_other) {
            let name = spirv::enum_row(kind::BuiltIn, number).map_or("", |r| r.name);
            self.e.unsupported(text!(
                "the built-in variable {name} with two types in one module"
            ));
        }
        let v = self.e.built_in_variable(number, class, id, words);
        self.touch(v, class);
        v
    }
    /// The variable that has a location, which has to exist.
    fn asm_location(&mut self, what: Location, at: Val) -> u32 {
        let spaces = match what {
            Location::Payload => [Space::RayPayload, Space::RayPayloadIn],
            Location::Attribute => [Space::HitObjectAttribute, Space::HitAttribute],
            Location::Callable => [Space::CallableData, Space::CallableDataIn],
        };
        let wanted = self.const_int(at).map(|n| n as u32);
        let mut all = self.e.m.globals.iter();
        let found = all.find(|(id, g)| {
            spaces.contains(&g.space) && crate::hits::location(self.e.m, *id) == wanted
        });
        let Some((g, _)) = found else {
            self.e.unsupported(text!(
                "the location {} in 'spirv_asm', which no variable has,",
                wanted.unwrap_or(0)
            ));
            return 0;
        };
        match self.slot(g) {
            Slot::Variable { id, .. } => id,
            _ => 0,
        }
    }
    /// Cuts components off, and converts those that are left.
    fn asm_truncate(&mut self, a: &mut Around, l: &Line) -> Option<u32> {
        let type_of = |s: &mut Self, p: &Part| match *p {
            Part::Type(n) => Some(s.type_of(a.args[n as usize])),
            Part::SampledType(n) => Some(s.four_of(a.args[n as usize])),
            _ => None,
        };
        let (to, from) = (type_of(self, &l.parts[0]), type_of(self, &l.parts[1]));
        let mut words = List::new();
        let v = self.asm_operand(a, &mut words, kind::IdRef, &l.parts[2])?;
        let given = self.shape(a, &l.parts[2], v);
        let numbers = |t: Option<Type>| t.filter(|t| t.scalar().is_some() && t.width().is_some());
        let (Some(to), Some(from)) = (numbers(to), numbers(from)) else {
            self.e
                .unsupported("'__truncate' of something else than scalars and vectors");
            return Some(0);
        };
        let (want, have) = (to.width()?, from.width()?);
        if have < want {
            let what =
                text!("'__truncate' cannot make {want} components out of the {have} that it gets");
            let d = Diag::error(29111, self.e.span(), what);
            self.e
                .report(d.help("give it a type of the result with fewer components"));
            return Some(0);
        }
        let named = shape_of(self.e.m, from);
        if given != Shape::Unknown && given != named {
            let what = text!(
                "'__truncate' gets {}, and the type before it is {}",
                spell(given),
                spell(named)
            );
            self.misfit(what, "name the type of the value before the value");
        }
        let s = from.scalar()?;
        let v = self.resize(v, from, want);
        let id = self.convert(v, vector(s, want), to);
        a.values.insert(id, shape_of(self.e.m, to));
        Some(id)
    }
}
