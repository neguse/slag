//! Lists in the memory of a thread, which Apple's compiler only keeps right inside of a struct.

mod common;

use common::*;
use slag_base::Names;
use slag_ir::*;
use slag_passes::*;

fn wrapped(m: &Module<Mono>, lang: Lang, names: &mut Names) -> Module<Mono> {
    let mut m = m.clone();
    lists::wrap(&mut m, &Platform::new(lang), names);
    m
}
fn check(lang: Lang, text: &str, expected: &str) {
    let (m, mut names) = read(text);
    let m = wrapped(&m, lang, &mut names);
    assert_valid(&m, &names, "the lists");
    expect(print(&m, &names).as_ref(), expected);
}
fn check_kept(langs: &[Lang], text: &str) {
    let (m, names) = read(text);
    for &lang in langs {
        check(lang, text, print(&m, &names).as_ref());
    }
}

#[test]
fn random_programs_compute_the_same() {
    for (lists, lang) in [(0, Lang::Wgsl), (40, Lang::Glsl)] {
        let options = random::Options {
            lists,
            ..Default::default()
        };
        let (mut all, mut changed) = (0, 0);
        check_sizes(options, |m, names| {
            let mut m = m.clone();
            // The test calls the last function itself. The other ones can have callers outside of the program too.
            let last = m.funcs.len() - 1;
            for (_, f) in m.funcs.iter_mut().skip(last % 2).step_by(2) {
                f.inline = Inline::Exported(!0);
            }
            let new = wrapped(&m, lang, names);
            all += 1;
            changed += usize::from(new.structs.len() > m.structs.len());
            Some(new)
        });
        assert!(changed > all / 4, "only {changed} of {all} have such lists");
    }
}

#[test]
fn a_list_that_a_branch_changes_becomes_a_struct() {
    check(
        Lang::Metal,
        "
        fn get(%0/x: uint, %1/c: bool) -> float {
          %2/k = var : ptr<local, float[4]>
          store %2, const<float[4]>{float(1.0), float(2.0), float(3.0), float(4.0)}
          if^1 %1 {
            %3 = elem_ptr %2, int(1) : ptr<local, float>
            store %3, float(5.0)
            break^1
          } else {
            break^1
          }
          %4 = elem_ptr %2, %0 : ptr<local, float>
          %5 = load %4 : float
          return %5
        }
        ",
        "
        struct List { data: float[4] }
        fn get(%0/x: uint, %1/c: bool) -> float {
          %2/k = var : ptr<local, $List>
          store %2, const<$List>{const<float[4]>{float(1.0), float(2.0), float(3.0), float(4.0)}}
          if^2 %1 {
            %3 = field_ptr.0 %2 : ptr<local, float[4]>
            %4 = elem_ptr %3, int(1) : ptr<local, float>
            store %4, float(5.0)
            break^2
          } else {
            break^2
          }
          %5 = field_ptr.0 %2 : ptr<local, float[4]>
          %6 = elem_ptr %5, %0 : ptr<local, float>
          %7 = load %6 : float
          return %7
        }
        ",
    );
}

/// Nothing can get lost in a variable that never gets anything else. But naga gives each one zeros first.
#[test]
fn a_list_with_a_single_content_stays() {
    let text = "
        fn get(%0/x: uint, %1/a: float) -> float {
          %2/k = var : ptr<local, float[3]>
          %3 = make %1, float(2.0), %1 : float[3]
          store %2, %3
          %4 = elem_ptr %2, %0 : ptr<local, float>
          %5 = load %4 : float
          return %5
        }
        ";
    check_kept(&[Lang::Metal, Lang::Spirv, Lang::Glsl], text);
    check(
        Lang::Wgsl,
        text,
        "
        struct List { data: float[3] }
        fn get(%0/x: uint, %1/a: float) -> float {
          %2/k = var : ptr<local, $List>
          %3 = make %1, float(2.0), %1 : float[3]
          %4 = make %3 : $List
          store %2, %4
          %5 = field_ptr.0 %2 : ptr<local, float[3]>
          %6 = elem_ptr %5, %0 : ptr<local, float>
          %7 = load %6 : float
          return %7
        }
        ",
    );
}

