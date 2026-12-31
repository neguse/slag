//! What the host gives to a shader and gets back.

use crate::scene::{Placed, Scene};
use crate::texture::{Image, Sampler};
use slag_base::{List, Map};
use slag_ir::GlobalId;

/// A resource, as it is written into the memory of parameters and buffers or beside it. Zero means that nothing is bound.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Handle(pub u64);

impl Handle {
    /// A texture and a sampler for a parameter that holds both in one.
    pub fn with_sampler(self, sampler: Handle) -> Handle {
        Handle(self.0 & u32::MAX as u64 | sampler.0 << 32)
    }
}

/// Bytes that shaders read and write, for constant, structured and raw buffers.
#[derive(Clone, Debug, Default)]
pub struct Buffer {
    pub bytes: List<u8>,
    /// The hidden counter of a structured buffer.
    pub counter: u32,
    /// The resources in it that have no bytes, by the numbers that [`slag_layout::Bound`] gives them.
    pub bound: Map<u32, Handle>,
}

/// What the host has given for one parameter.
#[derive(Clone, Debug, Default)]
struct Param {
    bytes: List<u8>,
    bound: Map<u32, Handle>,
}

#[derive(Clone, Debug)]
pub(crate) enum Resource {
    Buffer(Buffer),
    Image(Image),
    Sampler(Sampler),
    Scene(Placed),
}

/// Everything that is bound while a shader runs. Buffers and images keep what the shader wrote.
///
/// The memory of each parameter, and of each buffer, lies as [`slag_layout`] says with the options with which the program was made.
/// The program asks there too, so there is no second description of these places.
/// Where that gives bytes to a resource, the first 8 of them hold its [`Handle`]. Where it does not, the resource has a number, and [`Host::bind_number`] takes it.
/// Without options of a target the layout is that of a C compiler for a 64-bit machine, in which buffers take 16 bytes and other resources 8.
#[derive(Clone, Debug, Default)]
pub struct Host {
    resources: List<Resource>,
    params: Map<GlobalId, Param>,
    constants: Map<u32, u64>,
}

impl Host {
    pub fn new() -> Host {
        Host::default()
    }
    fn add(&mut self, r: Resource) -> Handle {
        self.resources.push(r);
        Handle(self.resources.len() as u64)
    }
    pub fn add_buffer(&mut self, bytes: &[u8]) -> Handle {
        let bytes = List::from(bytes);
        self.add(Resource::Buffer(Buffer {
            bytes,
            ..Buffer::default()
        }))
    }
    pub fn add_image(&mut self, image: Image) -> Handle {
        self.add(Resource::Image(image))
    }
    pub fn add_sampler(&mut self, sampler: Sampler) -> Handle {
        self.add(Resource::Sampler(sampler))
    }
    /// For an acceleration structure. An instance of a model that the scene does not have shows nothing.
    pub fn add_scene(&mut self, scene: Scene) -> Handle {
        self.add(Resource::Scene(Placed::new(scene)))
    }
    /// The memory of a parameter, for a host that fills it in. It is as long as what has been written so far.
    pub fn param_memory(&mut self, param: GlobalId) -> &mut List<u8> {
        &mut self.params.get_or_insert_with(param, Param::default).bytes
    }
    /// Writes into the memory of a parameter, which grows as needed.
    pub fn set(&mut self, param: GlobalId, offset: usize, bytes: &[u8]) {
        let memory = self.param_memory(param);
        let end = offset + bytes.len();
        if memory.len() < end {
            memory.resize(end, 0);
        }
        memory[offset..end].copy_from_slice(bytes);
    }
    /// Binds a resource to a parameter, or to the place in it that lies `offset` bytes from its start.
    pub fn bind(&mut self, param: GlobalId, offset: usize, resource: Handle) {
        self.set(param, offset, &resource.0.to_le_bytes());
    }
    /// Binds a resource that has no bytes to the place in a parameter with this number.
    pub fn bind_number(&mut self, param: GlobalId, number: u32, resource: Handle) {
        let p = self.params.get_or_insert_with(param, Param::default);
        p.bound.insert(number, resource);
    }
    /// Replaces the value of a specialization constant. The bits are those of [`slag_ir::Scalar::wrap`].
    pub fn specialize(&mut self, number: u32, bits: u64) {
        self.constants.insert(number, bits);
    }
    /// What [`Host::specialize`] has set.
    pub fn constant(&self, number: u32) -> Option<u64> {
        self.constants.get(&number).copied()
    }
    pub fn buffer(&self, h: Handle) -> Option<&Buffer> {
        match self.resource(h)? {
            Resource::Buffer(b) => Some(b),
            _ => None,
        }
    }
    pub fn buffer_mut(&mut self, h: Handle) -> Option<&mut Buffer> {
        match self.resource_mut(h)? {
            Resource::Buffer(b) => Some(b),
            _ => None,
        }
    }
    pub fn image(&self, h: Handle) -> Option<&Image> {
        match self.resource(h)? {
            Resource::Image(i) => Some(i),
            _ => None,
        }
    }
    pub fn image_mut(&mut self, h: Handle) -> Option<&mut Image> {
        match self.resource_mut(h)? {
            Resource::Image(i) => Some(i),
            _ => None,
        }
    }
    pub(crate) fn sampler(&self, h: Handle) -> Option<&Sampler> {
        match self.resource(h)? {
            Resource::Sampler(s) => Some(s),
            _ => None,
        }
    }
    pub(crate) fn scene(&self, h: Handle) -> Option<&Placed> {
        match self.resource(h)? {
            Resource::Scene(s) => Some(s),
            _ => None,
        }
    }
    /// The address of the first byte of a buffer, for shaders that use pointers, or of an acceleration structure.
    pub fn address(&self, h: Handle) -> u64 {
        (h.0 & u32::MAX as u64) << 32
    }
    fn index(h: Handle) -> Option<usize> {
        (h.0 & u32::MAX as u64).checked_sub(1).map(|i| i as usize)
    }
    fn resource(&self, h: Handle) -> Option<&Resource> {
        self.resources.get(Host::index(h)?)
    }
    fn resource_mut(&mut self, h: Handle) -> Option<&mut Resource> {
        self.resources.get_mut(Host::index(h)?)
    }
    pub(crate) fn param(&self, g: GlobalId) -> Option<&List<u8>> {
        self.params.get(&g).map(|p| &p.bytes)
    }
    pub(crate) fn bound(&self, g: GlobalId) -> Option<&Map<u32, Handle>> {
        self.params.get(&g).map(|p| &p.bound)
    }
    pub(crate) fn param_mut(&mut self, g: GlobalId) -> Option<&mut List<u8>> {
        self.params.get_mut(&g).map(|p| &mut p.bytes)
    }
}
