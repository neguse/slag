//! How the interpreter runs a program for another target.
//!
//! A program can ask which target it is for, and the bytes of its buffers lie by the rules of that target.
//! So the interpreter gives the results of the target only if it does both the same way.

use crate::CodeTarget;
use slag_interp::Memory;
use slag_ir::{Lang, Need, Platform, Rules, Space};
use slag_layout::rules::Family;

impl CodeTarget {
    /// The interpreter as a target of its own. It has the rules of a C compiler, and `raw` for types in raw buffers: [`Rules::Std430`], or [`Rules::Scalar`].
    pub fn interpreter(raw: Rules) -> CodeTarget {
        let mut t = CodeTarget::new(Platform::new(Lang::Interp));
        t.layout.platform.storage_rules = (raw == Rules::Std430).then_some(raw);
        t
    }
    /// What another target has for whom the interpreter runs the program.
    pub(crate) fn stands_for(&self) -> Option<Need> {
        (self.layout.platform.lang != Lang::Interp).then(|| self.offers())
    }
    /// How the program shares memory with the host.
    pub(crate) fn memory(&self) -> Memory {
        let platform = &self.layout.platform;
        let usual = Memory {
            raw: match platform.storage_rules {
                Some(Rules::Std430) => Rules::Std430,
                _ => Rules::Scalar,
            },
            ..Memory::default()
        };
        if platform.lang == Lang::Interp {
            return usual;
        }
        let family = Family::of(platform.lang);
        Memory {
            constants: family.constant(Rules::Target, &self.layout).rules(),
            elements: family.structured(Rules::Target, &self.layout).rules(),
            pointees: family.pointee(Space::Device, &self.layout).rules(),
            filler: platform.lang.filler(),
            ..usual
        }
    }
    /// The platform by which the host finds the places of the parameters.
    pub(crate) fn platform_to_run(&self) -> Platform {
        let memory = self.memory();
        let mut platform = Platform::new(Lang::Interp);
        platform.constant_rules = Some(memory.constants);
        platform.storage_rules = Some(memory.elements);
        platform
    }
}
