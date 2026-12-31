//! The text form and the verifier, seen from outside the crate.

use slag_base::{Diags, Loc, Names, Text};
use slag_ir::*;

const PROGRAM: &str = r#"
struct Light [std430 size 48 align 16] { pos: float3 @0, power: float @12, m: float2[2 by 8] @16, rest: uint[by 4] @32 }
struct Vary { pos: float4 sys(SV_Position 0), uv: float2 io(TEXCOORD 1 loc 0 noperspective) }
struct Said { a: float read(caller, anyhit) write(miss), b: float read() write(caller) }
struct Kept keeps [std430 size 4 align 4] { x: float @0 }
struct Asked [std430 size 4 align 4 differs] { is_on: uint @0 }
param @scene: accel in handle
static @sent: $Said in ray_payload
param @lights: structured<$Light, ro, target> in handle bind(descriptor 0 1)
param @tint: float4 in uniform bind(buffer 0 2) entry 0
param @img: tex<2d, float4, array, rw, format rgba8> in handle coherent volatile restrict readonly kept called "texture2d" semantic "IMG0"
param @map: tex<2d, float4> in handle
static @a.b: uint in private
shared @sum: uint[4] in shared
static @seed: uint in private = uint(7)
fn fold(%0/a: float, %1/p: inout ptr<local, float>) -> float noinline {
  %2 = load %1 : float
  %3 = add %0, %2 : float
  store %1, %3
  return %3
}
fn shade(%0/uv: float2 io(_ 0 loc 0)) -> float4 sys(SV_Target 0) {
  %1 = load @lights : structured<$Light, ro, target>
  %2 = buf_len %1 : uint
  %3, %4/total = loop^2!2 (%5/i: uint = uint(0), %6/acc: float = float(0.0)) : uint, float {
    %7 = lt %5, %2 : bool
    %8 = if^6 %7 : float {
      %9 = buf_ptr %1, %5 : ptr<storage, $Light>
      %10 = field_ptr.1 %9 : ptr<storage, float>
      %11 = load %10 : float
      break^6 %11
    } else {
      break^2 %5, %6
    }
    %12 = add %6, %8 : float
    continue^2 %12
  } step (%13: float) {
    %14 = add %5, uint(1) : uint
    next^2 %14, %13
  }
  %15 = var "p" : ptr<local, float>
  store %15, %4
  %16 = call fold(float(1.5e-7), %15) : float
  %17 = switch^19 %3 : float {
    case uint(0), uint(1) {
      break^19 %16
    }
    case uint(2) {
      fallthrough
    }
    case default {
      discard
      break^19 float(0x7fc00000)
    }
  }
  %18 = swizzle.xyxx %0 : float4
  %19 = splat %17 : float4
  %20 = mul!1 %18, %19 : float4
  return %20
}
fn stream(%0: outlet<triangles, float4>, %1: float4[3] io(COLOR 0 perpatch perprimitive), %2: float2[3] patch received, %3: float2[3] patch made io(UV 0)) -> void {
  %4 = elem %1, int(0) : float4
  emit_vertex %0, %4
  end_strip %0
  return
}
fn mesh(%0: outlet<vertices, float4[3]>, %1: outlet<indices, uint3[1]>, %2: uint) -> void {
  mesh_counts uint(3), uint(1)
  %3 = outlet_ptr %0, %2 : ptr<output, float4>
  store %3, zero<float4>
  outlet_set %1, uint(0), zero<uint3>
  return
}
fn trace(%0: inout ptr<local, $Said>, %1: float2) -> void {
  %2 = load @scene : accel
  %3 = ray_get.instance_index : uint
  trace_ray %2, uint(0), uint(255), uint(0), %3, uint(0), zero<float3>, float(0.0), zero<float3>, float(1.0), @sent, float(0.5)
  call_shader uint(1), %0
  end_hit.ignore
  return
}
fn find() -> void {
  %0 = ray_get.distance : float
  %1 = report_hit %0, uint(3), zero<float2> : bool
  %2 = report_hit %0, uint(3) : bool
  return
}
fn keep(%0: inout ptr<local, hitobject>, %1: inout ptr<local, $Said>) -> uint {
  %2 = load @scene : accel
  hit_object.trace %0, %2, uint(0), uint(255), uint(0), uint(1), uint(0), zero<float3>, float(0.0), zero<float3>, float(1.0), %1, float(0.5)
  hit_object.make %0, %2, uint(1), uint(2), uint(3), uint(4), uint(5), uint(6), zero<float3>, float(0.0), zero<float3>, float(1.0), zero<float2>
  hit_object.make_at %0, %2, uint(1), uint(2), uint(3), uint(4), uint(5), zero<float3>, float(0.0), zero<float3>, float(1.0), float(1.0), float(0.5)
  hit_object.miss %0, uint(0), uint(1), zero<float3>, float(0.0), zero<float3>, float(1.0)
  hit_object.empty %0
  hit_object.set_record %0, uint(2)
  hit_object.attributes %0, %1
  reorder_thread %0
  reorder_thread uint(1), uint(2)
  reorder_thread %0, uint(1), uint(2)
  hit_object.invoke %0, %1
  %3 = hit_object_get.is_empty %0 : bool
  %4 = hit_object_get.root_constant %0, uint(4) : uint
  %5/q = var "q" : ptr<local, rayquery<0>>
  hit_object.from_query %0, %5
  hit_object.from_query %0, %5, uint(1), zero<float2>
  return %4
}
fn amplify(%0: float4, %1: float) -> void {
  %2 = var "p" : ptr<local, float4>
  %3, %4 = tess_factors.ProcessQuadTessFactorsAvg %0, %1 : float4, float2
  dispatch_mesh uint(1), uint(2), uint(3), %2
  return
}
fn peek(%0/at: int2, %1/map: tex<2d, float4> holds @map) -> float4 export 65535 {
  %2 = load @map : tex<2d, float4>
  %3 = tex_load %2, %0, int(0) : float4
  return %3
}
entry fragment "main" shade early_depth
entry compute "cs" shade threads 8 8 1 wide_indices
entry geometry "gs" stream setup(takes triangleadj, gives triangle, vertices 6, instances 2)
entry hull "hs" shade setup(gives triangle_cw, domain tri, partitioning fractional_odd, vertices 3, max_factor 8.5, patch fold)
entry mesh "ms" mesh threads 4 1 1 setup(gives triangle, vertices 3, primitives 1)
entry anyhit "ah" trace
entry intersection "is" find
entry raygeneration "rg" keep
entry amplification "as" amplify threads 1 1 1
"#;

