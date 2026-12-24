//! The order of the loads and stores around atomic operations.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::*;

/// The body of the only function, and the numbers and messages of what was found.
fn settled(platform: &Platform, body: &str) -> (Vec<String>, Vec<String>) {
    let text = format!(
        "
shared @g: uint in shared
fn f(%0: ptr<storage, uint>, %1: tex<2d, uint, rw>) -> void {{
{body}
  return
}}
"
    );
    let (mut m, names) = read(&text);
    let order: Vec<FuncId> = m.funcs.ids().collect();
    let mut diags = Diags::new();
    let is_done = orders::settle(&mut m, &order, platform, &mut diags).is_some();
    assert_eq!(is_done, !diags.has_errors());
    if is_done {
        assert_valid(&m, &names, "settling the orders");
    }
    let text = print(&m, &names).to_string();
    let lines = text.lines().map(str::trim);
    let kept = lines.filter(|l| l.contains("atomic") || l.contains("barrier"));
    let found = diags.iter().map(|d| format!("{} {}", d.code, d.message));
    (kept.map(String::from).collect(), found.collect())
}

fn at(lang: Lang, version: (u8, u8)) -> Platform {
    Platform {
        version,
        ..Platform::new(lang)
    }
}

const LOAD: &str = "  %2 = atomic.load.device %0, int(1) : uint";
const STORE: &str = "  %2 = atomic.store.device %0, uint(1), int(2) : uint";
const ADD: &str = "  %2 = atomic.add.device %0, uint(1), int(3) : uint";

#[test]
fn barriers_stand_where_an_order_needs_them() {
    let d3d = Platform::new(Lang::Hlsl);
    let around = |body: &str| {
        let (lines, found) = settled(&d3d, body);
        assert!(found.is_empty(), "{found:?}");
        lines
    };
    let barrier = "barrier.buffers.device";
    assert_eq!(around(LOAD), ["%2 = atomic.load.device %0 : uint", barrier]);
    assert_eq!(
        around(STORE),
        [barrier, "%2 = atomic.store.device %0, uint(1) : uint"]
    );
    assert_eq!(
        around(ADD),
        [
            barrier,
            "%2 = atomic.add.device %0, uint(1) : uint",
            barrier
        ]
    );
    // An operation without an order costs nothing.
    assert_eq!(
        around("  %2 = atomic.add.device %0, uint(1), int(0) : uint"),
        ["%2 = atomic.add.device %0, uint(1) : uint"]
    );
}

#[test]
fn a_barrier_orders_the_memory_of_the_operation() {
    let glsl = Platform::new(Lang::Glsl);
    let first = |body: &str| settled(&glsl, body).0.remove(0);
    assert_eq!(
        first("  %2 = atomic.store.device @g, uint(1), int(2) : uint"),
        "barrier.shared"
    );
    assert_eq!(
        first("  %2 = atomic.store.workgroup %0, uint(1), int(2) : uint"),
        "barrier.buffers"
    );
    assert_eq!(
        first(
            "  %2 = make int(0), int(0) : int2\n  %3 = tex_atomic.store.device %1, %2, uint(1), int(2) : uint"
        ),
        "barrier.images.device"
    );
}

#[test]
fn spirv_says_the_order_in_the_instruction() {
    let spirv = Platform::new(Lang::Spirv);
    let of = |body: &str| settled(&spirv, body).0;
    assert_eq!(of(LOAD), ["%2 = atomic.load.device.acquire %0 : uint"]);
    assert_eq!(
        of(ADD),
        ["%2 = atomic.add.device.acquire_release %0, uint(1) : uint"]
    );
    // Vulkan refuses a load that releases.
    assert_eq!(
        of("  %2 = atomic.load.device %0, int(3) : uint"),
        [
            "barrier.buffers.device",
            "%2 = atomic.load.device %0 : uint",
            "barrier.buffers.device"
        ]
    );
}

#[test]
fn a_comparison_that_fails_has_no_stronger_order() {
    let spirv = Platform::new(Lang::Spirv);
    let of = |orders: &str| {
        let body =
            format!("  %2 = atomic.compare_exchange.device %0, uint(1), uint(2), {orders} : uint");
        settled(&spirv, &body).0.remove(0)
    };
    let expected = |orders: &str| {
        format!("%2 = atomic.compare_exchange.device.{orders} %0, uint(1), uint(2) : uint")
    };
    assert_eq!(of("int(3), int(1)"), expected("acquire_release.acquire"));
    assert_eq!(of("int(0), int(1)"), expected("acquire.acquire"));
    // It stores nothing, so there is nothing to release.
    assert_eq!(of("int(3), int(3)"), expected("acquire_release.acquire"));
    assert_eq!(of("int(2), int(2)"), expected("release"));
}

#[test]
fn an_order_is_not_weakened_silently() {
    let strongest = "  %2 = atomic.add.device %0, uint(1), int(4) : uint";
    for lang in [Lang::Spirv, Lang::Glsl, Lang::Hlsl, Lang::Dxil] {
        let (_, found) = settled(&Platform::new(lang), strongest);
        assert_eq!(found.len(), 1, "{lang:?}");
        assert!(found[0].starts_with("E55204"), "{found:?}");
    }
    let (lines, found) = settled(&at(Lang::Metal, (3, 2)), strongest);
    assert_eq!((lines.len(), found.len()), (3, 0));
    let (_, found) = settled(&at(Lang::Metal, (3, 1)), LOAD);
    assert!(found[0].starts_with("E55204"), "{found:?}");
    let (lines, found) = settled(&Platform::new(Lang::Wgsl), LOAD);
    assert_eq!(lines, ["%2 = atomic.load.device %0 : uint"]);
    assert!(found[0].starts_with("S0510"), "{found:?}");
}

#[test]
fn an_order_has_to_be_known() {
    let body =
        "  %2 = load %0 : uint\n  %3 = cast %2 : int\n  %4 = atomic.load.device %0, %3 : uint";
    let (_, found) = settled(&Platform::new(Lang::Spirv), body);
    assert!(found[0].starts_with("E40012"), "{found:?}");
}