/// Structs of small numbers are hit too, and other passes take care of a list in which nobody searches.
#[test]
fn every_list_that_a_loop_changes_becomes_a_struct() {
    check(
        Lang::Metal,
        "
        struct Item { weight: half, on: bool, flags: bool2 }
        fn get(%0/x: uint, %1/c: bool) -> float {
          %2/items = var : ptr<local, $Item[3]>
          %3/vectors = var : ptr<local, float4[3]>
          %4/known = var : ptr<local, float[3]>
          loop^1 (%5/i: uint = uint(0)) {
            %6 = lt %5, uint(3) : bool
            if^2 %6 { break^2 } else { break^1 }
            %7 = elem_ptr %2, %5 : ptr<local, $Item>
            store %7, const<$Item>{half(1.0), true, const<bool2>{true, false}}
            %8 = elem_ptr %3, %5 : ptr<local, float4>
            store %8, const<float4>{float(1.0), float(2.0), float(3.0), float(4.0)}
            continue^1
          } step () {
            %9 = add %5, uint(1) : uint
            next^1 %9
          }
          %10 = elem_ptr %4, int(1) : ptr<local, float>
          store %10, float(2.0)
          %11 = elem_ptr %2, %0 : ptr<local, $Item>
          %12 = field_ptr.0 %11 : ptr<local, half>
          %13 = load %12 : half
          %14 = elem_ptr %3, %0 : ptr<local, float4>
          %15 = load %14 : float4
          %16 = load %10 : float
          %17 = cast %13 : float
          %18 = swizzle.x %15 : float
          %19 = add %16, %17 : float
          %20 = add %18, %19 : float
          return %20
        }
        ",
        "
        struct Item { weight: half, on: bool, flags: bool2 }
        struct List#1 { data: $Item[3] }
        struct List#2 { data: float4[3] }
        fn get(%0/x: uint, %1/c: bool) -> float {
          %2/items = var : ptr<local, $List#1>
          %3/vectors = var : ptr<local, $List#2>
          %4/known = var : ptr<local, float[3]>
          loop^3 (%5/i: uint = uint(0)) {
            %6 = lt %5, uint(3) : bool
            if^5 %6 {
              break^5
            } else {
              break^3
            }
            %7 = field_ptr.0 %2 : ptr<local, $Item[3]>
            %8 = elem_ptr %7, %5 : ptr<local, $Item>
            store %8, const<$Item>{half(1.0), true, const<bool2>{true, false}}
            %9 = field_ptr.0 %3 : ptr<local, float4[3]>
            %10 = elem_ptr %9, %5 : ptr<local, float4>
            store %10, const<float4>{float(1.0), float(2.0), float(3.0), float(4.0)}
            continue^3
          } step () {
            %11 = add %5, uint(1) : uint
            next^3 %11
          }
          %12 = elem_ptr %4, int(1) : ptr<local, float>
          store %12, float(2.0)
          %13 = field_ptr.0 %2 : ptr<local, $Item[3]>
          %14 = elem_ptr %13, %0 : ptr<local, $Item>
          %15 = field_ptr.0 %14 : ptr<local, half>
          %16 = load %15 : half
          %17 = field_ptr.0 %3 : ptr<local, float4[3]>
          %18 = elem_ptr %17, %0 : ptr<local, float4>
          %19 = load %18 : float4
          %20 = load %12 : float
          %21 = cast %16 : float
          %22 = swizzle.x %19 : float
          %23 = add %20, %21 : float
          %24 = add %22, %23 : float
          return %24
        }
        ",
    );
}

/// DXC keeps every list right, and nothing else stands between it and the device.
#[test]
fn direct3d_keeps_its_lists() {
    check_kept(
        &[Lang::Hlsl, Lang::Dxil],
        "
        static @k: float[3] in private
        fn get(%0/x: uint) -> float {
          %1 = elem_ptr @k, %0 : ptr<private, float>
          store %1, float(1.0)
          %2 = elem_ptr @k, uint(1) : ptr<private, float>
          %3 = load %2 : float
          return %3
        }
        ",
    );
}

