//! Whole modules, printed in every language that their first line names.
//!
//! The text has to be the one of the file with the same name, where there is one.
//! With `SLAG_BLESS` set, these files are written instead.

mod common;

use common::{LANGS, accepts, print};
use std::fmt::Write;
use std::path::Path;

#[test]
fn modules_are_printed_as_expected() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/text");
    let mut sources: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "ir"))
        .collect();
    sources.sort();
    assert!(!sources.is_empty());
    let mut wrong = String::new();
    for path in sources {
        let name = path.file_stem().unwrap().to_str().unwrap();
        let source = std::fs::read_to_string(&path).unwrap();
        let langs = source.lines().next().unwrap().trim_start_matches("//");
        for word in langs.split_whitespace() {
            let lang = LANGS.into_iter().find(|l| l.name() == word).unwrap();
            let text = match print(&source, lang) {
                Ok(text) => text,
                Err(e) => {
                    write!(wrong, "{name} in {word}: {e}").unwrap();
                    continue;
                }
            };
            if let Err(e) = accepts(lang, name, &source, &text) {
                wrong.push_str(&e);
            }
            let expected = path.with_extension(word);
            if expected.exists() {
                if std::env::var_os("SLAG_BLESS").is_some() {
                    std::fs::write(&expected, &text).unwrap();
                }
                let wanted = std::fs::read_to_string(&expected).unwrap();
                if wanted != text {
                    let line = wanted.lines().zip(text.lines()).find(|(a, b)| a != b);
                    writeln!(
                        wrong,
                        "{name}.{word} has changed, first at {line:?}. SLAG_BLESS=1 accepts the new text."
                    )
                    .unwrap();
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}
