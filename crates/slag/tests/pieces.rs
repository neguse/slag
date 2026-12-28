//! A call can end after every step of the work. The answer is the same wherever that was.

mod common;

use common::*;
use slag::ir::{Lang, Platform};
use slag::{CodeTarget, Request, Status, Target};

fn check_in_pieces(folder: &str, request: impl Fn(&str, &str) -> Request) {
    let mut interrupted = 0;
    for_all(folder, request, |files, request| {
        let whole = session(files).compile(request);
        // The first one ends every call as soon as it can.
        for work in [1, 5000] {
            let (answer, calls) = in_pieces(&mut session(files), request, work);
            assert_same(
                &answer,
                &whole,
                &format!("{} in {calls} pieces", files[0].0),
            );
            // A mistake in the words of a file ends the work before the first step.
            interrupted += usize::from(calls > 1);
        }
    });
    assert!(interrupted > 100, "{interrupted}");
}

#[test]
fn programs_do_the_same() {
    check_in_pieces("programs", |file, _| request_to_run(file));
}

#[test]
fn mistakes_are_told_in_the_same_way() {
    check_in_pieces("messages", |file, _| request(file));
}

#[test]
fn code_is_the_same() {
    check_in_pieces("targets", |file, source| {
        let mut r = request(file);
        r.experimental = true;
        r.complete = true;
        r.targets = [Lang::Spirv, Lang::Metal, Lang::Hlsl]
            .map(|lang| {
                let mut t = CodeTarget::new(Platform::new(lang));
                // Without an entry point, the functions with `export` are all that there is.
                t.library = !source.contains("[shader(");
                Target::Code(t)
            })
            .into();
        r
    });
}

#[test]
fn a_limit_leaves_nothing_behind() {
    let mut stopped = 0;
    for_all(
        "programs",
        |file, _| request_to_run(file),
        |files, request| {
            let whole = session(files).compile(request);
            for work in [1000, 4000, 16_000] {
                let mut s = session(files);
                let mut limited = request.clone();
                limited.limits.work_per_request = Some(work);
                if s.compile(&limited).status == Status::Limit {
                    stopped += 1;
                    let name = format!("{} after {work}", files[0].0);
                    assert_same(&s.compile(request), &whole, &name);
                }
            }
        },
    );
    assert!(stopped > 100, "{stopped}");
}