#[test]
fn functions_take_and_give_the_struct() {
    check(
        Lang::Metal,
        "
        fn change(%0/k: inout ptr<local, int[3]>, %1/x: uint) -> void noinline {
          %2 = elem_ptr %0, %1 : ptr<local, int>
          store %2, int(7)
          return
        }
        fn look(%0/k: int[3], %1/x: uint) -> int noinline {
          %2 = elem %0, %1 : int
          return %2
        }
        fn make(%0/x: int) -> int[3] noinline {
          %1 = gt %0, int(3) : bool
          if^1 %1 { return const<int[3]>{int(1), int(2), int(3)} } else { break^1 }
          %2 = make %0, int(5), %0 : int[3]
          return %2
        }
        fn main(%0/x: uint, %1/y: int) -> int {
          %2/k = var : ptr<local, int[3]>
          %3 = call make(%1) : int[3]
          store %2, %3
          call change(%2, %0)
          %4 = load %2 : int[3]
          %5 = call look(%4, %0) : int
          return %5
        }
        ",
        "
        struct List { data: int[3] }
        fn change(%0/k: inout ptr<local, $List>, %1/x: uint) -> void noinline {
          %2 = field_ptr.0 %0 : ptr<local, int[3]>
          %3 = elem_ptr %2, %1 : ptr<local, int>
          store %3, int(7)
          return
        }
        fn look(%0/k: $List, %1/x: uint) -> int noinline {
          %2 = field.0 %0 : int[3]
          %3 = elem %2, %1 : int
          return %3
        }
        fn make(%0/x: int) -> $List noinline {
          %1 = gt %0, int(3) : bool
          if^1 %1 {
            return const<$List>{const<int[3]>{int(1), int(2), int(3)}}
          } else {
            break^1
          }
          %2 = make %0, int(5), %0 : int[3]
          %3 = make %2 : $List
          return %3
        }
        fn main(%0/x: uint, %1/y: int) -> int {
          %2/k = var : ptr<local, $List>
          %3 = call make(%1) : $List
          store %2, %3
          call change(%2, %0)
          %4 = load %2 : $List
          %5 = call look(%4, %0) : int
          return %5
        }
        ",
    );
}

/// The others only know plain lists, so what they get is a copy, and what they change comes back.
#[test]
fn code_outside_of_the_program_keeps_its_lists() {
    check(
        Lang::Metal,
        "
        fn change(%0/k: inout ptr<local, int[3]>, %1/x: uint) -> void noinline {
          %2 = elem_ptr %0, %1 : ptr<local, int>
          store %2, int(7)
          return
        }
        fn shared(%0/k: inout ptr<local, int[3]>, %1/with: int[3], %2/x: uint) -> int[3] export 65535 {
          call change(%0, %2)
          %3 = elem %1, %2 : int
          %4 = elem_ptr %0, int(0) : ptr<local, int>
          store %4, %3
          %5 = load %0 : int[3]
          return %5
        }
        fn main(%0/x: uint) -> int {
          %1/k = var : ptr<local, int[3]>
          store %1, const<int[3]>{int(1), int(2), int(3)}
          %2 = load %1 : int[3]
          %3 = call shared(%1, %2, %0) : int[3]
          store %1, %3
          %4 = elem_ptr %1, %0 : ptr<local, int>
          %5 = load %4 : int
          return %5
        }
        ",
        "
        struct List { data: int[3] }
        fn change(%0/k: inout ptr<local, $List>, %1/x: uint) -> void noinline {
          %2 = field_ptr.0 %0 : ptr<local, int[3]>
          %3 = elem_ptr %2, %1 : ptr<local, int>
          store %3, int(7)
          return
        }
        fn shared(%0/k: inout ptr<local, int[3]>, %1/with: int[3], %2/x: uint) -> int[3] export 65535 {
          %3 = var : ptr<local, $List>
          %4 = field_ptr.0 %3 : ptr<local, int[3]>
          %5 = load %0 : int[3]
          store %4, %5
          call change(%3, %2)
          %6 = load %4 : int[3]
          store %0, %6
          %7 = elem %1, %2 : int
          %8 = elem_ptr %0, int(0) : ptr<local, int>
          store %8, %7
          %9 = load %0 : int[3]
          return %9
        }
        fn main(%0/x: uint) -> int {
          %1/k = var : ptr<local, $List>
          store %1, const<$List>{const<int[3]>{int(1), int(2), int(3)}}
          %2 = field_ptr.0 %1 : ptr<local, int[3]>
          %3 = load %2 : int[3]
          %4 = field_ptr.0 %1 : ptr<local, int[3]>
          %5 = var : ptr<local, int[3]>
          %6 = load %4 : int[3]
          store %5, %6
          %7 = call shared(%5, %3, %0) : int[3]
          %8 = make %7 : $List
          %9 = load %5 : int[3]
          store %4, %9
          store %1, %8
          %10 = field_ptr.0 %1 : ptr<local, int[3]>
          %11 = elem_ptr %10, %0 : ptr<local, int>
          %12 = load %11 : int
          return %12
        }
        ",
    );
}

