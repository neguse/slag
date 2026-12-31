//! Resources that a program chooses while it runs.

use crate::common::*;
use slag_base::{Diags, Loc, Names};
use slag_ir::*;
use slag_passes::*;

/// The program after its resources have names, in its simplest form. An error gives the messages.
fn chosen(lang: Lang, text: &str) -> Result<String, String> {
    chosen_with(lang, text, &mut Diags::new())
}

/// The numbers of the warnings that a program gets when all its instructions come from this place.
fn warnings(lang: Lang, text: &str, place: Loc) -> String {
    let mut diags = Diags::new();
    let (mut m, names) = read(text);
    put_all_at(&mut m, place);
    choose(lang, m, names, &mut diags).unwrap();
    let all: Vec<String> = diags.iter().map(|d| d.code.to_string()).collect();
    all.join(" ")
}

fn chosen_with(lang: Lang, text: &str, diags: &mut Diags) -> Result<String, String> {
    let (m, names) = read(text);
    choose(lang, m, names, diags)
}

fn choose(
    lang: Lang,
    mut m: Module<Mono>,
    mut names: Names,
    diags: &mut Diags,
) -> Result<String, String> {
    let platform = Platform::new(lang);
    let layouts = slag_layout::assign(&mut m, &platform, &names, diags);
    let clean_all = |m: &mut Module<Mono>| {
        let (mut t, funcs) = split(m);
        for (_, f) in funcs.iter_mut() {
            clean(&mut f.body, &mut t);
        }
    };
    clean_all(&mut m);
    let done = resources::split_resources(
        &mut m,
        &platform,
        &mut Room::unlimited(),
        &mut names,
        diags,
        &layouts,
    );
    if done.is_none() {
        let all = diags.iter().map(|d| format!("{}: {}\n", d.code, d.message));
        return Err(all.collect());
    }
    clean_all(&mut m);
    let order = calls::callees_first(&m, &names, diags).unwrap();
    let m: Module<Mono> = compact::compact(&m, &order);
    let problems = verify(&m, &names);
    assert!(problems.is_empty(), "{problems:#?}\n{}", print(&m, &names));
    let text = print(&m, &names).to_string();
    // The declarations are what the program says.
    let is_code = |l: &&str| !l.starts_with("param ") && !l.starts_with("struct ");
    Ok(text
        .lines()
        .filter(is_code)
        .map(|l| format!("{l}\n"))
        .collect())
}

fn check(text: &str, expected: &str) {
    expect(&chosen(Lang::Spirv, text).unwrap(), expected);
}

#[test]
fn a_choice_between_parameters_is_a_branch_around_the_use() {
    let text = "
param @a: bytes<ro> in handle
param @b: bytes<ro> in handle
fn main(%0/c: bool) -> uint {
  %1 = load @a : bytes<ro>
  %2 = load @b : bytes<ro>
  %3 = select %0, %1, %2 : bytes<ro>
  %4 = byte_load %3, uint(4) : uint
  return %4
}
";
    let expected = "
fn main(%0/c: bool) -> uint {
  %1 = if^0 %0 : uint {
    %2 = load @a : bytes<ro>
    %3 = byte_load %2, uint(4) : uint
    break^0 %3
  } else {
    %4 = load @b : bytes<ro>
    %5 = byte_load %4, uint(4) : uint
    break^0 %5
  }
  return %1
}
";
    for lang in [Lang::Spirv, Lang::Glsl, Lang::Wgsl, Lang::Metal, Lang::Hlsl] {
        expect(&chosen(lang, text).unwrap(), expected);
    }
}

const FOUR: &str = "
param @a: tex<2d, float4> in handle
param @b: tex<2d, float4> in handle
param @p: sampler in handle
param @q: sampler in handle
";

