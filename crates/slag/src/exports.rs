//! The functions with `export` that a library has besides its entry points.

use crate::{CodeTarget, Front, load};
use slag_base::{Diag, Diags, List, Stop, text};
use slag_expand::Export;
use slag_ir::{Lang, Offer, Stage, TermId};
use slag_sema::EntryPoint;
use slag_sema::world::flag;

impl Front {
    /// The functions that the code for a target gives to others. Reports those that it cannot have.
    ///
    /// SPIR-V for a device has nothing that a function could be called by, and pipelines take shaders without a library.
    pub(crate) fn exports(
        &mut self,
        target: &CodeTarget,
        offer: &Offer,
    ) -> Result<List<Export>, Stop> {
        let mut out = List::new();
        let lang = target.layout.platform.lang;
        // A file of GLSL has one `main`, so its entry points are apart in a library too. Each file has the functions then.
        let is_split = target.separate && lang != Lang::Glsl;
        if !target.library || is_split || target.only_layout || lang == Lang::Spirv {
            return Ok(out);
        }
        for m in self.main.clone() {
            for s in self.world.run(|w| load::functions(w, m, 0))? {
                let w = &mut self.world;
                if !w.has(s, flag::EXPORT) || w.decl(s).body.is_none() {
                    continue;
                }
                let func = w.run(|w| w.entry_ref(s))?;
                // Such a function has no code until somebody calls it with arguments.
                if w.terms.has_params(func) {
                    continue;
                }
                if lang == Lang::Dxil {
                    let what = text!("the exported function '{}' in DXIL", w.sym_name(s));
                    let help = "compile the library to HLSL, or let a function with '[shader(...)]' call this one";
                    w.diags
                        .push(Diag::unsupported(w.syms[s].span, what).help(help));
                    continue;
                }
                let stages = self.stages_of(func, offer)?;
                out.push(Export { func, stages });
            }
        }
        Ok(out)
    }
    /// The stages in which a target has everything that a function uses, as bits. Says what is missing if there is none.
    fn stages_of(&mut self, func: TermId, offer: &Offer) -> Result<u32, Stop> {
        let before = self.new_messages();
        let mut stages = 0;
        let mut missing = Diags::new();
        for &stage in Stage::ALL {
            let e = EntryPoint {
                func,
                stage,
                shader: None,
            };
            self.world.run(|w| w.check_entry_needs(e, offer, false))?;
            let found = self.new_messages();
            if !found.has_errors() {
                stages |= 1 << stage as u32;
            } else if stage == Stage::Compute {
                // Where no stage fits, one of them is enough to say why.
                missing = found;
            }
        }
        self.world.diags = before;
        if stages == 0 {
            self.world.diags.append(&mut missing);
        }
        Ok(stages)
    }
}
