//! Code as an array for a program in C or C++.

/// What the elements of the array are.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Style {
    /// No array, only the code.
    #[default]
    None,
    /// A text for text, and what suits the code otherwise.
    Fitting,
    Text,
    /// A text with any bytes in it.
    BinaryText,
    Bytes(usize),
}

impl Style {
    pub const NAMES: [(&'static str, Style); 8] = [
        ("none", Style::None),
        ("default", Style::Fitting),
        ("text", Style::Text),
        ("binary-text", Style::BinaryText),
        ("u8", Style::Bytes(1)),
        ("u16", Style::Bytes(2)),
        ("u32", Style::Bytes(4)),
        ("u64", Style::Bytes(8)),
    ];
}

/// How the code is written into a file for C.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Embed {
    pub style: Style,
    pub name: Option<String>,
}

/// Lines get about this long. Editors and compilers have trouble with one line for everything.
const WIDTH: usize = 116;
const INDENT: &str = "    ";

/// What the code is, which decides about its form when the command line does not.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Content {
    Text,
    /// Numbers of 32 bits, as in SPIR-V.
    Words,
    Bytes,
}

impl Embed {
    /// The name of the file. Compilers and people know a header by its ending.
    pub fn path(&self, path: &str) -> String {
        let ending = path.rsplit_once('.').map_or("", |(_, e)| e);
        let is_header = ["h", "hpp", "hxx", "h++", "hh"].contains(&ending);
        match self.style == Style::None || is_header || path == "-" {
            true => path.into(),
            false => format!("{path}.h"),
        }
    }
    /// The declaration of the array and of its size.
    pub fn write(&self, code: &[u8], content: Content) -> Vec<u8> {
        let style = match (self.style, content) {
            (Style::None, _) => return code.to_vec(),
            (Style::Fitting, Content::Text) => Style::Text,
            // A text in C ends at the first zero byte, so this style is only for text.
            (Style::Fitting | Style::Text, Content::Words) => Style::Bytes(4),
            (Style::Fitting | Style::Text, Content::Bytes) => Style::Bytes(1),
            (style, _) => style,
        };
        let name = self.name.as_deref().unwrap_or("data");
        let mut out = String::new();
        let size = match style {
            Style::Bytes(size) => {
                let ty = match size {
                    1 => "unsigned char",
                    2 => "uint16_t",
                    4 => "uint32_t",
                    _ => "uint64_t",
                };
                out += &format!("const {ty} {name}[] = \n{{\n");
                // `0x`, two digits for a byte, a comma and a space.
                let in_line = WIDTH / (2 * size + 4);
                let elements: Vec<&[u8]> = code.chunks(size).collect();
                for line in elements.chunks(in_line) {
                    let number = |bytes: &&[u8]| {
                        // Bytes that are missing at the end are zero.
                        let digits: String = (0..size)
                            .rev()
                            .map(|i| format!("{:02x}", bytes.get(i).unwrap_or(&0)))
                            .collect();
                        format!("0x{digits}")
                    };
                    let numbers: Vec<String> = line.iter().map(number).collect();
                    out += &format!("{INDENT}{},\n", numbers.join(", "));
                }
                out += "};\n";
                code.len()
            }
            _ => {
                out += &format!("const char {name}[] = \n");
                let lines = match style {
                    Style::Text => lines_of_text(code),
                    _ => lines_of_bytes(code),
                };
                for line in &lines {
                    out += &format!("{INDENT}\"{line}\"\n");
                }
                if lines.is_empty() {
                    out += &format!("{INDENT}\"\"\n");
                }
                out += ";\n";
                code.len()
            }
        };
        out += &format!("\nconst size_t {name}_sizeInBytes = {size};\n\n");
        out.into_bytes()
    }
}

/// One text for each line of the code.
fn lines_of_text(code: &[u8]) -> Vec<String> {
    let lines = code.split_inclusive(|&b| b == b'\n');
    lines
        .map(|l| l.iter().map(|&b| escaped(b)).collect())
        .collect()
}

fn lines_of_bytes(code: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for &b in code {
        line += &escaped(b);
        if line.len() >= WIDTH {
            out.push(std::mem::take(&mut line));
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// A byte in a text of C.
fn escaped(b: u8) -> String {
    match b {
        b'\n' => "\\n".into(),
        b'\t' => "\\t".into(),
        b'\r' => "\\r".into(),
        b'"' => "\\\"".into(),
        b'\\' => "\\\\".into(),
        // `??=` and others mean another sign to old compilers.
        b'?' => "\\?".into(),
        b' '..=b'~' => (b as char).into(),
        // With all three digits, a digit behind it does not belong to it.
        _ => format!("\\{b:03o}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(style: Style, code: &[u8], content: Content) -> String {
        let embed = Embed {
            style,
            name: Some("x".into()),
        };
        String::from_utf8(embed.write(code, content)).unwrap()
    }

    #[test]
    fn numbers_have_the_order_of_the_machine() {
        let code = [1, 2, 3, 4, 0xff, 0, 0, 0];
        assert_eq!(
            written(Style::Fitting, &code, Content::Words),
            "const uint32_t x[] = \n{\n    0x04030201, 0x000000ff,\n};\n\nconst size_t x_sizeInBytes = 8;\n\n"
        );
        assert!(written(Style::Bytes(2), &code[..3], Content::Bytes).contains("0x0201, 0x0003,\n"));
        assert!(written(Style::Bytes(8), &code, Content::Words).contains("0x000000ff04030201,\n"));
    }

    #[test]
    fn text_keeps_its_lines() {
        assert_eq!(
            written(Style::Fitting, b"a \"b\"\nc", Content::Text),
            "const char x[] = \n    \"a \\\"b\\\"\\n\"\n    \"c\"\n;\n\nconst size_t x_sizeInBytes = 7;\n\n"
        );
        assert!(written(Style::BinaryText, b"\x007", Content::Bytes).contains("\"\\0007\""));
        // SPIR-V has zeros in it, at which a text would end.
        assert!(written(Style::Text, &[1, 0, 0, 0], Content::Words).contains("uint32_t"));
    }

    #[test]
    fn a_file_with_an_array_is_a_header() {
        let mut embed = Embed::default();
        assert_eq!(embed.path("a.spv"), "a.spv");
        embed.style = Style::Fitting;
        assert_eq!(embed.path("a.spv"), "a.spv.h");
        assert_eq!(embed.path("a.hpp"), "a.hpp");
        assert_eq!(embed.path("-"), "-");
    }
}
