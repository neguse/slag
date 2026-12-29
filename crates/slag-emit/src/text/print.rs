//! Texts that a shader prints for whoever debugs it.

use super::expr::Expr;
use super::*;

impl Emitter<'_> {
    /// `args` starts with the format.
    pub(super) fn print(&mut self, args: &[Expr], types: &[Type]) -> Expr {
        let mut texts: List<Text> = List::new();
        for (a, t) in args.iter().zip(types) {
            texts.push(match t {
                // Without this, a pointer is what it points to.
                Type::Ptr { .. } => self.address(a),
                _ => a.arg(self.lang),
            });
        }
        match self.lang {
            Lang::Glsl => {
                self.extension("GL_EXT_debug_printf");
                Expr::call("debugPrintfEXT", &texts)
            }
            Lang::Hlsl => Expr::call("printf", &texts),
            Lang::Metal => {
                if types.iter().skip(1).any(|t| *t == Type::String) {
                    let help = "write the number into the format";
                    self.absent("width or precision that an argument gives for a text", help);
                }
                self.head("#include <metal_logging>");
                Expr::call("os_log_default.log", &texts)
            }
            Lang::Wgsl | Lang::Spirv | Lang::Dxil | Lang::Interp => {
                self.lacks_operation("printf");
                Expr::atom("0")
            }
        }
    }
}
