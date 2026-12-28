//! Work graphs: records and nodes are handles that Direct3D has to find by reading the code.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::{Wishes, legalize};

/// The finished program, or what it is refused for.
fn legal(text: &str) -> Result<String, String> {
    let (mut m, mut names) = read(text);
    let mut platform = Platform::new(Lang::Hlsl);
    platform.version = (6, 8);
    let mut diags = Diags::new();
    let layouts = slag_layout::assign(&mut m, &platform, &names, &mut diags);
    let done = legalize(
        m,
        &layouts,
        &platform,
        &Wishes::NONE,
        &mut Room::unlimited(),
        &mut names,
        &mut diags,
    );
    let said: String = diags
        .iter()
        .map(|d| format!("{} {}\n", d.code, d.message))
        .collect();
    let Some(done) = done.filter(|_| !diags.has_errors()) else {
        return Err(said);
    };
    let problems = verify_target(&done, &platform, &names);
    let text = print(&done, &names).to_string();
    assert!(problems.is_empty(), "{problems:#?}\n{text}");
    Ok(text)
}

/// A function that gives away the records of a node, and one that takes a node.
const PASSES: &str = r#"
struct Record { value: float }
fn begin(%0/to: node<NodeOutput, $Record>) -> node<ThreadNodeOutputRecords, $Record> {
  %1 = node_allocate %0, uint(1) : node<ThreadNodeOutputRecords, $Record>
  return %1
}
fn send(%0/to: node<NodeOutput, $Record>, %1/x: float) -> void {
  %2 = call begin(%0) : node<ThreadNodeOutputRecords, $Record>
  %3 = node_record %2, uint(0) : ptr<record, $Record>
  %4 = field_ptr.0 %3 : ptr<record, float>
  store %4, %1
  node_complete %2
  return
}
fn main(%0/work: node<ThreadNodeInputRecord, $Record>, %1/next: node<NodeOutput, $Record> port(records 1)) -> void {
  %2 = node_record %0, uint(0) : ptr<record, $Record>
  %3 = field_ptr.0 %2 : ptr<record, float>
  %4 = load %3 : float
  call send(%1, %4)
  return
}
entry node "main" main threads 1 1 1 setup(node thread)
"#;

#[test]
fn functions_with_nodes_are_put_into_their_callers() {
    let text = legal(PASSES).unwrap();
    assert!(!text.contains("call "), "{text}");
    assert_eq!(text.matches("\nfn ").count(), 1, "{text}");
    // The parameters stay, because the graph finds the nodes by what they say.
    let sign = "%0/work: node<ThreadNodeInputRecord, $Record>, %1/next: node<NodeOutput, $Record> port(records 1)";
    assert!(text.contains(sign), "{text}");
}

fn node(body: &str) -> String {
    format!(
        r#"
struct Record {{ value: float }}
shared @mem: uint
fn main(%0/a: node<NodeOutput, $Record>, %1/b: node<NodeOutput, $Record>, %2/i: uint3 sys(SV_DispatchThreadID 0)) -> void {{
{body}
  return
}}
entry node "main" main threads 1 1 1 setup(node LAUNCH, grid 1 1 1)
"#
    )
}

#[test]
fn a_node_has_to_be_known_without_running_the_shader() {
    let text = node(
        "  %3 = swizzle.x %2 : uint
  %4 = eq %3, uint(0) : bool
  %5 = select %4, %0, %1 : node<NodeOutput, $Record>
  %6 = node_allocate %5, uint(0) : node<ThreadNodeOutputRecords, $Record>
  node_complete %6",
    );
    let said = legal(&text.replace("LAUNCH", "broadcasting")).unwrap_err();
    assert!(said.starts_with("S0511 "), "{said}");
}

#[test]
fn a_thread_node_has_no_group() {
    for body in [
        "  store @mem, uint(1)",
        "  memory_barrier uint(2), uint(0)",
        "  memory_barrier uint(1), uint(1)",
    ] {
        let text = node(body);
        let text = text.replace(", %2/i: uint3 sys(SV_DispatchThreadID 0)", "");
        assert!(legal(&text.replace("LAUNCH", "broadcasting")).is_ok());
        let said = legal(&text.replace("LAUNCH, grid 1 1 1", "thread")).unwrap_err();
        assert!(said.starts_with("S0512 "), "{said}");
    }
}

#[test]
fn only_broadcasting_nodes_have_a_grid_of_threads() {
    let text = node("  memory_barrier uint(1), uint(0)");
    assert!(legal(&text.replace("LAUNCH", "broadcasting")).is_ok());
    for launch in ["thread", "coalescing"] {
        let said = legal(&text.replace("LAUNCH, grid 1 1 1", launch)).unwrap_err();
        assert!(said.starts_with("S0803 "), "{said}");
    }
}