/// Whoever calls such a function hands it a plain list, which gets its struct inside.
#[test]
fn a_list_from_outside_of_the_program_gets_a_struct_when_it_changes() {
    check(
        Lang::Metal,
        "
        fn shared(%0/k: int[3], %1/x: uint) -> int export 65535 {
          %2 = var : ptr<local, int[3]>
          store %2, %0
          %3 = elem_ptr %2, int(0) : ptr<local, int>
          store %3, int(7)
          %4 = elem_ptr %2, %1 : ptr<local, int>
          %5 = load %4 : int
          return %5
        }
        ",
        "
        struct List { data: int[3] }
        fn shared(%0: int[3], %1/x: uint) -> int export 65535 {
          %2/k = make %0 : $List
          %3 = var : ptr<local, $List>
          store %3, %2
          %4 = field_ptr.0 %3 : ptr<local, int[3]>
          %5 = elem_ptr %4, int(0) : ptr<local, int>
          store %5, int(7)
          %6 = field_ptr.0 %3 : ptr<local, int[3]>
          %7 = elem_ptr %6, %1 : ptr<local, int>
          %8 = load %7 : int
          return %8
        }
        ",
    );
}

#[test]
fn a_static_variable_becomes_a_struct_with_its_first_values() {
    check(
        Lang::Spirv,
        "
        static @k: float[3] in private = const<float[3]>{float(1.0), float(2.0), float(3.0)}
        fn change(%0/x: uint) -> void {
          %1 = elem_ptr @k, %0 : ptr<private, float>
          store %1, float(4.0)
          return
        }
        fn main(%0/x: uint) -> float[3] export 65535 {
          call change(%0)
          %1 = load @k : float[3]
          store @k, zero<float[3]>
          return %1
        }
        ",
        "
        struct List { data: float[3] }
        static @k: $List in private = const<$List>{const<float[3]>{float(1.0), float(2.0), float(3.0)}}
        fn change(%0/x: uint) -> void {
          %1 = field_ptr.0 @k : ptr<private, float[3]>
          %2 = elem_ptr %1, %0 : ptr<private, float>
          store %2, float(4.0)
          return
        }
        fn main(%0/x: uint) -> float[3] export 65535 {
          call change(%0)
          %1 = field_ptr.0 @k : ptr<private, float[3]>
          %2 = load %1 : float[3]
          store @k, const<$List>{zero<float[3]>}
          return %2
        }
        ",
    );
}

/// A part of a value is a copy, whatever has made the value.
#[test]
fn a_list_from_a_result_is_a_copy() {
    check(
        Lang::Metal,
        "
        struct Pair { list: float3[2], n: uint }
        fn give(%0/n: uint) -> $Pair noinline {
          %1 = make zero<float3[2]>, %0 : $Pair
          return %1
        }
        fn main(%0/x: uint) -> float3 {
          %1 = call give(%0) : $Pair
          %2 = field.0 %1 : float3[2]
          %3/a = var : ptr<local, float3[2]>
          store %3, %2
          %4 = elem_ptr %3, %0 : ptr<local, float3>
          %5 = load %4 : float3
          return %5
        }
        ",
        "
        struct Pair { list: float3[2], n: uint }
        struct List { data: float3[2] }
        fn give(%0/n: uint) -> $Pair noinline {
          %1 = make zero<float3[2]>, %0 : $Pair
          return %1
        }
        fn main(%0/x: uint) -> float3 {
          %1 = call give(%0) : $Pair
          %2 = field.0 %1 : float3[2]
          %3 = make %2 : $List
          %4/a = var : ptr<local, $List>
          store %4, %3
          %5 = field_ptr.0 %4 : ptr<local, float3[2]>
          %6 = elem_ptr %5, %0 : ptr<local, float3>
          %7 = load %6 : float3
          return %7
        }
        ",
    );
}