#[test]
fn resources_that_one_condition_chooses_make_no_other_pairs() {
    check(
        &format!(
            "{FOUR}
fn main(%0/c: bool, %1/uv: float2) -> float4 {{
  %2, %3 = if^2 %0 : tex<2d, float4>, sampler {{
    %4 = load @a : tex<2d, float4>
    %5 = load @p : sampler
    break^2 %4, %5
  }} else {{
    %6 = load @b : tex<2d, float4>
    %7 = load @q : sampler
    break^2 %6, %7
  }}
  %8 = tex_sample.zero %2, %3, %1 : float4
  return %8
}}
"
        ),
        "
fn main(%0/c: bool, %1/uv: float2) -> float4 {
  %2 = if^0 %0 : float4 {
    %3 = load @a : tex<2d, float4>
    %4 = load @p : sampler
    %5 = tex_sample.zero %3, %4, %1 : float4
    break^0 %5
  } else {
    %6 = load @b : tex<2d, float4>
    %7 = load @q : sampler
    %8 = tex_sample.zero %6, %7, %1 : float4
    break^0 %8
  }
  return %2
}
",
    );
}

#[test]
fn resources_that_two_conditions_choose_make_all_pairs() {
    check(
        &format!(
            "{FOUR}
fn main(%0/c: bool, %1/d: bool, %2/uv: float2) -> float4 {{
  %3 = load @a : tex<2d, float4>
  %4 = load @b : tex<2d, float4>
  %5 = select %0, %3, %4 : tex<2d, float4>
  %6 = load @p : sampler
  %7 = load @q : sampler
  %8 = select %1, %6, %7 : sampler
  %9 = tex_sample.zero %5, %8, %2 : float4
  return %9
}}
"
        ),
        "
fn main(%0/c: bool, %1/d: bool, %2/uv: float2) -> float4 {
  %3 = if^0 %0 : float4 {
    %4 = if^1 %1 : float4 {
      %5 = load @a : tex<2d, float4>
      %6 = load @p : sampler
      %7 = tex_sample.zero %5, %6, %2 : float4
      break^1 %7
    } else {
      %8 = load @a : tex<2d, float4>
      %9 = load @q : sampler
      %10 = tex_sample.zero %8, %9, %2 : float4
      break^1 %10
    }
    break^0 %4
  } else {
    %11 = if^11 %1 : float4 {
      %12 = load @b : tex<2d, float4>
      %13 = load @p : sampler
      %14 = tex_sample.zero %12, %13, %2 : float4
      break^11 %14
    } else {
      %15 = load @b : tex<2d, float4>
      %16 = load @q : sampler
      %17 = tex_sample.zero %15, %16, %2 : float4
      break^11 %17
    }
    break^0 %11
  }
  return %3
}
",
    );
}

#[test]
fn a_loop_that_exchanges_resources_has_one_selector() {
    check(
        &format!(
            "{FOUR}
fn main(%0/n: int, %1/at: int2) -> float4 {{
  %2 = load @a : tex<2d, float4>
  %3 = load @b : tex<2d, float4>
  %4 = loop^4 (%5: int = int(0), %6: tex<2d, float4> = %2, %7: tex<2d, float4> = %3, %8: float4 = zero<float4>) : float4 {{
    %9 = lt %5, %0 : bool
    if^8 %9 {{ break^8 }} else {{ break^4 %8 }}
    %10 = tex_load %6, %1, int(0) : float4
    %11 = add %8, %10 : float4
    continue^4 %11
  }} step (%12: float4) {{
    %13 = add %5, int(1) : int
    next^4 %13, %7, %6, %12
  }}
  return %4
}}
"
        ),
        "
fn main(%0/n: int, %1/at: int2) -> float4 {
  %2 = loop^0 (%3: bool = true, %4: int = int(0), %5: float4 = zero<float4>) : float4 {
    %6 = lt %4, %0 : bool
    if^2 %6 {
      break^2
    } else {
      break^0 %5
    }
    %7 = if^5 %3 : float4 {
      %8 = load @a : tex<2d, float4>
      %9 = tex_load %8, %1, int(0) : float4
      break^5 %9
    } else {
      %10 = load @b : tex<2d, float4>
      %11 = tex_load %10, %1, int(0) : float4
      break^5 %11
    }
    %12 = add %5, %7 : float4
    continue^0 %12
  } step (%13: float4) {
    %14 = add %4, int(1) : int
    %15 = not %3 : bool
    next^0 %15, %14, %13
  }
  return %2
}
",
    );
}

