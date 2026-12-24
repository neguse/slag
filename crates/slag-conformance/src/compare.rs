//! Shows a failed text line next to what upstream prints for the same command.
//!
//! A rule alone does not say what its author looked at.
//! The line of upstream's output that satisfies it does, and the nearest line of the other output shows whether the same fact is there in another spelling.

use std::fmt::Write;

use crate::filecheck::{self, Match};

/// A rule that the output of slag does not satisfy.
#[derive(Debug, PartialEq)]
pub struct Gap {
    pub rule_line: usize,
    pub rule: String,
    /// The lines of upstream's output that satisfy the rule.
    pub upstream: Vec<String>,
    /// The line of slag's output that has the most words in common with them.
    pub nearest: Option<String>,
    /// Another place satisfies the rule, so only the order or a variable is different.
    pub is_elsewhere: bool,
}

/// Lists the gaps of `slag`. The first one is where the check stops.
pub fn gaps(source: &str, prefix: &str, upstream: &str, slag: &str) -> Vec<Gap> {
    let Err(stop) = filecheck::check(source, prefix, slag) else {
        return Vec::new();
    };
    let matches = filecheck::trace(source, prefix, upstream);
    let absent = filecheck::missing_anywhere(source, prefix, slag);
    let mut rules = vec![(stop.rule_line, stop.rule)];
    let is_elsewhere = absent.iter().all(|(line, _)| *line != stop.rule_line);
    rules.extend(
        absent
            .into_iter()
            .filter(|(line, _)| *line != stop.rule_line),
    );
    let gap = |(index, (rule_line, rule)): (usize, (usize, String))| {
        let found = matches.iter().find(|found| found.rule_line == rule_line);
        let upstream = found.map_or(Vec::new(), |found| lines(upstream, found));
        // Without a line of upstream, as for `NOT`, the words of the rule are the best hint.
        let sample = if upstream.is_empty() {
            rule.clone()
        } else {
            upstream.join(" ")
        };
        Gap {
            rule_line,
            nearest: nearest(&sample, slag),
            rule,
            upstream,
            is_elsewhere: index == 0 && is_elsewhere,
        }
    };
    rules.into_iter().enumerate().map(gap).collect()
}

/// Prints the gaps, one rule after another.
pub fn describe(gaps: &[Gap]) -> String {
    let mut text = String::new();
    for gap in gaps {
        let mark = if gap.is_elsewhere {
            " (matches elsewhere)"
        } else {
            ""
        };
        let _ = writeln!(text, "  rule {}{mark}: {}", gap.rule_line, gap.rule);
        for line in &gap.upstream {
            let _ = writeln!(text, "    upstream: {line}");
        }
        if let Some(line) = &gap.nearest {
            let _ = writeln!(text, "    slag:     {line}");
        }
    }
    text
}

fn lines(text: &str, found: &Match) -> Vec<String> {
    let (first, last) = found.lines;
    let lines = text.lines().skip(first - 1).take(last + 1 - first);
    lines.map(|line| line.trim().to_string()).collect()
}

/// Splits a line into words, without the numbers that both compilers put after names.
fn words(text: &str) -> Vec<&str> {
    let split = text.split(|c: char| !c.is_alphanumeric() && c != '_');
    split
        .map(|word| {
            word.trim_end_matches(|c: char| c.is_ascii_digit() || c == '_')
                .trim_start_matches('_')
        })
        .filter(|word| !word.is_empty())
        .collect()
}

fn nearest(sample: &str, text: &str) -> Option<String> {
    let wanted = words(sample);
    let score = |line: &str| {
        let found = words(line);
        let mut left = wanted.clone();
        let mut common = 0;
        for word in &found {
            if let Some(at) = left.iter().position(|other| other == word) {
                left.swap_remove(at);
                common += word.len().min(6);
            }
        }
        // Long lines contain many words by chance.
        common * 8 - common.min(found.len())
    };
    let mut best = (0, None);
    for line in text.lines() {
        let score = score(line);
        if score > best.0 {
            best = (score, Some(line.trim().to_string()));
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &str = "// CHECK: struct S\n// CHECK: float4 a_0;\n// CHECK: return a_0;\n";

    #[test]
    fn shows_every_rule_that_is_missing() {
        let upstream = "struct S\n{\n    float4 a_0;\n}\nreturn a_0;\n";
        let slag = "struct S\n{\n    float4 a;\n}\nreturn a;\n";
        let gaps = gaps(RULES, "CHECK", upstream, slag);
        assert_eq!(gaps.len(), 2);
        assert_eq!(gaps[0].upstream, ["float4 a_0;"]);
        assert_eq!(gaps[0].nearest.as_deref(), Some("float4 a;"));
        assert_eq!((gaps[1].rule_line, gaps[1].is_elsewhere), (3, false));
        assert!(describe(&gaps).contains("rule 2: float4 a_0;"));
    }

    #[test]
    fn tells_a_wrong_order_from_missing_text() {
        let upstream = "struct S\nfloat4 a_0;\nreturn a_0;\n";
        let gaps = gaps(
            RULES,
            "CHECK",
            upstream,
            "float4 a_0;\nstruct S\nreturn a_0;\n",
        );
        assert_eq!(gaps.len(), 1);
        assert!(gaps[0].is_elsewhere);
    }
}
