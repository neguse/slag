//! The names of warnings, which options can give instead of their numbers.

/// The names that upstream gives to the warnings that slag reports.
const NAMES: &[(&str, u32)] = &[
    ("binding-attribute-ignored-on-uniform", 39071),
    ("builtin-macro-redefinition", 15404),
    ("comma-operator-used-in-expression", 41024),
    ("compile-time-for-is-deprecated", 30525),
    ("constexpr-on-callable-ignored", 31228),
    ("constexpr-unsupported", 31227),
    ("constructor-uninitialized-field", 41020),
    ("dangling-equality-expr", 30058),
    ("deprecated-bracket-attributes-placement", 31204),
    ("deprecated-modifier-usage", 31231),
    ("deprecated-usage", 31200),
    ("directive-expects-expression", 15204),
    ("entry-point-and-profile-are-incompatible", 36112),
    ("expected-token-in-macro-arguments", 15500),
    ("explicit-uniform-location", 31104),
    ("field-not-default-initialized", 41021),
    ("float-hex-literal-precision-lost", 40019),
    ("float-literal-too-small", 40010),
    ("float-literal-unrepresentable", 40009),
    ("global-uniform-not-expected", 39019),
    ("image-format-unsupported-by-backend", 31105),
    ("implicit-conversion-to-double", 30082),
    ("inheritance-unstable", 30816),
    ("integer-constant-overflow", 40016),
    ("interface-default-initializer", 30521),
    ("invalid-token-paste-result", 15503),
    ("keyword-used-as-name", 20103),
    ("macro-not-defined", 15401),
    ("macro-redefinition", 15400),
    ("main-entry-point-renamed", 40100),
    ("mesh-output-must-be-out", 54001),
    ("missing-return", 41010),
    ("multisampled-subpass-input-not-supported-on-metal", 56107),
    ("non-copyable-type-cannot-conform-to-interface", 38109),
    (
        "non-uniform-entry-point-parameter-treated-as-uniform",
        38040,
    ),
    ("parameter-bindings-overlap", 39001),
    ("possibly-using-uninitialized-variable", 41035),
    ("post-depth-coverage-target-not-supported", 50062),
    ("pragma-warning-cannot-insert-here", 15615),
    ("pragma-warning-pop-empty", 15611),
    ("pragma-warning-push-not-popped", 15612),
    ("pragma-warning-suppress-cannot-identify-next-line", 15614),
    ("pragma-warning-unknown-specifier", 15613),
    ("precise-qualifier-unsupported-on-target", 56005),
    ("redeclaration-compatibility-warning", 30204),
    ("register-modifier-but-no-vk-binding-nor-shift", 39029),
    ("register-modifier-but-no-vulkan-layout", 39013),
    ("requested-bindless-space-index-unavailable", 39012),
    (
        "resource-selection-introduces-conditional-derivative",
        56020,
    ),
    (
        "resource-selection-introduces-conditional-unknown-operation",
        56021,
    ),
    ("returning-with-uninitialized-out", 41018),
    ("specified-stage-doesnt-match-attribute", 38006),
    ("undefined-identifier-in-preprocessor-expression", 15205),
    ("unhandled-mod-on-entry-point-parameter", 38010),
    ("unintended-empty-statement", 20101),
    ("unknown-attribute-name", 31000),
    ("unknown-pragma-directive-ignored", 15601),
    ("unnecessary-hlsl-mesh-output-modifier", 54004),
    ("unreachable-code", 41000),
    ("unrecommended-implicit-conversion", 30081),
    ("unscoped-enum-case-named-like-enum", 30203),
    ("use-of-non-short-circuiting-operator", 30056),
    ("user-defined-warning", 15901),
    ("using-internal-capability-name", 36113),
    ("using-uninitialized-global-variable", 41017),
    ("using-uninitialized-out", 41015),
    ("using-uninitialized-variable", 41016),
    ("vk-index-without-vk-location", 39022),
    ("wave-size-unsupported-on-target", 56113),
];

/// The numbers in a list with commas, which has numbers and names in any way of writing them, such as `missing-return` and `missingReturn`.
/// Upstream has many warnings that slag never reports, so an unknown name is no mistake.
pub fn numbers(list: &str) -> impl Iterator<Item = u32> {
    list.split(',').filter_map(|n| {
        let n = n.trim();
        let named = || NAMES.iter().find(|(name, _)| letters(name).eq(letters(n)));
        n.parse().ok().or_else(|| named().map(|&(_, code)| code))
    })
}

/// What two ways of writing a name have in common.
fn letters(name: &str) -> impl Iterator<Item = char> {
    let parts = name.chars().filter(|c| !matches!(c, '-' | '_'));
    parts.map(|c| c.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_warning_has_a_number_and_a_name() {
        let of = |list| numbers(list).collect::<Vec<u32>>();
        assert_eq!(of("41010, 30081"), [41010, 30081]);
        assert_eq!(
            of("missing-return,missingReturn,MISSING_RETURN"),
            [41010; 3]
        );
        assert_eq!(of("nobody-knows-this,38040"), [38040]);
    }
}