/// The numbers of the resources in arrays are chosen with the resources, and so is the data beside them.
#[test]
fn indices_and_data_go_with_the_resource_that_needs_them() {
    check(
        "
struct Material { map: tex<2d, float4>, rough: float }
param @one: tex<2d, float4> in handle
param @many: tex<2d, float4>[8] in handle
fn main(%0/k: int, %1/i: uint, %2/at: int2) -> float4 {
  %3 = switch^3 %0 : $Material {
    case int(0) {
      %4 = load @one : tex<2d, float4>
      %5 = make %4, float(1.0) : $Material
      break^3 %5
    }
    case int(1) {
      %6 = load @many : tex<2d, float4>[8]
      %7 = elem %6, %1 : tex<2d, float4>
      %8 = make %7, float(2.0) : $Material
      break^3 %8
    }
    case default {
      %9 = load @many : tex<2d, float4>[8]
      %10 = elem %9, uint(5) : tex<2d, float4>
      %11 = make %10, float(3.0) : $Material
      break^3 %11
    }
  }
  %12 = field.0 %3 : tex<2d, float4>
  %13 = tex_load %12, %2, int(0) : float4
  %14 = field.1 %3 : float
  %15 = splat %14 : float4
  %16 = mul %13, %15 : float4
  return %16
}
",
        "
fn main(%0/k: int, %1/i: uint, %2/at: int2) -> float4 {
  %3, %4, %5 = switch^0 %0 : bool, uint, float {
    case int(0) {
      break^0 true, undef<uint>, float(1.0)
    }
    case int(1) {
      break^0 false, %1, float(2.0)
    }
    case default {
      break^0 false, uint(5), float(3.0)
    }
  }
  %6 = if^4 %3 : float4 {
    %7 = load @one : tex<2d, float4>
    %8 = tex_load %7, %2, int(0) : float4
    break^4 %8
  } else {
    %9 = nonuniform %4 : uint
    %10 = elem_ptr @many, %9 : ptr<handle, tex<2d, float4>>
    %11 = load %10 : tex<2d, float4>
    %12 = tex_load %11, %2, int(0) : float4
    break^4 %12
  }
  %13 = splat %5 : float4
  %14 = mul %6, %13 : float4
  return %14
}
",
    );
}

#[test]
fn the_address_of_an_element_is_made_again_for_each_buffer() {
    check(
        "
struct Item { v: float4[3], n: int }
param @a: structured<$Item, rw, target> in handle
param @b: structured<$Item, rw, target> in handle
fn main(%0/c: bool, %1/i: uint, %2/k: int) -> void {
  %3 = load @a : structured<$Item, rw, target>
  %4 = load @b : structured<$Item, rw, target>
  %5 = select %0, %3, %4 : structured<$Item, rw, target>
  %6 = buf_ptr %5, %1 : ptr<storage, $Item>
  %7 = field_ptr.0 %6 : ptr<storage, float4[3]>
  %8 = elem_ptr %7, %2 : ptr<storage, float4>
  %9 = load.align16 %8 : float4
  store.align16 %8, %9
  %10 = field_ptr.1 %6 : ptr<storage, int>
  %11 = atomic.add %10, int(1) : int
  return
}
",
        "
fn main(%0/c: bool, %1/i: uint, %2/k: int) -> void {
  %3 = cast %2 : uint
  %4 = if^1 %0 : float4 {
    %5 = load @a : structured<$Item, rw, target>
    %6 = buf_ptr %5, %1 : ptr<storage, $Item>
    %7 = field_ptr.0 %6 : ptr<storage, float4[3]>
    %8 = elem_ptr %7, %3 : ptr<storage, float4>
    %9 = load.align16 %8 : float4
    break^1 %9
  } else {
    %10 = load @b : structured<$Item, rw, target>
    %11 = buf_ptr %10, %1 : ptr<storage, $Item>
    %12 = field_ptr.0 %11 : ptr<storage, float4[3]>
    %13 = elem_ptr %12, %3 : ptr<storage, float4>
    %14 = load.align16 %13 : float4
    break^1 %14
  }
  if^14 %0 {
    %15 = load @a : structured<$Item, rw, target>
    %16 = buf_ptr %15, %1 : ptr<storage, $Item>
    %17 = field_ptr.0 %16 : ptr<storage, float4[3]>
    %18 = elem_ptr %17, %3 : ptr<storage, float4>
    store.align16 %18, %4
    break^14
  } else {
    %19 = load @b : structured<$Item, rw, target>
    %20 = buf_ptr %19, %1 : ptr<storage, $Item>
    %21 = field_ptr.0 %20 : ptr<storage, float4[3]>
    %22 = elem_ptr %21, %3 : ptr<storage, float4>
    store.align16 %22, %4
    break^14
  }
  if^27 %0 {
    %23 = load @a : structured<$Item, rw, target>
    %24 = buf_ptr %23, %1 : ptr<storage, $Item>
    %25 = field_ptr.1 %24 : ptr<storage, int>
    %26 = atomic.add.device %25, int(1) : int
    break^27
  } else {
    %27 = load @b : structured<$Item, rw, target>
    %28 = buf_ptr %27, %1 : ptr<storage, $Item>
    %29 = field_ptr.1 %28 : ptr<storage, int>
    %30 = atomic.add.device %29, int(1) : int
    break^27
  }
  return
}
",
    );
}

