//! Loops in which all threads do the same, and the way out that they get.

mod common;

use common::*;
use slag_base::Names;
use slag_ir::*;
use slag_passes::*;

fn settled(m: &Module<Mono>, lang: Lang, names: &mut Names) -> Module<Mono> {
    let mut m = m.clone();
    alike::settle(&mut m, &Platform::new(lang), names);
    m
}
fn check(lang: Lang, text: &str, expected: &str) {
    let (m, mut names) = read(text);
    let new = settled(&m, lang, &mut names);
    assert_valid(&new, &names, "the loops");
    expect(print(&new, &names).as_ref(), expected);
}

/// A compute shader for Metal with one loop in it.
///
/// It hands on what `%12/x` was one round before, and `%14/s`, which starts as `start` and is `next` in the next round.
/// `%3/id` is the number of the thread, `%5/n` is known only when the shader runs, `%11/k` counts the rounds and `%15` is the same number without a sign.
struct Shader {
    /// The type of `x`.
    ty: &'static str,
    rounds: &'static str,
    start: &'static str,
    within: &'static str,
    next: &'static str,
}

/// All threads do the same in this one.
const ALIKE: Shader = Shader {
    ty: "int",
    rounds: "%5",
    start: "uint(0)",
    within: "",
    next: "%14",
};

fn text_of(s: &Shader) -> String {
    let Shader {
        ty,
        rounds,
        start,
        within,
        next,
    } = s;
    format!(
        r#"
        param @in: structured<int, ro, std430> in handle
        param @out: structured<uint, rw, std430> in handle
        param @tex: tex<2d, float4> in handle
        fn main(%0/tid: uint3 sys(SV_DispatchThreadID 0)) -> void {{
          %1/in = load @in : structured<int, ro, std430>
          %2/out = load @out : structured<uint, rw, std430>
          %3/id = swizzle.x %0 : uint
          %4 = buf_ptr %1, uint(4) : ptr<storage, int>
          %5/n = load %4 : int
          %8, %9 = loop^1 (%11/k: int = int(0), %12/x: {ty} = {ty}(4), %13/last: {ty} = {ty}(0), %14/s: uint = {start}) : {ty}, uint {{
            %10 = ge %11, {rounds} : bool
            if^2 %10 {{
              break^1 %13, %14
            }} else {{
              break^2
            }}
            %15 = cast %11 : uint
            {within}
            %16 = mul %12, {ty}(3) : {ty}
            %17 = add %11, int(1) : int
            continue^1 %17, %16, %12, {next}
          }} step (%20: int, %21: {ty}, %22: {ty}, %23: uint) {{
            next^1 %20, %21, %22, %23
          }}
          %30 = cast %8 : uint
          %31 = mul %30, %9 : uint
          %32 = add %3, uint(8) : uint
          %33 = buf_ptr %2, %32 : ptr<storage, uint>
          store %33, %31
          return
        }}
        entry compute "main" main threads 4 1 1
        "#
    )
}

/// How many `if`s get the condition.
fn conditions(lang: Lang, text: &str) -> usize {
    let (m, mut names) = read(text);
    let new = settled(&m, lang, &mut names);
    assert_valid(&new, &names, "the loops");
    let new = print(&new, &names).as_ref().to_string();
    // None of these texts has such an instruction of its own.
    let found = new.matches(" = or ").count();
    if found == 0 {
        expect(&new, print(&m, &names).as_ref());
    }
    found
}

/// Programs whose last function is a compute shader. The evaluator finds the number of the thread in a variable.
fn check_programs(
    lang: Lang,
    seeds: std::ops::Range<u64>,
    make: impl Fn(u64, &mut Names) -> Module<Mono>,
    arguments: impl Fn(&Module<Mono>, FuncId, &mut random::Rng) -> Vec<eval::V>,
) {
    let (all, mut changed) = (seeds.end - seeds.start, 0);
    check_made(None, seeds, make, arguments, |m, names| {
        let mut m = m.clone();
        let last = FuncId(m.funcs.len() as u32 - 1);
        m.entries.push(EntryPoint {
            name: names.add("main"),
            func: last,
            stage: Stage::Compute,
            threads: [Count::Known(1); 3],
            early_depth: false,
            wide_indices: false,
            setup: Setup::default(),
            params: Default::default(),
            note: None,
        });
        let mut new = settled(&m, lang, names);
        let number = [5, 6, 7].map(|n| new.uint(n));
        let is_input = |g: &&mut Global| g.kind == GlobalKind::Input;
        if let Some(g) = new.globals.iter_mut().map(|(_, g)| g).find(is_input) {
            let all = number.map(|n| n.as_const().unwrap());
            g.init = Some(new.consts.add(Const::Composite(g.ty, all.into())));
        }
        changed += u64::from(print(&new, names) != print(&m, names));
        Some(new)
    });
    assert!(
        changed > all / 20,
        "only {changed} of {all} have such loops for {lang:?}"
    );
}

