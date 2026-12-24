//! Append and consume buffers for languages that have none.

mod common;

use common::*;
use slag_ir::*;
use slag_passes::*;

fn declared(lang: Lang, text: &str) -> String {
    let (mut m, mut names) = read(text);
    counters::declare(&mut m, &Platform::new(lang), &mut names);
    let problems = verify(&m, &names);
    assert!(problems.is_empty(), "{problems:#?}");
    print(&m, &names).to_string()
}

const QUEUES: &str = r#"
param @from: structured<uint, consume, c> in handle bind(b 0 3)
param @to: structured<uint, append, c> in handle bind(b 0 5)
fn main() -> void {
  %0 = load @from : structured<uint, consume, c>
  %1 = buf_count.-1 %0 : uint
  %2 = buf_ptr %0, %1 : ptr<storage, uint>
  %3 = load %2 : uint
  %4 = load @to : structured<uint, append, c>
  %5 = buf_count.1 %4 : uint
  %6 = buf_ptr %4, %5 : ptr<storage, uint>
  store %6, %3
  return
}
"#;

/// The first element that is appended is number 0, and the last one is consumed first.
#[test]
fn a_counter_gives_the_number_of_the_element() {
    let expected = r#"
param @from_elements: structured<uint, rw, c> in handle bind(b 0 3)
param @to_elements: structured<uint, rw, c> in handle bind(b 0 5)
param @from_counter: structured<uint, rw, scalar> in handle bind(b 0 4)
param @to_counter: structured<uint, rw, scalar> in handle bind(b 0 6)
fn main() -> void {
  %0 = load @from_elements : structured<uint, rw, c>
  %1 = load @from_counter : structured<uint, rw, scalar>
  %2 = buf_ptr %1, uint(0) : ptr<storage, uint>
  %3 = atomic.sub.device %2, uint(1) : uint
  %4 = sub %3, uint(1) : uint
  %5 = buf_ptr %0, %4 : ptr<storage, uint>
  %6 = load %5 : uint
  %7 = load @to_elements : structured<uint, rw, c>
  %8 = load @to_counter : structured<uint, rw, scalar>
  %9 = buf_ptr %8, uint(0) : ptr<storage, uint>
  %10 = atomic.add.device %9, uint(1) : uint
  %11 = buf_ptr %7, %10 : ptr<storage, uint>
  store %11, %6
  return
}
"#;
    for lang in [Lang::Metal, Lang::Wgsl] {
        expect(&declared(lang, QUEUES), expected);
    }
}

#[test]
fn languages_with_such_buffers_keep_them() {
    expect(&declared(Lang::Hlsl, QUEUES), QUEUES);
}

/// The number behind an element of an array is that of the next element, so a counter there would share its buffer.
#[test]
fn buffers_in_arrays_get_no_counters() {
    let text = r#"
param @many: structured<uint, append, c>[3] in handle bind(b 0 0)
param @one: structured<uint, append, c> in handle bind(b 0 6)
fn main() -> void {
  %0 = load @one : structured<uint, append, c>
  %1 = buf_count.1 %0 : uint
  return
}
"#;
    expect(&declared(Lang::Metal, text), text);
}
