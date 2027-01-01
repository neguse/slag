//! Rules of older sources that a host can ask for, and the checks and reports that it can switch on and off.

use crate::common::*;
use slag::base::{List, Meter};
use slag::interp::{Host, Options};
use slag::ir::{EntryId, Lang, Platform};
use slag::{Answer, Code, CodeTarget, Dialect, Request, Status, Target};

fn answer(file: &str, source: &str, ask: impl Fn(&mut Request)) -> Answer {
    let mut r = request(file);
    ask(&mut r);
    session(&[(file, source)]).compile(&r)
}
/// The numbers of the messages for a source, without any and with what `ask` changes.
fn both(file: &str, source: &str, ask: impl Fn(&mut Request)) -> [Vec<String>; 2] {
    let codes = |a: &Answer| codes(a).into_iter().map(String::from).collect();
    [
        codes(&answer(file, source, |_| {})),
        codes(&answer(file, source, ask)),
    ]
}
fn hlsl(r: &mut Request) {
    r.targets = List::from([Target::Code(CodeTarget::new(Platform::new(Lang::Hlsl)))]);
}
fn text_of(a: &Answer) -> String {
    assert_eq!(a.status, Status::Ok, "{}", pages(a));
    match &a.outputs[0].code[0] {
        Code::Text(t) => t.as_str().into(),
        c => panic!("{c:?} is no text"),
    }
}

