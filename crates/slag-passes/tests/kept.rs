//! What functions keep for their reverse derivatives.

use crate::common::{put_all_at, read};
use slag_base::{Diags, Loc, Sources, text};
use slag_passes::kept;

/// The notes about a module, each with what it says about its places.
fn told(text: &str) -> Vec<String> {
    told_at(text, Loc::NONE)
}

/// The same when all instructions come from one place.
fn told_at(text: &str, place: Loc) -> Vec<String> {
    let (mut m, names) = read(text);
    put_all_at(&mut m, place);
    let mut diags = Diags::new();
    kept::report(&m, &names, &Sources::default(), &mut diags);
    let line = |d: &slag_base::Diag| {
        // The place of the function itself has no text.
        let labels = d.labels.iter().map(|l| l.text.trim_end());
        let labels: Vec<_> = labels.filter(|l| !l.is_empty()).collect();
        format!("{}; {}", d.message, labels.join(", "))
    };
    diags.iter().map(line).collect()
}

#[test]
fn the_parts_that_the_way_there_writes_are_counted() {
    let there = "
struct Pair { a: bool, b: uint64_t }
struct Kept keeps { x: float, all: $Pair[2][3], y: float, nobody: float4 }
fn there(%0: float, %1: out ptr<local, $Kept>, %2: $Pair[2][3]) -> void {
  %3 = field_ptr.0 %1 : ptr<local, float>
  store %3, %0
  %4 = field_ptr.2 %1 : ptr<local, float>
  store %4, %0
  %5 = field_ptr.1 %1 : ptr<local, $Pair[2][3]>
  store %5, %2
  return
}";
    let expected = "checkpointing context of 104 bytes associated with: 'there'; 2 instances of 4 bytes (float), 96 bytes (FixedArray<FixedArray<Pair, 2> , 3> )";
    assert_eq!(told_at(there, Loc(1)), [expected]);
    // Without places nobody knows whether one part of the program keeps both numbers.
    let each = expected.replace(
        "2 instances of 4 bytes (float)",
        "4 bytes (float), 4 bytes (float)",
    );
    assert_eq!(told(there), [each]);
    // The way back only reads it, and any other struct is no context.
    let none = ["no checkpoint contexts to report; "];
    let lines = there.lines().filter(|l| !l.contains("store"));
    let back = lines.collect::<Vec<_>>().join("\n");
    assert_eq!(told(&back.replace("%1: out ", "%1: ")), none);
    assert_eq!(told(&there.replace(" keeps", "")), none);
}

#[test]
fn structs_in_structs_are_measured_once() {
    let mut all = text!("struct S0 {{ a: float }}\n");
    for i in 1..3000 {
        // An empty array makes the same type stand there twice without any more bytes.
        all.push_str(&format!("struct S{i} {{ a: $S{0}, b: $S{0}[0] }}\n", i - 1));
    }
    let there = format!(
        "{all}struct Kept keeps {{ x: $S2999 }}
fn there(%0: out ptr<local, $Kept>, %1: $S2999) -> void {{
  %2 = field_ptr.0 %0 : ptr<local, $S2999>
  store %2, %1
  return
}}"
    );
    assert_eq!(
        told(&there),
        ["checkpointing context of 4 bytes associated with: 'there'; 4 bytes (S2999)"]
    );
}
