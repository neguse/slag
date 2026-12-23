//! Accesses to memory that threads of other groups see at once.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::*;

const PROGRAM: &str = r#"
param @a: structured<uint, rw, std430> in handle bind(descriptor 0 0) coherent
param @b: structured<uint, rw, std430> in handle bind(descriptor 0 1)
param @t: tex<2d, uint, rw>[4] in handle bind(descriptor 0 2) coherent
fn main(%0/i: uint2) -> void {
  %1 = load @a : structured<uint, rw, std430>
  %2 = load @b : structured<uint, rw, std430>
  %3 = buf_ptr %1, uint(1) : ptr<storage, uint>
  %4 = load %3 : uint
  %5 = buf_ptr %2, %4 : ptr<storage, uint>
  store %5, %4
  %6 = elem_ptr @t, %4 : ptr<handle, tex<2d, uint, rw>>
  %7 = load %6 : tex<2d, uint, rw>
  %8 = tex_load %7, %0 : uint
  tex_store %7, %0, %8
  return
}
entry compute "main" main threads 1 1 1
"#;

fn marked(platform: Platform) -> (String, String) {
    let (mut m, names) = read(PROGRAM);
    let mut diags = Diags::new();
    coherence::mark(&mut m, &platform, &mut diags);
    let said = diags.iter().map(|d| format!("{} {}\n", d.code, d.message));
    (print(&m, &names).to_string(), said.collect())
}

#[test]
fn only_accesses_to_coherent_resources_are_marked() {
    let (text, said) = marked(Platform::new(Lang::Spirv));
    assert_eq!(said, "");
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let marked = lines.iter().filter(|l| l.contains("!1"));
    let marked: Vec<&str> = marked.copied().collect();
    let want = [
        "%4 = load!1 %3 : uint",
        "%8 = tex_load!1 %7, %0 : uint",
        "tex_store!1 %7, %0, %8",
    ];
    assert_eq!(marked, want, "{text}");
}

#[test]
fn targets_without_such_memory_say_so() {
    let old = Platform::new(Lang::Metal);
    let new = Platform {
        version: (3, 2),
        ..old
    };
    assert_eq!(marked(new).1, "");
    for platform in [old, Platform::new(Lang::Wgsl)] {
        let (text, said) = marked(platform);
        assert!(!text.contains("!1"), "{text}");
        assert!(said.starts_with("S0503 "), "{said}");
    }
}
