//! `spirv_asm`: instructions that the program itself writes.
//!
//! The checker has looked at the operands, so only what depends on types and on the rest of the module can still be wrong here.

use super::debug;
use super::emit::{Emitter, FuncInfo, Slot};
use super::fit::{self, Kit, Shape, declared, shape_of, spell};
use super::func::{Body, Place, Value, is_joint};
use super::handed::Handed;
use super::names::{capability, memory_access, op, storage_class};
use super::rules::{AGAINST_VULKAN, ELSEWHERE, MISFIT, Mode, OWN_MEMORY, OWN_MEMORY_HELP};
use super::shapes::Shapes;
use super::system::{BuiltInKey, Words};
use super::types::vector;
use core::cmp::Ordering;
use slag_base::*;
use slag_ir::spirv::grammar::kind;
use slag_ir::spirv::{self, Block, Home, Line, Location, Need, Opcode, Part, Target};
use slag_ir::*;

/// Whether an instruction compares neighbouring threads, which only some stages have.
fn crosses(o: Opcode) -> bool {
    let name = o.name();
    name.contains("ImplicitLod")
        || name.starts_with("DPd")
        || name.starts_with("Fwidth")
        || name == "ImageQueryLod"
}

/// Whether several threads compute the result of an instruction together.
fn joins(l: &Line) -> bool {
    matches!(l.op, Opcode::Op(n) if is_joint(n))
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
    /// The function that is one instruction, if the block is its call.
    call: Option<Text>,
    ids: Map<Text, u32>,
    /// The sets of extended instructions that the block imports.
    sets: Map<Text, spirv::Set>,
    /// The bits of the numeric types that the block itself declares, and whether they have a sign.
    numbers: Map<u32, (u32, bool)>,
    code: Name,
    /// The results that stand outside of functions, so that a constant may name them.
    fixed: Set<u32>,
    /// The class of the variable that the current instruction hands to other shaders.
    payload: Option<Handed>,
    /// The types of pointers into the memory of the device, and the results that have one.
    devices: Set<u32>,
    /// What is known of the types that the block names, and of its results.
    types: Map<u32, Shape>,
    values: Map<u32, Shape>,
    /// The results of instructions without an effect.
    idle: Set<u32>,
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

/// What asks for capabilities, extensions or a version, and where it stands.
pub struct Asked {
    pub loc: Loc,
    pub need: Need,
    pub what: Text,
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
            info.is_joint |= joins(l);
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
        for (k, p) in l.kinds(|_| None, |_| None).list {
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
                    self.extension(a.need.extension);
                }
                continue;
            };
            // Of some instructions the grammar names the extension only at their capability.
            let of = |&c: &u16| spirv::enum_need(kind::Capability, c as u32);
            let extension = match a.need.extension {
                "" => all.first().and_then(of).map_or("", |n| n.extension),
                e => e,
            };
            if let Err(l) = self.w.need_either(version, extension) {
                self.lacking(&a.what, l);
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

impl Body<'_, '_> {
    /// Writes the instructions of a block. What declares something goes to its section.
    pub fn asm(&mut self, i: &Inst, args: &[Val]) {
        let code = Name(i.data);
        let Some(block) = self.e.blocks.get(&code).cloned() else {
            return;
        };
        let mut a = Around {
            args,
            call: block.call.clone(),
            ids: Map::new(),
            sets: block.sets(),
            numbers: Map::new(),
            code,
            fixed: Set::new(),
            payload: None,
            devices: Set::new(),
            types: Map::new(),
            values: Map::new(),
            idle: Set::new(),
        };
        for (n, l) in block.lines.iter().enumerate() {
            let home = match self.describes_source(&a, l) {
                true => Home::Own,
                false => l.home(),
            };
            // Nothing in the code can follow a jump, but what is said about the module still holds.
            if self.block == 0 && home == Home::Code {
                continue;
            }
            let Some(id) = self.asm_line(&mut a, l, n, home) else {
                continue;
            };
            match &l.target {
                Some(Target::Result) => {
                    self.set_made(i, id, a.idle.contains(&id));
                    self.note_joint(i, args, id, block.lines.iter().any(joins));
                }
                Some(Target::Id(name)) => {
                    self.e.w.name_code(id, name);
                    if !matches!(home, Home::Code | Home::Annotation) {
                        a.fixed.insert(id);
                    }
                    a.ids.insert(name.clone(), id);
                }
                None => {}
            }
        }
    }
    /// Whether an instruction tells debuggers what the source has. Except for those about the code next to them, they stand before all functions.
    fn describes_source(&self, a: &Around, l: &Line) -> bool {
        let [_, Part::Id(set), number, ..] = &l.parts[..] else {
            return false;
        };
        let set = a.ids.get(set).and_then(|id| a.values.get(id));
        let number = match *number {
            Part::Number(n) => Some(n),
            Part::Immediate(n) => self.immediate(a, n).map(|n| n as u32),
            _ => None,
        };
        l.op.name() == "ExtInst"
            && set == Some(&Shape::Set(Kit::Source))
            && !number.is_some_and(debug::is_about_code)
    }
    /// Notes whether the value of the block depends on what several threads compute together.
    fn note_joint(&mut self, i: &Inst, args: &[Val], id: u32, joins: bool) {
        let Some(ty) = i.results.first().map(|v| self.b.values[v]) else {
            return;
        };
        if joins && self.e.m.ty(ty).scalar().is_some() {
            let ty = self.e.type_id(ty);
            self.join(ty, id);
            return;
        }
        for v in args.iter().filter_map(|a| a.as_value()) {
            if let &Value::Id(from) = &self.values[v] {
                self.follow_joint(&[from], id);
            }
        }
    }
    /// Sets the value of the whole block.
    fn set_made(&mut self, i: &Inst, id: u32, is_idle: bool) {
        let Some(v) = i.results.first() else { return };
        self.values[v] = match self.e.m.ty(self.b.values[v]) {
            _ if is_idle => Value::Idle(id),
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
                self.e.extension(s);
                return None;
            }
            (Home::Import, Some(Part::Str(s))) => {
                if s.starts_with("NonSemantic.") {
                    self.non_semantic();
                }
                let id = self.e.w.set(s);
                a.values.insert(id, Shape::Set(Kit::of(s)));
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
        let handed = Handed::of(l.op);
        let operands = l.kinds(
            |n| Some(self.immediate(a, n)? as u32),
            |id| a.sets.get(id).copied(),
        );
        if let Some(what) = operands.wrong {
            self.misfit(
                what,
                "the instruction gets it from a constant, which needs another value",
            );
        }
        self.check_count(l, operands.misses);
        let is_idle = operands.set.is_some_and(spirv::is_nonsemantic);
        let operands = operands.list;
        self.e.check_rules(l, &operands);
        let mut shapes = Shapes::new(l);
        let outline = spirv::outline(spirv::op_row(number as u32)?.pattern);
        for (at, (k, p)) in operands.into_iter().enumerate() {
            a.payload = handed.filter(|_| at > 0);
            self.check_literal(a, l, k, p);
            // An operand can be missing only when the code that gives it cannot be reached.
            let word = match self.idle(a, p) {
                // Names and decorations are no code, and may be about such a result.
                Some(id) if is_idle || matches!(home, Home::Name | Home::Annotation) => {
                    words.push(id);
                    id
                }
                Some(_) => {
                    self.refuse_idle();
                    return None;
                }
                None => self.asm_operand(a, &mut words, k, p)?,
            };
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
            if let Some(what) = a.payload {
                self.check_handed(a.args, l.op.name(), a.call.is_some(), what, p);
            }
            let shape = self.shape(a, p, word);
            shapes.add(k, word, shape);
            if at == outline.has_type as usize {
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
        if let Some((storage_class::Function | storage_class::Private, _)) = class
            && name.starts_with("Atomic")
        {
            self.misfit(text!("Op{name} {OWN_MEMORY}"), OWN_MEMORY_HELP);
        }
        if let Some((class, _)) = class
            && name == "Bitcast"
            && class != storage_class::PhysicalStorageBuffer
        {
            let what = "OpBitcast finds no bits in an address, because only pointers have numbers";
            self.misfit(
                what.into(),
                "take the address from a pointer, such as '&p->x' or '$p'",
            );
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
        let ty = outline.has_type.then(|| words[0]);
        let result = ty.and_then(|t| a.types.get(&t).copied());
        let result = result.unwrap_or(Shape::Unknown);
        let is_far = ty.is_some_and(|t| a.devices.contains(&t));
        // What has been said about an access to memory is not said again.
        if !matches!((name, class), ("Load" | "Store", Some(_)))
            && let Some(w) = shapes.check(self.e.m, result)
        {
            self.misfit(w.what, &w.help);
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
                if is_idle {
                    a.idle.insert(id);
                }
                return Some(id);
            }
            _ => {}
        }
        let id = outline.result.map(|_| self.e.w.id());
        if let Some(id) = id {
            words.insert(ty.is_some() as usize, id);
            a.values.insert(id, result);
            if is_idle {
                a.idle.insert(id);
            }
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
                if l.op.is_end() && self.is_step() {
                    self.e
                        .unsupported(text!("Op{name} in the code that repeats a loop"));
                }
                self.stmt(number, &words);
                if l.op.is_end() {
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
                // An empty struct has no memory, but the instruction has got the address of a variable for it.
                Shape::Void => return Shape::Pointer(None),
                _ => return Shape::Unknown,
            },
            Part::Texel(n) => return shape_of(m, self.four_of(a.args[n as usize])),
            Part::BuiltIn(_, n) => {
                return match of(self, n) {
                    Shape::Number(b, n) if b != fit::Base::Bool => Shape::Pointer(Some((b, n))),
                    _ => Shape::Pointer(None),
                };
            }
            Part::Location(_, n) => {
                return match of(self, n) {
                    p @ Shape::Pointer(_) => p,
                    _ => Shape::Pointer(None),
                };
            }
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
            self.e.extension("SPV_KHR_non_semantic_info");
        }
    }
    /// Reports an instruction with more or fewer operands than its numbers ask for. A decoration, for example, can have some of its own.
    fn check_count(&mut self, l: &Line, misses: Ordering) {
        let (word, help) = match misses {
            Ordering::Equal => return,
            Ordering::Less => ("few", "add the operands that belong to these numbers"),
            Ordering::Greater => ("many", "remove those that belong to none of these numbers"),
        };
        let name = l.op.name();
        self.misfit(
            text!("Op{name} has too {word} operands for its numbers"),
            help,
        );
    }
    /// Reports a value of the program where the instruction itself holds a number. The id of the value would be taken for it.
    fn check_literal(&mut self, a: &Around, l: &Line, k: u8, p: &Part) {
        let is_id = !matches!(p, Part::Number(_) | Part::Immediate(_) | Part::Str(_));
        if !is_id || !spirv::is_literal(k) {
            return;
        }
        let what = text!(
            "Op{} holds {} as a number, and here it gets a value of the program",
            l.op.name(),
            spirv::kind_name(k)
        );
        let help = match a.call {
            Some(_) => "write '[[vk::ext_literal]]' in front of the parameter, and pass a constant",
            None => "write the number, or '!' and a constant",
        };
        self.misfit(what, help);
    }
    /// The bits of a number that stands inside of the instruction, if the program knows it.
    fn immediate(&self, a: &Around, n: u32) -> Option<u64> {
        match *self.const_of(a.args[n as usize])? {
            Const::Scalar(s, bits) => {
                // The bits above those of the type say nothing.
                let shift = 64 - s.bits().clamp(1, 64);
                Some(bits << shift >> shift)
            }
            Const::Zero(_) => Some(0),
            _ => None,
        }
    }
    /// Appends the words of an operand, and gives the first of them. `None` when it has no value.
    fn asm_operand(&mut self, a: &Around, words: &mut List<u32>, k: u8, p: &Part) -> Option<u32> {
        let word = match *p {
            Part::Id(ref name) => *a.ids.get(name)?,
            Part::Value(n) => self.asm_value(a.args[n as usize]),
            Part::Address(n) => match a.payload {
                Some(what) => self.asm_payload(a.args[n as usize], what, a.call.is_some()),
                None => self.asm_address(a.args[n as usize]),
            },
            Part::Type(n) => self.asm_type(self.type_of(a.args[n as usize])),
            Part::SampledType(n) => {
                let t = self.four_of(a.args[n as usize]);
                self.e.ty(t)
            }
            Part::ImageType(n) | Part::SampledImageType(n) => {
                let v = a.args[n as usize];
                let Type::Texture(t) = self.type_of(v) else {
                    self.e
                        .unsupported("'__imageType' of something that is no texture");
                    return Some(0);
                };
                let image = self.image_type_of(v, &t);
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
            Part::Immediate(n) => match self.immediate(a, n) {
                Some(bits) => bits,
                None => {
                    let known = "a number that is known when the program is compiled";
                    match &a.call {
                        Some(name) => self.misfit(
                            text!("'{name}' needs {known}"),
                            "pass a literal or a 'static const' variable",
                        ),
                        None => {
                            self.misfit(text!("'!' needs {known}"), "write a constant behind it")
                        }
                    }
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
        self.refuse_cells(t);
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
        let t = self.type_of(v);
        self.refuse_cells(t);
        match t {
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
    /// The block would have to know of the structs around the elements.
    fn refuse_cells(&mut self, t: Type) {
        if self.e.holds_cells(t) {
            let what = "an array of pointers in 'spirv_asm'";
            let help = "give the pointers to the block one by one";
            self.e.report(Diag::unsupported(self.e.span(), what, help));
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
    pub fn asm_address(&mut self, v: Val) -> u32 {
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
            Part::Address(n) | Part::Value(n) | Part::Location(_, n) => n,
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
    /// The id of an operand that is the result of an instruction without an effect.
    fn idle(&self, a: &Around, p: &Part) -> Option<u32> {
        match *p {
            Part::Id(ref name) => a.ids.get(name).copied().filter(|id| a.idle.contains(id)),
            Part::Value(n) => match self.values[a.args[n as usize].as_value()?] {
                Value::Idle(id) => Some(id),
                _ => None,
            },
            _ => None,
        }
    }
    /// Reports code that needs such a result. A driver may leave out the instruction that gives it.
    pub fn refuse_idle(&mut self) {
        let what = "this needs the result of an instruction whose set has no effect on the program";
        let help = "take the value from an instruction of SPIR-V itself, or from a set with an effect, such as 'glsl450'";
        self.misfit(what.into(), help);
    }
    pub fn misfit(&mut self, what: Text, help: &str) {
        let d = Diag::new(Severity::Error, MISFIT, self.e.block_span(), what);
        self.e.report_here(d.help(help));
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
        // The author cannot know that a built-in variable changes here, and only the model of memory decides who has to say it.
        if is_load && self.e.volatile.contains(&pointer) {
            match words.get_mut(2) {
                Some(mask) => *mask |= memory_access::Volatile,
                None => words.push(memory_access::Volatile),
            }
        }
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
            let help = "copy the value to a variable of the function, and give the block that";
            self.e.refuse(what, help);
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
        let m = self.e.m;
        // The program has named the variable, or slag has made it for a call.
        let named = match at.as_const().map(|c| m.consts.get(c)) {
            Some(Const::Global(g)) => Some(*g),
            _ => None,
        };
        let wanted = self.const_int(at).map(|n| n as u32);
        let is_it = |(id, g): (GlobalId, &Global)| {
            let is_there = what.spaces().contains(&g.space);
            (is_there && crate::hits::location(m, id) == wanted).then_some(id)
        };
        let Some(g) = named.or_else(|| m.globals.iter().find_map(is_it)) else {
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
