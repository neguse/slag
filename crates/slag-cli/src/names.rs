//! The names of warnings and notes, which options can give instead of their numbers.

use crate::args::Bad;
use crate::errors::is_error;

/// The names that upstream gives to its warnings.
/// slag never reports some of them, but scripts turn them off for `slangc`.
const WARNINGS: &[(&str, u32)] = &[
    ("apply-for-bwd-requires-experimental-feature", 30132),
    ("binding-attribute-ignored-on-uniform", 39071),
    ("builtin-macro-redefinition", 15404),
    (
        "cannot-synthesize-dadd-dzero-for-custom-differential",
        30123,
    ),
    ("comma-operator-used-in-expression", 41024),
    ("compile-time-for-is-deprecated", 30525),
    ("constexpr-on-callable-ignored", 31228),
    ("constexpr-unsupported", 31227),
    ("constructor-uninitialized-field", 41020),
    ("coverage-counter-width-capped-for-metal", 45115),
    ("coverage-reserved-space-ignored", 45107),
    ("coverage-target-not-supported", 45102),
    ("dangling-equality-expr", 30058),
    ("debug-info-include-source-unsupported-for-target", 21),
    ("deprecated-allow-glsl-option", 117),
    ("deprecated-bracket-attributes-placement", 31204),
    (
        "deprecated-generic-parameter-count-overload-tie-breaker",
        40021,
    ),
    ("deprecated-modifier-usage", 31231),
    ("deprecated-msvc-style-bitfield-packing", 134),
    ("deprecated-struct-cast-from-zero", 30087),
    ("deprecated-usage", 31200),
    ("directive-expects-expression", 15204),
    ("dxil-not-found", 52001),
    ("entry-point-and-profile-are-incompatible", 36112),
    ("enum-case-implicit-tag-value-overflow", 32006),
    ("expect-dynamic-uniform-argument", 41201),
    ("expect-dynamic-uniform-value", 41203),
    ("expected-token-in-macro-arguments", 15500),
    ("explicit-stage-doesnt-match-implied-stage", 32),
    ("explicit-uniform-location", 31104),
    ("failed-equality-constraint-canonical-order", 30407),
    ("field-not-default-initialized", 41021),
    ("float-hex-literal-precision-lost", 40019),
    ("float-literal-too-small", 40010),
    ("float-literal-unrepresentable", 40009),
    (
        "for-loop-changing-iteration-variable-in-opposite-direction",
        30511,
    ),
    ("for-loop-initial-value-changes-in-comparison", 30527),
    ("for-loop-iterator-value-cannot-reach-comparison", 30528),
    ("for-loop-not-modifying-iteration-variable", 30512),
    ("for-loop-predicate-checking-different-var", 30508),
    ("for-loop-side-effect-changing-different-var", 30507),
    (
        "for-loop-terminates-in-fewer-iterations-than-max-iters",
        30519,
    ),
    ("func-extension-requires-experimental-feature", 30131),
    (
        "generic-param-in-extension-not-referenced-by-target-type",
        30856,
    ),
    ("generic-param-shadows-outer-generic", 30515),
    ("global-uniform-not-expected", 39019),
    ("glsl-module-import-in-hlsl", 125),
    ("ignored-documentation-on-overload-candidate", 90001),
    ("ignoring-unsupported-serialized-module-format-version", 133),
    ("ignoring-unsupported-serialized-module-version", 131),
    ("image-format-unsupported-by-backend", 31105),
    ("implicit-conversion-to-double", 30082),
    ("inheritance-unstable", 30816),
    ("integer-constant-overflow", 40016),
    ("integer-literal-too-large", 40004),
    ("integer-literal-truncated", 40005),
    ("interface-default-initializer", 30521),
    ("invalid-token-paste-result", 15503),
    ("keyword-used-as-name", 20103),
    ("legacy-allow-glsl-overrides-explicit-source-language", 129),
    ("link-time-constant-array-size", 31010),
    ("loop-runs-for-zero-iterations", 30514),
    ("macro-not-defined", 15401),
    ("macro-redefinition", 15400),
    ("main-entry-point-renamed", 40100),
    ("mesh-output-must-be-out", 54001),
    ("missing-return", 41010),
    ("module-implementation-has-file-extension", 30506),
    ("multisampled-subpass-input-not-supported-on-metal", 56107),
    ("mutating-method-on-function-input-parameter-warning", 30068),
    ("no-derivative-on-non-differentiable-this-type", 31159),
    ("non-copyable-type-cannot-conform-to-interface", 38109),
    (
        "non-uniform-entry-point-parameter-treated-as-uniform",
        38040,
    ),
    ("octal-literal", 10002),
    ("operator-shift-left-overflow", 41030),
    ("operator-shift-on-narrow-type", 41034),
    ("operator-shift-right-overflow", 41045),
    ("parameter-bindings-overlap", 39001),
    ("possibly-using-uninitialized-value", 41036),
    ("possibly-using-uninitialized-variable", 41035),
    ("post-depth-coverage-target-not-supported", 50062),
    (
        "potential-issues-with-prefer-recompute-on-side-effect-method",
        42050,
    ),
    ("potentially-aliased-out-parameter", 30051),
    ("pragma-once-ignored", 15602),
    ("pragma-warning-cannot-insert-here", 15615),
    ("pragma-warning-pop-empty", 15611),
    ("pragma-warning-push-not-popped", 15612),
    ("pragma-warning-suppress-cannot-identify-next-line", 15614),
    ("pragma-warning-unknown-specifier", 15613),
    ("precise-qualifier-unsupported-on-target", 56005),
    ("primary-module-file-must-start-with-module-decl", 30504),
    ("profile-implicitly-upgraded", 41012),
    ("redeclaration-compatibility-warning", 30204),
    ("redundant-glsl-module-import", 119),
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
    ("same-profile-specified-more-than-once", 40),
    ("same-stage-specified-more-than-once", 30),
    ("separate-debug-info-unsupported-for-target", 18),
    ("source-language-directive-overrides-selected-language", 120),
    ("special-type-leaks-from-parameter-group", 31106),
    ("special-type-member-leaks-from-parameter-group", 31107),
    ("specified-stage-doesnt-match-attribute", 38006),
    ("spirv-instruction-with-too-many-operands", 29106),
    ("spirv-layout-sensitive-type-in-asm", 29116),
    ("spirv-opt-failed", 57001),
    ("spirv-version-not-supported", 50011),
    ("switch-fallthrough-restructured", 41026),
    ("target-defined-float-conversion", 30036),
    ("target-defined-value", 30005),
    ("undefined-identifier-in-preprocessor-expression", 15205),
    ("unhandled-mod-on-entry-point-parameter", 38010),
    ("unintended-empty-statement", 20101),
    ("unknown-attribute-name", 31000),
    ("unknown-pragma-directive-ignored", 15601),
    ("unnecessary-hlsl-mesh-output-modifier", 54004),
    ("unreachable-code", 41000),
    ("unrecommended-implicit-conversion", 30081),
    ("unscoped-enum-case-named-like-enum", 30203),
    ("use-of-no-diff-on-differentiable-func", 38032),
    ("use-of-non-short-circuiting-operator", 30056),
    ("user-defined-warning", 15901),
    ("using-internal-capability-name", 36113),
    ("using-uninitialized-global-variable", 41017),
    ("using-uninitialized-out", 41015),
    ("using-uninitialized-value", 41033),
    ("using-uninitialized-variable", 41016),
    ("vertex-shader-missing-sv-position", 38052),
    ("vk-index-without-vk-location", 39022),
    ("wave-size-mismatch-on-target", 56115),
    ("wave-size-unsupported-on-target", 56113),
];

