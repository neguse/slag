//! Rules of upstream's tests in words that fit the output of both compilers.
//!
//! Some rules were copied from upstream's output together with things that the test is not about, such as the number of a name or the way to write a selection.
//! `rules.txt` has another rule for each of them, which asks for the same fact.
//! It counts only for the version of the test for which it was written, and only while upstream's own output fulfils it.
//!
//! ```text
//! tests/spirv/example.slang 0123456789ab
//!   12 CHECK: OpFAdd %float
//!   14-16 CHECK-DAG: OpDecorate %{{.*}} Binding 0
//!   15 GLSL: binding = 0
//! ```
//!
//! The numbers are the lines of the rules that are replaced.
//! Several rules can replace the same lines, and rules with another prefix between them stay as they are.

use std::collections::{BTreeMap, BTreeSet};

use crate::filecheck;

/// Stands between the rules that share one line, so that all other lines keep their numbers.
pub const NEXT_RULE: char = '\u{b}';

#[derive(Debug, Default)]
pub struct Rewrites {
    tests: BTreeMap<String, Rewritten>,
}

#[derive(Debug)]
pub struct Rewritten {
    pub hash: String,
    pub edits: Vec<Edit>,
}

#[derive(Debug, PartialEq)]
pub struct Edit {
    /// The first and the last line of what is replaced.
    pub lines: (usize, usize),
    /// Whole rules with one prefix.
    pub rules: Vec<String>,
}

impl Rewrites {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut tests: BTreeMap<String, Rewritten> = BTreeMap::new();
        let mut open: Option<(String, Rewritten)> = None;
        for (index, line) in text.lines().enumerate() {
            let fail = |what: &str| Err(format!("rules.txt:{}: {what}", index + 1));
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let Some(rule) = line.strip_prefix("  ") else {
                let Some((path, hash)) = line.split_once(' ') else {
                    return fail("a test needs its path and its hash");
                };
                if let Some((path, test)) = open.take() {
                    tests.insert(path, test);
                }
                if tests.contains_key(path) {
                    return fail("the test is here twice");
                }
                let test = Rewritten {
                    hash: hash.trim().into(),
                    edits: Vec::new(),
                };
                open = Some((path.into(), test));
                continue;
            };
            let Some((_, test)) = &mut open else {
                return fail("a rule belongs behind the path of its test");
            };
            let parts = rule.split_once(' ').and_then(|(lines, rule)| {
                let (first, last) = lines.split_once('-').unwrap_or((lines, lines));
                let lines: (usize, usize) = (first.parse().ok()?, last.parse().ok()?);
                (lines.0 > 0 && lines.0 <= lines.1).then(|| (lines, rule.to_string()))
            });
            let Some((lines, rule)) = parts else {
                return fail("a rule needs the lines that it replaces");
            };
            match test.edits.last_mut() {
                Some(edit) if edit.lines == lines && edit.shares_prefix(&rule) => {
                    edit.rules.push(rule);
                }
                Some(edit) if edit.lines.0 > lines.0 => return fail("the lines come in order"),
                _ => test.edits.push(Edit {
                    lines,
                    rules: vec![rule],
                }),
            }
        }
        tests.extend(open);
        Ok(Rewrites { tests })
    }

    pub fn tests(&self) -> impl Iterator<Item = (&String, &Rewritten)> {
        self.tests.iter()
    }

    /// The test with the other rules for `prefix`. `None` when it has none.
    pub fn source(
        &self,
        path: &str,
        hash: &str,
        source: &str,
        prefix: &str,
    ) -> Option<Result<String, String>> {
        let test = self.tests.get(path)?;
        let is_meant = |edit: &&Edit| edit.replaces(source, prefix);
        let edits: Vec<&Edit> = test.edits.iter().filter(is_meant).collect();
        if edits.is_empty() {
            return None;
        }
        if test.hash != hash {
            return Some(Err(format!(
                "the rules in `rules.txt` were written for the version {} of the test, but this is {hash}",
                test.hash
            )));
        }
        let mut lines: Vec<String> = source.split('\n').map(str::to_string).collect();
        for edit in edits {
            let (first, last) = edit.lines;
            let mut rules = edit.rules.iter().map(|rule| format!("// {rule}"));
            for line in &mut lines[first - 1..last] {
                if filecheck::has_rule(line, prefix) {
                    let all: Vec<String> = rules.by_ref().collect();
                    *line = all.join(&NEXT_RULE.to_string());
                }
            }
        }
        Some(Ok(lines.join("\n")))
    }
}