const READ: &str = "
fn read(%0/t: tex<2d, float4>, %1/s: sampler, %2/uv: float2) -> float4 {
  %3 = tex_sample.zero %0, %1, %2 : float4
  return %3
}
";

#[test]
fn a_call_gets_one_of_the_resources() {
    check(
        &format!(
            "{FOUR}{READ}
fn main(%0/c: bool, %1/uv: float2) -> float4 {{
  %2 = load @a : tex<2d, float4>
  %3 = load @b : tex<2d, float4>
  %4 = select %0, %2, %3 : tex<2d, float4>
  %5 = load @p : sampler
  %6 = call read(%4, %5, %1) : float4
  return %6
}}
"
        ),
        "
fn read#0(%0/uv: float2) -> float4 {
  %1 = load @a : tex<2d, float4>
  %2 = load @p : sampler
  %3 = tex_sample.zero %1, %2, %0 : float4
  return %3
}
fn read#1(%0/uv: float2) -> float4 {
  %1 = load @b : tex<2d, float4>
  %2 = load @p : sampler
  %3 = tex_sample.zero %1, %2, %0 : float4
  return %3
}
fn main(%0/c: bool, %1/uv: float2) -> float4 {
  %2 = if^0 %0 : float4 {
    %3 = call read#0(%1) : float4
    break^0 %3
  } else {
    %4 = call read#1(%1) : float4
    break^0 %4
  }
  return %2
}
",
    );
}

#[test]
fn a_way_without_a_resource_takes_that_of_another_way() {
    check(
        &format!(
            "{FOUR}
fn main(%0/k: int, %1/at: int2) -> float4 {{
  %2 = switch^2 %0 : tex<2d, float4> {{
    case int(0) {{
      %3 = load @a : tex<2d, float4>
      break^2 %3
    }}
    case int(1) {{
      %4 = load @b : tex<2d, float4>
      break^2 %4
    }}
    case default {{
      break^2 undef<tex<2d, float4>>
    }}
  }}
  %5 = tex_load %2, %1, int(0) : float4
  return %5
}}
"
        ),
        "
fn main(%0/k: int, %1/at: int2) -> float4 {
  %2 = switch^0 %0 : bool {
    case int(0) {
      break^0 true
    }
    case int(1) {
      break^0 false
    }
    case default {
      break^0 true
    }
  }
  %3 = if^4 %2 : float4 {
    %4 = load @a : tex<2d, float4>
    %5 = tex_load %4, %1, int(0) : float4
    break^4 %5
  } else {
    %6 = load @b : tex<2d, float4>
    %7 = tex_load %6, %1, int(0) : float4
    break^4 %7
  }
  return %3
}
",
    );
}