/// The names of its remarks. Those with 0 have no number.
const NOTES: &[(&str, u32)] = &[
    ("attempting-to-assign-to-const-variable", 30049),
    ("class-handle-is-not-assignable", 30046),
    ("class-requires-host-cpp", 0),
    ("compound-assignment-binary-operator-applies", 40026),
    ("consider-op-copy-object", 29102),
    ("differentiable-requirement-needs-differentiable-member", 0),
    ("do-you-mean-static-const", 0),
    ("do-you-mean-uniform", 0),
    ("downstream-compile-time", 102),
    ("dynamic-dispatch-code-generated-here", 50102),
    ("implicit-cast-used-as-lvalue", 30064),
    ("implicit-cast-used-as-lvalue-ref", 30062),
    ("implicit-cast-used-as-lvalue-type", 30063),
    ("include-output", 0),
    ("initializer-list-member-visibility-mismatch", 30516),
    ("invalid-equality-constraint-sub-type", 30406),
    ("invisible-overload-candidate", 40014),
    ("module-format-not-finalized", 88),
    ("more-overload-candidates", 40015),
    ("no-such-address", 29103),
    ("note-concrete-to-interface-ptr-unsafe", 0),
    ("note-explicit-conversion-possible", 0),
    ("note-synthesizing-method", 30022),
    ("overload-candidate", 40011),
    ("overload-candidate-argument-type-mismatch", 40018),
    ("pragma-warning-point-suppress", 15616),
    ("report-checkpoint-intermediates", 0),
    ("report-checkpoint-none", 0),
    ("see-call-of-func", 0),
    ("see-call-of-func-ir", 0),
    ("see-constant-buffer-definition", 0),
    ("see-declaration-of", 0),
    ("see-declaration-of-interface-requirement", 0),
    ("see-declaration-of-ir", 0),
    ("see-declaration-of-modifier", 0),
    ("see-definition-of", 0),
    ("see-definition-of-constraint", 0),
    ("see-definition-of-conversion-function", 0),
    ("see-definition-of-struct", 0),
    ("see-generic-constraint-declaration", 0),
    ("see-overload-considered", 0),
    ("see-previous-declaration-of", 0),
    ("see-previous-definition", 0),
    ("see-previous-definition-of", 0),
    ("see-using-of", 0),
    ("see-using-of-node-type", 0),
    ("specialized-dynamic-dispatch-code-generated-here", 50103),
    ("suggest-constraint-for-missing-member", 30032),
    (
        "suggest-generic-interface-constraint-for-missing-member",
        30033,
    ),
    ("this-type-mismatch-after-erasure", 30021),
    ("type-and-limit", 0),
    ("use-let-each-for-generic-value-pack-param", 30509),
    ("use-let-for-generic-value-param", 30499),
];