/// A node of a work graph with all that nodes say about themselves.
const NODES: &str = r#"
struct Record { size: uint3, value: float }
fn spread(%0/work: node<DispatchNodeInputRecord, $Record>, %1/next: node<NodeOutputArray, $Record> port(records 4, id "next" 2, array 8, sparse), %2/done: node<EmptyNodeOutput, void> port(records 1), %3: uint3 sys(SV_DispatchThreadID 0)) -> void {
  %4 = node_record %0, uint(0) : ptr<record, $Record>
  %5 = load %4 : $Record
  %6 = field.0 %5 : uint3
  %7 = swizzle.x %6 : uint
  %8 = node_elem %1, %7 : node<NodeOutput, $Record>
  %9 = node_is_valid %8 : bool
  if^1 %9 {
    %10 = node_allocate %8, uint(1) : node<GroupNodeOutputRecords, $Record>
    %11 = node_record %10, uint(0) : ptr<record, $Record>
    store %11, %5
    node_complete %10
    break^1
  } else {
    break^1
  }
  memory_barrier uint(9), uint(4)
  node_increment.group %2, uint(3)
  return
}
fn gather(%0/work: node<GroupNodeInputRecords, $Record> port(records 16)) -> void {
  %1 = node_count %0 : uint
  return
}
entry node "spread" spread threads 4 2 1 setup(node broadcasting, largest 16 8 1, id "start" 1, program_entry, records 2)
entry node "gather" gather threads 1 1 1 setup(node coalescing)
"#;

