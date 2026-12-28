//! The files that a text names, as far as that shows without following its directives.

use slag_base::Text;

/// What a line asks for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Wanted {
    /// `#include "a.h"` or `#include <a.h>`
    Include(Text),
    /// `import a.b;` or `import "a/b";`, with `/` between the parts.
    Import(Text),
    /// `__include a;`
    Part(Text),
}

/// Finds the lines that ask for a file.
///
/// This knows nothing of conditions, macros and comments over several lines, so a line may have no effect in the end.
/// It only says which files are worth getting early, and a wrong answer costs no more than a file that nobody needed.
pub fn wanted(text: &str) -> impl Iterator<Item = Wanted> {
    text.split(['\n', '\r']).filter_map(wanted_by)
}

fn wanted_by(line: &str) -> Option<Wanted> {
    let line = line.trim_start();
    if let Some(directive) = line.strip_prefix('#') {
        let path = after_word(directive.trim_start(), "include")?;
        let path = match path.strip_prefix('<') {
            Some(path) => path.split_once('>')?.0,
            None => quoted(path)?,
        };
        return Some(Wanted::Include(Text::from(path)));
    }
    let line = after_word(line, "__exported").unwrap_or(line);
    let import = after_word(line, "import").or_else(|| after_word(line, "__import"));
    let (name, wanted): (_, fn(Text) -> Wanted) = match import {
        Some(name) => (name, Wanted::Import),
        None => (after_word(line, "__include")?, Wanted::Part),
    };
    if let Some(path) = quoted(name) {
        return Some(wanted(Text::from(path)));
    }
    let name = name.split_once(';')?.0.trim_end();
    let is_name = |part: &str| {
        let mut all = part.chars();
        let first = all.next();
        let starts = first.is_some_and(|c| c.is_alphabetic() || c == '_');
        starts && all.all(|c| c.is_alphanumeric() || c == '_')
    };
    name.split('.')
        .all(is_name)
        .then(|| wanted(Text::from(&*name.replace('.', "/"))))
}

/// What follows a word, if the text starts with it.
fn after_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(word)?;
    let ends = |c: char| !c.is_alphanumeric() && c != '_';
    rest.starts_with(ends).then(|| rest.trim_start())
}

fn quoted(text: &str) -> Option<&str> {
    Some(text.strip_prefix('"')?.split_once('"')?.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_that_ask_for_files_are_found() {
        let text = "#include \"a.h\"\r\n  # include <b/c.h> // why\n#include NAME\nimport x.y_1;\n\timport \"d/e\";\n__exported import z;\n__include part;\nimports q;\nint import;\n// #include \"no.h\"\n#included \"no.h\"\nimport the rest of it;";
        let names = |w: Wanted| match w {
            Wanted::Include(n) => slag_base::text!("include {n}"),
            Wanted::Import(n) => slag_base::text!("import {n}"),
            Wanted::Part(n) => slag_base::text!("part {n}"),
        };
        let found: slag_base::List<Text> = wanted(text).map(names).collect();
        let found: slag_base::List<&str> = found.iter().map(|t| t.as_str()).collect();
        assert_eq!(
            &found[..],
            [
                "include a.h",
                "include b/c.h",
                "import x/y_1",
                "import d/e",
                "import z",
                "part part"
            ]
        );
    }
}
