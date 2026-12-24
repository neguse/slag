//! Lays the inputs of a compute test out in memory for a kernel that runs on the CPU or on a GPU with Metal.
//!
//! The reflection JSON of the kernel gives the offsets and the numbers.
//! On the CPU this module follows the memory layout of `slang-cpp-types.h`: a buffer is a pointer and a count, a constant buffer is a pointer, and a texture is a pointer to an object.
//! On Metal a buffer is a pointer, a texture and a sampler are IDs of 8 bytes, and what does not lie in memory has a number among the arguments of the function.

use std::collections::BTreeMap;

use crate::json::Json;
use crate::test_input::{Buffer, Conformance, Data, Field, Input, Inputs, Sampler, Texture, Value};

/// The machine that reads the memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Machine {
    Cpu,
    Metal,
}

/// What a pointer in a block points at, or what an argument of the function is.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Block(usize),
    /// A block that the shader reads as texels of this format.
    Texels(usize, String),
    Texture(Texture),
    Sampler(Sampler),
    Scene,
}

/// The arguments of a Metal function that have numbers of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Buffer,
    Texture,
    Sampler,
}

impl Class {
    const ALL: [Class; 3] = [Class::Buffer, Class::Texture, Class::Sampler];

    /// The name in the reflection JSON, which upstream took over from Direct3D.
    fn name(self) -> &'static str {
        match self {
            Class::Buffer => "constantBuffer",
            Class::Texture => "shaderResource",
            Class::Sampler => "samplerState",
        }
    }
}

/// An argument of the function.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub class: Class,
    pub index: usize,
    pub target: Target,
}

/// A pointer that the host writes after it has placed the blocks.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub block: usize,
    pub offset: usize,
    pub target: Target,
}

/// A buffer to print after the run.
#[derive(Clone, Debug, PartialEq)]
pub struct Dump {
    pub block: usize,
    pub bytes: usize,
    /// The element type for typed output.
    pub scalar: Option<String>,
}

/// The memory of one run. The first block holds the global parameters, and the second one those of the entry point.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memory {
    pub blocks: Vec<Vec<u8>>,
    pub links: Vec<Link>,
    pub slots: Vec<Slot>,
    pub dumps: Vec<Dump>,
}

pub const GLOBALS: usize = 0;
pub const PARAMETERS: usize = 1;

/// Collects the names of the types that `new` creates, because their layout is not in the reflection of the kernel.
pub fn object_types(inputs: &Inputs) -> Vec<String> {
    fn visit(input: &Input, names: &mut Vec<String>) {
        match &input.value {
            Value::Aggregate(fields) => fields.iter().for_each(|field| visit(&field.input, names)),
            Value::Array(items) => items.iter().for_each(|item| visit(item, names)),
            Value::Specialize { content, .. } => visit(content, names),
            Value::Object { type_name, content } => {
                if let Some(name) = type_name
                    && !names.contains(name)
                {
                    names.push(name.clone());
                }
                visit(content, names);
            }
            _ => {}
        }
    }
    let mut names = Vec::new();
    inputs
        .fields
        .iter()
        .for_each(|field| visit(&field.input, &mut names));
    names
}

/// A place in memory with its type from the reflection JSON.
#[derive(Clone, Copy)]
struct Cursor<'a> {
    block: usize,
    offset: usize,
    /// The first number of each class.
    slots: [usize; 3],
    /// Which element of the arrays around this place it is.
    /// The numbers of one resource go up through all elements before those of the next field begin.
    element: usize,
    layout: &'a Json,
}

impl<'a> Cursor<'a> {
    /// The start of a new block.
    fn start(block: usize, layout: &'a Json) -> Self {
        Cursor {
            block,
            offset: 0,
            slots: [0; 3],
            element: 0,
            layout,
        }
    }
}

pub struct Binder<'a> {
    machine: Machine,
    reflection: &'a Json,
    /// Layouts of the types that `new` creates.
    types: &'a BTreeMap<String, Json>,
    /// Starts with the lines of the test and grows by the pairs that the values need.
    conformances: Vec<Conformance>,
    memory: Memory,
    /// Blocks behind constant buffers, by the place of the pointer or by the number.
    contents: BTreeMap<(usize, usize), usize>,
    named: BTreeMap<String, usize>,
}