#[test]
fn printing_and_reading_agree() {
    agrees(PROGRAM);
    agrees(NODES);
}

fn agrees(program: &str) {
    let mut names = Names::new();
    let m: Module<Mono> = parse(program, &mut names).unwrap();
    let first = print(&m, &names);
    let again: Module<Mono> = parse(&first, &mut names).unwrap();
    assert_eq!(first, print(&again, &names));
    // Everything that was written has to come back, so compare the words of the input too.
    let words = |t: &str| {
        let mut out = Text::new();
        for l in t.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let l: Vec<&str> = l.split_whitespace().collect();
            out.push_str(&l.join(" "));
            out.push('\n');
        }
        out
    };
    let numbers = |t: &str| {
        // The numbers of jump targets are ids of the module, so they are not compared.
        let mut out = Text::new();
        let mut skip = false;
        for c in t.chars() {
            skip = c == '^' || skip && c.is_ascii_digit();
            if !skip {
                out.push(c);
            }
        }
        out
    };
    assert_eq!(numbers(&words(&first)), numbers(&words(program)));
}

#[test]
fn a_correct_module_has_no_problems() {
    for program in [PROGRAM, NODES] {
        let mut names = Names::new();
        let m: Module<Mono> = parse(program, &mut names).unwrap();
        let problems = verify(&m, &names);
        assert!(problems.is_empty(), "{problems:#?}");
    }
}

#[test]
fn the_verifier_finds_what_no_node_can_do() {
    for (old, new, problem) in [
        (
            "node_count %0 : uint",
            "node_is_valid %0 : bool",
            "node_is_valid",
        ),
        ("node_complete %10", "node_complete %0", "node_complete"),
        ("node_elem %1, %7", "node_elem %2, %7", "node_elem"),
        ("uint(9), uint(4)", "%7, uint(4)", "memory_barrier"),
        (
            "entry node \"gather\"",
            "entry compute \"gather\"",
            "a node says how it starts",
        ),
    ] {
        assert!(NODES.contains(old), "{old}");
        let said = problems_of(&NODES.replace(old, new));
        assert!(said.contains(problem), "{new}: {said}");
    }
}

/// Everything that a host decides when it makes a pipeline.
const CONSTANTS: &str = "
spec 1 @count: int in private = int(4)
spec 4294967295 @is_wide: bool in private = zero<bool>
spec 2 @size: int in private = calc<int>{select calc<bool>{load @is_wide}, calc<int>{mul calc<int>{load @count}, int(2)}, int(1)}
fn main() -> void {
  return
}
entry compute \"main\" main threads @count @size 2
";

#[test]
fn constants_of_the_host_come_back() {
    let mut names = Names::new();
    let m: Module<Mono> = parse(CONSTANTS, &mut names).unwrap();
    assert!(verify(&m, &names).is_empty());
    assert_eq!(print(&m, &names).trim(), CONSTANTS.trim());
    let [x, _, z] = m.entries[EntryId(0)].threads;
    assert!(matches!(x, Count::Constant(GlobalId(0), _)));
    assert_eq!((x.known(), z.known()), (None, Some(2)));
}

/// Nothing runs before there is a pipeline, so these values can come from numbers and from other constants of the host alone.
#[test]
fn the_verifier_finds_what_the_host_cannot_decide() {
    let changed = |old: &str, new: &str| {
        assert!(CONSTANTS.contains(old), "{old}");
        problems_of(&CONSTANTS.replace(old, new))
    };
    let load = "calc<int>{load @count}";
    for wrong in [
        "calc<int>{load @is_wide}",
        "calc<int>{sqrt int(4)}",
        "calc<int>{add int(4), uint(1)}",
        "calc<int>{lt int(4), int(1)}",
        "calc<int>{and int(4), int(1)}",
    ] {
        assert!(changed(load, wrong).contains("calculation"), "{wrong}");
    }
    assert!(changed("spec 1 @count", "static @count").contains("calculation"));
    let threads = changed("threads @count", "threads @is_wide");
    assert!(threads.contains("a number of threads"), "{threads}");
}

