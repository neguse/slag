//! What the functions and types of the core library are for.
//!
//! The library inside the compiler has no comments, because applications that embed it would carry them for nothing. Only the server has these texts.

const TEXTS: &str = include_str!("library.txt");

/// The text about what the library calls `Atomic.add` or `sin`, in the form of a comment.
///
/// One text can stand under several names. The search takes microseconds, so there is no index.
pub fn text(path: &str) -> Option<&'static str> {
    let mut all = TEXTS.split("\n# ").skip(1);
    all.find_map(|piece| {
        let (names, text) = piece.split_once('\n')?;
        names.split(' ').any(|n| n == path).then_some(text)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_name_has_one_text() {
        let mut seen = BTreeSet::new();
        for piece in TEXTS.split("\n# ").skip(1) {
            let (names, text) = piece.split_once('\n').unwrap();
            assert!(!text.trim().is_empty(), "{names}");
            for n in names.split(' ') {
                assert!(seen.insert(n), "{n} stands there twice");
            }
        }
        assert!(text("lerp").unwrap().contains("interpolation"));
        assert_eq!(text("ler"), None);
    }
}
