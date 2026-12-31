//! The back half alone makes the same code from the text of a program as the whole compiler from its sources.

use crate::common;
use slag::base::List;
use slag::ir::{Lang, Platform};
use slag::{Answer, Code, CodeTarget, Output, Request, Status, Target, compile_mono};
use std::collections::BTreeSet;

/// A target that also gives the text.
fn telling(lang: Lang) -> CodeTarget {
    CodeTarget {
        tells_mono: true,
        ..CodeTarget::new(Platform::new(lang))
    }
}

/// Everything in an output that comes from the back half, as lines.
fn seen(o: &Output) -> String {
    let json = o.reflection.as_ref().and_then(|r| r.json());
    let mut out = format!("{:?}, blank: {}\n", o.status, o.is_blank);
    for text in json.iter().chain(&o.mono) {
        out += text;
    }
    for code in o.code.iter().chain(&o.descriptions) {
        out += &match code {
            Code::Text(text) => text.to_string(),
            code => format!("{:?}\n", code.bytes()),
        };
    }
    out
}

/// The numbers of the errors. Without places, several about the same thing become one.
fn errors(a: &Answer) -> BTreeSet<String> {
    let errors = a.messages.iter();
    let errors = errors.filter(|m| m.severity == slag::base::Severity::Error);
    errors.map(|m| m.code.to_string()).collect()
}

#[test]
fn the_text_of_a_program_gives_the_same_code() {
    let (mut same, mut refused) = (0, 0);
    for folder in ["programs", "targets", "reflection"] {
        let whole = |file: &str, _: &str| Request {
            complete: true,
            experimental: true,
            ..common::request(file)
        };
        common::for_all(folder, whole, |files, request| {
            let mut session = common::session(files);
            for lang in Lang::ALL.into_iter().filter(|l| *l != Lang::Interp) {
                let request = Request {
                    targets: List::from([Target::Code(telling(lang))]),
                    ..request.clone()
                };
                let first = session.compile(&request);
                let Some(text) = &first.outputs[0].mono else {
                    // The front half has refused it.
                    assert_eq!(first.status, Status::Failed);
                    continue;
                };
                let second = compile_mono("a.mono-ir", text, &request);
                let place = format!("{} for {}", files[0].0, lang.name());
                let pages = common::pages(&second);
                let (a, b) = (seen(&first.outputs[0]), seen(&second.outputs[0]));
                if a != b {
                    let line = a.lines().zip(b.lines()).find(|(a, b)| a != b);
                    panic!("{place}: {line:?}\n{pages}");
                }
                assert_eq!(first.status, second.status, "{place}: {pages}");
                assert_eq!(errors(&first), errors(&second), "{place}");
                match first.status {
                    Status::Ok => same += 1,
                    _ => refused += 1,
                }
            }
        });
    }
    assert!(same > 500 && refused > 5, "{same} and {refused}");
}