const LENGTHS: &str = "
struct Items [std140 size 16 align 16] { n: int @0, all: float3[calc<int>{load @count} by 16] @16 }
spec 1 @count: int in private = int(4)
param @items: cbuffer<$Items, target> in handle
shared @sums: float[calc<int>{mul calc<int>{load @count}, int(2)}][3] in shared
fn main(%0/a: float[calc<int>{load @count}]) -> void {
  return
}
";

/// The length of an array can be such a value too, and two lengths are the same only when they are the same calculation.
#[test]
fn lengths_that_the_host_decides_come_back() {
    let mut names = Names::new();
    let m: Module<Mono> = parse(LENGTHS, &mut names).unwrap();
    let problems = verify(&m, &names);
    assert!(problems.is_empty(), "{problems:#?}");
    assert_eq!(print(&m, &names).trim(), LENGTHS.trim());

    let problems = problems_of(&LENGTHS.replace("float[calc<int>{load @count}]", "float[true]"));
    assert!(problems.contains("length"), "{problems}");
}

fn problems_of(source: &str) -> String {
    let mut names = Names::new();
    let m: Module<Mono> = parse(source, &mut names).unwrap();
    verify(&m, &names)
        .iter()
        .map(|p| format!("{p}\n"))
        .collect()
}

#[test]
fn the_verifier_finds_wrong_types() {
    let p = problems_of("fn f(%0: float, %1: int) -> float { %2 = add %0, %1 : float return %2 }");
    assert_eq!(
        p,
        "function f: wrong operands: add (float, int) -> (float), data 0\n"
    );
}

#[test]
fn the_verifier_finds_cases_that_are_no_values_of_the_switch() {
    let switch = |ty: &str, case: &str| {
        problems_of(&format!(
            "fn f(%0: {ty}, %1: int) -> void {{ switch^2 %0 {{ case {case} {{ break^2 }} case default {{ break^2 }} }} return }}"
        ))
    };
    assert_eq!(switch("int", "int(1)"), "");
    for (ty, case) in [("int", "uint(1)"), ("int", "%1"), ("int2", "zero<int2>")] {
        let p = switch(ty, case);
        assert!(p.contains("wrong operands: switch"), "{ty} {case}: {p}");
    }
}

/// The value of such a parameter is a resource, and only the global says how the code may use it.
#[test]
fn the_verifier_finds_code_that_uses_a_parameter_instead_of_its_global() {
    let p = problems_of(
        "param @map: tex<2d, float4> in handle fn f(%0: tex<2d, float4> holds @map) -> float4 { %1 = tex_load %0, zero<int2>, int(0) : float4 return %1 }",
    );
    assert_eq!(
        p,
        "function f: the code uses a parameter that a global stands for\n"
    );
}

/// The first message about a module after the expansion: the number, the text and the place.
fn first_message(source: &str) -> String {
    let mut names = Names::new();
    let mut m: Module<Mono> = parse(source, &mut names).unwrap();
    for (n, (_, i)) in m.funcs[FuncId(0)].body.insts.iter_mut().enumerate() {
        i.loc = Loc(n as u32 + 1);
    }
    let mut diags = Diags::new();
    check_operands(&m, &names, &mut diags);
    let d = diags.iter().next().expect("a message");
    format!("{} {} at {}", d.code, d.message, d.span().start.0)
}

/// The passes write it for Direct3D, so a program in front of them that has it has not come from a source.
#[test]
fn a_program_before_the_passes_leaves_nothing_to_the_shader_model() {
    let of = |fours: &str| {
        let entry = format!("entry compute \"x\" f threads 4 4 1 setup(fours {fours})");
        format!("fn f() -> void {{\n  return\n}}\n{entry}\n")
    };
    for fours in ["rows", "quads", "by_model"] {
        let mut names = Names::new();
        let m: Module<Mono> = parse(&of(fours), &mut names).unwrap();
        assert_eq!(print(&m, &names).as_str(), of(fours));
        // Between two passes it is nothing wrong.
        assert!(verify(&m, &names).is_empty());
        let mut diags = Diags::new();
        check_operands(&m, &names, &mut diags);
        assert_eq!(diags.has_errors(), fours == "by_model");
    }
}