impl<'a> Binder<'a> {
    pub fn new(
        machine: Machine,
        reflection: &'a Json,
        types: &'a BTreeMap<String, Json>,
        conformances: Vec<Conformance>,
    ) -> Self {
        Binder {
            machine,
            reflection,
            types,
            conformances,
            memory: Memory {
                blocks: vec![Vec::new(), Vec::new()],
                ..Memory::default()
            },
            contents: BTreeMap::new(),
            named: BTreeMap::new(),
        }
    }

    /// Places every input and returns the memory.
    pub fn bind(mut self, inputs: &Inputs) -> Result<(Memory, Vec<Conformance>), String> {
        for (index, field) in inputs.fields.iter().enumerate() {
            let cursor = match &field.name {
                Some(path) => self.root_path(path)?,
                None => self.root_index(index)?,
            };
            self.assign(cursor, &field.input, field.name.as_deref())?;
        }
        if self.machine == Machine::Metal {
            self.pass_uniforms();
        }
        Ok((self.memory, self.conformances))
    }

    fn entry(&self) -> Option<&'a Json> {
        self.reflection.get("entryPoints")?.list().first()
    }

    /// Lists the global parameters and then those of the entry point, with the scope that they belong to.
    fn parameters(&self) -> Vec<(Cursor<'a>, &'a Json)> {
        let list = |json: Option<&'a Json>| json.map(Json::list).unwrap_or_default();
        let globals = list(self.reflection.get("parameters"));
        let locals = list(self.entry().and_then(|entry| entry.get("parameters")));
        let global = Cursor::start(GLOBALS, &Json::Null);
        let local = Cursor {
            slots: self.end_of_globals(),
            ..Cursor::start(PARAMETERS, &Json::Null)
        };
        let globals = globals.iter().map(|parameter| (global, parameter));
        globals
            .chain(locals.iter().map(|parameter| (local, parameter)))
            .collect()
    }

    /// The numbers of the entry point begin after those of the global parameters, and the JSON counts them from 0.
    fn end_of_globals(&self) -> [usize; 3] {
        let globals = self.reflection.get("parameters");
        let globals = globals.map(Json::list).unwrap_or_default().iter();
        let all = globals.chain(self.reflection.get("globalScope"));
        let bindings: Vec<&Json> = all.flat_map(bindings).collect();
        Class::ALL.map(|class| {
            let end = |one: &&Json| {
                let count = one.get("count").and_then(Json::number).unwrap_or(1);
                Some(one.get("index")?.number()? + count)
            };
            let same = bindings.iter().filter(|one| kind(one) == class.name());
            same.filter_map(end).max().unwrap_or(0)
        })
    }

    /// Passes the two blocks with the plain values that are not in a constant buffer of their own.
    fn pass_uniforms(&mut self) {
        let base = self.end_of_globals()[Class::Buffer as usize];
        let entry = self.entry().and_then(|entry| entry.get("scope"));
        for (block, base, scope) in [
            (GLOBALS, 0, self.reflection.get("globalScope")),
            (PARAMETERS, base, entry),
        ] {
            let index = scope.and_then(|scope| binding(scope, Class::Buffer.name(), "index"));
            if let Some(index) = index {
                self.memory.slots.push(Slot {
                    class: Class::Buffer,
                    index: base + index,
                    target: Target::Block(block),
                });
            }
        }
    }

    fn root_index(&self, index: usize) -> Result<Cursor<'a>, String> {
        let parameters = self.parameters();
        // Varying parameters such as the thread index have no place in memory.
        let mut bound = parameters
            .iter()
            .filter_map(|&(scope, one)| variable(scope, one));
        bound
            .nth(index)
            .ok_or(format!("the shader has no parameter {index}"))
    }

    fn root_path(&mut self, path: &str) -> Result<Cursor<'a>, String> {
        let end = path.find(['.', '[']).unwrap_or(path.len());
        let (name, rest) = path.split_at(end);
        let parameters = self.parameters();
        let mut found = parameters
            .iter()
            .filter(|(_, one)| one.get("name").and_then(Json::text) == Some(name));
        let root = found.find_map(|&(scope, one)| variable(scope, one));
        let root = root.ok_or(format!("the shader has no parameter `{name}`"))?;
        self.follow(root, rest)
    }

    /// Follows the rest of a path, such as `.a[1]`.
    fn follow(&mut self, mut cursor: Cursor<'a>, mut path: &str) -> Result<Cursor<'a>, String> {
        while !path.is_empty() {
            let end = path[1..].find(['.', '[']).map_or(path.len(), |end| end + 1);
            let (step, rest) = path.split_at(end);
            cursor = match step.strip_prefix('.') {
                Some(name) => self.member(cursor, name)?,
                None => {
                    let index = step.trim_matches(['[', ']']).parse();
                    self.element(cursor, index.map_err(|_| format!("bad index `{step}`"))?)?
                }
            };
            path = rest;
        }
        Ok(cursor)
    }

    fn member(&mut self, cursor: Cursor<'a>, name: &str) -> Result<Cursor<'a>, String> {
        let cursor = self.content(cursor);
        let fields = cursor
            .layout
            .get("fields")
            .map(Json::list)
            .unwrap_or_default();
        let field = fields
            .iter()
            .find(|field| field.get("name").and_then(Json::text) == Some(name));
        field
            .and_then(|field| variable(cursor, field))
            .ok_or(format!("there is no field `{name}`"))
    }

    fn element(&mut self, cursor: Cursor<'a>, index: usize) -> Result<Cursor<'a>, String> {
        let cursor = self.content(cursor);
        let Cursor { offset, layout, .. } = cursor;
        let place = match kind(layout) {
            "struct" => {
                let fields = layout.get("fields").map(Json::list).unwrap_or_default();
                fields.get(index).and_then(|field| variable(cursor, field))
            }
            "array" => {
                let element = layout.get("elementType");
                let stride = layout.get("uniformStride").and_then(Json::number);
                let count = layout.get("elementCount").and_then(Json::number);
                let is_in_slots = Class::ALL.iter().any(|class| slots(layout, *class) > 0);
                let stride = stride.or(is_in_slots.then_some(0));
                element.zip(stride).map(|(element, stride)| Cursor {
                    offset: offset + index * stride,
                    element: cursor.element * count.unwrap_or(1) + index,
                    layout: element,
                    ..cursor
                })
            }
            "vector" => layout.get("elementType").map(|element| Cursor {
                offset: offset + index * scalar_size(element),
                layout: element,
                ..cursor
            }),
            _ => None,
        };
        place.ok_or(format!("a `{}` has no element {index}", kind(layout)))
    }

    /// Follows the pointer of a constant buffer or a parameter block, and creates its block when it is new.
    fn content(&mut self, cursor: Cursor<'a>) -> Cursor<'a> {
        if !matches!(kind(cursor.layout), "constantBuffer" | "parameterBlock") {
            return cursor;
        }
        let Some(element) = cursor.layout.get("elementType") else {
            return cursor;
        };
        let is_in_memory = self.machine == Machine::Cpu || size(cursor.layout) > 0;
        if !is_in_memory && slot(cursor, Class::Buffer).is_none() {
            // Metal has no buffer for a block that holds nothing but textures and samplers.
            return self.content(Cursor {
                layout: element,
                ..cursor
            });
        }
        const NUMBERED: usize = usize::MAX;
        let place = match slot(cursor, Class::Buffer) {
            Some(index) => (NUMBERED, index),
            None => (cursor.block, cursor.offset),
        };
        let block = match self.contents.get(&place) {
            Some(&block) => block,
            None => {
                let block = self.new_block(vec![0; size(element)]);
                self.link(cursor, Target::Block(block));
                self.contents.insert(place, block);
                block
            }
        };
        self.content(Cursor {
            block,
            offset: 0,
            layout: element,
            ..cursor
        })
    }

    fn new_block(&mut self, bytes: Vec<u8>) -> usize {
        self.memory.blocks.push(bytes);
        self.memory.blocks.len() - 1
    }

    fn write(&mut self, cursor: Cursor, bytes: &[u8]) {
        let block = &mut self.memory.blocks[cursor.block];
        let end = cursor.offset + bytes.len();
        if block.len() < end {
            block.resize(end, 0);
        }
        block[cursor.offset..end].copy_from_slice(bytes);
    }

    fn link(&mut self, cursor: Cursor, target: Target) {
        let class = match target {
            Target::Block(_) | Target::Scene => Class::Buffer,
            Target::Texels(..) | Target::Texture(_) => Class::Texture,
            Target::Sampler(_) => Class::Sampler,
        };
        if let Some(index) = slot(cursor, class) {
            self.memory.slots.push(Slot {
                class,
                index,
                target,
            });
            return;
        }
        self.write(cursor, &[0; 8]);
        self.memory.links.push(Link {
            block: cursor.block,
            offset: cursor.offset,
            target,
        });
    }

    fn assign(
        &mut self,
        cursor: Cursor<'a>,
        input: &Input,
        name: Option<&str>,
    ) -> Result<(), String> {
        match &input.value {
            Value::Data(data) => self.assign_data(cursor, data),
            Value::Buffer(buffer) => self.assign_buffer(cursor, buffer, input.is_output, name),
            Value::Texture(texture) => {
                self.link(cursor, Target::Texture(texture.clone()));
                Ok(())
            }
            Value::TextureSampler(texture, sampler) => {
                self.link(cursor, Target::Texture(texture.clone()));
                if self.machine == Machine::Metal {
                    let behind = Cursor {
                        offset: cursor.offset + 8,
                        ..cursor
                    };
                    self.link(behind, Target::Sampler(*sampler));
                }
                Ok(())
            }
            Value::Sampler(sampler) => {
                match self.machine {
                    // The CPU textures ignore the sampler, so a null pointer is enough.
                    Machine::Cpu => self.write(cursor, &[0; 8]),
                    Machine::Metal => self.link(cursor, Target::Sampler(*sampler)),
                }
                Ok(())
            }
            Value::AccelerationStructure => match self.machine {
                Machine::Cpu => Err("an acceleration structure does not exist on the CPU".into()),
                Machine::Metal => {
                    self.link(cursor, Target::Scene);
                    Ok(())
                }
            },
            Value::Aggregate(fields) => self.assign_fields(cursor, fields),
            Value::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    let element = self.element(cursor, index)?;
                    self.assign(element, item, None)?;
                }
                Ok(())
            }
            Value::Specialize { content, .. } => self.assign(cursor, content, name),
            Value::Object { type_name, content } => {
                self.assign_object(cursor, type_name.as_deref(), content)
            }
        }
    }

    fn assign_fields(&mut self, cursor: Cursor<'a>, fields: &[Field]) -> Result<(), String> {
        for (index, field) in fields.iter().enumerate() {
            let place = match &field.name {
                Some(name) => self.follow(cursor, &format!(".{name}"))?,
                None => self.element(cursor, index)?,
            };
            self.assign(place, &field.input, field.name.as_deref())?;
        }
        Ok(())
    }

    fn assign_data(&mut self, cursor: Cursor<'a>, data: &Data) -> Result<(), String> {
        if !data.addresses.is_empty() {
            return Err("only a buffer can hold the address of another buffer".into());
        }
        let cursor = self.content(cursor);
        let mut bytes = to_bytes(&data.words);
        // A single word also initializes smaller types, whose neighbors must stay intact.
        if kind(cursor.layout) == "scalar" {
            bytes.truncate(size(cursor.layout));
        }
        self.write(cursor, &bytes);
        Ok(())
    }

    fn assign_buffer(
        &mut self,
        cursor: Cursor<'a>,
        buffer: &Buffer,
        is_output: bool,
        name: Option<&str>,
    ) -> Result<(), String> {
        let block = self.new_block(to_bytes(&buffer.words()));
        for (offset, target) in &buffer.data.addresses {
            let target = *self.named.get(target).ok_or(format!(
                "the buffer `{target}` is not declared before its address"
            ))?;
            self.memory.links.push(Link {
                block,
                offset: offset * 4,
                target: Target::Block(target),
            });
        }
        if let Some(name) = name {
            self.named.insert(name.to_string(), block);
        }
        let bytes = self.memory.blocks[block].len();
        let element = element_type(cursor.layout);
        let shape = cursor.layout.get("baseShape").and_then(Json::text);
        let target = match self.machine {
            Machine::Metal if shape == Some("textureBuffer") => {
                let format = buffer.format.clone().or_else(|| texel_format(element?));
                let format = format.ok_or("the format of the texels is not known")?;
                Target::Texels(block, format)
            }
            _ => Target::Block(block),
        };
        self.link(cursor, target);
        let access = cursor.layout.get("access").and_then(Json::text);
        if self.machine == Machine::Metal && matches!(access, Some("append" | "consume")) {
            // Metal has no counters, so both compilers take a buffer with one number behind that of the elements.
            let counter = buffer.counter.unwrap_or(0);
            let counter = self.new_block(counter.to_le_bytes().to_vec());
            let [first, texture, sampler] = cursor.slots;
            let behind = Cursor {
                offset: cursor.offset + 8,
                slots: [first + 1, texture, sampler],
                ..cursor
            };
            self.link(behind, Target::Block(counter));
        }
        if kind(cursor.layout) == "resource" && self.machine == Machine::Cpu {
            let stride = match shape {
                Some("byteAddressBuffer") => 1,
                _ if buffer.stride > 0 => buffer.stride,
                _ => element.map_or(4, size).max(1),
            };
            self.write_count(cursor, bytes / stride);
        }
        if is_output {
            self.memory.dumps.push(Dump {
                block,
                bytes,
                scalar: element.and_then(scalar_name).map(str::to_string),
            });
        }
        Ok(())
    }

    fn write_count(&mut self, cursor: Cursor, count: usize) {
        let place = Cursor {
            offset: cursor.offset + 8,
            ..cursor
        };
        self.write(place, &(count as u64).to_le_bytes());
    }

    /// Returns the number by which the kernel finds the methods of a type behind an interface.
    fn rank(&mut self, derived: &str, base: &str) -> u32 {
        let used = self.conformances.iter().filter_map(|one| one.id);
        let next = used.max().map_or(0, |last| last + 1);
        let same = |one: &&mut Conformance| one.derived == derived && one.base == base;
        if let Some(known) = self.conformances.iter_mut().find(same) {
            return *known.id.get_or_insert(next);
        }
        self.conformances.push(Conformance {
            derived: derived.to_string(),
            base: base.to_string(),
            id: Some(next),
        });
        next
    }

    fn assign_object(
        &mut self,
        cursor: Cursor<'a>,
        type_name: Option<&str>,
        content: &Input,
    ) -> Result<(), String> {
        // `new StructuredBuffer<T>{ ... }` lists the elements of a buffer.
        if kind(cursor.layout) == "resource"
            && let Some(element) = cursor.layout.get("resultType")
            && let Value::Aggregate(items) = &content.value
        {
            let stride = size(element);
            let block = self.new_block(vec![0; stride * items.len()]);
            self.link(cursor, Target::Block(block));
            if self.machine == Machine::Cpu {
                self.write_count(cursor, items.len());
            }
            for (index, item) in items.iter().enumerate() {
                let place = Cursor {
                    offset: index * stride,
                    ..Cursor::start(block, element)
                };
                self.assign(place, &item.input, None)?;
            }
            return Ok(());
        }
        let place = self.content(cursor);
        if kind(place.layout) != "Interface" {
            return self.assign(place, content, None);
        }
        let concrete = type_name.ok_or("a value behind an interface needs a type name")?;
        let layout = self
            .types
            .get(concrete)
            .ok_or(format!("the layout of `{concrete}` is not known"))?;
        let interface = place
            .layout
            .get("name")
            .and_then(Json::text)
            .unwrap_or_default();
        let rank = self.rank(concrete, interface);
        // The value holds the type, the rank of the conformance, and then the fields.
        const HEADER: usize = 16;
        if size(layout) + HEADER > size(place.layout) {
            return Err(format!("`{concrete}` does not fit into `{interface}`"));
        }
        let mut header = [0; HEADER];
        header[8..12].copy_from_slice(&rank.to_le_bytes());
        self.write(place, &header);
        let fields = Cursor {
            offset: place.offset + HEADER,
            layout,
            ..place
        };
        self.assign(fields, content, None)
    }
}

fn kind(layout: &Json) -> &str {
    layout.get("kind").and_then(Json::text).unwrap_or_default()
}

/// Returns the bytes that a type takes in memory.
fn size(layout: &Json) -> usize {
    let sizes = layout.get("sizes").map(Json::list).unwrap_or_default();
    // The parts of a vector have no size of their own.
    if sizes.is_empty() && kind(layout) == "scalar" {
        return scalar_size(layout);
    }
    let uniform = sizes.iter().find(|size| kind(size) == "uniform");
    uniform
        .and_then(|size| size.get("value"))
        .and_then(Json::number)
        .unwrap_or_default()
}

/// Lists the places of a variable, one for each kind.
fn bindings(variable: &Json) -> impl Iterator<Item = &Json> {
    let several = variable.get("bindings").map(Json::list).unwrap_or_default();
    variable.get("binding").into_iter().chain(several)
}

/// Returns the offset or the index of a variable among the places of one kind.
fn binding(variable: &Json, wanted: &str, key: &str) -> Option<usize> {
    let found = bindings(variable).find(|one| kind(one) == wanted)?;
    found.get(key)?.number()
}

/// Returns how many numbers of a class a type takes.
fn slots(layout: &Json, class: Class) -> usize {
    let sizes = layout.get("sizes").map(Json::list).unwrap_or_default();
    let size = sizes.iter().find(|size| kind(size) == class.name());
    size.and_then(|size| size.get("value"))
        .and_then(Json::number)
        .unwrap_or(0)
}

/// Returns the number of a place, or nothing when it lies in memory.
fn slot(cursor: Cursor, class: Class) -> Option<usize> {
    let count = slots(cursor.layout, class);
    let first = cursor.slots[class as usize];
    (count > 0).then_some(first + cursor.element * count)
}

/// Returns the place of a variable inside of another one, or nothing for a varying one, which has none.
fn variable<'a>(parent: Cursor<'a>, variable: &'a Json) -> Option<Cursor<'a>> {
    let offset = binding(variable, "uniform", "offset");
    let indices = Class::ALL.map(|class| binding(variable, class.name(), "index"));
    if offset.is_none() && indices.iter().all(Option::is_none) {
        return None;
    }
    let mut slots = parent.slots;
    for (slot, index) in slots.iter_mut().zip(indices) {
        *slot += index.unwrap_or(0);
    }
    Some(Cursor {
        offset: parent.offset + offset.unwrap_or(0),
        slots,
        layout: variable.get("type")?,
        ..parent
    })
}

/// Names the format whose texels have the type of the elements.
fn texel_format(element: &Json) -> Option<String> {
    let (count, scalar) = match kind(element) {
        "vector" => (
            element.get("elementCount")?.number()?,
            element.get("elementType")?,
        ),
        _ => (1, element),
    };
    let channels = ["R", "RG", "RGBA", "RGBA"].get(count.checked_sub(1)?)?;
    let numbers = match scalar.get("scalarType")?.text()? {
        "float32" => "32Float",
        "float16" => "16Float",
        "int32" => "32Sint",
        "uint32" => "32Uint",
        _ => return None,
    };
    Some(format!("{channels}{numbers}"))
}

/// Returns the element type of a buffer, or of the data behind a pointer.
fn element_type(layout: &Json) -> Option<&Json> {
    ["resultType", "elementType", "valueType"]
        .iter()
        .find_map(|key| layout.get(key))
}

/// Returns upstream's name for the scalar type of an element, which heads a typed dump.
fn scalar_name(element: &Json) -> Option<&'static str> {
    let scalar = match kind(element) {
        "scalar" => element,
        "vector" | "matrix" => element.get("elementType")?,
        _ => return None,
    };
    Some(match scalar.get("scalarType")?.text()? {
        "bool" => "bool",
        "int8" => "int8_t",
        "uint8" => "uint8_t",
        "int16" => "int16_t",
        "uint16" => "uint16_t",
        "int32" => "int32_t",
        "uint32" => "uint32_t",
        "int64" => "int64_t",
        "uint64" => "uint64_t",
        "intptr" => "intptr_t",
        "uintptr" => "uintptr_t",
        "float16" => "half",
        "float32" => "float",
        "float64" => "double",
        _ => return None,
    })
}