/// Names that upstream also takes, because its warnings had them once.
const OLD_NAMES: &[(&str, &str)] = &[("overlapping-bindings", "parameter-bindings-overlap")];

/// What an option turns on or off.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort {
    Warning,
    Note,
}

/// The numbers in a list with commas, which has numbers and names in any way of writing them, such as `missing-return` and `missingReturn`.
///
/// A name that nobody has is a mistake, because the message that the user means would stay.
/// A number that nobody has is left out, because a script can name a warning that only another version gives.
pub fn numbers(option: &str, list: &str, sort: Sort) -> Result<Vec<u32>, Bad> {
    let (table, what) = match sort {
        Sort::Warning => (WARNINGS, "warning"),
        Sort::Note => (NOTES, "note"),
    };
    let find = |n: &str| {
        let is_old = |(old, _): &&(&str, &str)| letters(old).eq(letters(n));
        let n = OLD_NAMES.iter().find(is_old).map_or(n, |&(_, new)| new);
        let number: Option<u32> = n.parse().ok();
        let is_it = |&&(name, code): &&(&str, u32)| match number {
            Some(n) => n == code && n != 0,
            None => letters(name).eq(letters(n)),
        };
        table.iter().find(is_it).map(|&(_, code)| code)
    };
    let mut out = Vec::new();
    for n in list.split(',').map(str::trim) {
        match find(n) {
            Some(0) => {
                let why =
                    format!("slag gives the note '{n}' no number, by which it could be found");
                return Err(Bad::Refused(format!("'{option} {n}'"), why));
            }
            Some(code) => out.push(code),
            None if n.parse().is_ok_and(|n: u32| !is_taken(n)) => {}
            // A number can also be too large for any version.
            None if n.len() > 9 && n.bytes().all(|b| b.is_ascii_digit()) => {}
            None => {
                let is_in = |table: &[(&str, u32)]| table.iter().any(|(_, c)| n == c.to_string());
                let why = match sort {
                    _ if n.parse().is_ok_and(is_error) => {
                        format!("'{n}' is an error, and '{option}' is only about {what}s")
                    }
                    Sort::Warning if is_in(NOTES) => {
                        format!("'{n}' is a note; '-notes-disable {n}' leaves it out")
                    }
                    Sort::Note if is_in(WARNINGS) => {
                        format!("'{n}' is a warning; '-warnings-disable {n}' leaves it out")
                    }
                    Sort::Warning => format!(
                        "there is no warning '{n}' for '{option}'; '-dump-warning-diagnostics' prints the numbers and names of all"
                    ),
                    Sort::Note => format!(
                        "there is no note '{n}' for '{option}'; '-enable-machine-readable-diagnostics' shows the numbers of notes"
                    ),
                };
                return Err(Bad::Wrong(31111, why));
            }
        }
    }
    Ok(out)
}

/// Whether some message has this number.
fn is_taken(number: u32) -> bool {
    let has = |table: &[(&str, u32)]| table.iter().any(|&(_, code)| code == number);
    // The tables write a zero for a message without a number.
    number == 0 || is_error(number) || has(WARNINGS) || has(NOTES)
}

/// A line with the number and the name for each warning.
pub fn listing() -> String {
    let mut all = WARNINGS.to_vec();
    all.sort_by_key(|&(name, code)| (code, name));
    let line = |(name, code): (&str, u32)| format!("{code} : {name}\n");
    all.into_iter().map(line).collect()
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
        let of = |list| numbers("-warnings-disable", list, Sort::Warning);
        assert_eq!(of("41010, 30081"), Ok(vec![41010, 30081]));
        assert_eq!(
            of("missing-return,missingReturn,MISSING_RETURN"),
            Ok(vec![41010; 3])
        );
        assert_eq!(of("overlappingBindings"), Ok(vec![39001]));
        assert!(matches!(
            of("nobody-knows-this,38040"),
            Err(Bad::Wrong(31111, _))
        ));
        // An error is no warning.
        assert!(matches!(of("39999"), Err(Bad::Wrong(31111, _))));
        // Neither is a note.
        assert!(matches!(of("40011"), Err(Bad::Wrong(31111, _))));
        assert_eq!(of("987654,41010,99999999999999"), Ok(vec![41010]));
    }

    #[test]
    fn a_note_can_only_be_found_by_its_number() {
        let of = |list| numbers("-notes-disable", list, Sort::Note);
        assert_eq!(of("40011,overload-candidate"), Ok(vec![40011; 2]));
        assert!(matches!(
            of("see-previous-definition"),
            Err(Bad::Refused(..))
        ));
        assert!(matches!(of("0"), Err(Bad::Wrong(31111, _))));
        assert!(matches!(of("41010"), Err(Bad::Wrong(31111, _))));
    }
}
