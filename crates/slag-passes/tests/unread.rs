//! Memory that its declaration calls `writeonly`.

mod common;

use common::*;
use slag_base::{Diags, List};
use slag_ir::*;
use slag_passes::*;

const PROGRAM: &str = r#"
struct Pair [std430 size 8 align 4] { one: uint @0 writeonly, two: uint @4 writeonly }
param @a: structured<uint, rw, std430> in handle bind(descriptor 0 0) writeonly
param @b: structured<uint, rw, std430> in handle bind(descriptor 0 1) writeonly
param @c: structured<$Pair, rw, std430> in handle bind(descriptor 0 2)
fn main(%0/i: uint) -> void {
  %1 = load @a : structured<uint, rw, std430>
  %2 = load @b : structured<uint, rw, std430>
  %3 = load @c : structured<$Pair, rw, std430>
  %4 = buf_ptr %1, %0 : ptr<storage, uint>
  %5 = load %4 : uint
  %6 = buf_ptr %2, %5 : ptr<storage, uint>
  store %6, %5
  %7 = buf_ptr %3, uint(0) : ptr<storage, $Pair>
  %8 = field_ptr.0 %7 : ptr<storage, uint>
  %9 = atomic.add.device %8, uint(1) : uint
  %10 = load %8 : uint
  %11 = field_ptr.1 %7 : ptr<storage, uint>
  store %11, %10
  return
}
entry compute "main" main threads 1 1 1
"#;

#[test]
fn the_word_goes_where_something_reads() {
    let (mut m, names) = read(PROGRAM);
    let order: List<FuncId> = m.funcs.ids().collect();
    let mut diags = Diags::new();
    unread::settle(&mut m, &order, &names, &mut diags);
    let said: Vec<String> = diags
        .iter()
        .map(|d| format!("{} {}", d.code, d.message))
        .collect();
    // Each declaration is told about once.
    let want = [
        "E30119 'a' is 'writeonly', but this reads it, so the word has no effect",
        "E30119 'one' is 'writeonly', but this reads it, so the word has no effect",
    ];
    assert_eq!(said, want);
    // Those that nothing reads keep it.
    let left = PROGRAM
        .replacen("@0 writeonly", "@0", 1)
        .replacen("0 0) writeonly", "0 0)", 1);
    let (left, own) = read(&left);
    assert_eq!(*print(&m, &names), *print(&left, &own));
}
