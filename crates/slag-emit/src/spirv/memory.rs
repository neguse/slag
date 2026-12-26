//! What loads and stores say about the memory that they use.
//!
//! SPIR-V has two models of memory.
//! In the older one, a whole variable is coherent or not, and barriers see every access to memory that threads share.
//! Only the model of Vulkan can name the threads that see a single access, so a module gets it when a program does that.
//! There, a barrier sees only accesses that are not private, so every access to shared memory has to say that it is not.

use super::emit::Emitter;
use super::func::{Body, Place};
use super::names::{capability, memory_access, memory_semantics, storage_class};
use core::iter;
use slag_base::*;
use slag_ir::*;

/// What an instruction that loads or stores says.
#[derive(Clone, Copy, Default, Debug)]
pub struct Access {
    pub flags: u16,
    pub told: MemoryUse,
}

impl Access {
    /// For a [`Op::Load`] or [`Op::Store`].
    pub fn of(i: &Inst) -> Access {
        Access {
            flags: i.flags,
            told: MemoryUse::from_bits(i.data),
        }
    }
    /// For the other instructions that use memory.
    pub fn flags(flags: u16) -> Access {
        Access {
            flags,
            ..Access::default()
        }
    }
}

impl Emitter<'_> {
    /// Chooses the model of Vulkan when some access names the threads that see it, or when the host wants it.
    /// Cooperative vectors and matrices exist only together with it.
    pub fn choose_memory_model(&mut self) {
        let m = self.m;
        let names_threads = |i: &Inst| {
            matches!(
                i.op,
                Op::Load
                    | Op::Store
                    | Op::CoopLoad
                    | Op::CoopStore
                    | Op::CoopMatLoad
                    | Op::CoopMatStore
            ) && MemoryUse::from_bits(i.data).scope.is_some()
        };
        let mut funcs = m.funcs.iter().filter(|(f, _)| self.funcs[*f].stages != 0);
        let used = funcs.find_map(|(_, f)| {
            let b = &f.body;
            let insts = b.order.as_slice().iter().map(|&i| &b.insts[i]);
            let users = insts.filter(|i| {
                let mut results = i.results.iter();
                // Some give nothing, and all that they take can be constants.
                i.op.is_cooperative()
                    || names_threads(i)
                    || results.any(|v| self.is_cooperative(b.values[v]))
            });
            let mut places = users.map(|i| i.loc);
            let first = places.next()?;
            let known = |at: &Loc| *at != Loc::NONE;
            Some(
                iter::once(first)
                    .chain(places)
                    .find(known)
                    .unwrap_or(f.span.start),
            )
        });
        if used.is_some() || self.options.has_vulkan_memory || self.blocks_want_vulkan_memory() {
            self.has_vulkan_memory = true;
            self.loc = used.unwrap_or(self.loc);
            if self.need((1, 3), "the memory model of Vulkan") {
                self.capability(capability::VulkanMemoryModel);
                // Without it, no access or atomic instruction may concern all threads of the device.
                self.capability(capability::VulkanMemoryModelDeviceScope);
            }
        }
    }
    /// Whether a type is a cooperative vector or matrix. A value of a larger type comes to use only through its parts.
    fn is_cooperative(&self, ty: TypeId) -> bool {
        let t = match self.m.ty(ty) {
            Type::Ptr { to, .. } => self.m.ty(to),
            t => t,
        };
        matches!(t, Type::CoopVec { .. } | Type::CoopMat { .. })
    }
    /// What a barrier has to say so that it concerns the accesses of other threads.
    pub fn barrier_order(&self) -> u32 {
        match self.has_vulkan_memory {
            true => memory_semantics::MakeAvailable | memory_semantics::MakeVisible,
            false => 0,
        }
    }
}

impl Body<'_, '_> {
    /// What a load or store says about the memory, after its operands.
    pub fn access(&mut self, p: &Place, a: Access, is_load: bool) -> List<u32> {
        let mut a = a;
        if p.class == storage_class::PhysicalStorageBuffer && a.told.align.is_none() {
            a.told.align = Some(self.e.scalar_align(p.to));
        }
        self.told_access(p.class, a, is_load)
    }
    /// The same for memory of a class, with the alignment that the access itself tells.
    pub fn told_access(&mut self, class: u32, a: Access, is_load: bool) -> List<u32> {
        let coherent = a.flags & flags::COHERENT != 0;
        let mut words = self.shared_access(class, coherent, a.told.scope, is_load);
        if let Some(align) = a.told.align {
            if words.is_empty() {
                words.push(0);
            }
            words[0] |= memory_access::Aligned;
            // The operands have the order of the bits, and that of the alignment is the lowest one here.
            words.insert(1, align);
        }
        words
    }
    /// The same without an alignment, for memory of a class.
    pub fn shared_access(
        &mut self,
        class: u32,
        coherent: bool,
        scope: Option<Scope>,
        is_load: bool,
    ) -> List<u32> {
        let is_shared = matches!(
            class,
            storage_class::StorageBuffer
                | storage_class::PhysicalStorageBuffer
                | storage_class::Workgroup
                | storage_class::Uniform
        );
        if !self.e.has_vulkan_memory || !is_shared {
            return List::new();
        }
        let private = memory_access::NonPrivatePointer;
        // This is how far a coherent variable reaches in the older model.
        let scope = scope.or(coherent.then_some(Scope::QueueFamily));
        let Some(scope) = scope else {
            return List::from([private]);
        };
        let scope = self.e.scope(scope);
        let seen = match is_load {
            true => memory_access::MakePointerVisible,
            false => memory_access::MakePointerAvailable,
        };
        List::from([private | seen, scope])
    }
}