fn scalar_size(element: &Json) -> usize {
    match element
        .get("scalarType")
        .and_then(Json::text)
        .unwrap_or_default()
    {
        "bool" | "int8" | "uint8" => 1,
        "int16" | "uint16" | "float16" => 2,
        "int64" | "uint64" | "float64" | "intptr" | "uintptr" => 8,
        _ => 4,
    }
}

pub fn to_bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_input;

    const SCALAR: &str = r#"{"kind": "scalar", "scalarType": "float32", "sizes": [{"kind": "uniform", "value": 4}]}"#;

    fn bind(parameters: &str, types: &[(&str, &str)], lines: &str) -> (Memory, Vec<Conformance>) {
        let text = format!(r#"{{"parameters": [{parameters}], "entryPoints": [{{}}]}}"#);
        let reflection = Json::parse(&text).unwrap();
        let types = types
            .iter()
            .map(|(name, text)| (name.to_string(), Json::parse(text).unwrap()));
        let types = types.collect();
        let inputs = test_input::parse(lines).unwrap();
        Binder::new(Machine::Cpu, &reflection, &types, Vec::new())
            .bind(&inputs)
            .unwrap()
    }

    fn parameter(name: &str, offset: usize, layout: &str) -> String {
        format!(
            r#"{{"name": "{name}", "binding": {{"kind": "uniform", "offset": {offset}}}, "type": {layout}}}"#
        )
    }

    #[test]
    fn places_buffers_as_pointer_and_count() {
        let layout = format!(
            r#"{{"kind": "resource", "baseShape": "structuredBuffer", "resultType": {SCALAR}}}"#
        );
        let line = "//TEST_INPUT:ubuffer(data=[1 2], stride=4):out,name=b";
        let (memory, _) = bind(&parameter("b", 16, &layout), &[], line);
        assert_eq!(memory.blocks[GLOBALS].len(), 32);
        assert_eq!(memory.blocks[GLOBALS][24], 2);
        assert_eq!(memory.links[0].target, Target::Block(2));
        assert_eq!(memory.dumps[0].scalar.as_deref(), Some("float"));
        assert_eq!(memory.dumps[0].bytes, 8);
    }

    #[test]
    fn follows_paths_through_constant_buffers() {
        let inner = format!(
            r#"{{"kind": "struct", "fields": [{}, {}], "sizes": [{{"kind": "uniform", "value": 8}}]}}"#,
            parameter("x", 0, SCALAR),
            parameter("y", 4, SCALAR)
        );
        let layout = format!(r#"{{"kind": "constantBuffer", "elementType": {inner}}}"#);
        let lines = "//TEST_INPUT: set c.y = 2\n//TEST_INPUT: set c.x = 1";
        let (memory, _) = bind(&parameter("c", 0, &layout), &[], lines);
        assert_eq!(memory.blocks[2], [1, 0, 0, 0, 2, 0, 0, 0]);
        assert_eq!(memory.links.len(), 1);
        let lines = "//TEST_INPUT: set c = new{ 3, 4 }";
        let (memory, _) = bind(&parameter("c", 0, &layout), &[], lines);
        assert_eq!(memory.blocks[2], [3, 0, 0, 0, 4, 0, 0, 0]);
    }

    #[test]
    fn fills_vectors_part_by_part() {
        let layout = r#"{"kind": "vector", "elementCount": 2, "elementType": {"kind": "scalar", "scalarType": "float16"}}"#;
        let lines = "//TEST_INPUT: set v = {1, 2}";
        let (memory, _) = bind(&parameter("v", 4, layout), &[], lines);
        assert_eq!(memory.blocks[GLOBALS], [0, 0, 0, 0, 1, 0, 2, 0]);
    }

    #[test]
    fn writes_the_rank_of_a_type_behind_an_interface() {
        let layout =
            r#"{"kind": "Interface", "name": "I", "sizes": [{"kind": "uniform", "value": 24}]}"#;
        let concrete = format!(
            r#"{{"kind": "struct", "fields": [{}], "sizes": [{{"kind": "uniform", "value": 4}}]}}"#,
            parameter("v", 0, SCALAR)
        );
        let parameters = [parameter("a", 0, layout), parameter("b", 24, layout)].join(",");
        let lines = "//TEST_INPUT: set a = new A{7}\n//TEST_INPUT: set b = new B{8}";
        let types = [("A", concrete.as_str()), ("B", concrete.as_str())];
        let (memory, conformances) = bind(&parameters, &types, lines);
        let block = &memory.blocks[GLOBALS];
        assert_eq!((block[8], block[16]), (0, 7));
        assert_eq!((block[24 + 8], block[24 + 16]), (1, 8));
        assert_eq!(conformances[1].id, Some(1));
    }

    #[test]
    fn reports_a_parameter_that_does_not_exist() {
        let reflection = Json::parse(r#"{"parameters": []}"#).unwrap();
        let types = BTreeMap::new();
        let inputs = test_input::parse("//TEST_INPUT: set q = 1").unwrap();
        let binder = Binder::new(Machine::Cpu, &reflection, &types, Vec::new());
        assert!(binder.bind(&inputs).unwrap_err().contains('q'));
    }
}
