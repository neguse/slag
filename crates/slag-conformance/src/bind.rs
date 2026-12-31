//! Lays the inputs of a compute test out in memory for a kernel that runs on the CPU, or on a GPU with Metal, Vulkan or Direct3D.
//!
//! The reflection JSON of the kernel gives the offsets and the numbers.
//! On the CPU this module follows the memory layout of `slang-cpp-types.h`: a buffer is a pointer and a count, a constant buffer is a pointer, and a texture is a pointer to an object.
//! On Metal a buffer is a pointer, a texture and a sampler are IDs of 8 bytes, and what does not lie in memory has a number among the arguments of the function.
//! On Vulkan only pointers to data and the numbers of descriptors lie in memory.
//! Everything else is a descriptor, and the plain parameters of the entry point are the push constants.
//! On Direct3D only data lies in memory, and everything else has a register in one of four classes.

use std::collections::BTreeMap;

use crate::json::Json;
use crate::test_input::{Buffer, Conformance, Data, Field, Input, Inputs, Sampler, Texture, Value};

/// The machine that reads the memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Machine {
    Cpu,
    Metal,
    Vulkan,
    Direct3d,
}

/// What a pointer in a block points at, or what an argument of the function is.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Block(usize),
    /// A block that the shader reads as texels of this format.
    Texels(usize, String),
    /// A block of structures. Direct3D wants to know their size, and counts with a number in another block.
    Elements {
        block: usize,
        stride: usize,
        counter: Option<usize>,
        is_only_read: bool,
    },
    Texture(Texture),
    Sampler(Sampler),
    Scene,
}

/// The kinds of numbers that the reflection JSON gives to what does not lie in memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    /// The arguments of a Metal function, and the registers of Direct3D for constant buffers, for what is only read, and for samplers.
    Buffer,
    Texture,
    Sampler,
    /// The registers of Direct3D for what shaders write.
    Unordered,
    /// The bindings of Vulkan.
    Descriptor,
    /// The sets of descriptors that parameter blocks have for themselves.
    Set,
    /// The push constants.
    Constants,
}

impl Class {
    const ALL: [Class; 7] = [
        Class::Buffer,
        Class::Texture,
        Class::Sampler,
        Class::Unordered,
        Class::Descriptor,
        Class::Set,
        Class::Constants,
    ];
    const REGISTERS: [Class; 4] = [
        Class::Unordered,
        Class::Texture,
        Class::Buffer,
        Class::Sampler,
    ];

    /// The name in the reflection JSON. Upstream took those for Metal over from Direct3D.
    fn name(self) -> &'static str {
        match self {
            Class::Buffer => "constantBuffer",
            Class::Texture => "shaderResource",
            Class::Sampler => "samplerState",
            Class::Unordered => "unorderedAccess",
            Class::Descriptor => "descriptorTableSlot",
            Class::Set => "subElementRegisterSpace",
            Class::Constants => "pushConstantBuffer",
        }
    }
}

/// Where a shader finds what does not lie in memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    /// An argument of a Metal function. Buffers, textures and samplers have numbers of their own.
    Argument(Class, usize),
    /// One element of a binding of Vulkan.
    Descriptor {
        set: usize,
        binding: usize,
        element: usize,
    },
    /// The push constants of Vulkan, which are one block.
    Constants,
    /// A register of Direct3D.
    Register {
        class: Class,
        index: usize,
        space: usize,
    },
}

/// Something that the host hands to the shader outside of the memory.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub place: Place,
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
    /// The set that the descriptors belong to, or the space of the registers.
    set: usize,
    /// The first number of each class.
    slots: [usize; Class::ALL.len()],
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
            set: 0,
            slots: [0; Class::ALL.len()],
            element: 0,
            layout,
        }
    }
}

/// What the block behind a constant buffer is known by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Known {
    /// The place that the host hands it to.
    Place(Place),
    /// The pointer in this block at this offset.
    Pointer(usize, usize),
}

