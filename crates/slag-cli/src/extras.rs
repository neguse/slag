//! What the command line says about files, about messages and about slag itself, and not about the program.
//!
//! The library has nothing of this: it writes no files and starts no other programs, and its messages are records that a host shows as it likes.

use crate::args::{Bad, one_of};
use crate::embed::{Embed, Style};
use crate::foreign;

/// A question about slag, which is answered before the program is compiled.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Version,
    /// The numbers and names of all warnings.
    Warnings,
    /// Where the compiler with this name is.
    Path(String),
    /// The options, or those of one group.
    Help(Option<String>),
}

/// In which form messages are printed.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Shape {
    #[default]
    Page,
    /// As Visual Studio finds places in the output of a build.
    Studio,
    /// Fields that tabs separate.
    Rows,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Color {
    Always,
    Never,
    /// Only for a terminal.
    #[default]
    Auto,
}

const SHAPES: [(&str, Shape); 2] = [("default", Shape::Page), ("vs", Shape::Studio)];
const COLORS: [(&str, Color); 3] = [
    ("always", Color::Always),
    ("never", Color::Never),
    ("auto", Color::Auto),
];
/// The languages that `slangc` knows, and whether they can have an array. In C and C++ it looks the same.
const LANGUAGES: [(&str, bool); 11] = [
    ("c", true),
    ("C", true),
    ("cpp", true),
    ("c++", true),
    ("C++", true),
    ("cxx", true),
    ("slang", false),
    ("glsl", false),
    ("hlsl", false),
    ("cu", false),
    ("cuda", false),
];
const FILE_SYSTEMS: [(&str, ()); 3] = [("default", ()), ("load-file", ()), ("os", ())];

/// The words for messages. They count even when a mistake stands before them, so they are looked for on their own.
const ROWS: &str = "-enable-machine-readable-diagnostics";
const FORMAT: &str = "-diagnostic-format";
const COLOR: &str = "-diagnostic-color";

/// Finds out how messages are printed, also those about the command line itself.
pub fn look_of_messages(words: &[String]) -> (Shape, Color) {
    let last = |option: &str| {
        let at = words.iter().rposition(|w| w == option)?;
        words.get(at + 1).map(String::as_str)
    };
    fn named<T: Copy + Default>(table: &[(&str, T)], name: Option<&str>) -> T {
        let found = table.iter().find(|(n, _)| Some(*n) == name);
        found.map_or(T::default(), |f| f.1)
    }
    let shape = match words.iter().any(|w| w == ROWS) {
        true => Shape::Rows,
        false => named(&SHAPES, last(FORMAT)),
    };
    (shape, named(&COLORS, last(COLOR)))
}

#[derive(Clone, Debug, Default)]
pub struct Extras {
    pub asks: Vec<Ask>,
    /// Where to write what the host can ask about the program.
    pub reflection: Option<String>,
    /// Where to write the program as the back half of the compiler gets it.
    pub mono: Option<String>,
    /// Where to write the rule for `make`.
    pub dependencies: Option<String>,
    pub shows_includes: bool,
    pub embed: Embed,
    /// Whether the compilers for the targets look at the code.
    pub validates: bool,
    skips_validation: bool,
    /// The compilers of `-<compiler>-path`, with their files or folders.
    pub paths: Vec<(String, String)>,
}

impl Extras {
    /// Follows an option. Returns `false` for one that is not about any of this.
    pub fn follow(
        &mut self,
        option: &str,
        mut value: impl FnMut() -> Result<String, Bad>,
    ) -> Result<bool, Bad> {
        match option {
            "-v" | "-version" => self.asks.push(Ask::Version),
            "-dump-warning-diagnostics" => self.asks.push(Ask::Warnings),
            "-reflection-json" => self.reflection = Some(value()?),
            "-mono-ir" => self.mono = Some(value()?),
            "-depfile" => {
                if self.dependencies.replace(value()?).is_some() {
                    let what = "'-depfile' is given twice, but there is only one such file; remove one of them";
                    return Err(Bad::Wrong(82, what.into()));
                }
            }
            "-output-includes" => self.shows_includes = true,
            "-source-embed-style" => self.embed.style = one_of(option, &value()?, &Style::NAMES)?,
            "-source-embed-name" => self.embed.name = Some(value()?),
            "-source-embed-language" => {
                let name = value()?;
                if !one_of(option, &name, &LANGUAGES)? {
                    let what = format!(
                        "slag writes arrays only for C and C++; write '{option} c' instead of '{name}'"
                    );
                    return Err(Bad::Wrong(51, what));
                }
            }
            "-validate-with-downstream-compiler" => self.validates = true,
            "-skip-spirv-validation" => self.skips_validation = true,
            ROWS => {}
            FORMAT => _ = one_of(option, &value()?, &SHAPES)?,
            COLOR => _ = one_of(option, &value()?, &COLORS)?,
            "-file-system" => one_of(option, &value()?, &FILE_SYSTEMS)?,
            "-default-downstream-compiler" => {
                let (language, compiler) = (value()?, value()?);
                if !LANGUAGES.iter().any(|(name, _)| *name == language) {
                    let what = format!(
                        "there is no language '{language}' for '{option}'; the languages are 'slang', 'hlsl', 'glsl', 'c', 'cpp' and 'cuda'"
                    );
                    return Err(Bad::Wrong(19, what));
                }
                if !foreign::compilers().contains(&compiler.as_str()) {
                    let what = format!(
                        "there is no compiler '{compiler}' for '{option}'; the compilers are '{}'",
                        foreign::compilers().join("', '")
                    );
                    return Err(Bad::Wrong(16, what));
                }
            }
            _ => {
                let Some(name) = option
                    .strip_prefix('-')
                    .and_then(|o| o.strip_suffix("-path"))
                else {
                    return Ok(false);
                };
                let (name, is_question) = match name.strip_prefix("get-") {
                    Some(name) => (name, true),
                    None => (name, false),
                };
                if !foreign::compilers().contains(&name) {
                    return Ok(false);
                }
                match is_question {
                    true => self.asks.push(Ask::Path(name.into())),
                    false => self.paths.push((name.into(), value()?)),
                }
            }
        }
        Ok(true)
    }
    /// What the options say together that makes no sense.
    pub fn conflict(&self) -> Option<Bad> {
        (self.validates && self.skips_validation).then(|| {
            let what = "'-validate-with-downstream-compiler' cannot be combined with '-skip-spirv-validation'; remove the one that is not meant";
            Bad::Wrong(136, what.into())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_words_about_messages_count() {
        let look = |line: &str| {
            let words: Vec<String> = line.split(' ').map(String::from).collect();
            look_of_messages(&words)
        };
        assert_eq!(look("a.slang"), (Shape::Page, Color::Auto));
        assert_eq!(
            look("-diagnostic-format vs -diagnostic-color never -bad"),
            (Shape::Studio, Color::Never)
        );
        assert_eq!(
            look("-diagnostic-format vs -diagnostic-format default").0,
            Shape::Page
        );
        assert_eq!(
            look("-enable-machine-readable-diagnostics -diagnostic-format vs").0,
            Shape::Rows
        );
    }
}
