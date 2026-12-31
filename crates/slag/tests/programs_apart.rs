//! What is found out for one program changes no other one, whatever a session was asked before.

use crate::common::*;
use slag::ir::{Lang, Platform};
use slag::{CodeTarget, Request, Session, Status, Target};

/// The check of the module sees no mistake. `size` makes a type without an end, but only for the argument that `main` gives, so only that program can tell.
const LATE: &str = r#"
interface IStep { associatedtype Next; }
struct Wrap<T : IStep> { T.Next next; int y; }
struct Loop : IStep { typedef Wrap<Loop> Next; int x; }
RWStructuredBuffer<int> result;
int size<T : IStep>() { Wrap<T> w; w.y = 1; return w.y; }
[shader("compute")][numthreads(1, 1, 1)] void main() { result[0] = size<Loop>(); }
[shader("compute")][numthreads(1, 1, 1)] void other() { result[0] = 7; }
"#;

/// The same for a function that only some targets call.
const LATE_ON_METAL: &str = r#"
interface IStep { associatedtype Next; }
struct Wrap<T : IStep> { T.Next next; int y; }
struct Loop : IStep { typedef Wrap<Loop> Next; int x; }
RWStructuredBuffer<int> result;
int size<T : IStep>() { Wrap<T> w; w.y = 1; return w.y; }
[shader("compute")][numthreads(1, 1, 1)] void main()
{
    __target_switch
    {
    case metal: result[0] = size<Loop>(); break;
    case wgsl: result[0] = size<Loop>(); break;
    default: result[0] = 7; break;
    }
}
"#;

/// The types that `main` needs grow without an end, and those of `other` do not.
const GROWN: &str = r#"
interface IMake { static int make(int n); }
struct End : IMake { static int make(int n) { return n; } }
struct Pair<T : IMake> : IMake { static int make(int n) { return T.make(n) + 1; } }
int grown<T : IMake>(int n) { if (n == 0) return T.make(0); return grown<Pair<T>>(n - 1); }
RWStructuredBuffer<int> result;
[shader("compute")][numthreads(1, 1, 1)] void main() { result[0] = grown<End>(3); }
[shader("compute")][numthreads(1, 1, 1)] void other() { result[0] = End.make(3); }
"#;

/// The shift in `late` has no place that the checker knows, and a request can have the same shift in its own text.
const ELSEWHERE: &str = r#"
struct Amount<let N : int> { static const int value = 1 << N; }
int get<let N : int>() { return Amount<N>.value; }
RWStructuredBuffer<int> result;
[shader("compute")][numthreads(1, 1, 1)] void main<let N : int>() { result[0] = N; }
[shader("compute")][numthreads(1, 1, 1)] void late() { result[0] = get<40>(); }
"#;

fn for_targets(entry: &str, langs: &[Lang]) -> Request {
    let mut r = request_to_run("test.slang");
    r.entries[0].name = text(entry);
    let targets = langs.iter();
    r.targets = targets
        .map(|l| Target::Code(CodeTarget::new(Platform::new(*l))))
        .collect();
    r
}

fn alone(source: &str, request: &Request) -> String {
    whole(&session(&[("test.slang", source)]).compile(request))
}

#[test]
fn a_mistake_that_only_a_program_shows_is_told_for_every_program() {
    let wrong = for_targets("main", &[Lang::Metal]);
    let expected = alone(LATE, &wrong);
    let mut s: Session = session(&[("test.slang", LATE)]);
    let first = s.compile(&wrong);
    assert_eq!(first.status, Status::Failed);
    assert_eq!(codes(&first), ["E41001"]);
    assert_eq!(whole(&first), expected);
    // The checker knows by now that the type has no end, and it has told so.
    assert_eq!(whole(&s.compile(&wrong)), expected);
    // Neither may the program that is right suffer from the other one.
    let right = for_targets("other", &[Lang::Metal]);
    let answer = s.compile(&right);
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    assert_eq!(whole(&answer), alone(LATE, &right));
    assert_eq!(whole(&s.compile(&wrong)), expected);
    let elsewhere = for_targets("main", &[Lang::Spirv]);
    assert_eq!(whole(&s.compile(&elsewhere)), alone(LATE, &elsewhere));
}

#[test]
fn a_program_does_not_pay_for_what_was_too_much_in_the_last_one() {
    let mut s = session(&[("test.slang", GROWN)]);
    s.compile(&for_targets("main", &[Lang::Metal]));
    let request = for_targets("other", &[Lang::Metal]);
    let answer = s.compile(&request);
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    assert_eq!(whole(&answer), alone(GROWN, &request));
}

/// A source that asks for the target has a program for each of them.
#[test]
fn every_target_of_a_request_hears_what_is_wrong_with_its_program() {
    let both = for_targets("main", &[Lang::Metal, Lang::Spirv, Lang::Wgsl]);
    let answer = session(&[("test.slang", LATE_ON_METAL)]).compile(&both);
    let status: Vec<Status> = answer.outputs.iter().map(|o| o.status).collect();
    assert_eq!(status, [Status::Failed, Status::Ok, Status::Failed]);
    let targets: Vec<Vec<u32>> = answer.messages.iter().map(|m| m.targets.to_vec()).collect();
    assert_eq!(targets, [[0, 2]], "{}", pages(&answer));
}

/// Both programs are right, so nothing but the state between them can make a difference.
#[test]
fn a_message_never_leads_into_the_text_of_an_earlier_request() {
    let mut s = session(&[("test.slang", ELSEWHERE)]);
    let named = s.compile(&for_targets("main<(1<<40)>", &[Lang::Metal]));
    assert_eq!(named.status, Status::Ok, "{}", pages(&named));
    for lang in [Lang::Metal, Lang::Wgsl] {
        let request = for_targets("late", &[lang]);
        let expected = alone(ELSEWHERE, &request);
        assert!(expected.contains("E30005"), "{expected}");
        assert_eq!(whole(&s.compile(&request)), expected);
    }
}

/// The checker remembers what it has said about the shift, and the next program has to hear it all the same.
#[test]
fn a_warning_that_only_a_request_brings_up_is_told_every_time() {
    let request = for_targets("main<Amount<40>.value>", &[Lang::Metal]);
    let mut s = session(&[("test.slang", ELSEWHERE)]);
    let first = s.compile(&request);
    assert_eq!(first.status, Status::Ok, "{}", pages(&first));
    assert!(codes(&first).contains(&"E30005"), "{}", pages(&first));
    assert_eq!(whole(&s.compile(&request)), whole(&first));
}