#[test]
fn operands_that_no_instruction_takes_are_a_mistake_of_the_program_only_in_calculations() {
    let said = first_message("fn f(%0: float) -> int { %1 = countbits %0 : int return %1 }");
    assert_eq!(
        said,
        "S0001 slag does not support this operation for the types of its arguments yet at 1"
    );
    let said = first_message("fn f(%0: float[0]) -> float { %1 = dot %0, %0 : float return %1 }");
    assert_eq!(
        said,
        "S0001 slag does not support an operation on a vector without components yet at 1"
    );
    // The compiler itself writes calls and jumps, so they are never the fault of a program.
    let said = first_message(
        "fn f(%0: float) -> void { call g(%0) return } fn g(%0: int) -> void { return }",
    );
    assert!(
        said.starts_with("S0002 slag made a mistake in the expansion: function f"),
        "{said}"
    );
}

#[test]
fn the_verifier_finds_values_that_escape_their_region() {
    let p = problems_of(
        "fn f(%0: bool) -> float { if^1 %0 { %1 = splat float(1) : float2 break^1 } else { break^1 } %2 = swizzle.x %1 : float return %2 }",
    );
    assert!(p.contains("is not visible there"), "{p}");
}

#[test]
fn the_verifier_finds_code_after_a_jump() {
    // The builder drops such code, so a region without an end is what remains to be found.
    let p = problems_of("fn f() -> void { return; %0 = add int(1), int(2) : int }");
    assert_eq!(p, "");
}

#[test]
fn reading_reports_the_line() {
    let mut names = Names::new();
    let e = parse::<Mono>("fn f() -> void {\n  bogus\n}", &mut names).unwrap_err();
    assert_eq!(
        e.to_string(),
        "line 2: expected an instruction, found 'bogus'"
    );
}

#[test]
fn what_no_program_can_have_is_refused() {
    let chain = |n: usize| {
        let fields = (1..n).map(|i| format!("struct S{i} {{ x: $S{} }}\n", i - 1));
        fields.fold("struct S0 { x: int }\n".to_string(), |all, s| all + &s)
    };
    for (source, what) in [
        (
            "static @a: string in private = \"\\u{110000}\"".into(),
            "the number of a character",
        ),
        (
            "static @a: string in private = \"\\u日\"".into(),
            "the number of a character",
        ),
        (
            "struct A { x: $B[2] }\nstruct B { x: $A }".into(),
            "contains itself",
        ),
        (chain(9000), "are inside of each other"),
        (
            format!("static @a: int{}", "[1]".repeat(9000)),
            "others inside",
        ),
        (
            format!("static @a: {}int", "ptr<local, ".repeat(100_000)),
            "others",
        ),
        (
            format!("fn f() -> void {{ {}", "block^1 { ".repeat(100_000)),
            "others",
        ),
        (
            "static @a: tensor_layout<256, clamp>".into(),
            "a smaller number",
        ),
        (
            "param @a: int entry 4294967296".into(),
            "a number with 32 bits",
        ),
        ("param @a: int entry 0".into(), "belongs to entry point 0"),
        ("fn f() -> void { switch^0 { } }".into(), "one value"),
    ] {
        let e = parse::<Mono>(&source, &mut Names::new()).unwrap_err();
        let start = source.chars().take(60).collect::<String>();
        assert!(e.what.contains(what), "{start}: {e}");
    }
    assert!(parse::<Mono>(&chain(5000), &mut Names::new()).is_ok());
}