/// A loop in functions that are called with the same numbers by all threads.
#[test]
fn functions_take_the_condition_from_those_that_call_them() {
    let text = r#"
        param @in: structured<int, ro, std430> in handle
        param @out: structured<int, rw, std430> in handle
        fn last(%0/n: int) -> int {
          %1 = loop^1 (%2/k: int = int(0), %3/x: int = int(4), %4/last: int = int(0)) : int {
            %5 = ge %2, %0 : bool
            if^2 %5 { break^1 %4 } else { break^2 }
            %6 = mul %3, int(3) : int
            %7 = add %2, int(1) : int
            continue^1 %7, %6, %3
          } step (%8: int, %9: int, %10: int) { next^1 %8, %9, %10 }
          return %1
        }
        fn twice(%0/n: int) -> int {
          %1 = call last(%0) : int
          %2 = call last(%1) : int
          return %2
        }
        fn unused(%0/n: int) -> int {
          %1 = call twice(%0) : int
          return %1
        }
        fn main(%0/tid: uint3 sys(SV_DispatchThreadID 0)) -> void {
          %1/in = load @in : structured<int, ro, std430>
          %2/out = load @out : structured<int, rw, std430>
          %3 = buf_ptr %1, uint(4) : ptr<storage, int>
          %4/n = load %3 : int
          %5 = call twice(%4) : int
          %6 = swizzle.x %0 : uint
          %7 = buf_ptr %2, %6 : ptr<storage, int>
          store %7, %5
          return
        }
        entry compute "main" main threads 4 1 1
        "#;
    check(
        Lang::Metal,
        text,
        r#"
        param @in: structured<int, ro, std430> in handle
        param @out: structured<int, rw, std430> in handle
        fn last(%0/n: int, %1: bool) -> int {
          %2 = loop^0 (%3/k: int = int(0), %4/x: int = int(4), %5/last: int = int(0)) : int {
            %6 = ge %3, %0 : bool
            %7 = or %1, %6 : bool
            if^3 %7 {
              break^0 %5
            } else {
              break^3
            }
            %8 = mul %4, int(3) : int
            %9 = add %3, int(1) : int
            continue^0 %9, %8, %4
          } step (%10: int, %11: int, %12: int) {
            next^0 %10, %11, %12
          }
          return %2
        }
        fn twice(%0/n: int, %1: bool) -> int {
          %2 = call last(%0, %1) : int
          %3 = call last(%2, %1) : int
          return %3
        }
        fn unused(%0/n: int) -> int {
          %1 = call twice(%0, false) : int
          return %1
        }
        fn main(%0/tid: uint3 sys(SV_DispatchThreadID 0)) -> void {
          %1 = swizzle.x %0 : uint
          %2 = add %1, uint(1) : uint
          %3 = mul %1, %2 : uint
          %4 = bitand %3, uint(1) : uint
          %5/never = ne %4, uint(0) : bool
          %6/in = load @in : structured<int, ro, std430>
          %7/out = load @out : structured<int, rw, std430>
          %8 = buf_ptr %6, uint(4) : ptr<storage, int>
          %9/n = load %8 : int
          %10 = call twice(%9, %5) : int
          %11 = swizzle.x %0 : uint
          %12 = buf_ptr %7, %11 : ptr<storage, int>
          store %12, %10
          return
        }
        entry compute "main" main threads 4 1 1
        "#,
    );
}