pub struct Binder<'a> {
    machine: Machine,
    reflection: &'a Json,
    /// Layouts of the types that `new` creates.
    types: &'a BTreeMap<String, Json>,
    /// Starts with the lines of the test and grows by the pairs that the values need.
    conformances: Vec<Conformance>,
    memory: Memory,
    /// Blocks behind constant buffers.
    contents: BTreeMap<Known, usize>,
    named: BTreeMap<String, usize>,
    /// How many descriptors each binding of the set has from which Vulkan's shaders take them by a number.
    heap: BTreeMap<usize, usize>,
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
            heap: BTreeMap::new(),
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
        for (scope, one) in self.parameters() {
            if let Some(cursor) = variable(scope, one) {
                self.complete(cursor);
            }
        }
        if self.machine != Machine::Cpu {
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
    fn end_of_globals(&self) -> [usize; Class::ALL.len()] {
        let all = |parameters: Option<&'a Json>, scope: Option<&'a Json>| -> Vec<&'a Json> {
            let parameters = parameters.map(Json::list).unwrap_or_default().iter();
            parameters.chain(scope).flat_map(bindings).collect()
        };
        let json = self.reflection;
        let globals = all(json.get("parameters"), json.get("globalScope"));
        let locals = self
            .entry()
            .map(|entry| all(entry.get("parameters"), entry.get("scope")));
        let is_apart = |one: &Json| one.get("space").and_then(Json::number).unwrap_or(0) > 0;
        let mut ends = Class::ALL.map(|class| {
            let end = |one: &&Json| {
                // The parameters of the entry point only go on in the first set.
                let count = one.get("count").and_then(Json::number).unwrap_or(1);
                let index = one.get("index")?.number()?;
                (!is_apart(one)).then_some(index + count)
            };
            let same = globals.iter().filter(|one| kind(one) == class.name());
            same.filter_map(end).max().unwrap_or(0)
        });
        // What is in no block has the first set for itself, also when only the entry point has such parameters.
        let numbered = match self.machine {
            Machine::Direct3d => &Class::REGISTERS[..],
            _ => &[Class::Descriptor],
        };
        let is_outside =
            |one: &&Json| numbered.iter().any(|class| kind(one) == class.name()) && !is_apart(one);
        if globals
            .iter()
            .chain(locals.iter().flatten())
            .any(is_outside)
        {
            let set = &mut ends[Class::Set as usize];
            *set = (*set).max(1);
        }
        ends
    }

    /// Passes the two blocks with the plain values that are not in a constant buffer of their own.
    fn pass_uniforms(&mut self) {
        let ends = self.end_of_globals();
        let entry = self.entry();
        for (block, base, scope, parameters) in [
            (
                GLOBALS,
                [0; Class::ALL.len()],
                self.reflection.get("globalScope"),
                self.reflection.get("parameters"),
            ),
            (
                PARAMETERS,
                ends,
                entry.and_then(|entry| entry.get("scope")),
                entry.and_then(|entry| entry.get("parameters")),
            ),
        ] {
            let Some(scope) = scope else {
                continue;
            };
            let number = |class: Class, key| binding(scope, class.name(), key);
            let index = |class: Class| Some(base[class as usize] + number(class, "index")?);
            let place = match self.machine {
                Machine::Cpu => None,
                Machine::Metal => {
                    index(Class::Buffer).map(|index| Place::Argument(Class::Buffer, index))
                }
                Machine::Vulkan if number(Class::Constants, "index").is_some() => {
                    Some(Place::Constants)
                }
                Machine::Vulkan => index(Class::Descriptor).map(|binding| Place::Descriptor {
                    set: number(Class::Descriptor, "space").unwrap_or(0),
                    binding,
                    element: 0,
                }),
                Machine::Direct3d => index(Class::Buffer).map(|index| Place::Register {
                    class: Class::Buffer,
                    index,
                    space: number(Class::Buffer, "space").unwrap_or(0),
                }),
            };
            let Some(place) = place else {
                continue;
            };
            // The shader can read values that the test does not set.
            let parameters = parameters.map(Json::list).unwrap_or_default().iter();
            let ends = parameters.filter_map(|one| {
                Some(binding(one, "uniform", "offset")? + size(one.get("type")?))
            });
            let bytes = &mut self.memory.blocks[block];
            bytes.resize(ends.max().unwrap_or(0).max(bytes.len()), 0);
            let target = Target::Block(block);
            self.memory.slots.push(Slot { place, target });
        }
    }

    /// Returns where something of a class goes, or nothing when it lies in memory.
    fn place(&self, cursor: Cursor, class: Class) -> Option<Place> {
        match self.machine {
            Machine::Cpu => None,
            Machine::Metal => {
                let count = slots(cursor.layout, class);
                let index = cursor.slots[class as usize] + cursor.element * count;
                (count > 0).then_some(Place::Argument(class, index))
            }
            Machine::Vulkan if has(cursor.layout, Class::Constants) => Some(Place::Constants),
            Machine::Vulkan => {
                // WGSL has no texture with its own sampler, so the sampler gets the number after that of the texture.
                let is_apart =
                    class == Class::Sampler && slots(cursor.layout, Class::Descriptor) > 1;
                has(cursor.layout, Class::Descriptor).then_some(Place::Descriptor {
                    set: cursor.set,
                    binding: cursor.slots[Class::Descriptor as usize] + usize::from(is_apart),
                    element: cursor.element,
                })
            }
            Machine::Direct3d => {
                // Whether something is only read decides about the class. A texture with its own sampler has two of them.
                let mut classes = [class].into_iter().chain(Class::REGISTERS);
                let class = classes.find(|class| has(cursor.layout, *class))?;
                let count = slots(cursor.layout, class);
                Some(Place::Register {
                    class,
                    index: cursor.slots[class as usize] + cursor.element * count,
                    space: cursor.set,
                })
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
        let mut cursor = cursor;
        let has_own_set = match self.machine {
            Machine::Vulkan => true,
            // Before shader model 5.1 there is only one space.
            Machine::Direct3d => slots(cursor.layout, Class::Set) > 0,
            _ => false,
        };
        if has_own_set && kind(cursor.layout) == "parameterBlock" {
            // The bindings start again in it.
            cursor.set = cursor.slots[Class::Set as usize];
            for class in [Class::Descriptor].iter().chain(&Class::REGISTERS) {
                cursor.slots[*class as usize] = 0;
            }
        }
        let place = self.place(cursor, Class::Buffer);
        let is_in_memory = self.machine == Machine::Cpu || size(cursor.layout) > 0;
        if !is_in_memory && place.is_none() {
            // A GPU gets no buffer for a block that holds nothing but textures and samplers.
            return self.content(Cursor {
                layout: element,
                ..cursor
            });
        }
        let known = match place {
            Some(place) => Known::Place(place),
            None => Known::Pointer(cursor.block, cursor.offset),
        };
        let block = match self.contents.get(&known) {
            Some(&block) => block,
            None => {
                let block = self.new_block(vec![0; size(element)]);
                self.link(cursor, Target::Block(block));
                self.contents.insert(known, block);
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

    /// Gives zeros to the constant buffers of which the test sets nothing, because the shader can read them.
    fn complete(&mut self, cursor: Cursor<'a>) {
        let cursor = self.content(cursor);
        let parts = match kind(cursor.layout) {
            "struct" => cursor
                .layout
                .get("fields")
                .map_or(0, |all| all.list().len()),
            "array" => {
                let count = cursor.layout.get("elementCount").and_then(Json::number);
                let element = cursor.layout.get("elementType").map_or("", kind);
                let can_hold = ["array", "struct", "constantBuffer", "parameterBlock"];
                count.filter(|_| can_hold.contains(&element)).unwrap_or(0)
            }
            _ => 0,
        };
        for index in 0..parts {
            if let Ok(part) = self.element(cursor, index) {
                self.complete(part);
            }
        }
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
            Target::Block(_) | Target::Elements { .. } | Target::Scene => Class::Buffer,
            Target::Texels(..) | Target::Texture(_) => Class::Texture,
            Target::Sampler(_) => Class::Sampler,
        };
        if let Some(place) = self.place(cursor, class) {
            self.memory.slots.push(Slot { place, target });
            return;
        }
        // Slang shows a handle as two numbers. What holds an address is a pointer or one number.
        if self.machine == Machine::Vulkan && kind(cursor.layout) == "vector" {
            self.number(cursor, class, target);
            return;
        }
        self.write(cursor, &[0; 8]);
        self.memory.links.push(Link {
            block: cursor.block,
            offset: cursor.offset,
            target,
        });
    }

    /// Writes the handle of a descriptor, which on Vulkan is its number in a set that no parameter uses.
    ///
    /// Slang's documentation says at which binding of the set each kind of descriptor is.
    fn number(&mut self, cursor: Cursor, class: Class, target: Target) {
        let set = self.reflection.get("bindlessSpaceIndex");
        let set = set.and_then(Json::number).unwrap_or(0);
        let binding = match class {
            Class::Sampler => 0,
            _ => 2,
        };
        let used = self.heap.entry(binding).or_default();
        let element = *used;
        *used += 1;
        self.write(cursor, &(element as u64).to_le_bytes());
        let place = Place::Descriptor {
            set,
            binding,
            element,
        };
        self.memory.slots.push(Slot { place, target });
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
                if self.machine == Machine::Vulkan && self.place(cursor, Class::Texture).is_none() {
                    return Err("the handle of a texture with its own sampler".into());
                }
                self.link(cursor, Target::Texture(texture.clone()));
                if self.machine != Machine::Cpu {
                    // On Vulkan both are one descriptor, so the second one completes the first.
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
                    Machine::Metal | Machine::Vulkan | Machine::Direct3d => {
                        self.link(cursor, Target::Sampler(*sampler));
                    }
                }
                Ok(())
            }
            Value::AccelerationStructure => match self.machine {
                Machine::Cpu => Err("an acceleration structure does not exist on the CPU".into()),
                Machine::Metal | Machine::Vulkan | Machine::Direct3d => {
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
        let access = cursor.layout.get("access").and_then(Json::text);
        let counts = matches!(access, Some("append" | "consume"));
        let target = match self.machine {
            Machine::Cpu => Target::Block(block),
            _ if shape == Some("textureBuffer") => {
                let format = buffer.format.clone().or_else(|| texel_format(element?));
                let format = format.ok_or("the format of the texels is not known")?;
                Target::Texels(block, format)
            }
            Machine::Direct3d if element.is_some_and(|element| size(element) > 0) => {
                let start = buffer.counter.or(counts.then_some(0));
                Target::Elements {
                    block,
                    stride: element.map_or(0, size),
                    counter: start.map(|start| self.new_block(start.to_le_bytes().to_vec())),
                    is_only_read: buffer.is_only_read,
                }
            }
            _ => Target::Block(block),
        };
        self.link(cursor, target);
        if matches!(self.machine, Machine::Metal | Machine::Vulkan) && counts {
            // Only Direct3D has counters, so both compilers take a buffer with one number behind that of the elements.
            let counter = buffer.counter.unwrap_or(0);
            let counter = self.new_block(counter.to_le_bytes().to_vec());
            let mut behind = Cursor {
                offset: cursor.offset + 8,
                ..cursor
            };
            behind.slots[Class::Buffer as usize] += 1;
            behind.slots[Class::Descriptor as usize] += 1;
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
            let target = match self.machine {
                Machine::Direct3d => Target::Elements {
                    block,
                    stride,
                    counter: None,
                    is_only_read: false,
                },
                _ => Target::Block(block),
            };
            self.link(cursor, target);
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

/// Whether something has a number of a class. A constant buffer says it for itself, apart from what it holds.
fn has(layout: &Json, class: Class) -> bool {
    match layout.get("containerVarLayout") {
        Some(container) => binding(container, class.name(), "index").is_some(),
        None => slots(layout, class) > 0,
    }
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
    let space = Class::ALL
        .iter()
        .find_map(|class| binding(variable, class.name(), "space"));
    Some(Cursor {
        offset: parent.offset + offset.unwrap_or(0),
        set: parent.set + space.unwrap_or(0),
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

    /// Places the inputs for Vulkan. The first parameters are global, and the others belong to the entry point.
    fn on_vulkan(globals: &[String], locals: &[String], lines: &str) -> Memory {
        let scope = |kind| {
            format!(r#"{{"kind": "constantBuffer", "binding": {{"kind": "{kind}", "index": 0}}}}"#)
        };
        let outside = match globals.is_empty() {
            true => r#"{"kind": "none"}"#.to_string(),
            false => scope("descriptorTableSlot"),
        };
        let text = format!(
            r#"{{"parameters": [{}], "globalScope": {outside}, "bindlessSpaceIndex": 7, "entryPoints": [{{"parameters": [{}], "scope": {}}}]}}"#,
            globals.join(","),
            locals.join(","),
            scope("pushConstantBuffer"),
        );
        let reflection = Json::parse(&text).unwrap();
        let types = BTreeMap::new();
        let inputs = test_input::parse(lines).unwrap();
        let binder = Binder::new(Machine::Vulkan, &reflection, &types, Vec::new());
        binder.bind(&inputs).unwrap().0
    }

    fn numbered(name: &str, class: Class, index: usize, layout: &str) -> String {
        let class = class.name();
        format!(
            r#"{{"name": "{name}", "binding": {{"kind": "{class}", "index": {index}}}, "type": {layout}}}"#
        )
    }

    /// A resource that takes this many descriptors.
    fn resource(shape: &str, access: &str, count: usize) -> String {
        format!(
            r#"{{"kind": "resource", "baseShape": "{shape}", "access": "{access}", "resultType": {SCALAR}, "sizes": [{{"kind": "descriptorTableSlot", "value": {count}}}]}}"#
        )
    }

    fn array(count: usize, element: &str) -> String {
        format!(
            r#"{{"kind": "array", "elementCount": {count}, "elementType": {element}, "sizes": [{{"kind": "descriptorTableSlot", "value": 1}}]}}"#
        )
    }

    /// The set, the binding and the element of each descriptor, in the order in which they were set.
    fn descriptors(memory: &Memory) -> Vec<(usize, usize, usize)> {
        let slots = memory.slots.iter().filter_map(|slot| match slot.place {
            Place::Descriptor {
                set,
                binding,
                element,
            } => Some((set, binding, element)),
            _ => None,
        });
        slots.collect()
    }

    const BUFFER: &str = "ubuffer(data=[1 2], stride=4)";

    /// A parameter block called `block` with a number `x` and a texture `t`.
    fn parameter_block(set: usize) -> String {
        let fields = [
            parameter("x", 0, SCALAR),
            numbered("t", Class::Descriptor, 1, &resource("texture2D", "read", 1)),
        ];
        let content = format!(
            r#"{{"kind": "struct", "fields": [{}], "sizes": [{{"kind": "uniform", "value": 4}}, {{"kind": "descriptorTableSlot", "value": 1}}]}}"#,
            fields.join(",")
        );
        let layout = format!(
            r#"{{"kind": "parameterBlock", "elementType": {content}, "containerVarLayout": {{"binding": {{"kind": "descriptorTableSlot", "index": 0}}}}, "sizes": [{{"kind": "subElementRegisterSpace", "value": 1}}]}}"#
        );
        numbered("block", Class::Set, set, &layout)
    }

    #[test]
    fn vulkan_gets_the_elements_of_all_arrays_around_as_one_number() {
        let buffer = resource("structuredBuffer", "read", 1);
        let list = numbered("list", Class::Descriptor, 3, &array(2, &array(4, &buffer)));
        let lines = format!("//TEST_INPUT: set list[1][2] = {BUFFER}");
        let memory = on_vulkan(&[list], &[], &lines);
        assert_eq!(descriptors(&memory), [(0, 3, 6), (0, 0, 0)]);
        assert_eq!(memory.slots[0].target, Target::Block(2));
    }

    #[test]
    fn a_sampler_apart_from_its_texture_has_the_next_number() {
        let lines = "//TEST_INPUT: set t = TextureSampler2D(size=4)";
        let of = |count| {
            let t = numbered(
                "t",
                Class::Descriptor,
                3,
                &resource("texture2D", "read", count),
            );
            descriptors(&on_vulkan(&[t], &[], lines))
        };
        assert_eq!(of(1), [(0, 3, 0), (0, 3, 0), (0, 0, 0)]);
        assert_eq!(of(2), [(0, 3, 0), (0, 4, 0), (0, 0, 0)]);
    }

    #[test]
    fn a_parameter_block_has_a_set_for_itself() {
        let lines = "//TEST_INPUT: set block.t = Texture2D(size=4)\n//TEST_INPUT: set block.x = 7";
        let memory = on_vulkan(&[parameter_block(2)], &[], lines);
        // The numbers of the block come first, in a buffer that Slang adds.
        assert_eq!(descriptors(&memory), [(2, 0, 0), (2, 1, 0), (0, 0, 0)]);
        assert_eq!(memory.blocks[2], [7, 0, 0, 0]);
    }

    #[test]
    fn a_block_of_the_entry_point_leaves_the_first_set_to_what_is_in_no_block() {
        let lines = format!(
            "//TEST_INPUT: set block.t = Texture2D(size=4)\n//TEST_INPUT: set mine = {BUFFER}"
        );
        let buffer = resource("structuredBuffer", "read", 1);
        let mine = numbered("mine", Class::Descriptor, 0, &buffer);
        let memory = on_vulkan(&[], &[parameter_block(0), mine], &lines);
        assert_eq!(descriptors(&memory), [(1, 0, 0), (1, 1, 0), (0, 0, 0)]);
        let lines = "//TEST_INPUT: set block.t = Texture2D(size=4)";
        let memory = on_vulkan(&[], &[parameter_block(0)], lines);
        assert_eq!(descriptors(&memory), [(0, 0, 0), (0, 1, 0)]);
    }

    #[test]
    fn plain_parameters_of_the_entry_point_are_push_constants() {
        let buffer = resource("structuredBuffer", "read", 1);
        let globals = [
            parameter("a", 4, SCALAR),
            numbered("b", Class::Descriptor, 1, &buffer),
        ];
        let locals = [
            parameter("k", 0, SCALAR),
            numbered("mine", Class::Descriptor, 0, &buffer),
        ];
        let lines = [
            "set a = 5".to_string(),
            "set k = 6".to_string(),
            format!("set mine = {BUFFER}"),
        ];
        let lines = lines.map(|line| format!("//TEST_INPUT: {line}")).join("\n");
        let memory = on_vulkan(&globals, &locals, &lines);
        assert_eq!(memory.blocks[GLOBALS], [0, 0, 0, 0, 5, 0, 0, 0]);
        assert_eq!(memory.blocks[PARAMETERS], [6, 0, 0, 0]);
        // The entry point goes on behind the global parameters.
        assert_eq!(descriptors(&memory), [(0, 2, 0), (0, 0, 0)]);
        let last = memory.slots.last().unwrap();
        assert_eq!(
            (last.place, &last.target),
            (Place::Constants, &Target::Block(PARAMETERS))
        );
    }

    #[test]
    fn the_counter_of_a_buffer_is_the_next_descriptor() {
        let buffer = resource("structuredBuffer", "append", 2);
        let added = numbered("added", Class::Descriptor, 4, &buffer);
        let lines = "//TEST_INPUT: set added = ubuffer(data=[0 0], stride=4, counter=1)";
        let memory = on_vulkan(&[added], &[], lines);
        assert_eq!(descriptors(&memory)[..2], [(0, 4, 0), (0, 5, 0)]);
        assert_eq!(memory.slots[1].target, Target::Block(3));
        assert_eq!(memory.blocks[3], [1, 0, 0, 0]);
    }

    #[test]
    fn a_handle_in_memory_is_the_number_of_a_descriptor_and_a_pointer_is_an_address() {
        let handle = r#"{"kind": "vector", "elementCount": 2, "elementType": {"kind": "scalar", "scalarType": "uint32"}, "sizes": [{"kind": "uniform", "value": 8}]}"#;
        let pointer = r#"{"kind": "pointer", "valueType": "float", "sizes": [{"kind": "uniform", "value": 8}]}"#;
        let number = r#"{"kind": "scalar", "scalarType": "uint64", "sizes": [{"kind": "uniform", "value": 8}]}"#;
        let globals = [
            parameter("a", 0, handle),
            parameter("s", 8, handle),
            parameter("b", 16, handle),
            parameter("p", 24, pointer),
            parameter("n", 32, number),
        ];
        let lines = [
            format!("set a = {BUFFER}"),
            "set s = Sampler".to_string(),
            format!("set b = {BUFFER}"),
            format!("set p = {BUFFER}"),
            format!("set n = {BUFFER}"),
        ];
        let lines = lines.map(|line| format!("//TEST_INPUT: {line}")).join("\n");
        let memory = on_vulkan(&globals, &[], &lines);
        assert_eq!(descriptors(&memory)[..3], [(7, 2, 0), (7, 0, 0), (7, 2, 1)]);
        let mut wanted = [0; 40];
        wanted[16] = 1;
        assert_eq!(memory.blocks[GLOBALS], wanted);
        let links = memory.links.iter().map(|link| link.offset);
        assert_eq!(links.collect::<Vec<_>>(), [24, 32]);
    }

    #[test]
    fn a_constant_buffer_of_which_nothing_is_set_holds_zeros() {
        let content = format!(
            r#"{{"kind": "struct", "fields": [{}], "sizes": [{{"kind": "uniform", "value": 8}}]}}"#,
            parameter("x", 4, SCALAR)
        );
        let block = format!(
            r#"{{"kind": "constantBuffer", "elementType": {content}, "containerVarLayout": {{"binding": {{"kind": "descriptorTableSlot", "index": 0}}}}, "sizes": [{{"kind": "descriptorTableSlot", "value": 1}}]}}"#
        );
        let one = numbered("one", Class::Descriptor, 1, &block);
        let two = numbered("two", Class::Descriptor, 2, &array(2, &block));
        let lines = "//TEST_INPUT: set two[1].x = 9";
        let memory = on_vulkan(&[one, two], &[], lines);
        let places = [(0, 2, 1), (0, 1, 0), (0, 2, 0), (0, 0, 0)];
        assert_eq!(descriptors(&memory), places);
        assert_eq!(memory.blocks[2], [0, 0, 0, 0, 9, 0, 0, 0]);
        assert_eq!(memory.blocks[3], [0; 8]);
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
