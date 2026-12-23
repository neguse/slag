//! Hosts build with `slag.h`, so it has to say what the library does.

#[test]
fn the_header_is_that_of_the_code() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/include/slag.h");
    let made = slag_capi::header();
    if std::env::var_os("SLAG_BLESS").is_some() {
        std::fs::write(path, &made).unwrap();
    }
    let kept = std::fs::read_to_string(path).unwrap_or_default();
    assert!(
        made == kept,
        "include/slag.h is out of date. Run the tests with SLAG_BLESS=1 to write it"
    );
}