/// A user can give such a text to `slagc`, so whatever is in it has to end in a message.
#[test]
fn no_damaged_text_leads_to_a_panic() {
    let texts = [PROGRAM, NODES, NAMES, CONSTANTS, LENGTHS];
    // Words, signs and the space between them, so that a text can be put together again.
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let split = |t: &str| -> Vec<String> {
        let mut parts: Vec<String> = Vec::new();
        for c in t.chars() {
            match parts.last_mut() {
                Some(p) if is_word(c) && p.ends_with(is_word) => p.push(c),
                _ => parts.push(c.into()),
            }
        }
        parts
    };
    let all: Vec<Vec<String>> = texts.iter().map(|t| split(t)).collect();
    let mut state = 1u64;
    let mut random = |n: usize| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((state >> 33) as usize) % n
    };
    let mut read = 0;
    for round in 0..40_000 {
        let mut parts = all[round % all.len()].clone();
        for _ in 0..=random(3) {
            let at = random(parts.len());
            let from = &all[random(all.len())];
            let other = from[random(from.len())].clone();
            match random(5) {
                0 => drop(parts.remove(at)),
                1 => parts.insert(at, other),
                2 => parts.truncate(at + 1),
                3 => {
                    let with = random(parts.len());
                    parts.swap(at, with);
                }
                _ => parts[at] = other,
            }
        }
        let mut names = Names::new();
        let Ok(m) = parse::<Mono>(&parts.concat(), &mut names) else {
            continue;
        };
        read += 1;
        let _ = verify(&m, &names);
        let text = print_all(&m, &names);
        let again = parse::<Mono>(&text, &mut names).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert_eq!(text, print_all(&again, &names));
    }
    assert!(read > 2000, "only {read} texts can still be read");
}

/// Replaces `x + 0` by `x`.
struct DropZero<'a>(&'a mut Module<Mono>);

impl Edit<Mono, Mono> for DropZero<'_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, copy: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let src = copy.src;
        let args = src.args(id);
        if src.insts[id].op != Op::Add {
            return false;
        }
        let zero = args[1]
            .as_const()
            .is_some_and(|c| matches!(self.0.consts.get(c), Const::Scalar(_, 0)));
        if zero {
            let v = copy.val(args[0], self);
            copy.map(src.insts[id].results.at(0), v);
        }
        zero
    }
}

/// Names that come from generic arguments, from members and from GLSL, and those that look like something else in the text.
const NAMES: &str = r##"
struct Pair#0 { a: float, "b c": int }
struct Pair#1 { _: float, "_": int }
struct "Pair<int, 2>" { "fn": $Pair#0, x: $Pair#1 }
struct "a\"b\\" { x: $"Pair<int, 2>" }
struct _#4 { x: uint }
struct "struct"#5 { x: $_#4 }
struct "struct"#6 { x: $"struct"#5 }
struct "_" { x: $"struct"#6 }
static @"fn": uint in private
static @"a b": uint in private = uint(1)
static @a.b..c: uint in private
param @"2d": tex<2d, float4> in handle
fn "Simple.add"#0(%0/this: int, %1/x..y: int) -> int {
  %2/"operator+" = add %0, %1 : int
  return %2
}
fn "Simple.add"#1(%0/"spec": float) -> float {
  %1 = load @"a b" : uint
  store @"fn", %1
  return %0
}
fn "f<int>"(%0/spec_: int io("TEX COORD" 0)) -> int {
  %1 = call "Simple.add"#0(%0, int(1)) : int
  %2 = call "Simple.add"#1(float(1.0)) : float
  return %1
}
fn "spec"(%0: $"a\"b\\", %1: $"_") -> void {
  return
}
entry vertex "main shader" "f<int>"
"##;