/// A converter makes a variable of a value that the program uses more than once.
#[test]
fn values_are_structs_too() {
    check(
        Lang::Metal,
        "
        struct Pair { lists: float3[2][2], n: uint }
        fn main(%0/x: uint, %1/c: bool, %2/p: $Pair) -> float3 {
          %3/p = var : ptr<local, $Pair>
          store %3, %2
          %4 = field_ptr.0 %3 : ptr<local, float3[2][2]>
          %5 = elem_ptr %4, %0 : ptr<local, float3[2]>
          %6/used = load %5 : float3[2]
          %7/a = var : ptr<local, float3[2]>
          %8/b = var : ptr<local, float3[2]>
          store %7, %6
          store %8, %6
          %9 = if^1 %1 : float3[2] { break^1 %6 } else { break^1 zero<float3[2]> }
          %10 = elem %9, %0 : float3
          %11 = elem_ptr %7, %0 : ptr<local, float3>
          %12 = load %11 : float3
          %13 = elem_ptr %8, %0 : ptr<local, float3>
          %14 = load %13 : float3
          %15 = add %10, %12 : float3
          %16 = add %15, %14 : float3
          // Nobody needs a variable for this one.
          %17 = elem_ptr %4, int(0) : ptr<local, float3[2]>
          %18 = load %17 : float3[2]
          %19 = elem %18, %0 : float3
          %20 = add %16, %19 : float3
          return %20
        }
        ",
        "
        struct Pair { lists: float3[2][2], n: uint }
        struct List { data: float3[2] }
        fn main(%0/x: uint, %1/c: bool, %2/p: $Pair) -> float3 {
          %3/p = var : ptr<local, $Pair>
          store %3, %2
          %4 = field_ptr.0 %3 : ptr<local, float3[2][2]>
          %5 = elem_ptr %4, %0 : ptr<local, float3[2]>
          %6 = load %5 : float3[2]
          %7/used = make %6 : $List
          %8/a = var : ptr<local, $List>
          %9/b = var : ptr<local, $List>
          store %8, %7
          store %9, %7
          %10 = if^10 %1 : $List {
            break^10 %7
          } else {
            break^10 const<$List>{zero<float3[2]>}
          }
          %11 = field.0 %10 : float3[2]
          %12 = elem %11, %0 : float3
          %13 = field_ptr.0 %8 : ptr<local, float3[2]>
          %14 = elem_ptr %13, %0 : ptr<local, float3>
          %15 = load %14 : float3
          %16 = field_ptr.0 %9 : ptr<local, float3[2]>
          %17 = elem_ptr %16, %0 : ptr<local, float3>
          %18 = load %17 : float3
          %19 = add %12, %15 : float3
          %20 = add %19, %18 : float3
          %21 = elem_ptr %4, int(0) : ptr<local, float3[2]>
          %22 = load %21 : float3[2]
          %23 = elem %22, %0 : float3
          %24 = add %20, %23 : float3
          return %24
        }
        ",
    );
}

/// glslang makes a plain variable of a value to search in it, but it finds the parts of something where they are.
#[test]
fn glslang_searches_new_lists_only_in_structs() {
    check(
        Lang::Glsl,
        "
        struct Pair { list: float3[2], rows: float3[2][3] }
        static @done: uint in private
        fn main(%0/x: uint, %1/p: $Pair, %2/v: float3) -> float3 {
          %3 = field.0 %1 : float3[2]
          %4 = elem %3, %0 : float3
          %5 = field.1 %1 : float3[2][3]
          %6 = elem %5, %0 : float3[2]
          %7 = elem %6, %0 : float3
          %8 = make %4, %7 : float3[2]
          %9 = elem %8, %0 : float3
          // This one has to be kept while something changes.
          %10 = field.1 %1 : float3[2][3]
          %11 = elem %10, uint(1) : float3[2]
          store @done, uint(1)
          %12 = elem %11, %0 : float3
          %13 = add %9, %12 : float3
          return %13
        }
        ",
        "
        struct Pair { list: float3[2], rows: float3[2][3] }
        struct List#1 { data: float3[2] }
        struct List#2 { data: float3[2][3] }
        static @done: uint in private
        fn main(%0/x: uint, %1/p: $Pair, %2/v: float3) -> float3 {
          %3 = field.0 %1 : float3[2]
          %4 = elem %3, %0 : float3
          %5 = field.1 %1 : float3[2][3]
          %6 = elem %5, %0 : float3[2]
          %7 = elem %6, %0 : float3
          %8 = make %4, %7 : float3[2]
          %9 = make %8 : $List#1
          %10 = field.0 %9 : float3[2]
          %11 = elem %10, %0 : float3
          %12 = field.1 %1 : float3[2][3]
          %13 = elem %12, uint(1) : float3[2]
          %14 = make %13 : $List#1
          store @done, uint(1)
          %15 = field.0 %14 : float3[2]
          %16 = elem %15, %0 : float3
          %17 = add %11, %16 : float3
          return %17
        }
        ",
    );
}