/// Parameters of each kind that can be assigned, and a helper that sees the same copies.
const ASSIGNED: &str = "uniform uint x;
uniform uint4 values[2];
struct Data { uint value; };
uniform Data data;
uniform uint y;
uniform uint z;
void more(inout uint v) { v++; }
void replace(uint by) { x += by; y += by; more(z); values[1].x += by; data.value += by; }
[shader(\"compute\")] [numthreads(3, 1, 1)] void main(uint3 id : SV_DispatchThreadID)
{
    if (id.x != 0) replace(id.x);
    printf(\"%d;\", x + y + z + values[1].x + data.value);
}
";

fn assignable(r: &mut Request) {
    r.dialect.mutable_parameters = true;
}

#[test]
fn a_shader_can_assign_to_copies_of_its_parameters() {
    let mut r = request_to_run("a.hlsl");
    assignable(&mut r);
    let answer = session(&[("a.hlsl", ASSIGNED)]).compile(&r);
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    let p = answer.outputs[0].program.as_ref().unwrap();
    let program = p.prepare().unwrap();
    let mut host = Host::new();
    let mut set = |name, words: &[u32]| {
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        host.set(program.param(name).unwrap(), 0, &bytes);
    };
    set("x", &[5]);
    set("y", &[7]);
    set("z", &[11]);
    set("values", &[13, 0, 0, 0, 17, 0, 0, 0]);
    set("data", &[19]);
    let (entry, options) = (EntryId(0), Options::default());
    let mut meter = Meter::unlimited();
    let ran = slag::interp::dispatch(&program, entry, [1, 1, 1], &mut host, &options, &mut meter);
    // Each thread starts from what the host has set, whatever the ones before it have done.
    assert_eq!(ran.unwrap().text.as_str(), "59;64;68;");
}

#[test]
fn only_what_is_assigned_gets_a_copy() {
    let source = "float a; float b; Texture2D t; RWStructuredBuffer<float> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { a += 1; o[0] = a + b + t[uint2(0)].x; }
";
    let ask = |r: &mut Request| {
        hlsl(r);
        assignable(r);
    };
    let code = text_of(&answer("a.hlsl", source, ask));
    assert_eq!(code.matches("static ").count(), 1, "{code}");
    assert!(code.contains("static float a_0;"), "{code}");
    // The members of a buffer have one copy together, which starts from the buffer.
    let source = source.replace("float a; float b;", "cbuffer Both { float a; float b; };");
    let code = text_of(&answer("a.hlsl", &source, ask));
    assert_eq!(code.matches("static ").count(), 1, "{code}");
    assert!(code.contains("{ Both_1.a_1, Both_1.b_1 }"), "{code}");
}

#[test]
fn parameters_without_a_place_for_a_copy_stay_as_they_are() {
    let main = "[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { ";
    for (declared, write) in [
        ("const float a;", "a = 1;"),
        ("struct S { Texture2D t; float x; }; S s;", "s.x = 1;"),
        ("struct S { float x; }; ParameterBlock<S> s;", "s.x = 1;"),
        ("tbuffer B { float x; };", "x = 1;"),
        ("[SpecializationConstant] const int c = 1;", "c = 2;"),
    ] {
        let source = format!("{declared}\n{main}{write} }}\n");
        let [before, after] = both("a.hlsl", &source, assignable);
        assert!(before.contains(&"E30011".into()), "{declared}: {before:?}");
        assert!(after.contains(&"E30011".into()), "{declared}: {after:?}");
    }
    // Slang has other words for this, so its sources keep their meaning.
    let source = format!("uniform float a;\n{main}a = 1; }}\n");
    let [_, after] = both("a.slang", &source, assignable);
    assert_eq!(after, ["E30011"]);
    let [before, after] = both("a.hlsl", &source, assignable);
    assert_eq!((&before[..], &after[..]), (&["E30011".into()][..], &[][..]));
}

fn named(r: &mut Request) {
    r.dialect.named_blocks = true;
}

#[test]
fn a_buffer_without_a_variable_can_be_used_by_its_own_name() {
    let source = "cbuffer Mixed { float4 a; float4 b; };
tbuffer Other { float4 c; };
RWStructuredBuffer<float4> output;
float4 twice(float4 Mixed) { return Mixed * 2; }
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { output[0] = twice(Mixed.b) + a + Other.c; }
";
    let [before, after] = both("a.slang", source, named);
    assert_eq!(
        (&before[..], &after[..]),
        (&["E30015".into(), "E30015".into()][..], &[][..])
    );
    // It is the buffer and not what it holds, so both of these functions fit.
    let source = "cbuffer Mixed { float4 a; };
T first<T>(T value) { return value; }
uint first<T>(ConstantBuffer<T> value) { return 7; }
void f() { first(Mixed); }
";
    let [_, after] = both("a.slang", source, named);
    assert_eq!(after, ["E39999"]);
}

/// The older compiler has a variable for the numbers of each `cbuffer`. All of them can be copied and assigned at once.
#[test]
fn all_numbers_of_a_buffer_can_be_assigned_at_once() {
    let source = "cbuffer Mixed { uint a; uint b; };
uint kind<T>(T value) { return 1; }
uint kind<T>(ConstantBuffer<T> value) { return 2; }
T same<T>(T value) { return value; }
[shader(\"compute\")] [numthreads(2, 1, 1)] void main()
{
    Mixed.a += b;
    Mixed = same(Mixed);
    printf(\"%u %u %u;\", Mixed.a, b, kind(Mixed));
}
";
    let mut r = request_to_run("a.hlsl");
    named(&mut r);
    assignable(&mut r);
    let answer = session(&[("a.hlsl", source)]).compile(&r);
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    let program = answer.outputs[0]
        .program
        .as_ref()
        .unwrap()
        .prepare()
        .unwrap();
    let mut host = Host::new();
    let bytes: Vec<u8> = [5u32, 7].iter().flat_map(|w| w.to_le_bytes()).collect();
    let buffer = host.add_buffer(&bytes);
    host.bind(program.param("Mixed").unwrap(), 0, buffer);
    let (entry, options) = (EntryId(0), Options::default());
    let mut meter = Meter::unlimited();
    let ran = slag::interp::dispatch(&program, entry, [1, 1, 1], &mut host, &options, &mut meter);
    assert_eq!(ran.unwrap().text.as_str(), "12 7 1;12 7 1;");
}

#[test]
fn a_buffer_with_a_texture_stays_what_the_host_has_set() {
    let source = "cbuffer Held { float c; Texture2D t; };
T copy<T>(T value) { return value; }
RWStructuredBuffer<float> output;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { output[0] = copy(Held).c + Held.t[uint2(0)].x; }
";
    let ask = |r: &mut Request| {
        named(r);
        assignable(r);
        hlsl(r);
        r.warnings.hidden.push(31106);
        r.warnings.hidden.push(31107);
    };
    assert_eq!(codes(&answer("a.hlsl", source, ask)), [""; 0]);
    let source = source.replace("main() { ", "main() { Held.c = 1; ");
    assert_eq!(codes(&answer("a.hlsl", &source, ask)), ["E30011"]);
}

#[test]
fn cases_can_be_seen_without_the_name_of_their_enum() {
    let source = "enum Color { Red, Green = 4 };
enum class Shape { Round };
int f() { return int(Green); }
int g() { return int(Color.Green); }
";
    let open = |r: &mut Request| r.dialect.unscoped_enums = true;
    let [before, after] = both("a.slang", source, open);
    assert_eq!((&before[..], &after[..]), (&["E30015".into()][..], &[][..]));
    let closed = source
        .replace("Green)", "Round)")
        .replace("Color.", "Shape.");
    let [_, after] = both("a.slang", &closed, open);
    assert_eq!(after, ["E30015"]);
}

#[test]
fn methods_of_hlsl_can_change_their_struct() {
    let source = "struct S
{
    float x;
    void set() { x = 1; }
    void keep() const { x = 1; }
};
";
    let free = |r: &mut Request| r.dialect.mutating_methods = true;
    let [before, after] = both("a.hlsl", source, free);
    assert_eq!((before.len(), after.len()), (2, 1), "{before:?} {after:?}");
    let [before, after] = both("a.slang", source, free);
    assert_eq!(before, after);
}

#[test]
fn notes_for_tools_can_be_skipped() {
    let source = "float brightness < string UIName = \"Brightness\"; float UIMin = 0.0; > = 1.5;
bool f(float a, float b) { return a < b; }
";
    let skip = |r: &mut Request| r.dialect.annotations = true;
    let [before, after] = both("a.slang", source, skip);
    assert!(before.iter().any(|c| c.starts_with("E2")), "{before:?}");
    assert!(!after.iter().any(|c| c.starts_with("E2")), "{after:?}");
}

#[test]
fn any_interface_can_be_used_with_dyn() {
    let source = "dyn interface I { [mutating] void f(); associatedtype A; }\n";
    let ask = |r: &mut Request| r.version = 2026;
    let free = |r: &mut Request| {
        ask(r);
        r.dialect.free_dyn = true;
    };
    let before = answer("a.slang", source, ask);
    assert_eq!(codes(&before), ["E33075", "E33073"]);
    let after = answer("a.slang", source, free);
    assert_eq!(after.status, Status::Ok, "{}", pages(&after));
}

/// Variables of many kinds that nobody gives a value.
const UNSET: &str = "struct Plain { int a = 5; int b; };
struct Needs { int a = 5; int b; __init(int x) { b = x; } };
struct Partly { int c = 3; int d; __init(int x) { c = x; } };
struct Both { Plain plain; Needs needs; int c = 3; };
static int still;
static Plain kept;
T make<T>() { T x; return x; }
int sum() { int all; for (int j = 0; j < 4; j++) { int one; one += j; all += one; } return all; }
void main()
{
    int x; float3 v; int list[3];
    printf(\"%d %f %d\\n\", x, v.z, list[2]);
    Plain plain;
    printf(\"%d %d\\n\", plain.a, plain.b);
    Needs needs;
    Both both;
    printf(\"%d %d %d\\n\", needs.a, both.plain.a, both.c);
    Partly partly = Partly(9);
    printf(\"%d %d\\n\", partly.c, partly.d);
    printf(\"%d %d\\n\", still, kept.a);
    printf(\"%d %d\\n\", make<int>(), make<Plain>().a);
    printf(\"%d\\n\", sum());
}
";

fn zeroed(r: &mut Request) {
    r.dialect.zeroed_variables = true;
}

/// What the type says still counts, but only when it says something about every part.
#[test]
fn variables_can_start_with_zeros() {
    let [before, after] = both("a.slang", UNSET, zeroed);
    for code in ["E41016", "E41017", "E41020"] {
        assert!(before.iter().any(|c| c == code), "{code} in {before:?}");
    }
    assert_eq!(after, [""; 0]);
    let mut r = request_to_run("a.slang");
    zeroed(&mut r);
    let printed = run(&session(&[("a.slang", UNSET)]).compile(&r));
    assert_eq!(printed, "0 0.000000 0\n5 0\n0 0 0\n9 0\n0 5\n0 0\n6\n");
}

const BELOW: &str = "interface IThing { }
struct Root { float a; }
struct Flat { float a; int b = 2; __init<let N : int = 3>(int x = 3) { b = x + 70; } }
struct Leaf : Root { int b = 2; __init<let N : int = 3>(int x = 3) { b = x + 70; } }
struct Thing : IThing { float a; int b = 2; __init<let N : int = 3>(int x = 3) { b = x + 70; } }
void main()
{
    Flat f = Flat(1.5); Leaf l = Leaf(1.5); Leaf m = { 1.5 }; Thing t = Thing(1.5);
    printf(\"%f %d\\n\", f.a, f.b);
    printf(\"%f %d %f %d\\n\", l.a, l.b, m.a, m.b);
    printf(\"%f %d\\n\", t.a, t.b);
}
";

/// With the option a struct that names a base or an interface promises that it needs no arguments, and then it is never made from its fields.
#[test]
fn a_base_takes_the_constructor_away_when_variables_start_with_zeros() {
    let mut r = request_to_run("a.slang");
    let printed = run(&session(&[("a.slang", BELOW)]).compile(&r));
    assert_eq!(printed, "1.500000 2\n1.500000 2 1.500000 2\n1.500000 2\n");
    zeroed(&mut r);
    let printed = run(&session(&[("a.slang", BELOW)]).compile(&r));
    assert_eq!(
        printed,
        "1.500000 2\n0.000000 71 0.000000 71\n0.000000 71\n"
    );
}

const BESIDE: &str = "struct Point { int a; int b = 9; }
extension Point { __init(int x = 7) { a = x + 50; } }
struct Sure : IDefaultInitializable { int a; int b = 9; }
struct Made { Point v; __init() { } }
struct Below : Point { int w = 4; }
struct Pair { Sure v[2]; }
struct Row { Point v[2]; }
static Point kept;
void main()
{
    Point a; Made b; Below c; Sure d; Pair e; Row f;
    printf(\"%d %d %d\\n\", a.a, kept.a, b.v.a);
    printf(\"%d %d %d\\n\", c.a, c.b, c.w);
    printf(\"%d %d %d\\n\", d.b, e.v[1].b, f.v[1].b);
    Point g = {};
    printf(\"%d %d\\n\", g.a, Point().a);
}
";

/// The option looks only for what a struct says itself, and for a base it makes a call, which finds the constructors of extensions too.
#[test]
fn constructors_of_extensions_do_not_give_the_zeros() {
    let mut r = request_to_run("a.slang");
    zeroed(&mut r);
    let printed = run(&session(&[("a.slang", BESIDE)]).compile(&r));
    assert_eq!(printed, "0 0 0\n57 9 4\n9 0 9\n57 57\n");
}

/// There is no texture that is zero, and all threads of a group would set the variable that they share.
#[test]
fn some_variables_have_no_value_to_start_with() {
    let source = "Texture2D<float4> image;
groupshared int counts[4];
RWStructuredBuffer<float> o;
[shader(\"compute\")] [numthreads(4, 1, 1)] void main(uint i : SV_GroupIndex)
{
    Texture2D<float4> chosen;
    if (i == 9) chosen = image;
    o[i] = chosen.Load(int3(0)).x + counts[i];
}
";
    let [before, after] = both("a.slang", source, zeroed);
    assert_eq!(before, ["E41035", "E41017"]);
    assert_eq!(after, before);
}

#[test]
fn a_dialect_does_not_leak_into_the_next_request() {
    let mut s = session(&[("a.hlsl", "float a;\nvoid f() { a = 1; }\n")]);
    let mut r = request("a.hlsl");
    r.warnings.hidden.push(39019);
    assert_eq!(codes(&s.compile(&r)), ["E30011"]);
    assignable(&mut r);
    assert_eq!(s.compile(&r).status, Status::Ok);
    r.dialect = Dialect::NONE;
    assert_eq!(codes(&s.compile(&r)), ["E30011"]);
}

#[test]
fn values_that_differ_between_threads_are_found_on_request() {
    let source = "RWStructuredBuffer<int> o;
void take(dynamic_uniform int v) { o[0] = v; }
struct Shared { dynamic_uniform int index; }
int twice(int x) { return x * 2; }
[shader(\"compute\")] [numthreads(4, 1, 1)] void main(int id : SV_DispatchThreadID, uniform int host)
{
    take(host);
    take(twice(host));
    take(twice(id));
    take(asDynamicUniform(id));
    int n = 0;
    for (int i = 0; i < 4; i++) { if (i == id) break; n += 1; }
    take(n);
    Shared s;
    s.index = host;
    s.index = id;
    take(s.index);
}
";
    let ask = |r: &mut Request| {
        hlsl(r);
        r.checks_uniformity = true;
    };
    let found = answer("a.slang", source, ask);
    let places: Vec<_> = found
        .messages
        .iter()
        .map(|m| (m.code.as_str(), m.place.line))
        .collect();
    let wanted = [("E41201", 9), ("E41201", 13), ("E41203", 16)];
    assert_eq!(places, wanted, "{}", pages(&found));
    assert!(codes(&answer("a.slang", source, hlsl)).is_empty());
}

#[test]
fn a_request_can_ask_what_derivatives_keep() {
    let source = "RWStructuredBuffer<float> o;
[Differentiable] float power(float x, int n)
{
    float y = 1;
    [MaxIters(8)] for (int i = 0; i < n; i++) y = y * x;
    return y;
}
[shader(\"compute\")] [numthreads(1, 1, 1)] void update(uint3 id : SV_DispatchThreadID)
{
    var x = diffPair(o[1], 0);
    bwd_diff(power)(x, int(id.x), 1);
    o[0] = x.d;
}
";
    let ask = |r: &mut Request| {
        hlsl(r);
        r.reports_kept = true;
    };
    let page = pages(&answer("a.slang", source, ask));
    assert!(
        page.starts_with("note: checkpointing context of "),
        "{page}"
    );
    assert!(page.contains("associated with: 'power'"), "{page}");
    assert!(page.contains("32 bytes (FixedArray<float, 8> )"), "{page}");
    // Some targets have no functions that could keep something, but the numbers are the same.
    for lang in Lang::ALL.into_iter().filter(|&l| l != Lang::Interp) {
        let ask = |r: &mut Request| {
            ask(r);
            r.targets = List::from([Target::Code(CodeTarget::new(Platform::new(lang)))]);
        };
        assert_eq!(pages(&answer("a.slang", source, ask)), page, "{lang:?}");
    }
    let source = source.replace("bwd_diff(power)(x, int(id.x), 1);", "");
    let told = pages(&answer("a.slang", &source, ask));
    assert_eq!(told, "note: no checkpoint contexts to report\n\n");
}

#[test]
fn warnings_come_in_groups() {
    let source = "struct V { float4 at; };
[shader(\"vertex\")] V main() { V v; return v; }
";
    let [plain, pedantic] = both("a.slang", source, |r| r.warnings.pedantic = true);
    let position = String::from("E38052");
    assert!(!plain.contains(&position), "{plain:?}");
    assert!(pedantic.contains(&position), "{pedantic:?}");
    let [_, named] = both("a.slang", source, |r| r.warnings.show([38052]));
    assert_eq!(named, pedantic);
    assert!(!plain.is_empty());
    let [_, essential] = both("a.slang", source, |r| r.warnings.essential_only = true);
    assert!(essential.is_empty(), "{essential:?}");
}