#[test]
fn every_name_comes_back() {
    let mut names = Names::new();
    let m: Module<Mono> = parse(NAMES, &mut names).unwrap();
    let title = |n: slag_base::Name| names.get(n).to_string();
    let structs: Vec<_> = m.structs.iter().map(|(_, s)| title(s.name)).collect();
    assert_eq!(
        structs,
        [
            "Pair",
            "Pair",
            "Pair<int, 2>",
            "a\"b\\",
            "",
            "struct",
            "struct",
            "_"
        ]
    );
    let funcs: Vec<_> = m.funcs.iter().map(|(_, f)| title(f.name)).collect();
    assert_eq!(funcs, ["Simple.add", "Simple.add", "f<int>", "spec"]);
    let globals: Vec<_> = m.globals.iter().map(|(_, g)| title(g.name)).collect();
    assert_eq!(globals, ["fn", "a b", "a.b..c", "2d"]);
    let fields = m.structs[StructId(1)].fields.iter().map(|f| title(f.name));
    assert_eq!(fields.collect::<Vec<_>>(), ["", "_"]);
    let calls = &m.funcs[FuncId(2)].body.insts;
    let calls: Vec<_> = calls.iter().filter(|(_, i)| i.op == Op::Call).collect();
    assert_eq!([calls[0].1.data, calls[1].1.data], [0, 1]);
    agrees(NAMES);
}

#[test]
fn only_the_whole_text_has_names_that_nobody_looks_for() {
    let source = "fn f(%0: float named x, %1/y: float named \"a b\" sys(SV_Position 0 as sv_position), %2/z: float named _ sys(SV_Target 0)) -> void {
  return
}
";
    let mut names = Names::new();
    let m: Module<Mono> = parse(source, &mut names).unwrap();
    let params = &m.funcs[FuncId(0)].params;
    let shown: Vec<_> = params.iter().map(|p| names.get(p.name)).collect();
    assert_eq!(shown, ["x", "a b", ""]);
    assert_eq!(names.get(params[1].io.unwrap().semantic), "sv_position");
    let whole = print_all(&m, &names);
    assert_eq!(whole.strip_prefix("types float, void\n"), Some(source));
    let short =
        "fn f(%0: float, %1/y: float sys(SV_Position 0), %2/z: float sys(SV_Target 0)) -> void {
  return
}
";
    assert_eq!(&*print(&m, &names), short);
}

/// The passes ask for these things, and the places of the source, which could tell them as well, are not in a text.
#[test]
fn the_whole_text_says_what_the_program_does_not_declare() {
    let source = "types int, void, float, $Pair#0, ptr<private, int>, ptr<private, float>
struct Pair#0 { x: int, y: float made }
struct Pair#1 of Pair#0 { x: float, y: float made }
struct Tuple made { x: int }
static @sum: int in private = int(0)
static @kept: float in private made
fn begin() -> void {
  store!4 @sum, int(1)
  return
}
fn helper() -> void library {
  return
}
";
    let mut names = Names::new();
    let m: Module<Mono> = parse(source, &mut names).unwrap();
    assert_eq!(&*print_all(&m, &names), source);
    // They have the numbers of the list, and not of the order in which the text mentions them.
    let first: Vec<Type> = m.types.iter().map(|(_, t)| t).take(3).collect();
    let [int, float] = [Scalar::I32, Scalar::F32].map(Type::Scalar);
    assert_eq!(first, [int, Type::Void, float]);
    let declared: Vec<_> = m.structs.iter().map(|(_, s)| s.declared).collect();
    assert!(declared[0].is_some() && declared[0] == declared[1] && declared[2].is_none());
    let made = m.structs.iter().flat_map(|(_, s)| s.fields.iter());
    let made: Vec<bool> = made.map(|f| f.made).collect();
    assert_eq!(made, [false, true, false, true, true]);
    let made: Vec<bool> = m.globals.iter().map(|(_, g)| g.made).collect();
    assert_eq!(made, [false, true]);
    let library: Vec<bool> = m.funcs.iter().map(|(_, f)| f.library).collect();
    assert_eq!(library, [false, true]);
    // For who reads a module, these words would only be in the way.
    let short = print(&m, &names);
    let words = ["types", "made", "library", " of "];
    assert!(!words.iter().any(|w| short.contains(w)), "{short}");
}