/// The text of an entry point up to the condition, or up to its end if it does not get one.
fn check_start(lang: Lang, params: &str, more: &str, expected: &str) {
    let text = format!(
        r#"
        struct Pixel {{ place: float4 sys(SV_Position 0), color: float4 io(COLOR 0) }}
        {more}
        param @out: structured<uint, rw, std430> in handle
        fn main({params}) -> void {{
          %20/out = load @out : structured<uint, rw, std430>
          %21 = loop^1 (%22/k: uint = uint(0), %23/x: uint = uint(4), %24/last: uint = uint(0)) : uint {{
            %25 = ge %22, uint(100) : bool
            if^2 %25 {{ break^1 %24 }} else {{ break^2 }}
            %26 = mul %23, uint(3) : uint
            %27 = add %22, uint(1) : uint
            continue^1 %27, %26, %23
          }} step (%28: uint, %29: uint, %30: uint) {{ next^1 %28, %29, %30 }}
          %31 = buf_ptr %20, uint(0) : ptr<storage, uint>
          store %31, %21
          return
        }}
        "#
    );
    let (m, mut names) = read(&text);
    let new = settled(&m, lang, &mut names);
    assert_valid(&new, &names, "the loops");
    let new = print(&new, &names).as_ref().to_string();
    let start = new
        .split_inclusive('\n')
        .take_while(|l| !l.contains("= loop^"));
    expect(&start.collect::<String>(), expected);
}

