//! Types whose bytes the host sees.
//!
//! The IR gives every field an offset and every array a stride. The languages compute their own from the types.
//! This module finds declarations for which both agree. It adds padding, attributes and packed types where they are needed.
//! A layout that a language cannot express is reported, because the shader would read the wrong bytes.

use super::blocks::{Member, Shape};
use super::{Emitter, Kind, Renamed};
use crate::Length;
use slag_base::{List, Set, Text, list, text};
use slag_ir::*;

/// The rules by which a language places what it declares.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Abi {
    /// Not visible to the host, so the placement does not matter.
    #[default]
    Value,
    /// WGSL memory that threads share. Its structs may contain atomic types, which values cannot.
    Shared,
    Metal,
    Wgsl,
    Std140,
    Std430,
    Scalar,
    HlslConstant,
    HlslStructured,
}

/// How a place stores its value, when that differs from the type of the value.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Stored {
    pub abi: Abi,
    /// A Metal vector without padding, or an array of them.
    pub packed: bool,
    /// A Metal pointer that is stored as the number of its address, or an array of them.
    pub address: bool,
    /// A WGSL scalar that is reached only through atomic functions, or an array of them.
    pub atomic: bool,
    /// The target of a pointer that is written like the pointer itself.
    /// In GLSL these are the structs whose fields are those of the block, and in Metal arrays without a length.
    pub is_bare: bool,
    /// A variable that the language defines, with a scalar type of its own.
    pub native: Option<Scalar>,
    /// What has to follow the next index: GLSL has the built-in values of vertices as members of an array of blocks.
    pub each: Option<&'static str>,
    /// The type to which the address of this Metal place has to be converted.
    pub cast: Option<TypeId>,
}

impl Stored {
    pub fn new(abi: Abi) -> Stored {
        Stored {
            abi,
            ..Stored::default()
        }
    }
}

/// How a struct has been declared.
pub struct StructForm {
    pub name: Text,
    /// For each field, whether it is packed.
    pub packed: List<bool>,
    /// Where there are fields that the IR does not know: the index of the field that follows, and what they are filled with.
    pub gaps: List<(usize, List<Gap>)>,
    size: u32,
    align: u32,
    /// Whether an attribute gives it more alignment than its fields have by themselves.
    raised: bool,
    /// While the fields are being written, how deep the emitter is in types when it writes one of them.
    pub open: Option<u32>,
}

/// How the elements of an array are declared.
#[derive(Clone)]
pub struct Element {
    pub name: Text,
    /// What leads from an element to the value in it.
    pub member: Text,
    size: u32,
    align: u32,
}

/// Sizes that are too large to count stay the largest number, which then does not fit where the IR has it.
pub fn round_up(n: u32, align: u32) -> u32 {
    n.div_ceil(align.max(1)).saturating_mul(align.max(1))
}

impl Abi {
    fn vector(self, bytes: u32, n: u32, packed: bool) -> (u32, u32) {
        let whole = if n == 3 { 4 } else { n } * bytes;
        match self {
            Abi::Metal if packed => (bytes * n, bytes),
            Abi::Metal => (whole, whole),
            Abi::Scalar | Abi::HlslStructured | Abi::HlslConstant => (bytes * n, bytes),
            _ => (bytes * n, whole),
        }
    }
    /// Where the next field goes.
    fn place(self, end: u32, size: u32, align: u32) -> u32 {
        let at = round_up(end, align);
        if self == Abi::HlslConstant && size > 0 && at / 16 != at.saturating_add(size - 1) / 16 {
            round_up(at, 16)
        } else {
            at
        }
    }
    /// The size of a struct whose last field ends at `end`.
    ///
    /// In these two layouts the next field may follow directly.
    fn whole(self, end: u32, align: u32) -> u32 {
        match self {
            Abi::HlslConstant | Abi::Scalar => end,
            _ => round_up(end, align),
        }
    }
    /// The distance between array elements.
    fn stride(self, size: u32, align: u32) -> u32 {
        match self {
            Abi::Std140 | Abi::HlslConstant => round_up(round_up(size, align), 16),
            _ => round_up(size, align),
        }
    }
}

/// A field that only fills a gap between others.
#[derive(Clone, Copy)]
pub enum Gap {
    Number(Scalar),
    /// An array of this many numbers or, where the elements of arrays are never closer than that, of vectors of four.
    Array(u32, bool),
}