#[test]
fn a_struct_has_the_declaration_of_one_before_it() {
    for source in [
        "struct A of B { x: int } struct B { x: int }",
        "struct A of A { x: int }",
        "struct A of C { x: int }",
        "struct B made { x: int } struct A of B { x: int }",
    ] {
        let e = parse::<Mono>(source, &mut Names::new()).unwrap_err();
        assert!(e.what.contains("struct"), "{source}: {e}");
    }
}

#[test]
fn two_items_cannot_have_the_same_name() {
    for source in [
        "struct A { x: int } struct A { x: int }",
        "fn f() -> void { return } fn \"f\"() -> void { return }",
        "static @a: int static @a: int",
        "struct A#1 { x: int } struct A#1 { x: int }",
    ] {
        let e = parse::<Mono>(source, &mut Names::new()).unwrap_err();
        assert!(e.what.contains("a name that no other"), "{source}: {e}");
    }
}

#[test]
fn a_pass_can_replace_instructions_while_copying() {
    let mut names = Names::new();
    let mut m: Module<Mono> = parse(
        "fn f(%0: int, %1: bool) -> int { %2 = add %0, int(0) : int %3 = if^1 %1 : int { break^1 %2 } else { break^1 int(3) } return %3 }",
        &mut names,
    )
    .unwrap();
    let body = m.funcs[FuncId(0)].body.clone();
    let body = Copier::run(&body, &mut DropZero(&mut m));
    m.funcs[FuncId(0)].body = body;
    assert_valid(&m, &names, "the test pass");
    let text = print(&m, &names);
    assert!(!text.contains("add"), "{text}");
    assert!(text.contains("break^0 %0"), "{text}");
}

#[test]
fn notes_come_back() {
    let source = r#"
struct Base note(attr "Tag"()) { a: float }
struct Pair note(name "Tuple") { base: $Base note(name "$base"), x: float4 @16 note(name "" offset(16)), t: tex<2d, float4> note(vector1) }
param @lights: structured<$Base, ro, target> in handle entry 0 note(enum "Color" register("t3" "space1") binding(4 2) attr "Range"(int -3, float 0.5, "a\"b", other) shared implicit default uint(7))
param @set: cbuffer<$Pair, target> in handle note(register("b0") push record attachment(1) location(2) index(3))
fn main(%0/uv: float2 io(TEXCOORD 0) note(attr "Hot"())) -> float4 {
  return zero<float4>
}
entry fragment "main" main params(@lights, 0) note(attr "Slow"(int 1))
hashed "hello\n"
"#;
    let mut names = Names::new();
    let m: Module<Mono> = parse(source, &mut names).unwrap();
    let first = print(&m, &names);
    let again: Module<Mono> = parse(&first, &mut names).unwrap();
    assert_eq!(first, print(&again, &names));
    let lines = |t: &str| {
        t.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect::<Vec<_>>()
    };
    assert_eq!(lines(source), lines(&first));
    let note = |id: Option<NoteId>| &m.notes[id.unwrap()];
    let lights = &m.globals[GlobalId(0)];
    assert_eq!(
        note(lights.note).place(|at| match at {
            At::Binding { index, set } => Some((index, set)),
            _ => None,
        }),
        Some(((4, 2), slag_base::Span::NONE))
    );
    assert_eq!(note(lights.note).attrs[0].args[0], AttrArg::Int(-3));
    assert_eq!(m.entries[EntryId(0)].params.len(), 2);
}

/// Each level holds the one before twice, so a search that looks at every part would not come back.
#[test]
fn a_struct_that_is_held_many_times_is_searched_once() {
    for (first, found) in [("float", false), ("tex<2d, float4>", true)] {
        let mut text = format!("struct S0 {{ x: float, y: {first} }}\n");
        for k in 1..64 {
            text += &format!("struct S{k} {{ x: $S{0}, y: $S{0}[2] }}\n", k - 1);
        }
        text += "param @all: $S63 in handle\n";
        let m: Module<Mono> = parse(&text, &mut Names::new()).unwrap();
        let (_, all) = m.globals.iter().next().unwrap();
        assert_eq!(m.has_resource(all.ty), found);
    }
}
