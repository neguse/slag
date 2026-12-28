//! A module that is being written: its sections, its ids, and what it asks of the device.

use super::asm::push_string;
use super::names::{capability, op};
use super::{HEADER, MAGIC};
use crate::text::names::{LONGEST, is_word_of_metal};
use slag_base::{List, Map, Set, Text, text};
use slag_ir::spirv;
use slag_ir::spirv::grammar::CAPABILITIES;

/// A version that a feature needs and the target does not allow.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lacking(pub (u8, u8));

/// Appends one instruction. Fails when it has more words than its first word can count.
fn put(section: &mut List<u32>, op: u16, words: &[u32]) -> bool {
    let len = words.len() + 1;
    if len > 0xffff {
        return false;
    }
    section.push((len as u32) << 16 | op as u32);
    section.extend_from_slice(words);
    true
}

/// The same instructions without those that say again what another one has said.
fn without_twins(section: &[u32]) -> List<u32> {
    let mut seen = Set::new();
    let mut out = List::new();
    let mut rest = section;
    while let Some(&first) = rest.first() {
        let (inst, after) = rest.split_at((first >> 16).max(1) as usize);
        if seen.insert(inst) {
            out.extend_from_slice(inst);
        }
        rest = after;
    }
    out
}

/// The parts of a module, in the order in which the specification wants them.
#[derive(Default)]
pub struct Sections {
    pub entries: List<u32>,
    pub modes: List<u32>,
    pub strings: List<u32>,
    pub names: List<u32>,
    pub annotations: List<u32>,
    pub declarations: List<u32>,
    pub functions: List<u32>,
}

/// The first version that an extension works with. Only some of them ask for one.
fn since(extension: &str) -> (u8, u8) {
    match extension {
        "SPV_KHR_vulkan_memory_model" | "SPV_QCOM_cooperative_matrix_conversion" => (1, 3),
        "SPV_KHR_workgroup_memory_explicit_layout"
        | "SPV_KHR_opacity_micromap"
        | "SPV_AMDX_multi_level_acceleration_structure"
        | "SPV_EXT_mesh_shader"
        | "SPV_NV_shader_invocation_reorder"
        | "SPV_EXT_shader_invocation_reorder"
        | "SPV_NV_cluster_acceleration_structure"
        | "SPV_NV_linear_swept_spheres"
        | "SPV_QCOM_image_processing"
        | "SPV_QCOM_image_processing2" => (1, 4),
        _ => (1, 0),
    }
}

pub struct Writer {
    ceiling: (u8, u8),
    /// The newest version that is no reason to look for another way.
    usual: (u8, u8),
    version: (u8, u8),
    ids: u32,
    capabilities: List<u32>,
    extensions: List<Text>,
    sets: List<(Text, u32)>,
    pub sections: Sections,
    /// Declarations that have to exist only once, by their words without the result.
    known: Map<List<u32>, u32>,
    strings: Map<List<u32>, u32>,
    /// The names of functions so far, for `unique`.
    functions: Map<Text, u32>,
    /// The names of structs so far, for `unique`.
    structs: Map<Text, u32>,
    /// The program itself has written annotations or execution modes, so some of them may be there twice.
    pub has_twins: bool,
    /// Set when an instruction did not fit its format. The module is unusable then.
    pub overflow: bool,
    /// How many words have been written, and how many there may be.
    words: usize,
    most: usize,
}

/// A name that nothing in `given` has yet. The number is the one that the disassembler would show.
///
/// `given` says for each name which number comes next.
fn unique(given: &mut Map<Text, u32>, name: &str) -> Text {
    if name.is_empty() {
        return Text::new();
    }
    let Some(&next) = given.get(name) else {
        given.insert(name.into(), 0);
        return name.into();
    };
    let mut n = next;
    loop {
        let new = text!("{name}_{n}");
        n += 1;
        if !given.contains_key(&new) {
            given.insert(name.into(), n);
            given.insert(new.clone(), 0);
            return new;
        }
    }
}

/// The part of a name that is kept, as in the other outputs. Each value has one, and nothing depends on it.
fn short(name: &str) -> &str {
    let mut end = name.len().min(LONGEST);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    &name[..end]
}