/// More numbers than this are an array, which is easier to read.
const FEW: u32 = 4;

/// GLSL writes every element of an array that it makes, so a gap in a value cannot be too large there.
const MAX_FILLING: u32 = 256;

impl Emitter<'_> {
    pub fn abi(&self, rules: Rules, constant: bool) -> Abi {
        match (self.lang, rules) {
            (Lang::Metal, _) => Abi::Metal,
            (Lang::Wgsl, _) => Abi::Wgsl,
            (Lang::Hlsl, _) if constant => Abi::HlslConstant,
            (Lang::Hlsl, _) => Abi::HlslStructured,
            (_, Rules::Std140) => Abi::Std140,
            (_, Rules::Std430) => Abi::Std430,
            (_, Rules::Target) if constant => Abi::Std140,
            (_, Rules::Target) => Abi::Std430,
            _ => Abi::Scalar,
        }
    }
    /// Finds the structs whose size matters.
    pub fn find_repeated(&mut self) {
        let m = self.m;
        let mut add = |t: TypeId| {
            if let Type::Struct(s) = m.ty(t) {
                self.repeated.insert(s);
            }
        };
        for (_, t) in m.types.iter() {
            match t {
                Type::Array { elem, .. }
                | Type::LateArray { elem, .. }
                | Type::RuntimeArray { elem, .. }
                | Type::StructuredBuffer { elem, .. } => add(elem),
                Type::Ptr {
                    to,
                    space: Space::Device,
                } => add(to),
                _ => {}
            }
        }
        for (_, s) in m.structs.iter() {
            for f in s.fields.iter() {
                add(f.ty);
            }
        }
    }
    /// The size and alignment that the language gives to a declaration.
    fn measure(&mut self, t: TypeId, how: Stored) -> (u32, u32) {
        match self.m.ty(t) {
            Type::Scalar(s) => (s.bits().max(8) / 8, s.bits().max(8) / 8),
            Type::Vector(s, n) => how.abi.vector(s.bits().max(8) / 8, n as u32, how.packed),
            // Only the immediate data of WGSL has matrices, because it has no arrays of their lines.
            Type::Matrix {
                scalar, rows, cols, ..
            } => {
                let (size, align) = how.abi.vector(scalar.bits() / 8, cols as u32, false);
                (how.abi.stride(size, align) * rows as u32, align)
            }
            Type::Array { elem, len, stride } => {
                let e = self.element(elem, stride, how);
                let stride = how.abi.stride(e.size, e.align);
                let before = stride.saturating_mul(len.saturating_sub(1));
                match how.abi {
                    Abi::HlslConstant => (before.saturating_add(e.size), 16),
                    Abi::Scalar => (before.saturating_add(e.size), e.align),
                    Abi::Std140 => (stride.saturating_mul(len), round_up(e.align, 16)),
                    _ => (stride.saturating_mul(len), e.align),
                }
            }
            Type::LateArray { elem, stride, .. } | Type::RuntimeArray { elem, stride } => {
                let e = self.element(elem, stride, how);
                (0, e.align)
            }
            Type::Struct(s) => {
                self.struct_name(s, how.abi);
                let f = &self.forms[&(s, how.abi)];
                match how.abi {
                    Abi::HlslConstant => (f.size, 16),
                    _ => (f.size, f.align),
                }
            }
            Type::Ptr { .. } => (8, 8),
            _ => (4, 4),
        }
    }
    /// Whether vectors in a Metal type have to be packed to fit where they are.
    ///
    /// `at` is the offset, `align` the alignment of what contains it, and `room` the space up to the next thing.
    pub fn wants_packing(&self, t: TypeId, at: u32, align: u32, room: u32) -> bool {
        match self.m.ty(t) {
            Type::Vector(s, n) => {
                let (size, own) = Abi::Metal.vector(s.bits().max(8) / 8, n as u32, false);
                !at.is_multiple_of(own) || own > align || room < size
            }
            Type::Array { elem, stride, .. } | Type::RuntimeArray { elem, stride }
                if stride != 0 =>
            {
                // Alignments are powers of two, so the lowest bit of either number decides.
                self.wants_packing(elem, at | stride, align, stride)
            }
            _ => false,
        }
    }
    /// How the elements of an array with this stride are declared.
    pub fn element(&mut self, elem: TypeId, stride: u32, how: Stored) -> Element {
        let key = (elem, stride, how);
        if let Some(e) = self.elements.get(&key) {
            return e.clone();
        }
        let e = if self.enter("types inside types") {
            let e = self.new_element(elem, stride, how);
            self.leave();
            e
        } else {
            Element {
                name: "int".into(),
                member: Text::new(),
                size: 0,
                align: 1,
            }
        };
        self.elements.insert(key, e.clone());
        e
    }
    fn new_element(&mut self, elem: TypeId, stride: u32, how: Stored) -> Element {
        let name = self.type_as(elem, how);
        let (size, align) = if how.abi == Abi::Value || stride == 0 {
            (0, 1)
        } else {
            self.measure(elem, how)
        };
        let mut e = Element {
            name,
            member: Text::new(),
            size,
            align,
        };
        if how.abi == Abi::Value || stride == 0 || how.abi.stride(size, align) == stride {
            return e;
        }
        let small = match self.m.ty(elem) {
            Type::Scalar(s) if s.bits() == 32 => Some((s, ".x")),
            Type::Vector(s, 2) if s.bits() == 32 => Some((s, ".xy")),
            _ => None,
        };
        if let Some((s, member)) = small
            && stride == 16
            && matches!(how.abi, Abi::Metal | Abi::Wgsl)
            && !how.atomic
        {
            e.name = super::types::vector_name(self.lang, s, 4);
            e.member = member.into();
            (e.size, e.align) = (16, 16);
            return e;
        }
        if size > stride || !stride.is_multiple_of(align) {
            self.unsupported(format_args!(
                "elements of {size} bytes with a distance of {stride} bytes in {}",
                self.lang.title()
            ));
            return e;
        }
        let name = self.namer.fresh("Spaced");
        let mut body = Text::new();
        if self.lang == Lang::Wgsl {
            body.push_str(&text!("    @size({stride}) value : {},\n", e.name));
        } else {
            body.push_str(&text!("    {};\n", self.declare_text(&e.name, "value")));
            self.pad(&mut body, size, stride, how.abi);
        }
        self.decls
            .push_str(&text!("struct {name}\n{{\n{body}}};\n\n"));
        e.name = name;
        e.member = ".value".into();
        e.size = stride;
        e
    }
    /// Adds fields that fill the bytes from `from` to `to`, and returns what they are.
    pub fn pad(&mut self, body: &mut Text, from: u32, to: u32, abi: Abi) -> List<Gap> {
        let bytes = to - from;
        if self.lang == Lang::Metal {
            let words = from.is_multiple_of(4) && bytes.is_multiple_of(4);
            let (ty, n) = if words {
                ("uint", bytes / 4)
            } else {
                ("uchar", bytes)
            };
            let name = self.namer.fresh("pad");
            body.push_str(&text!("    array<{ty}, int({n})> {name};\n"));
            return list![Gap::Array(n, false)];
        }
        let mut gaps = List::new();
        // Only fields with less than a word leave gaps that do not begin or end with one.
        let from = self.pad_with_numbers(body, from, round_up(from, 4).min(to), &mut gaps);
        let words = (to - from) / 4;
        let end = from + words * 4;
        // An array of vectors begins at a multiple of its elements, and one of numbers would give the struct no other alignment.
        let in_rows = matches!(abi, Abi::HlslConstant | Abi::Std140);
        let (single, many) = match in_rows {
            _ if words <= FEW => (words, 0),
            false => (0, words),
            true => {
                let first = (round_up(from, 16) - from) / 4;
                (first, (words - first) / 4)
            }
        };
        let from = self.pad_with_numbers(body, from, from + single * 4, &mut gaps);
        if many > 0 {
            let name = self.namer.fresh("pad");
            let ty = match (in_rows, self.lang) {
                (false, _) => "uint",
                (_, Lang::Hlsl) => "uint4",
                _ => "uvec4",
            };
            body.push_str(&text!("    {ty} {name}[{many}];\n"));
            gaps.push(Gap::Array(many, in_rows));
        }
        let from = from + many * if in_rows { 16 } else { 4 };
        let from = self.pad_with_numbers(body, from, end, &mut gaps);
        self.pad_with_numbers(body, from, to, &mut gaps);
        gaps
    }
    /// Adds one field for each number that fills the bytes from `from` to `to`, and returns `to`.
    fn pad_with_numbers(
        &mut self,
        body: &mut Text,
        from: u32,
        to: u32,
        gaps: &mut List<Gap>,
    ) -> u32 {
        let mut at = from;
        while at < to {
            let fits = |s: &Scalar| {
                let bytes = s.bits() / 8;
                at.is_multiple_of(bytes) && to - at >= bytes
            };
            let s = [Scalar::U32, Scalar::U16].into_iter().find(fits);
            let s = s.unwrap_or(Scalar::U8);
            let ty = self.shape_name(Type::Scalar(s));
            let name = self.namer.fresh("pad");
            body.push_str(&text!("    {ty} {name};\n"));
            gaps.push(Gap::Number(s));
            at += s.bits() / 8;
        }
        to
    }
    /// The names of the fields of a struct, which are the same in all its declarations.
    pub fn field_name(&mut self, s: StructId, field: u32) -> Text {
        if !self.fields.contains_key(&s)
            && let Some(names) = self.kept_names(s)
        {
            self.fields.insert(s, names);
        }
        if !self.fields.contains_key(&s) {
            let def = &self.m.structs[s];
            // The target decides what the members of its own types are called.
            let is_outside = def.outside.as_ref().is_some_and(|o| o.name.is_some());
            let names = def
                .fields
                .iter()
                .map(|f| match f.native {
                    Some(name) => self.names.get(name).into(),
                    None if is_outside => self.names.get(f.name).into(),
                    None => self.namer.fresh(match self.names.get(f.name) {
                        "" => "inner",
                        name => name,
                    }),
                })
                .collect();
            self.fields.insert(s, names);
        }
        self.fields[&s][field as usize].clone()
    }
    /// The name of a struct, which is declared when it is first asked for.
    pub fn struct_name(&mut self, s: StructId, abi: Abi) -> Text {
        let abi = self.struct_abi(s, abi);
        if let Some(f) = self.forms.get(&(s, abi)) {
            let name = f.name.clone();
            // A pointer leads back to a struct that comes later in the text.
            // Its own fields know it already, but whatever is declared before it does not.
            if f.open.is_some_and(|depth| self.depth > depth) {
                let line = text!("struct {name};\n\n");
                if !self.decls.contains(&*line) {
                    self.decls.push_str(&line);
                }
            }
            return name;
        }
        let m = self.m;
        let def = &m.structs[s];
        let outside = def.outside.as_ref();
        for &(header, text) in outside.iter().flat_map(|o| o.headers.iter()) {
            self.need_header(header, text);
        }
        if let Some(name) = outside.and_then(|o| o.name) {
            let name: Text = self.names.get(name).into();
            self.namer.reserve(&name);
            let (size, align) = def.memory.map_or((0, 1), |m| (m.size, m.align));
            let form = StructForm {
                name: name.clone(),
                packed: list_of(def.fields.len()),
                gaps: List::new(),
                size,
                align,
                raised: false,
                open: None,
            };
            self.forms.insert((s, abi), form);
            return name;
        }
        let hint = text!("{}{}", self.names.get(def.name), self.suffix(s));
        // Its other forms do not go in and out of functions.
        let own = self.exported.structs.get(&s);
        let own = own
            .filter(|_| abi == self.struct_abi(s, Abi::Value))
            .cloned();
        let mut name = match &own {
            Some(name) => name.clone(),
            None => self.namer.fresh(&hint),
        };
        if let Some(own) = &own {
            self.follow_form(s, own);
        }
        // Registered first, so that a struct that contains itself ends here and not in an endless recursion.
        let form = StructForm {
            name: name.clone(),
            packed: list_of(def.fields.len()),
            gaps: List::new(),
            size: 0,
            align: 1,
            raised: false,
            open: Some(self.depth + 1),
        };
        self.forms.insert((s, abi), form);
        if !self.enter("structs inside structs") {
            return name;
        }
        let mut body = self.fields_of(s, abi);
        // A form of the struct that this one leads to can have taken the name in the meantime.
        let first = own.as_ref().and_then(|n| self.declared.get(n)).cloned();
        match (own, first) {
            (Some(own), None) => {
                self.declared.insert(own, (s, body.clone()));
            }
            (Some(_), Some((_, text))) if text == body => {
                self.leave();
                if let Some(form) = self.forms.get_mut(&(s, abi)) {
                    form.open = None;
                }
                return name;
            }
            (Some(own), Some(_)) => {
                name = self.namer.fresh(&hint);
                let renamed = Renamed {
                    kind: Kind::Struct,
                    at: def.span,
                    own: super::own::bare(&own).into(),
                    new: name.clone(),
                };
                self.renamed.push(renamed.warning(self.lang));
                if let Some(form) = self.forms.get_mut(&(s, abi)) {
                    form.name = name.clone();
                }
                // It names itself where a pointer in it leads back to it.
                body = self.fields_of(s, abi);
            }
            _ => {}
        }
        self.leave();
        if let Some(form) = self.forms.get_mut(&(s, abi)) {
            form.open = None;
        }
        let payload = match self.lang == Lang::Hlsl && def.names_users() {
            true => "[raypayload] ",
            false => "",
        };
        self.decls
            .push_str(&text!("struct {payload}{name}\n{{\n{body}}};\n\n"));
        name
    }
    /// Gives a struct in memory the names of fields that another form of it has, whose name it wants to have as well.
    ///
    /// With them both look the same where nothing else differs, and then they are one type.
    fn follow_form(&mut self, s: StructId, own: &Text) {
        let m = self.m;
        if m.structs[s].memory.is_some() && !self.declared.contains_key(own) {
            // Others can make a value only when its struct has the name, so this one comes first.
            let is_value = |o: StructId| m.structs[o].memory.is_none();
            let forms = self
                .exported
                .structs
                .iter()
                .filter(|(_, name)| *name == own);
            let value = forms.map(|(&o, _)| o).find(|&o| is_value(o));
            if let Some(value) = value {
                self.struct_name(value, Abi::Value);
            }
        }
        if let Some((first, _)) = self.declared.get(own)
            && let Some(names) = self.fields.get(first)
            && names.len() == m.structs[s].fields.len()
            && !self.fields.contains_key(&s)
        {
            self.fields.insert(s, names.clone());
        }
    }
    /// What tells the name of a struct in memory from that of its values.
    pub fn suffix(&self, s: StructId) -> &'static str {
        match self.lang {
            Lang::Wgsl => self.m.structs[s].suffix(),
            // The rules of all its buffers are those of its compiler, whatever they are called here.
            Lang::Metal if self.differs_in_memory(s) => "_natural",
            _ => "",
        }
    }
    /// The same for the parameters of exported functions, where code outside of the output uses the name.
    ///
    /// Whether the struct is also used as a value does not change this name, and neither do the names around it.
    pub fn exported_suffix(&self, s: StructId) -> &'static str {
        let own = self.suffix(s);
        match self.m.structs[s].memory {
            Some(memory) if own.is_empty() && memory.differs => match memory.rules {
                Rules::D3dConstant | Rules::Metal => "_constant",
                Rules::Target | Rules::D3dStructured => "_natural",
                _ => self.m.structs[s].suffix(),
            },
            Some(memory) if self.lang == Lang::Metal && memory.rules == Rules::Metal => {
                match own.is_empty() {
                    true => "",
                    false => "_constant",
                }
            }
            _ => own,
        }
    }
    fn fields_of(&mut self, s: StructId, abi: Abi) -> Text {
        match (abi, self.m.structs[s].memory) {
            (Abi::Value | Abi::Shared, _) | (_, None) => self.value_fields(s, abi),
            (_, Some(memory)) => self.memory_fields(s, abi, memory, false),
        }
    }
    /// The declaration that is used for a struct under some rules.
    fn struct_abi(&self, s: StructId, abi: Abi) -> Abi {
        match (abi, self.m.structs[s].memory) {
            // A copy of a struct from memory has the type that the struct has there.
            (Abi::Value | Abi::Shared, Some(memory)) => {
                self.abi(memory.rules, memory.rules == Rules::D3dConstant)
            }
            (Abi::Shared, None) if !self.atomic_structs.contains(&s) => Abi::Value,
            _ => abi,
        }
    }
    /// Finds the structs that are declared differently for values and for memory, because of atomic fields somewhere inside.
    pub fn find_atomic_structs(&mut self) {
        let m = self.m;
        // A struct can stand before those that it contains, so this goes on until nothing is added.
        let mut found = true;
        while found {
            found = false;
            for (s, def) in m.structs.iter() {
                let inside = def.fields.iter().enumerate().any(|(i, f)| {
                    let mut t = f.ty;
                    while let Some((elem, _)) = Length::of(m.ty(t)) {
                        t = elem;
                    }
                    self.atomic_fields.contains(&(s, i as u32))
                        || matches!(m.ty(t), Type::Struct(t) if self.atomic_structs.contains(&t))
                });
                if inside && !self.atomic_structs.contains(&s) {
                    self.atomic_structs.insert(s);
                    found = true;
                }
            }
        }
    }
    fn value_fields(&mut self, s: StructId, abi: Abi) -> Text {
        let m = self.m;
        let mut body = Text::new();
        for (i, f) in m.structs[s].fields.iter().enumerate() {
            let how = Stored {
                atomic: abi == Abi::Shared && self.atomic_fields.contains(&(s, i as u32)),
                ..Stored::new(abi)
            };
            let name = self.field_name(s, i as u32);
            let d = self.declare(f.ty, &name, how);
            let (before, mut after) = match f.io {
                // Inside of a program nothing looks for a meaning or an order.
                _ if self.lang == Lang::Hlsl && !self.seen.contains(&s) => Default::default(),
                Some(io) => self.field_io(s, i as u32, &io),
                None if self.lang == Lang::Hlsl => (self.order_of(f.ty).into(), Text::new()),
                None => Default::default(),
            };
            // HLSL refuses this for a payload inside of a payload, whose fields speak for themselves.
            if self.lang == Lang::Hlsl && !m.names_users(f.ty) {
                after.push_str(&f.access.map(super::rays::access_hlsl).unwrap_or_default());
            }
            let end = if self.lang == Lang::Wgsl { ',' } else { ';' };
            body.push_str(&text!("    {before}{d}{after}{end}\n"));
        }
        body
    }
    /// Whether Metal declares the struct in memory with other types than for a value, so that both need names of their own.
    fn differs_in_memory(&self, s: StructId) -> bool {
        let m = self.m;
        let mut open = List::from([s]);
        let mut seen = Set::new();
        while let Some(s) = open.pop() {
            let def = &m.structs[s];
            let Some(memory) = def.memory else {
                continue;
            };
            if !seen.insert(s) {
                continue;
            }
            for (i, f) in def.fields.iter().enumerate() {
                let at = f.offset.unwrap_or(0);
                let next = def.fields.get(i + 1).and_then(|f| f.offset);
                let room = next.unwrap_or(memory.size).saturating_sub(at);
                let mut t = f.ty;
                while let Some((elem, _)) = Length::of(m.ty(t)) {
                    t = elem;
                }
                match m.ty(t) {
                    Type::Struct(inner) => open.push(inner),
                    Type::Matrix { .. } | Type::Scalar(Scalar::Bool) => return true,
                    _ if self.wants_packing(f.ty, at, memory.align, room) => return true,
                    _ => {}
                }
            }
        }
        false
    }
    fn is_raised(&self, t: TypeId, abi: Abi) -> bool {
        let mut t = t;
        while let Some((elem, _)) = Length::of(self.m.ty(t)) {
            t = elem;
        }
        match self.m.ty(t) {
            Type::Struct(s) => self.forms.get(&(s, abi)).is_some_and(|f| f.raised),
            _ => false,
        }
    }
    /// The members of a block, with what they say about their memory.
    pub fn telling_fields(&mut self, s: StructId, abi: Abi) -> Text {
        match self.m.structs[s].memory {
            Some(memory) => self.memory_fields(s, abi, memory, true),
            None => self.value_fields(s, abi),
        }
    }
    fn memory_fields(&mut self, s: StructId, abi: Abi, memory: Memory, is_block: bool) -> Text {
        let m = self.m;
        let fields = &m.structs[s].fields;
        let mut body = Text::new();
        let mut end = 0;
        // In this layout a struct takes whole vectors of four, whatever is in it.
        let mut align = if abi == Abi::Std140 { 16 } else { 1 };
        let mut packed = List::new();
        let mut gaps = List::new();
        // In WGSL the distance to the next field is part of a field, so a line is written when the next one is known.
        let mut line = Text::new();
        let mut start = 0;
        let mut raised = false;
        let members = self
            .members
            .get(&Shape::Numbers(s))
            .cloned()
            .unwrap_or_default();
        let mut rest: &[Member] = &members;
        if !members.is_empty() {
            align = 8;
        }
        // In WGSL the first member of a struct lies at its beginning, so one that says nothing takes the room before a later one.
        let first = fields.first().and_then(|f| f.offset).unwrap_or(0);
        if self.lang == Lang::Wgsl && first > 0 {
            line = text!("{} : u32", self.namer.fresh("pad"));
            if memory.align > 4 {
                raised = true;
                line = text!("@align({}) {line}", memory.align);
            }
            gaps.push((0, list![Gap::Number(Scalar::U32)]));
            align = memory.align.max(4);
            end = 4;
        }
        for (i, f) in fields.iter().enumerate() {
            self.span = f.loc.or(m.structs[s].span);
            let at = f.offset.unwrap_or(end);
            let (before, after) = rest.split_at(rest.partition_point(|x| x.at < at));
            self.write_members(before, 0, &mut end, &mut body);
            rest = after;
            let next = fields
                .get(i + 1)
                .and_then(|f| f.offset)
                .unwrap_or(memory.size)
                .min(rest.first().map_or(u32::MAX, |x| x.at));
            let how = Stored {
                packed: abi == Abi::Metal
                    && self.wants_packing(f.ty, at, memory.align, next.saturating_sub(at)),
                atomic: self.atomic_fields.contains(&(s, i as u32)),
                ..Stored::new(abi)
            };
            packed.push(how.packed);
            let (size, own) = self.measure(f.ty, how);
            let name = self.field_name(s, i as u32);
            let d = self.declare(f.ty, &name, how);
            if self.lang == Lang::Wgsl {
                let is_first = line.is_empty();
                if !is_first {
                    let size = if round_up(end, own) != at {
                        text!("@size({}) ", at.saturating_sub(start))
                    } else {
                        Text::new()
                    };
                    if at < end || !at.is_multiple_of(own) {
                        self.bad_offset(at, fields, i);
                    }
                    body.push_str(&text!("    {size}{line},\n"));
                }
                // The first field also gives the struct its alignment.
                // By the specification, a struct with such a field has that alignment wherever it is.
                // Some compilers forget this, so fields of its type repeat it.
                let wanted = if is_first { own.max(memory.align) } else { own };
                line = if wanted > own || self.is_raised(f.ty, abi) {
                    raised = true;
                    text!("@align({wanted}) {d}")
                } else {
                    d
                };
                align = align.max(wanted);
                (start, end) = (at, at.saturating_add(size));
                continue;
            }
            let mut natural = abi.place(end, size, own);
            if natural < at {
                gaps.push((i, self.pad(&mut body, end, at, abi)));
                natural = abi.place(at, size, own);
            }
            if natural != at {
                self.bad_offset(at, fields, i);
            }
            let words = match is_block {
                true => super::globals::memory_words_glsl(f.coherent, f.memory_words),
                false => Text::new(),
            };
            body.push_str(&text!("    {words}{d};\n"));
            end = at.saturating_add(size);
            align = align.max(own);
        }
        self.write_members(rest, 0, &mut end, &mut body);
        let whole = abi.whole(end, align);
        // The space at the end matters only if something follows.
        let repeated = self.repeated.contains(&s);
        if self.lang == Lang::Wgsl {
            let size = if whole < memory.size && repeated {
                end = memory.size;
                text!("@size({}) ", memory.size - start)
            } else {
                Text::new()
            };
            body.push_str(&text!("    {size}{line},\n"));
        } else if whole < memory.size && abi != Abi::HlslConstant && repeated {
            let filled = self.pad(&mut body, end, memory.size, abi);
            gaps.push((fields.len(), filled));
            end = memory.size;
        }
        let form = self.forms.get_mut(&(s, abi));
        if let Some(form) = form {
            form.packed = packed;
            form.gaps = gaps;
            form.align = align;
            form.raised = raised;
            form.size = abi.whole(end, align);
        }
        body
    }
    /// Reports that no declaration puts field `i` where the layout has it.
    ///
    /// The one before it takes more bytes in the language than in the layout, so it has to come last.
    fn bad_offset(&mut self, at: u32, fields: &[Field], i: usize) {
        let name = |f: &Field| self.names.get(f.name);
        let own = name(&fields[i]);
        let help = match i.checked_sub(1).map(|k| name(&fields[k])) {
            Some(before) => {
                text!("declare '{own}' before '{before}', or choose another layout for the buffer")
            }
            None => "choose another layout for the buffer".into(),
        };
        self.absent(text!("way to put '{own}' at offset {at}"), &help);
    }
    /// Whether the memory behind a buffer or a pointer holds pointers.
    ///
    /// Metal refuses a pointer straight to a pointer there. It accepts one to a struct with pointers.
    pub fn leads_to_pointers(&self, t: TypeId) -> bool {
        let mut t = t;
        while let Some((elem, _)) = Length::of(self.m.ty(t)) {
            t = elem;
        }
        self.lang == Lang::Metal && matches!(self.m.ty(t), Type::Ptr { .. })
    }
    /// How the elements of a structured buffer are stored.
    pub fn buffer_element(&mut self, elem: TypeId, rules: Rules, constant: bool) -> Stored {
        let mut how = Stored::new(self.abi(rules, constant));
        how.address = self.leads_to_pointers(elem);
        // In these layouts a vector is only as aligned as its components, and the host may bind memory that is aligned no better.
        let tight = matches!(rules, Rules::Scalar | Rules::D3dStructured | Rules::C) && !constant;
        match self.m.ty(elem) {
            Type::Array { .. } if self.lang == Lang::Metal => {
                how.packed = self.wants_packing(elem, 0, if tight { 1 } else { 16 }, u32::MAX);
            }
            Type::Vector(s, n) => {
                how.packed = self.lang == Lang::Metal && n > 1 && tight;
                let size = s.bits().max(8) / 8 * 3;
                if n == 3 && self.lang == Lang::Wgsl && tight {
                    self.unsupported(format_args!(
                        "elements of three components with a distance of {size} bytes in WGSL"
                    ));
                }
            }
            Type::Struct(s) => {
                self.struct_name(s, how.abi);
                let abi = self.struct_abi(s, how.abi);
                let (size, memory) = (self.forms[&(s, abi)].size, self.m.structs[s].memory);
                if let Some(memory) = memory
                    && !constant
                    && size != memory.size
                    && self.misplaced.insert(elem)
                {
                    self.unsupported(format_args!(
                        "elements with a distance of {} bytes in {}, where they take {size},",
                        memory.size,
                        self.lang.title()
                    ));
                }
            }
            _ => {}
        }
        how
    }
    /// How a field is stored in a struct that is stored in some way.
    pub fn field_stored(&mut self, s: StructId, field: u32, how: Stored) -> Stored {
        self.struct_name(s, how.abi);
        let abi = self.struct_abi(s, how.abi);
        let packed = self.forms[&(s, abi)]
            .packed
            .get(field as usize)
            .is_some_and(|p| *p);
        Stored {
            packed,
            atomic: how.abi != Abi::Value && self.atomic_fields.contains(&(s, field)),
            abi,
            ..Stored::default()
        }
    }
    /// Adds values for the fields that the IR does not know to the values of the others.
    pub fn fill_gaps(&mut self, s: StructId, fields: &mut List<Text>) {
        self.struct_name(s, Abi::Value);
        let gaps = self.forms[&(s, self.struct_abi(s, Abi::Value))]
            .gaps
            .clone();
        // From the back, so that the places of the earlier gaps stay right.
        for (at, filled) in gaps.into_iter().rev() {
            for gap in filled.into_iter().rev() {
                let value = match (self.lang, gap) {
                    // What a list does not mention becomes zero.
                    (Lang::Metal, _) if at == fields.len() => continue,
                    (Lang::Metal, _) => "{}".into(),
                    (Lang::Glsl, Gap::Number(s @ (Scalar::U16 | Scalar::U8))) => {
                        text!("{}(0U)", self.shape_name(Type::Scalar(s)))
                    }
                    (Lang::Wgsl, Gap::Number(_)) => "0u".into(),
                    (_, Gap::Number(_)) => "0U".into(),
                    (Lang::Hlsl, Gap::Array(n, true)) => text!("(uint4[{n}])0"),
                    (Lang::Hlsl, Gap::Array(n, false)) => text!("(uint[{n}])0"),
                    (_, Gap::Array(n, _)) if n > MAX_FILLING => {
                        self.unsupported(format_args!(
                            "a value with a gap of {n} elements in {}",
                            self.lang.title()
                        ));
                        continue;
                    }
                    (_, Gap::Array(n, in_rows)) => {
                        let (ty, zero) = match in_rows {
                            true => ("uvec4", "uvec4(0U)"),
                            false => ("uint", "0U"),
                        };
                        text!("{ty}[{n}]({})", Text::joined((0..n).map(|_| zero), ", "))
                    }
                };
                fields.insert(at, value);
            }
        }
    }
}

fn list_of(n: usize) -> List<bool> {
    let mut l = List::new();
    l.resize(n, false);
    l
}
