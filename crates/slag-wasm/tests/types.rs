//! The types for TypeScript have to be those of the module.

#[test]
fn the_types_are_those_of_the_code() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/js/interface.d.ts");
    let made = slag_wasm::typescript();
    if std::env::var_os("SLAG_BLESS").is_some() {
        std::fs::write(path, &made).unwrap();
    }
    let kept = std::fs::read_to_string(path).unwrap_or_default();
    assert!(
        made == kept,
        "js/interface.d.ts is out of date. Run the tests with SLAG_BLESS=1 to write it"
    );
}
