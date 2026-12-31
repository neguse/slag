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

/// Each of these is true of every program that the front half gives away, and the passes count on it.
/// It stops being true while they work, so that the verifier alone cannot ask for it.
#[test]
fn what_the_front_half_never_writes_is_refused() {
    let request = Request {
        complete: true,
        experimental: true,
        targets: List::from([Target::Code(telling(Lang::Hlsl))]),
        ..Request::default()
    };
    let mut asked = common::request("a.slang");
    asked.targets = request.targets.clone();
    let mut session = common::session(&[("a.slang", "")]);
    let made = session.compile(&asked);
    let first = made.outputs[0].mono.as_ref().expect("a text");
    let first = first.lines().next().unwrap();
    let whole = "
param @flat: tex<2d, float4> in handle
param @smooth: sampler in handle
param @many: float in uniform
shared @sum: uint in shared
shared @other: uint in shared
static @count: uint in private = uint(0)
fn change(%0/x: inout ptr<local, uint>, %1/y: ref ptr<shared, uint>) -> void {
  store %0, uint(1)
  return
}
fn main(%0/at: float2 sys(SV_Position 0)) -> void {
  %1/x = var \"x\" : ptr<local, uint>
  store %1, uint(0)
  call change(%1, @other)
  %2 = load @flat : tex<2d, float4>
  %3 = load @smooth : sampler
  %4, %5 = tex_sample.zero.status %2, %3, %0 : float4, uint
  %6 = load @sum : uint
  return
}
entry fragment \"main\" main
";
    let refused = |old: &str, new: &str| {
        assert!(whole.contains(old), "{old}");
        let text = format!("{first}{}", whole.replacen(old, new, 1));
        let answer = compile_mono("a.mono-ir", &text, &request);
        common::pages(&answer)
    };
    let said = refused("", "");
    assert!(!said.contains("S0401") && !said.contains("S0400"), "{said}");
    let memory = "it cannot be in this memory";
    let nothing = "it holds nothing that a program can keep";
    let address = "a constant is an address, but not one that a program can keep";
    for (old, new, problem) in [
        (
            "param @many: float in uniform",
            "param @many: float in handle",
            memory,
        ),
        (
            "param @many: float in uniform",
            "param @many: ptr<storage, float> in uniform",
            nothing,
        ),
        (
            "param @many: float in uniform",
            "param @many: void in uniform",
            nothing,
        ),
        (
            "@smooth: sampler in handle",
            "@smooth: sampler in uniform",
            memory,
        ),
        (
            "shared @sum: uint in shared",
            "shared @sum: uint in private",
            memory,
        ),
        (
            "static @count: uint in private",
            "static @count: uint in uniform",
            memory,
        ),
        (
            "static @count: uint in private = uint(0)",
            "input @count: uint in input",
            memory,
        ),
        (
            "store %1, uint(0)",
            "store zero<ptr<local, uint>>, uint(0)",
            address,
        ),
        (
            "store %1, uint(0)",
            "store undef<ptr<private, uint>>, uint(0)",
            address,
        ),
        (
            "%1/y: ref ptr<shared, uint>",
            "%1/y: inout ptr<shared, uint>",
            "function change: a parameter that is given back is not in a variable of the caller",
        ),
        (
            "store %1, uint(0)",
            "end_strip",
            "function main: 'end_strip' names no stream, which the front half never writes",
        ),
        (
            "float4, uint",
            "float4, bool",
            "function main: 'tex_sample' gives its status as a 'bool', which the front half never writes",
        ),
    ] {
        let said = refused(old, new);
        assert!(
            said.starts_with("error[S0401]") && said.contains(problem),
            "{new}: {said}"
        );
    }
}
