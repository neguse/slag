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
                    *format = as_metal_wants(format, types.get(1..).unwrap_or_default());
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

/// Metal compares the format with the types of the arguments.
///
/// Its `long` has 64 bits, for which other targets write `ll`.
/// A vector needs the length of its elements, `hl` for 32 bits, because nothing makes them wider on the way as it does with a single number.
fn as_metal_wants(format: &str, types: &[Type]) -> Text {
    let mut out = Text::new();
    let mut rest = format.chars().peekable();
    let mut types = types.iter();
    while let Some(c) = rest.next() {
        out.push(c);
        if c != '%' {
            continue;
        }
        while let Some(c) = rest.next_if(|c| matches!(c, '-' | '+' | ' ' | '#' | '.' | '0'..='9')) {
            out.push(c);
        }
        if rest.next_if_eq(&'%').is_some() {
            out.push('%');
            continue;
        }
        let ty = types.next();
        let is_vector = rest.next_if_eq(&'v').is_some();
        if is_vector {
            out.push('v');
            while let Some(c) = rest.next_if(char::is_ascii_digit) {
                out.push(c);
            }
        }
        let mut length = Text::new();
        while let Some(c) = rest.next_if(|c| matches!(c, 'h' | 'l')) {
            length.push(c);
        }
        out.push_str(match ty {
            Some(Type::Vector(s, _)) if is_vector => match s.bits() {
                8 => "hh",
                16 => "h",
                64 => "l",
                _ => "hl",
            },
            _ if length.as_str() == "ll" => "l",
            _ => length.as_str(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_length_of_a_number_changes() {
        let long = Type::Scalar(Scalar::I64);
        let types = [long, long, long, Type::Scalar(Scalar::I32)];
        assert_eq!(
            as_metal_wants("all %% ll %-4lld, %llx%ld%d ll", &types).as_str(),
            "all %% ll %-4ld, %lx%ld%d ll"
        );
    }

    #[test]
    fn a_vector_says_how_long_its_elements_are() {
        let types = [
            Type::Scalar(Scalar::F32),
            Type::Vector(Scalar::F32, 4),
            Type::Vector(Scalar::U16, 2),
            Type::Vector(Scalar::U64, 3),
            Type::Vector(Scalar::U8, 2),
        ];
        assert_eq!(
            as_metal_wants("%f %1.2v4f %%v2 %v2u %v3lu %v2hhx v4", &types).as_str(),
            "%f %1.2v4hlf %%v2 %v2hu %v3lu %v2hhx v4"
        );
    }
}
