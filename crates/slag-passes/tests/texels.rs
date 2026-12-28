//! Accesses to textures that atomic instructions change.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::*;

/// SPIR-V gets the same instructions as Metal, because it becomes Metal's language on Apple's devices.
fn check(lang: Lang, text: &str, expected: &str) {
    if lang == Lang::Metal {
        check(Lang::Spirv, text, expected);
    }
    let (mut m, names) = read(text);
    let order = calls::callees_first(&m, &names, &mut Diags::new()).unwrap();
    let mut diags = Diags::new();
    texels::settle(&mut m, &order, &Platform::new(lang), &mut diags);
    assert!(diags.is_empty());
    let problems = verify(&m, &names);
    let text = print(&m, &names).to_string();
    assert!(problems.is_empty(), "{problems:#?}\n{text}");
    expect(&text, expected);
}

const PROGRAM: &str = "
param @image: tex<2d, uint, rw> in handle
param @other: tex<2d, uint, rw> in handle
fn add(%0/p: uint2) -> void {
  %1 = load @image : tex<2d, uint, rw>
  %2 = tex_atomic.add.device %1, %0, uint(1) : uint
  return
}
fn look(%0/p: uint2) -> uint {
  %1 = load @image : tex<2d, uint, rw>
  %2 = tex_load %1, %0 : uint
  %3 = load @other : tex<2d, uint, rw>
  tex_store %3, %0, %2
  return %2
}
fn change(%0/p: uint2) -> uint {
  %1 = load @image : tex<2d, uint, rw>
  tex_store %1, %0, uint(5)
  call add(%0)
  %2 = call look(%0) : uint
  return %2
}
fn show(%0/p: uint2) -> uint {
  %1 = load @image : tex<2d, uint, rw>
  %2 = tex_load %1, %0 : uint
  tex_store %1, %0, %2
  return %2
}
";

#[test]
fn everything_that_runs_with_an_atomic_instruction_is_atomic() {
    check(
        Lang::Metal,
        PROGRAM,
        "
        param @image: tex<2d, uint, rw> in handle
        param @other: tex<2d, uint, rw> in handle
        fn add(%0/p: uint2) -> void {
          %1 = load @image : tex<2d, uint, rw>
          %2 = tex_atomic.add.device %1, %0, uint(1) : uint
          return
        }
        fn look(%0/p: uint2) -> uint {
          %1 = load @image : tex<2d, uint, rw>
          %2 = tex_atomic.load.device %1, %0 : uint
          %3 = load @other : tex<2d, uint, rw>
          tex_store %3, %0, %2
          return %2
        }
        fn change(%0/p: uint2) -> uint {
          %1 = load @image : tex<2d, uint, rw>
          %2 = tex_atomic.store.device %1, %0, uint(5) : uint
          call add(%0)
          %3 = call look(%0) : uint
          return %3
        }
        fn show(%0/p: uint2) -> uint {
          %1 = load @image : tex<2d, uint, rw>
          %2 = tex_load %1, %0 : uint
          tex_store %1, %0, %2
          return %2
        }
        ",
    );
    // The others keep the order themselves.
    check(Lang::Hlsl, PROGRAM, PROGRAM);
    check(Lang::Glsl, PROGRAM, PROGRAM);
}