impl Edit {
    /// Whether the lines have a rule with this prefix.
    pub fn replaces(&self, source: &str, prefix: &str) -> bool {
        let (first, last) = self.lines;
        let mut lines = source.split('\n').skip(first - 1).take(last + 1 - first);
        let is_own = self
            .rules
            .iter()
            .all(|rule| filecheck::has_rule(rule, prefix));
        is_own && lines.any(|line| filecheck::has_rule(line, prefix))
    }

    /// Whether another rule for the same lines goes on with the same prefix.
    fn shares_prefix(&self, rule: &str) -> bool {
        let name = |rule: &str| {
            let end = rule.find([':', '{']).unwrap_or(rule.len());
            let name = &rule[..end];
            let suffixes = ["-DAG", "-NEXT", "-SAME", "-NOT", "-LABEL", "-EMPTY"];
            let plain = suffixes.iter().find_map(|suffix| name.strip_suffix(suffix));
            let plain = plain.or(name.split_once("-COUNT-").map(|(plain, _)| plain));
            plain.unwrap_or(name).to_string()
        };
        name(&self.rules[0]) == name(rule)
    }
}

/// Finds a new rule that says so little that a third of all lines fulfil it, or even an empty one.
///
/// Rules that forbid something cannot be tried in this way.
pub fn weak_rule(edits: &[Edit], source: &str, prefix: &str, output: &str) -> Option<usize> {
    let lines: BTreeSet<&str> = output.lines().map(str::trim).collect();
    let is_new = |line: usize| {
        edits
            .iter()
            .any(|e| (e.lines.0..=e.lines.1).contains(&line))
    };
    let is_weak = |&(line, count): &(usize, usize)| is_new(line) && count > 2 + lines.len() / 3;
    let rules = filecheck::breadth(source, prefix, output);
    let empty = filecheck::breadth(source, prefix, "");
    let nothing = empty
        .into_iter()
        .find(|&(line, count)| is_new(line) && count > 0);
    nothing
        .or(rules.into_iter().find(is_weak))
        .map(|(line, _)| line)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST: &str = "// CHECK: one\n// OTHER: two\n// CHECK-NEXT: three\n// CHECK: four";
    const RULES: &str = "# why\na/b.slang 12\n  1 CHECK: {{one|eins}}\n  3-4 CHECK-DAG: tres\n  3-4 CHECK-DAG: cuatro\n  4 OTHER: x\n";

    fn check(rules: &str, hash: &str, output: &str) -> Result<(), String> {
        let rewrites = Rewrites::parse(rules)?;
        let source = rewrites.source("a/b.slang", hash, TEST, "CHECK").unwrap()?;
        filecheck::check(&source, "CHECK", output).map_err(|error| error.rule)
    }

    #[test]
    fn new_rules_take_the_place_of_the_old_ones() {
        assert_eq!(check(RULES, "12", "eins\ncuatro\ntres"), Ok(()));
        assert_eq!(
            check(RULES, "12", "uno\ncuatro\ntres"),
            Err("{{one|eins}}".into())
        );
        assert_eq!(check(RULES, "12", "eins\ncuatro"), Err("DAG tres".into()));
        let rewrites = Rewrites::parse(RULES).unwrap();
        assert!(rewrites.source("a/b.slang", "12", TEST, "OTHER").is_none());
        assert!(rewrites.source("a/c.slang", "12", TEST, "CHECK").is_none());
    }

    #[test]
    fn they_count_only_for_the_test_that_they_were_written_for() {
        let error = check(RULES, "13", "eins\ncuatro\ntres").unwrap_err();
        assert!(error.contains("version 12"), "{error}");
    }

    #[test]
    fn a_rule_that_everything_fulfils_is_found() {
        let weak = |rule: &str| {
            let rules = format!("a/b.slang 12\n  1 CHECK: {rule}\n");
            let rewrites = Rewrites::parse(&rules).unwrap();
            let source = rewrites.source("a/b.slang", "12", TEST, "CHECK").unwrap();
            let edits = &rewrites.tests().next().unwrap().1.edits;
            weak_rule(
                edits,
                &source.unwrap(),
                "CHECK",
                "one\none\nx\nthree\nfour\nfive",
            )
        };
        assert_eq!(weak("one\n  1 CHECK: x"), None);
        assert_eq!(weak("{{one|t?}}\n  1 CHECK: x"), Some(1));
        assert_eq!(weak("{{o|e|x}}"), Some(1));
    }

    #[test]
    fn mistakes_in_the_file_are_reported() {
        for text in [
            "a/b.slang",
            "  1 CHECK: x",
            "a 1\n  x CHECK: y",
            "a 1\n  0 CHECK: y",
            "a 1\n  3-2 CHECK: y",
            "a 1\n  2 CHECK: x\n  1 CHECK: y",
            "a 1\nb 1\na 1",
        ] {
            assert!(Rewrites::parse(text).is_err(), "{text}");
        }
    }
}