#[test]
fn an_element_of_a_local_array_is_a_choice() {
    check(
        &format!(
            "{FOUR}
param @c: tex<2d, float4> in handle
fn main(%0/k: int, %1/at: int2) -> float4 {{
  %2 = load @a : tex<2d, float4>
  %3 = load @b : tex<2d, float4>
  %4 = load @c : tex<2d, float4>
  %5 = make %2, %3, %4 : tex<2d, float4>[3]
  %6 = elem %5, %0 : tex<2d, float4>
  %7 = tex_load %6, %1, int(0) : float4
  return %7
}}
"
        ),
        "
fn main(%0/k: int, %1/at: int2) -> float4 {
  %2 = eq %0, int(0) : bool
  %3 = eq %0, int(1) : bool
  %4 = select %3, uint(1), uint(2) : uint
  %5 = select %2, uint(0), %4 : uint
  %6 = switch^4 %5 : float4 {
    case uint(0) {
      %7 = load @a : tex<2d, float4>
      %8 = tex_load %7, %1, int(0) : float4
      break^4 %8
    }
    case uint(1) {
      %9 = load @b : tex<2d, float4>
      %10 = tex_load %9, %1, int(0) : float4
      break^4 %10
    }
    case default {
      %11 = load @c : tex<2d, float4>
      %12 = tex_load %11, %1, int(0) : float4
      break^4 %12
    }
  }
  return %6
}
",
    );
}

/// One of them has a name, and the other is only a number.
#[test]
fn an_address_and_a_binding_of_structures_are_a_choice() {
    check(
        "
param @scene: accel in handle
fn main(%0/c: bool, %1/a: uint2) -> void {
  %2 = resource_at %1 : accel
  %3 = load @scene : accel
  %4 = select %0, %2, %3 : accel
  %5 = var : ptr<local, rayquery<0>>
  ray_query.trace %5, %4, uint(0), uint(255), zero<float3>, float(0.0), zero<float3>, float(1.0)
  return
}
",
        "
fn main(%0/c: bool, %1/a: uint2) -> void {
  %2 = var : ptr<local, rayquery<0>>
  if^1 %0 {
    %3 = resource_at %1 : accel
    ray_query.trace %2, %3, uint(0), uint(255), zero<float3>, float(0.0), zero<float3>, float(1.0)
    break^1
  } else {
    %4 = load @scene : accel
    ray_query.trace %2, %4, uint(0), uint(255), zero<float3>, float(0.0), zero<float3>, float(1.0)
    break^1
  }
  return
}
",
    );
}

/// All ways to choose are there, and only a use of all combinations is too much.
#[test]
fn a_use_of_too_many_combinations_is_refused() {
    let program = |textures: usize, samplers: usize| {
        let choice = |kind: &str, ty: &str, n: usize, k: usize| {
            let globals: String = (0..n)
                .map(|i| format!("param @{kind}{i}: {ty} in handle\n"))
                .collect();
            let first = 100 * k + 10;
            let mut code = format!("  %{} = load @{kind}0 : {ty}\n", first);
            for i in 1..n {
                let v = first + 3 * i - 2;
                code += &format!(
                    "  %{v} = eq %{k}, int({i}) : bool\n  %{} = load @{kind}{i} : {ty}\n  %{} = select %{v}, %{}, %{} : {ty}\n",
                    v + 1,
                    v + 2,
                    v + 1,
                    v - 1,
                );
            }
            (globals, code, first + 3 * (n - 1))
        };
        let (t, choose_t, texture) = choice("t", "tex<2d, float4>", textures, 0);
        let (s, choose_s, sampler) = choice("s", "sampler", samplers, 2);
        format!(
            "{t}{s}fn main(%0/k: int, %1/uv: float2, %2/j: int) -> float4 {{\n{choose_t}{choose_s}  %400 = tex_sample.zero %{texture}, %{sampler}, %1 : float4\n  return %400\n}}\n"
        )
    };
    assert!(chosen(Lang::Spirv, &program(32, 32)).is_ok());
    let refused = chosen(Lang::Spirv, &program(33, 32)).unwrap_err();
    let expected = "E55204: this can use more than 1024 combinations of resources, and each needs code of its own\n";
    assert_eq!(refused, expected);
}