#[test]
fn elements_of_an_array_can_be_the_same_texture() {
    check(
        Lang::Metal,
        "
        param @list: tex<2d, int, rw>[4] in handle
        param @others: tex<2d, int, rw>[4] in handle
        fn f(%0/p: uint2, %1/i: uint, %2/k: uint) -> int export 32 {
          %3 = elem_ptr @list, %1 : ptr<handle, tex<2d, int, rw>>
          %4 = load %3 : tex<2d, int, rw>
          %5 = tex_atomic.max %4, %0, int(-7) : int
          %6 = elem_ptr @list, %2 : ptr<handle, tex<2d, int, rw>>
          %7 = load %6 : tex<2d, int, rw>
          %8 = tex_load %7, %0 : int
          %9 = elem_ptr @others, %1 : ptr<handle, tex<2d, int, rw>>
          %10 = load %9 : tex<2d, int, rw>
          %11 = tex_load %10, %0 : int
          %12 = add %8, %11 : int
          return %12
        }
        ",
        "
        param @list: tex<2d, int, rw>[4] in handle
        param @others: tex<2d, int, rw>[4] in handle
        fn f(%0/p: uint2, %1/i: uint, %2/k: uint) -> int export 32 {
          %3 = elem_ptr @list, %1 : ptr<handle, tex<2d, int, rw>>
          %4 = load %3 : tex<2d, int, rw>
          %5 = tex_atomic.max.device %4, %0, int(-7) : int
          %6 = elem_ptr @list, %2 : ptr<handle, tex<2d, int, rw>>
          %7 = load %6 : tex<2d, int, rw>
          %8 = tex_atomic.load.device %7, %0 : int
          %9 = elem_ptr @others, %1 : ptr<handle, tex<2d, int, rw>>
          %10 = load %9 : tex<2d, int, rw>
          %11 = tex_load %10, %0 : int
          %12 = add %8, %11 : int
          return %12
        }
        ",
    );
}

#[test]
fn a_texel_with_one_number_can_be_read_and_written_as_four() {
    check(
        Lang::Metal,
        "
        param @image: tex<2d, uint, rw> in handle
        fn f(%0/p: int2, %1/x: uint4) -> uint4 export 32 {
          %2 = load @image : tex<2d, uint, rw>
          tex_store %2, %0, %1
          %3 = tex_atomic.add %2, %0, uint(1) : uint
          %4 = tex_load %2, %0 : uint4
          return %4
        }
        ",
        "
        param @image: tex<2d, uint, rw> in handle
        fn f(%0/p: int2, %1/x: uint4) -> uint4 export 32 {
          %2 = load @image : tex<2d, uint, rw>
          %3 = swizzle.x %1 : uint
          %4 = tex_atomic.store.device %2, %0, %3 : uint
          %5 = tex_atomic.add.device %2, %0, uint(1) : uint
          %6 = tex_atomic.load.device %2, %0 : uint
          %7 = make %6, uint(0), uint(0), uint(1) : uint4
          return %7
        }
        ",
    );
}

#[test]
fn textures_that_a_program_finds_in_memory_can_be_the_same() {
    check(
        Lang::Metal,
        "
        param @known: tex<2d, uint, rw> in handle
        fn f(%0/a: ptr<device, tex<2d, uint, rw>>, %1/b: ptr<device, tex<2d, uint, rw>>, %2/c: ptr<device, tex<2d, float, rw>>, %3/p: uint2) -> uint export 32 {
          %4 = load %0 : tex<2d, uint, rw>
          %5 = tex_atomic.add %4, %3, uint(1) : uint
          %6 = load %1 : tex<2d, uint, rw>
          %7 = tex_load %6, %3 : uint
          %8 = load %2 : tex<2d, float, rw>
          tex_store %8, %3, float(1)
          %9 = load @known : tex<2d, uint, rw>
          tex_store %9, %3, %7
          return %7
        }
        ",
        "
        param @known: tex<2d, uint, rw> in handle
        fn f(%0/a: ptr<device, tex<2d, uint, rw>>, %1/b: ptr<device, tex<2d, uint, rw>>, %2/c: ptr<device, tex<2d, float, rw>>, %3/p: uint2) -> uint export 32 {
          %4 = load %0 : tex<2d, uint, rw>
          %5 = tex_atomic.add.device %4, %3, uint(1) : uint
          %6 = load %1 : tex<2d, uint, rw>
          %7 = tex_atomic.load.device %6, %3 : uint
          %8 = load %2 : tex<2d, float, rw>
          tex_store %8, %3, float(1.0)
          %9 = load @known : tex<2d, uint, rw>
          tex_store %9, %3, %7
          return %7
        }
        ",
    );
}