#[test]
fn a_fragment_shader_uses_its_place_as_its_number() {
    let entry = "entry fragment \"main\" main";
    check_start(
        Lang::Metal,
        "%0/p: $Pixel",
        entry,
        r#"
        struct Pixel { place: float4 sys(SV_Position 0), color: float4 io(COLOR 0) }
        param @out: structured<uint, rw, std430> in handle
        fn main(%0/p: $Pixel) -> void {
          %1 = field.0 %0 : float4
          %2 = swizzle.x %1 : float
          %3 = cast %2 : uint
          %4 = add %3, uint(1) : uint
          %5 = mul %3, %4 : uint
          %6 = bitand %5, uint(1) : uint
          %7/never = ne %6, uint(0) : bool
          %8/out = load @out : structured<uint, rw, std430>
        "#,
    );
}

#[test]
fn a_vertex_shader_gets_its_number() {
    let entry = "entry vertex \"main\" main";
    check_start(
        Lang::Metal,
        "%0/at: float4 io(AT 0)",
        entry,
        r#"
        struct Pixel { place: float4 sys(SV_Position 0), color: float4 io(COLOR 0) }
        param @out: structured<uint, rw, std430> in handle
        fn main(%0/at: float4 io(AT 0), %1: uint sys(SV_VulkanVertexID 0)) -> void {
          %2 = add %1, uint(1) : uint
          %3 = mul %1, %2 : uint
          %4 = bitand %3, uint(1) : uint
          %5/never = ne %4, uint(0) : bool
          %6/out = load @out : structured<uint, rw, std430>
        "#,
    );
}

#[test]
fn a_compute_shader_for_vulkan_gets_its_number() {
    let entry = "entry compute \"main\" main threads 4 1 1";
    check_start(
        Lang::Spirv,
        "",
        entry,
        r#"
        struct Pixel { place: float4 sys(SV_Position 0), color: float4 io(COLOR 0) }
        param @out: structured<uint, rw, std430> in handle
        input @SV_DispatchThreadID: uint3 in input sys(SV_DispatchThreadID 0) entry 0
        fn main() -> void {
          %0 = load @SV_DispatchThreadID : uint3
          %1 = swizzle.x %0 : uint
          %2 = add %1, uint(1) : uint
          %3 = mul %1, %2 : uint
          %4 = bitand %3, uint(1) : uint
          %5/never = ne %4, uint(0) : bool
          %6/out = load @out : structured<uint, rw, std430>
        "#,
    );
}

#[test]
fn a_compute_shader_for_vulkan_uses_the_number_that_it_has() {
    let entry = "
        input @id: uint3 in input sys(SV_DispatchThreadID 0) entry 0
        entry compute \"main\" main threads 4 1 1";
    check_start(
        Lang::Spirv,
        "",
        entry,
        r#"
        struct Pixel { place: float4 sys(SV_Position 0), color: float4 io(COLOR 0) }
        input @id: uint3 in input sys(SV_DispatchThreadID 0) entry 0
        param @out: structured<uint, rw, std430> in handle
        fn main() -> void {
          %0 = load @id : uint3
          %1 = swizzle.x %0 : uint
          %2 = add %1, uint(1) : uint
          %3 = mul %1, %2 : uint
          %4 = bitand %3, uint(1) : uint
          %5/never = ne %4, uint(0) : bool
          %6/out = load @out : structured<uint, rw, std430>
        "#,
    );
}

/// Metal has no such stage, so what is written for it never gets to Apple's compiler.
#[test]
fn a_geometry_shader_stays_as_it_is() {
    let entry = "entry geometry \"main\" main";
    check_start(
        Lang::Spirv,
        "",
        entry,
        r#"
        struct Pixel { place: float4 sys(SV_Position 0), color: float4 io(COLOR 0) }
        param @out: structured<uint, rw, std430> in handle
        fn main() -> void {
          %0/out = load @out : structured<uint, rw, std430>
        "#,
    );
}

#[test]
fn a_shader_for_direct3d_stays_as_it_is() {
    let entry = "entry compute \"main\" main threads 4 1 1";
    check_start(
        Lang::Hlsl,
        "",
        entry,
        r#"
        struct Pixel { place: float4 sys(SV_Position 0), color: float4 io(COLOR 0) }
        param @out: structured<uint, rw, std430> in handle
        fn main() -> void {
          %0/out = load @out : structured<uint, rw, std430>
        "#,
    );
}

/// Whether a loop gets the condition.
fn check_loops(all: &[(&str, bool, Shader)]) {
    for (what, is_wanted, s) in all {
        let found = conditions(Lang::Metal, &text_of(s));
        assert_eq!(found, usize::from(*is_wanted), "{what}");
    }
}

#[test]
fn a_loop_gets_a_way_out_that_no_thread_takes() {
    check(
        Lang::Metal,
        &text_of(&ALIKE),
        r#"
        param @in: structured<int, ro, std430> in handle
        param @out: structured<uint, rw, std430> in handle
        param @tex: tex<2d, float4> in handle
        fn main(%0/tid: uint3 sys(SV_DispatchThreadID 0)) -> void {
          %1 = swizzle.x %0 : uint
          %2 = add %1, uint(1) : uint
          %3 = mul %1, %2 : uint
          %4 = bitand %3, uint(1) : uint
          %5/never = ne %4, uint(0) : bool
          %6/in = load @in : structured<int, ro, std430>
          %7/out = load @out : structured<uint, rw, std430>
          %8/id = swizzle.x %0 : uint
          %9 = buf_ptr %6, uint(4) : ptr<storage, int>
          %10/n = load %9 : int
          %11, %12 = loop^10 (%13/k: int = int(0), %14/x: int = int(4), %15/last: int = int(0), %16/s: uint = uint(0)) : int, uint {
            %17 = ge %13, %10 : bool
            %18 = or %5, %17 : bool
            if^13 %18 {
              break^10 %15, %16
            } else {
              break^13
            }
            %19 = cast %13 : uint
            %20 = mul %14, int(3) : int
            %21 = add %13, int(1) : int
            continue^10 %21, %20, %14, %16
          } step (%22: int, %23: int, %24: int, %25: uint) {
            next^10 %22, %23, %24, %25
          }
          %26 = cast %11 : uint
          %27 = mul %26, %12 : uint
          %28 = add %8, uint(8) : uint
          %29 = buf_ptr %7, %28 : ptr<storage, uint>
          store %29, %27
          return
        }
        entry compute "main" main threads 4 1 1
        "#,
    );
}

/// The compiler writes the rounds of short loops out, and then no loop is left.
#[test]
fn short_loops_stay_as_they_are() {
    let with = |rounds, within| Shader {
        rounds,
        within,
        ..ALIKE
    };
    // The compiler asks for the texel only once in each round, but for the division four times as much is counted as for a sum.
    let divisions = "%40 = div %11, %5 : int\n%41 = div %40, %5 : int\n%42 = div %41, %5 : int";
    let in_the_middle =
        "%40 = eq %5, int(57) : bool\nif^4 %40 { break^1 %13, %14 } else { break^4 }";
    check_loops(&[
        ("a few rounds", false, with("int(8)", "")),
        ("many rounds", true, with("int(100)", "")),
        ("many instructions", true, with("int(16)", divisions)),
        ("another way out", true, with("int(8)", in_the_middle)),
    ]);
}

/// Such a loop has to stay in the code of the threads.
#[test]
fn a_loop_that_hands_on_a_number_of_the_thread_stays_as_it_is() {
    let with = |start, within, next| Shader {
        start,
        within,
        next,
        ..ALIKE
    };
    let mixed =
        "%40 = bitxor %14, %3 : uint\n%41 = mul %40, uint(5) : uint\n%42 = add %41, %15 : uint";
    let found = "%40 = eq %15, %3 : bool\n%41 = select %40, uint(5), %14 : uint";
    let replaced = "%40 = eq %15, uint(7) : bool\n%41 = select %40, %15, %14 : uint";
    check_loops(&[
        ("calculated with it", false, with("uint(0)", mixed, "%42")),
        ("chosen by it", false, with("uint(0)", found, "%41")),
        (
            "starts with it",
            false,
            with("%3", "%40 = add %14, %15 : uint", "%40"),
        ),
        // The compiler knows what comes out of these without the rounds in between.
        ("replaced now and then", true, with("%3", replaced, "%41")),
        (
            "the same more in each round",
            true,
            with("uint(0)", "%40 = add %14, %3 : uint", "%40"),
        ),
        (
            "made anew in each round",
            true,
            with("uint(0)", "%40 = add %15, %3 : uint", "%40"),
        ),
    ]);
}

#[test]
fn a_loop_in_which_each_thread_has_something_to_do_stays_as_it_is() {
    let with = |within, next| Shader {
        within,
        next,
        ..ALIKE
    };
    let texel = "
        %40 = load @tex : tex<2d, float4>
        %41 = tex_load %40, zero<int2>, int(0) : float4
        %42 = swizzle.x %41 : float
        %43 = cast %42 : uint
        %44 = add %14, %43 : uint";
    let atomic = "
        %40 = buf_ptr %2, uint(7) : ptr<storage, uint>
        %41 = atomic.add.device %40, uint(1) : uint";
    let along = "
        %40 = buf_ptr %2, %15 : ptr<storage, uint>
        store %40, %15";
    let at_one_place = "
        %40 = buf_ptr %2, uint(7) : ptr<storage, uint>
        store %40, %15";
    let in_a_loop = "
        loop^4 (%40: uint = uint(0)) {
          %41 = ge %40, uint(100) : bool
          if^5 %41 { break^4 } else { break^5 }
          %42 = add %40, %15 : uint
          %43 = buf_ptr %2, %42 : ptr<storage, uint>
          store %43, %42
          %44 = add %40, uint(1) : uint
          continue^4 %44
        } step (%45: uint) { next^4 %45 }";
    check_loops(&[
        ("a texel", false, with(texel, "%44")),
        ("an atomic addition", false, with(atomic, "%14")),
        ("a barrier", false, with("barrier.sync.shared", "%14")),
        (
            "a store to another place in each round",
            false,
            with(along, "%14"),
        ),
        // The compiler moves these out of the loop.
        ("a store to one place", true, with(at_one_place, "%14")),
        (
            "a store to another place in each of 100 rounds",
            true,
            Shader {
                rounds: "int(100)",
                ..with(along, "%14")
            },
        ),
        ("a store in a loop of its own", true, with(in_a_loop, "%14")),
    ]);
}

#[test]
fn a_loop_that_the_threads_leave_in_different_rounds_stays_as_it_is() {
    let with = |within| Shader { within, ..ALIKE };
    let changes = "
        %40 = add %3, %15 : uint
        %41 = buf_ptr %1, %40 : ptr<storage, int>
        %42 = load %41 : int
        %43 = eq %42, int(99) : bool
        if^4 %43 { break^1 %13, %14 } else { break^4 }";
    // The compiler can ask for this before the loop.
    let stays = "
        %40 = eq %3, uint(99) : bool
        if^4 %40 { break^1 %13, %14 } else { break^4 }";
    check_loops(&[
        ("a condition that changes", false, with(changes)),
        ("a condition that stays the same", true, with(stays)),
    ]);
}

/// The compiler mixes these up even in loops that stay in the code of the threads.
#[test]
fn a_loop_with_small_integers_and_two_ways_out_gets_another_one() {
    let mixed = "%40 = bitxor %14, %3 : uint\n%41 = mad %40, uint(5), %15 : uint";
    let leaves = "
        %40 = bitxor %14, %3 : uint
        %41 = mad %40, uint(5), %15 : uint
        %42 = gt %12, int16_t(99) : bool
        if^4 %42 { break^1 %12, %14 } else { break^4 }";
    let differs = "
        %40 = bitxor %14, %3 : uint
        %41 = mad %40, uint(5), %15 : uint
        %42 = gt %41, uint(99) : bool
        if^4 %42 { break^1 %12, %14 } else { break^4 }";
    let with = |ty, within| Shader {
        ty,
        within,
        next: "%41",
        ..ALIKE
    };
    check_loops(&[
        ("one way out", false, with("int16_t", mixed)),
        ("two ways out", true, with("int16_t", leaves)),
        (
            "two ways out, one for some threads",
            false,
            with("int16_t", differs),
        ),
    ]);
}

/// Apple's compiler breaks off when it wants to put a product into the place of such a loop, and DXC refuses the product that it has made.
#[test]
fn a_loop_that_only_adds_up_integers_gets_a_way_out() {
    let text = |ty: &str, rounds: &str, what: &str| {
        format!(
            r#"
            param @out: structured<uint, rw, std430> in handle
            fn f(%0/id: uint, %1/n: uint) -> {ty} {{
              %2 = loop^1 (%3/k: uint = uint(0), %4/s: {ty} = {ty}(0)) : {ty} {{
                %5 = gt %3, {rounds} : bool
                if^2 %5 {{ break^1 %4 }} else {{ break^2 }}
                {what}
                %7 = cast %6 : {ty}
                %8 = add %4, %7 : {ty}
                %9 = add %3, uint(1) : uint
                continue^1 %9, %8
              }} step (%10: uint, %11: {ty}) {{ next^1 %10, %11 }}
              return %2
            }}
            fn main(%0/id: uint3 sys(SV_DispatchThreadID 0)) -> void {{
              %1/out = load @out : structured<uint, rw, std430>
              %2/x = swizzle.x %0 : uint
              %3 = buf_ptr %1, %2 : ptr<storage, uint>
              %4/n = load %3 : uint
              %5 = call f(%2, %4) : {ty}
              %6 = cast %5 : uint
              store %3, %6
              return
            }}
            entry compute "main" main threads 4 1 1
            "#
        )
    };
    let product = "%6 = mul %3, %0 : uint";
    for (what, on_metal, on_hlsl, text) in [
        (
            "a product with a number of the thread",
            true,
            true,
            text("uint", "%1", product),
        ),
        ("with signs", true, true, text("int", "%1", product)),
        (
            "a shift",
            false,
            true,
            text("uint", "%1", "%6 = shl %3, uint(2) : uint"),
        ),
        (
            "another calculation",
            false,
            false,
            text("uint", "%1", "%6 = max %3, %0 : uint"),
        ),
        (
            "a known number of rounds",
            false,
            false,
            text("uint", "uint(100)", product),
        ),
        (
            "small integers",
            false,
            true,
            text("uint16_t", "%1", product),
        ),
    ] {
        for (lang, is_wanted) in [(Lang::Metal, on_metal), (Lang::Hlsl, on_hlsl)] {
            let found = conditions(lang, &text);
            assert_eq!(found, usize::from(is_wanted), "{what} for {lang:?}");
        }
    }
}

/// The compilers put variables and functions out of the way before they look at a loop.
#[test]
fn a_sum_in_a_variable_or_a_function_counts_as_well() {
    let text = |what: &str| {
        format!(
            r#"
            static @sum: uint in private
            param @out: structured<uint, rw, std430> in handle
            fn add(%0/s: inout ptr<local, uint>, %1/k: uint) -> void {{
              %2 = load %0 : uint
              %3 = add %2, %1 : uint
              store %0, %3
              return
            }}
            fn most(%0/s: inout ptr<local, uint>, %1/k: uint) -> void {{
              %2 = load %0 : uint
              %3 = max %2, %1 : uint
              store %0, %3
              return
            }}
            fn main(%0/id: uint3 sys(SV_DispatchThreadID 0)) -> void {{
              %1/out = load @out : structured<uint, rw, std430>
              %2/x = swizzle.x %0 : uint
              %3 = buf_ptr %1, %2 : ptr<storage, uint>
              %4/n = load %3 : uint
              %5 = var : ptr<local, uint>
              loop^1 (%6/k: uint = uint(0)) {{
                %7 = gt %6, %4 : bool
                if^2 %7 {{ break^1 }} else {{ break^2 }}
                {what}
                %20 = add %6, uint(1) : uint
                continue^1 %20
              }} step (%21: uint) {{ next^1 %21 }}
              %22 = load %5 : uint
              %23 = load @sum : uint
              %24 = add %22, %23 : uint
              store %3, %24
              return
            }}
            entry compute "main" main threads 4 1 1
            "#
        )
    };
    for (what, is_wanted, within) in [
        (
            "in a variable",
            true,
            "%8 = load @sum : uint
             %9 = add %8, %6 : uint
             store @sum, %9",
        ),
        ("in a function", true, "call add(%5, %6)"),
        (
            "a function that does something else",
            false,
            "call most(%5, %6)",
        ),
        (
            "with numbers from a buffer",
            false,
            "%8 = load %5 : uint
             %9 = buf_ptr %1, %6 : ptr<storage, uint>
             %10 = load %9 : uint
             %11 = add %8, %10 : uint
             store %5, %11",
        ),
    ] {
        for lang in [Lang::Metal, Lang::Hlsl] {
            let found = conditions(lang, &text(within));
            assert_eq!(found, usize::from(is_wanted), "{what} for {lang:?}");
        }
    }
}

/// Another input would have to come from the stage before, so the condition is made of what ends the loop.
#[test]
fn a_function_for_direct3d_takes_nothing_more() {
    check(
        Lang::Hlsl,
        r#"
        fn f(%0/from: int2) -> uint {
          %1 = loop^1 (%2/k: int = int(0), %3/s: uint = uint(0)) : uint {
            %4 = swizzle.y %0 : int
            %5 = lt %2, %4 : bool
            if^2 %5 { break^2 } else { break^1 %3 }
            %6 = cast %2 : uint
            %7 = add %3, %6 : uint
            %8 = add %2, int(1) : int
            continue^1 %8, %7
          } step (%9: int, %10: uint) { next^1 %9, %10 }
          return %1
        }
        "#,
        r#"
        fn f(%0/from: int2) -> uint {
          %1 = loop^0 (%2/k: int = int(0), %3/s: uint = uint(0)) : uint {
            %4 = swizzle.y %0 : int
            %5 = lt %2, %4 : bool
            %6 = swizzle.x %0 : int
            %7 = cast %6 : uint
            %8 = add %7, uint(1) : uint
            %9 = mul %7, %8 : uint
            %10 = bitand %9, uint(1) : uint
            %11/never = ne %10, uint(0) : bool
            %12 = not %5 : bool
            %13 = or %11, %12 : bool
            if^11 %13 {
              break^0 %3
            } else {
              break^11
            }
            %14 = cast %2 : uint
            %15 = add %3, %14 : uint
            %16 = add %2, int(1) : int
            continue^0 %16, %15
          } step (%17: int, %18: uint) {
            next^0 %17, %18
          }
          return %1
        }
        "#,
    );
}

fn first() -> u64 {
    std::env::var("SLAG_FIRST_PROGRAM").map_or(1, |s| s.parse().unwrap())
}

#[test]
fn random_programs_compute_the_same() {
    for (size, functions) in [(5, 1), (12, 2), (30, 3)] {
        let options = random::Options {
            size,
            functions,
            ..Default::default()
        };
        let make = |seed, names: &mut Names| random::module(seed, options, names);
        let seeds = first()..first() + programs() / 4;
        check_programs(Lang::Spirv, seeds, make, random::arguments);
    }
}

#[test]
fn random_loops_compute_the_same() {
    let seeds = first()..first() + programs();
    for lang in [Lang::Spirv, Lang::Hlsl] {
        check_programs(lang, seeds.clone(), loops::module, loops::arguments);
    }
}