/// The source has no struct, so a debugger gets the whole list whenever something in it changes.
#[test]
fn a_debugger_sees_the_list_of_the_source() {
    check(
        Lang::Spirv,
        "
        struct Pair { n: uint, list: float[3] }
        fn main(%0/x: uint, %1/c: bool) -> float {
          %2/k = var!1 : ptr<local, float[3]>
          store %2, const<float[3]>{float(1.0), float(2.0), float(3.0)}
          if^1 %1 {
            %3/pair = shown \"pair\" : $Pair
            tell %3, %2, uint(1)
            %4 = elem_ptr %2, %0 : ptr<local, float>
            store %4, float(4.0)
            break^1
          } else {
            break^1
          }
          %5 = elem_ptr %2, uint(0) : ptr<local, float>
          store %5, float(5.0)
          %6 = elem_ptr %2, %0 : ptr<local, float>
          %7 = load %6 : float
          return %7
        }
        ",
        "
        struct Pair { n: uint, list: float[3] }
        struct List { data: float[3] }
        fn main(%0/x: uint, %1/c: bool) -> float {
          %2/k = var : ptr<local, $List>
          %3 = shown : float[3]
          store %2, const<$List>{const<float[3]>{float(1.0), float(2.0), float(3.0)}}
          %4 = field_ptr.0 %2 : ptr<local, float[3]>
          %5 = load %4 : float[3]
          tell %3, %5
          if^6 %1 {
            %6/pair = shown \"pair\" : $Pair
            %7 = field_ptr.0 %2 : ptr<local, float[3]>
            %8 = load %7 : float[3]
            tell %3, %8
            tell %6, %8, uint(1)
            %9 = field_ptr.0 %2 : ptr<local, float[3]>
            %10 = elem_ptr %9, %0 : ptr<local, float>
            store %10, float(4.0)
            %11 = field_ptr.0 %2 : ptr<local, float[3]>
            %12 = load %11 : float[3]
            tell %3, %12
            tell %6, %12, uint(1)
            break^6
          } else {
            break^6
          }
          %13 = field_ptr.0 %2 : ptr<local, float[3]>
          %14 = elem_ptr %13, uint(0) : ptr<local, float>
          store %14, float(5.0)
          %15 = field_ptr.0 %2 : ptr<local, float[3]>
          %16 = load %15 : float[3]
          tell %3, %16
          %17 = field_ptr.0 %2 : ptr<local, float[3]>
          %18 = elem_ptr %17, %0 : ptr<local, float>
          %19 = load %18 : float
          return %19
        }
        ",
    );
}

/// glslang would copy the whole list for the call.
#[test]
fn glsl_has_no_functions_that_change_a_list() {
    let (m, names) = read(
        "
        struct Item { count: uint, list: float4[3] }
        fn change(%0/k: inout ptr<local, $Item>, %1/x: uint) -> void noinline {
          %2 = field_ptr.1 %0 : ptr<local, float4[3]>
          %3 = elem_ptr %2, %1 : ptr<local, float4>
          store %3, zero<float4>
          return
        }
        fn count(%0/k: inout ptr<local, uint>) -> void noinline {
          store %0, uint(1)
          return
        }
        struct Empty { }
        struct Nothing { all: $Empty[2] }
        fn keep(%0/k: inout ptr<local, $Nothing>, %1/x: uint) -> uint noinline {
          return %1
        }
        fn follow(%0/k: ptr<device_std430, $Item>) -> void noinline {
          %1 = field_ptr.0 %0 : ptr<device_std430, uint>
          store %1, uint(1)
          return
        }
        fn look(%0/k: $Item, %1/x: uint) -> float4 noinline {
          %2 = field.1 %0 : float4[3]
          %3 = elem %2, %1 : float4
          return %3
        }
        ",
    );
    let changed: Vec<_> = (m.funcs.iter())
        .filter(|&(f, _)| lists::is_changed_by(&m, f))
        .map(|(_, f)| names.get(f.name))
        .collect();
    assert_eq!(changed, ["change"]);
}
