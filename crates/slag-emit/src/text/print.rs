//! Texts that a shader prints for whoever debugs it.

use super::expr::Expr;
use super::*;

impl Emitter<'_> {
    /// `args` starts with the format.
    pub(super) fn print(&mut self, args: &[Expr], types: &[Type]) -> Expr {
        let mut texts: List<Text> = args.iter().map(|a| a.arg(self.lang)).collect();
        match self.lang {
            Lang::Glsl => {
                self.extension("GL_EXT_debug_printf");
                Expr::call("debugPrintfEXT", &texts)
            }
            Lang::Hlsl => Expr::call("printf", &texts),
            Lang::Metal => {
                self.need_version((3, 2), "printing");
                if types.iter().skip(1).any(|t| *t == Type::String) {
                    self.unsupported("printing a string that is not the format in metal");
                }
                self.head("#include <metal_logging>");
                if let Some(format) = texts.first_mut() {
                    *format = with_short_longs(format);
                }
                Expr::call("os_log_default.log", &texts)
            }
            Lang::Wgsl | Lang::Spirv | Lang::Dxil | Lang::Interp => {
                self.lacks_operation("printf");
                Expr::atom("0")
            }
        }
    }
}

/// Metal compares the format with the types of the arguments, and its `long` has 64 bits, for which other targets write `ll`.
fn with_short_longs(format: &str) -> Text {
    let mut out = Text::new();
    let mut inside = false;
    let mut last = ' ';
    for c in format.chars() {
        let is_second = inside && c == 'l' && last == 'l';
        if !is_second {
            out.push(c);
        }
        inside = match (inside, c) {
            (false, '%') => true,
            (true, '-' | '+' | ' ' | '#' | '.' | 'l' | '0'..='9') => true,
            _ => false,
        };
        last = c;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::with_short_longs;

    #[test]
    fn only_the_length_of_a_number_is_shortened() {
        assert_eq!(
            with_short_longs("all %% ll %-4lld, %llx%ld%d ll").as_str(),
            "all %% ll %-4ld, %lx%ld%d ll"
        );
    }
}
