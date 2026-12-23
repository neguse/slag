//! The names that programs use for textures.
//!
//! The library has one type for all of them, whose arguments say little to whoever reads them.

use crate::world::{World, flag};
use slag_base::{List, Text, text};
use slag_ir::{Sym, TermId};

impl World {
    /// Whether a texture comes with a sampler.
    pub(crate) fn is_combined_texture(&self, t: TermId) -> bool {
        let args = self.head_read(t).map(|(_, args)| self.terms.list(args));
        let combined = args.and_then(|args| args.get(7));
        combined.is_some_and(|&n| self.terms.as_int(n) == Some(1))
    }
    /// `Texture2D` and `float4` for `_Texture<float4, __Shape2D, 0, 0, 0, 0, 0, 0, 0>`.
    ///
    /// `own` are the arguments without proofs. `None` for what has no such name, such as a texture whose shape is a parameter.
    pub(crate) fn texture_name(&self, s: Sym, own: &[TermId]) -> Option<(Text, List<TermId>)> {
        if self.sym_name(s) != "_Texture" || !self.has(s, flag::LIBRARY) {
            return None;
        }
        let &[
            of,
            shape,
            array,
            multi,
            samples,
            access,
            shadow,
            combined,
            format,
        ] = own
        else {
            return None;
        };
        let number = |t: TermId| self.terms.as_int(t);
        let is = |t: TermId| number(t).map(|n| n != 0);
        let shape = self.head_read(shape)?.0;
        let shape = self.sym_name(shape).strip_prefix("__Shape")?;
        let (is_array, is_multi) = (is(array)?, is(multi)?);
        let access = match (number(access)?, shape) {
            (0, _) => "",
            (1, _) => "RW",
            (2, "Buffer") | (3, _) => "RasterizerOrdered",
            (2, _) => "W",
            (4, _) => "Feedback",
            _ => return None,
        };
        let mut arguments = List::new();
        let is_shadow = is(shadow)?;
        if !is_shadow {
            arguments.push(of);
            if is(samples) != Some(false) || is(format) != Some(false) && shape != "Buffer" {
                arguments.push(samples);
            }
        }
        if is(format) != Some(false) {
            arguments.push(format);
        }
        let name = if shape == "Buffer" {
            text!("{access}Buffer")
        } else {
            let what = match (is(combined)?, is_shadow) {
                (true, _) => "Sampler",
                (false, true) => "DepthTexture",
                (false, false) => "Texture",
            };
            let multi = if is_multi { "MS" } else { "" };
            let array = if is_array { "Array" } else { "" };
            let shadow = if is_shadow && what == "Sampler" {
                "Shadow"
            } else {
                ""
            };
            text!("{access}{what}{shape}{multi}{array}{shadow}")
        };
        // Not every combination has a name.
        let known = self.names.lookup(&name)?;
        self.class_in_image(self.syms[s].parent, known)?;
        Some((name, arguments))
    }
}