impl Writer {
    /// `chosen` is the newest version that the host allows, or zero when it does not say. `most` is how many bytes the module may have.
    pub fn new(chosen: (u8, u8), most: usize) -> Writer {
        // What is newer than the usual version is found on fewer devices than the extension that it comes from.
        let (ceiling, usual) = match chosen {
            (0, 0) => ((1, 6), (1, 5)),
            chosen => (chosen, chosen),
        };
        Writer {
            ceiling,
            usual,
            version: (1, 0),
            ids: 0,
            capabilities: List::from([capability::Shader]),
            extensions: List::new(),
            sets: List::new(),
            sections: Sections::default(),
            known: Map::new(),
            strings: Map::new(),
            functions: Map::new(),
            structs: Map::new(),
            has_twins: false,
            overflow: false,
            words: 0,
            most: most / size_of::<u32>(),
        }
    }
    /// Whether there are more words than there may be. Then the module ends anywhere, and nobody may see it.
    pub fn is_full(&self) -> bool {
        self.words > self.most
    }
    pub fn id(&mut self) -> u32 {
        self.ids += 1;
        self.ids
    }
    /// Whether code may use what a version has when there is something else for older ones. Asking does not raise the version of the module.
    pub fn prefers(&self, version: (u8, u8)) -> bool {
        version <= self.usual
    }
    pub fn ceiling(&self) -> (u8, u8) {
        self.ceiling
    }
    /// The version that the module needs so far.
    pub fn version(&self) -> (u8, u8) {
        self.version
    }
    pub fn need(&mut self, version: (u8, u8)) -> Result<(), Lacking> {
        if version > self.ceiling {
            return Err(Lacking(version));
        }
        self.version = self.version.max(version);
        Ok(())
    }
    /// Makes something available that a version has by itself, and for older ones an extension if this is not empty.
    ///
    /// A version that the host chose is better than an extension: the host has promised the version, but not the extension.
    pub fn need_either(&mut self, version: (u8, u8), extension: &str) -> Result<(), Lacking> {
        if extension.is_empty() || self.prefers(version) || version <= self.version {
            return self.need(version);
        }
        self.extension(extension)
    }
    pub fn extension(&mut self, name: &str) -> Result<(), Lacking> {
        self.need(since(name))?;
        if !self.extensions.iter().any(|e| &**e == name) {
            self.extensions.push(name.into());
        }
        Ok(())
    }
    /// Declares a capability, and what makes it available.
    pub fn capability(&mut self, c: u32) -> Result<(), Lacking> {
        if self.capabilities.contains(&c) {
            return Ok(());
        }
        let row = CAPABILITIES.iter().find(|r| r.0 as u32 == c);
        let (core, extension) = row.map_or((10, ""), |r| (r.1, spirv::name(r.2)));
        self.need_either((core / 10, core % 10), extension)?;
        self.capabilities.push(c);
        Ok(())
    }
    /// The same for a capability that several extensions have, when not the first of them is the one that devices know.
    pub fn capability_by(&mut self, c: u32, extension: &'static str) -> Result<(), Lacking> {
        self.extension(extension)?;
        if !self.capabilities.contains(&c) {
            self.capabilities.push(c);
        }
        Ok(())
    }
    pub fn capabilities(&self) -> &[u32] {
        &self.capabilities
    }
    pub fn has_capability(&self, c: u32) -> bool {
        self.capabilities.contains(&c)
    }
    /// An imported set of instructions.
    pub fn set(&mut self, name: &str) -> u32 {
        if let Some(s) = self.sets.iter().find(|s| &*s.0 == name) {
            return s.1;
        }
        let id = self.id();
        self.sets.push((name.into(), id));
        id
    }
    /// Appends an instruction to the section that `at` picks.
    pub fn put(
        &mut self,
        at: impl FnOnce(&mut Sections) -> &mut List<u32>,
        op: u16,
        words: &[u32],
    ) {
        self.words += words.len() + 1;
        self.overflow |= !put(at(&mut self.sections), op, words);
    }
    /// The first mode of an entry point for which a test holds. The test gets the mode and its operands.
    pub fn other_mode(&self, func: u32, test: impl Fn(&[u32]) -> bool) -> Option<u32> {
        let mut rest = &self.sections.modes[..];
        while let Some(&first) = rest.first() {
            let (inst, after) = rest.split_at((first >> 16).max(3) as usize);
            if inst[1] == func && test(&inst[2..]) {
                return Some(inst[2]);
            }
            rest = after;
        }
        None
    }
    /// The same for code that is not in its section yet.
    pub fn put_in(&mut self, code: &mut List<u32>, op: u16, words: &[u32]) {
        self.words += words.len() + 1;
        self.overflow |= !put(code, op, words);
    }
    /// Declares a type (without `ty`) or a constant that has no equal yet.
    pub fn declare(&mut self, op: u16, ty: Option<u32>, words: &[u32]) -> u32 {
        let mut key = List::from([op as u32, ty.unwrap_or(0)]);
        key.extend_from_slice(words);
        if let Some(&id) = self.known.get(&key) {
            return id;
        }
        let id = self.declare_new(op, ty, words);
        self.known.insert(key, id);
        id
    }
    /// Declares something that is not the same as its equals, such as a variable or a type that gets decorations.
    pub fn declare_new(&mut self, op: u16, ty: Option<u32>, words: &[u32]) -> u32 {
        let id = self.id();
        self.declare_as(id, op, ty, words);
        id
    }
    /// Declares something under an id that is already in use.
    pub fn declare_as(&mut self, id: u32, op: u16, ty: Option<u32>, words: &[u32]) {
        let mut all = List::with_capacity(words.len() + 2);
        all.extend(ty);
        all.push(id);
        all.extend_from_slice(words);
        self.put(|s| &mut s.declarations, op, &all);
    }
    pub fn decorate(&mut self, id: u32, decoration: u32, words: &[u32]) {
        let mut all = List::from([id, decoration]);
        all.extend_from_slice(words);
        self.put(|s| &mut s.annotations, op::Decorate, &all);
    }
    /// The same with a value that is an id.
    pub fn decorate_id(&mut self, id: u32, decoration: u32, value: u32) {
        let words = [id, decoration, value];
        self.put(|s| &mut s.annotations, op::DecorateId, &words);
    }
    pub fn decorate_string(&mut self, id: u32, decoration: u32, value: &str) {
        // The instruction came with version 1.4, and what is said about a semantic with this extension.
        if self.version < (1, 4) {
            _ = self.extension("SPV_GOOGLE_hlsl_functionality1");
        }
        let mut all = List::from([id, decoration]);
        push_string(&mut all, value);
        self.put(|s| &mut s.annotations, op::DecorateString, &all);
    }
    pub fn decorate_member(&mut self, id: u32, member: u32, decoration: u32, words: &[u32]) {
        let mut all = List::from([id, member, decoration]);
        all.extend_from_slice(words);
        self.put(|s| &mut s.annotations, op::MemberDecorate, &all);
    }
    pub fn name(&mut self, id: u32, name: &str) {
        if !name.is_empty() {
            let mut all = List::from([id]);
            push_string(&mut all, short(name));
            self.put(|s| &mut s.names, op::Name, &all);
        }
    }
    /// Names a function or something in it.
    ///
    /// Such names are only for people, but SPIRV-Cross writes them into Metal's language, where `this` or `level` cannot name a value.
    /// They get a number there, as all names have in the other outputs.
    pub fn name_code(&mut self, id: u32, name: &str) {
        if is_word_of_metal(name) {
            self.name(id, &text!("{name}_0"));
        } else {
            self.name(id, name);
        }
    }
    /// Names a function that is no entry point.
    ///
    /// Two functions can have the same name, but SPIRV-Cross takes structs that look the same for one type and then tells the functions apart no more.
    pub fn name_function(&mut self, id: u32, name: &str) {
        if is_word_of_metal(name) {
            self.functions.get_or_insert_with(name.into(), || 0);
        }
        let name = unique(&mut self.functions, short(name));
        self.name(id, &name);
    }
    /// Names a struct.
    ///
    /// SPIRV-Cross declares what an address leads to by its first name, and silently takes the wrong one of two structs that share it.
    pub fn name_struct(&mut self, id: u32, name: &str) {
        let name = unique(&mut self.structs, short(name));
        self.name(id, &name);
    }
    pub fn name_member(&mut self, id: u32, member: u32, name: &str) {
        if !name.is_empty() {
            let mut all = List::from([id, member]);
            push_string(&mut all, short(name));
            self.put(|s| &mut s.names, op::MemberName, &all);
        }
    }
    pub fn string(&mut self, text: &str) -> u32 {
        let mut words = List::new();
        push_string(&mut words, text);
        if let Some(&id) = self.strings.get(&words) {
            return id;
        }
        let id = self.id();
        let mut all = List::from([id]);
        all.extend_from_slice(&words);
        self.put(|s| &mut s.strings, op::String, &all);
        self.strings.insert(words, id);
        id
    }
    /// The finished binary.
    pub fn finish(mut self, addressing: u32, memory: u32) -> List<u32> {
        let mut out = List::from([
            MAGIC,
            (self.version.0 as u32) << 16 | (self.version.1 as u32) << 8,
            0,
            self.ids + 1,
            0,
        ]);
        debug_assert!(out.len() == HEADER);
        self.capabilities.sort_unstable();
        self.extensions.sort_unstable();
        for c in &self.capabilities {
            put(&mut out, op::Capability, &[*c]);
        }
        for e in &self.extensions {
            let mut words = List::new();
            push_string(&mut words, e);
            put(&mut out, op::Extension, &words);
        }
        for (name, id) in &self.sets {
            let mut words = List::from([*id]);
            push_string(&mut words, name);
            put(&mut out, op::ExtInstImport, &words);
        }
        put(&mut out, op::MemoryModel, &[addressing, memory]);
        if self.capabilities.contains(&capability::BindlessTextureNV) {
            // The numbers of textures and samplers have this many bits.
            put(&mut out, op::SamplerImageAddressingModeNV, &[64]);
        }
        let mut s = self.sections;
        if self.has_twins {
            s.annotations = without_twins(&s.annotations);
            s.modes = without_twins(&s.modes);
        }
        for part in [
            s.entries,
            s.modes,
            s.strings,
            s.names,
            s.annotations,
            s.declarations,
            s.functions,
        ] {
            out.extend_from_slice(&part);
        }
        out
    }
}