/// The two are chosen by one condition, so many of them are no reason to give each a number of its own.
#[test]
fn many_pairs_stay_pairs() {
    let n = 200;
    let globals = (0..n).map(|i| {
        format!("param @t{i}: tex<2d, float4> in handle\nparam @s{i}: sampler in handle\n")
    });
    let cases = (0..n).map(|i| {
        let label = match i + 1 == n {
            true => "default".to_string(),
            false => format!("int({i})"),
        };
        let v = 10 + 2 * i;
        format!(
            "    case {label} {{\n      %{v} = load @t{i} : tex<2d, float4>\n      %{} = load @s{i} : sampler\n      break^2 %{v}, %{}\n    }}\n",
            v + 1, v + 1,
        )
    });
    let text = format!(
        "{}fn main(%0/k: int, %1/uv: float2) -> float4 {{\n  %2, %3 = switch^2 %0 : tex<2d, float4>, sampler {{\n{}  }}\n  %4 = tex_sample.zero %2, %3, %1 : float4\n  return %4\n}}\n",
        globals.collect::<String>(),
        cases.collect::<String>(),
    );
    let new = chosen(Lang::Spirv, &text).unwrap();
    assert_eq!(new.matches("tex_sample").count(), n);
}

/// A fragment shader that gives one of two textures to a function.
fn gives_one_to(function: &str) -> String {
    format!(
        "{FOUR}
{function}
fn main(%0/c: bool, %1/uv: float2) -> float4 {{
  %2 = load @a : tex<2d, float4>
  %3 = load @b : tex<2d, float4>
  %4 = select %0, %2, %3 : tex<2d, float4>
  %5 = call use(%4, %1) : float4
  %6 = call use(%4, %1) : float4
  %7 = add %5, %6 : float4
  return %7
}}
"
    )
}

#[test]
fn what_needs_other_threads_is_named_once() {
    let ways = [
        ("%2 = ddx %1 : float2", "E56020"),
        ("%2 = wave.sum %1 : float2", "E56021"),
        ("%2 = add %1, %1 : float2", ""),
    ];
    for (way, expected) in ways {
        let function = format!(
            "
fn inner(%0/t: tex<2d, float4>, %1/uv: float2) -> float4 {{
  {way}
  %3 = load @p : sampler
  %4 = tex_sample.zero %0, %3, %2 : float4
  return %4
}}
fn use(%0/t: tex<2d, float4>, %1/uv: float2) -> float4 {{
  %2 = call inner(%0, %1) : float4
  return %2
}}"
        );
        for lang in [Lang::Spirv, Lang::Glsl, Lang::Wgsl, Lang::Metal, Lang::Hlsl] {
            let text = gives_one_to(&function);
            assert_eq!(warnings(lang, &text, Loc(1)), expected, "{way}");
            // Without places nobody knows that both calls are the same mistake.
            let each = format!("{expected} {expected}");
            assert_eq!(warnings(lang, &text, Loc::NONE), each.trim(), "{way}");
        }
    }
}

#[test]
fn a_block_needs_what_its_instructions_need() {
    let blocks = [
        ("result = OpImageFetch $$1 $0 #0", ""),
        (
            "%c = OpImageFetch $$1 $0 #0; result = OpFAdd $$1 %c %c",
            "E56021",
        ),
        ("%c = OpFAdd $$1 $1 $1; result = OpDPdx $$1 %c", "E56020"),
    ];
    for (block, expected) in blocks {
        let function = format!(
            "
fn use(%0/t: tex<2d, float4>, %1/uv: float2) -> float4 {{
  %2 = asm \"{block}\" %0, undef<float4> : float4
  return %2
}}"
        );
        let text = gives_one_to(&function);
        assert_eq!(warnings(Lang::Spirv, &text, Loc(1)), expected, "{block}");
    }
}
