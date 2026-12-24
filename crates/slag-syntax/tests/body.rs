//! Statements and expressions, in the form that `dump_stmt` gives them.

mod common;

use common::*;

#[track_caller]
fn check(cases: &[(&str, &str)]) {
    for (source, tree) in cases {
        assert_eq!(body(source), *tree, "{source}");
    }
}

#[track_caller]
fn check_as(options: slag_syntax::Options, cases: &[(&str, &str)]) {
    for (source, tree) in cases {
        let (found, problems) = body_as(source, options);
        assert_eq!((found.as_str(), problems.as_str()), (*tree, ""), "{source}");
    }
}

#[test]
fn operators_bind_as_in_c() {
    check(&[
        ("a + b * c;", "(+ a (* b c))"),
        ("a - b - c;", "(- (- a b) c)"),
        (
            "a << 1 + 2 < b == c & d;",
            "(& (== (< (<< a (+ 1 2)) b) c) d)",
        ),
        (
            "a || b && c | d ^ a & b;",
            "(|| a (&& b (| c (^ d (& a b)))))",
        ),
        ("a = b = c;", "(= a (= b c))"),
        ("a += b ? c : d;", "(= + a (? b c d))"),
        ("a ? b : c ? d : i;", "(? a b (? c d i))"),
        ("a, b = c, d;", "(, (, a (= b c)) d)"),
        ("-a * !b;", "(* (- a) (! b))"),
        ("- -a - ~b;", "(- (- (- a)) (~ b))"),
        ("++a.x--;", "(++ (post-- (. a x)))"),
        ("*a.x[1](2);", "(* (call (index (. a x) 1) 2))"),
        ("a % b / c;", "(/ (% a b) c)"),
        ("a >> b >= c != d;", "(!= (>= (>> a b) c) d)"),
        ("a >>= b;", "(= >> a b)"),
        ("a->b::c;", "(:: (-> a b) c)"),
        ("a is int && b as T;", "(&& (is a int) (as b T))"),
    ]);
}

#[test]
fn literals_keep_how_they_were_written() {
    check(&[
        ("1; 2u; 3L; 4ull; 5z;", "1 2u 3l 4ull 5z"),
        ("0x1F; 0b101u;", "0x1f 0x5u"),
        ("1.0; .5f; 2.0h; 1e3lf;", "1.0 0.5f 2.0h 1000.0lf"),
        (r#""a\n" "b";"#, r#""a\nb""#),
        ("'A';", "65u"),
        ("true; false; nullptr; none;", "true false nullptr none"),
        ("this.x; This::y;", "(. this x) (:: This y)"),
        ("::a;", "(:: a)"),
    ]);
}

#[test]
fn an_angle_bracket_after_a_generic_name_starts_arguments() {
    check(&[
        ("max<int>(a, b);", "(call (<> max int) a b)"),
        (
            "Array<Array<int, 3>, 4>();",
            "(call (<> Array (<> Array int 3) 4))",
        ),
        (
            "Buffer<unorm float4> x;",
            "(var x (<> Buffer (type [unorm] float4)))",
        ),
        (
            "Array<int, (a > b)>();",
            "(call (<> Array int (paren (> a b))))",
        ),
        ("Array<int, 1 + 2> x;", "(var x (<> Array int (+ 1 2)))"),
        ("f<a>;", "(<> f a)"),
    ]);
}

#[test]
fn an_angle_bracket_after_a_variable_compares() {
    check(&[
        ("a < b;", "(< a b)"),
        ("a < b > (c);", "(> (< a b) (paren c))"),
        ("f(a < b, c > (d));", "(call f (< a b) (> c (paren d)))"),
        ("a < b && c > d;", "(&& (< a b) (> c d))"),
    ]);
}

#[test]
fn an_angle_bracket_after_an_unknown_name_depends_on_what_follows() {
    check(&[
        ("x<int>(a);", "(call (<> x int) a)"),
        ("x < y;", "(< x y)"),
        ("x < y > z;", "(var z (<> x y))"),
        ("a = x < y > z;", "(= a (> (< x y) z))"),
        ("a.load<int>(b);", "(call (<> (. a load) int) b)"),
        (
            "c = a.x < b.x || a.y > b.y;",
            "(= c (|| (< (. a x) (. b x)) (> (. a y) (. b y))))",
        ),
        ("x<y<int>>::z;", "(:: (<> x (<> y int)) z)"),
    ]);
}

#[test]
fn names_of_a_body_hide_those_outside() {
    check(&[
        // `max` is a function outside, and a variable here.
        (
            "int max; max < b > (c);",
            "(var max int) (> (< max b) (paren c))",
        ),
        ("int T; (T) - 1;", "(var T int) (- (paren T) 1)"),
        ("{ int T; } (T) - 1;", "{(var T int)} (cast T (- 1))"),
        ("struct a { }; (a) - 1;", "(struct a {}) (cast a (- 1))"),
        (
            "typedef int a; (a) - 1;",
            "(typealias a int) (cast a (- 1))",
        ),
        (
            "for (int T = 0;;) { (T) - 1; } (T) - 1;",
            "(for (var T int = 0) _ _ {(- (paren T) 1)}) (cast T (- 1))",
        ),
    ]);
}

#[test]
fn parentheses_cast_when_they_hold_a_type() {
    check(&[
        ("(int)a;", "(cast int a)"),
        ("(int) - 1;", "(cast int (- 1))"),
        ("(a) - 1;", "(- (paren a) 1)"),
        ("(x) 1;", "(cast x 1)"),
        ("(float4)a.x * b;", "(* (cast float4 (. a x)) b)"),
        ("(vector<float, 3>)a;", "(cast (<> vector float 3) a)"),
        ("(int*)a;", "(cast (ptr int) a)"),
        ("(int[3])a;", "(cast (index int 3) a)"),
        ("(x::y) -1;", "(cast (:: x y) (- 1))"),
        ("(x::y) - 1;", "(- (paren (:: x y)) 1)"),
        ("(a) is int;", "(is (paren a) int)"),
        ("(a, b);", "(paren (, a b))"),
    ]);
}

#[test]
fn tuples_exist_since_2026() {
    check_as(
        SLANG_2026,
        &[
            ("(a, b);", "(tuple a b)"),
            ("();", "(tuple)"),
            ("(a = b, c);", "(tuple (= a b) c)"),
            ("(a);", "(paren a)"),
            (
                "Array<(int, float), 2> x;",
                "(var x (<> Array (tuple int float) 2))",
            ),
        ],
    );
}

#[test]
fn some_words_have_an_expression_syntax_of_their_own() {
    check(&[
        (
            "sizeof(int); alignof(a.x);",
            "(sizeof int) (alignof (. a x))",
        ),
        ("countof(T);", "(countof T)"),
        ("__fwd_diff(f)(a);", "(call (fwd_diff f) a)"),
        ("try f(a);", "(try (call f a))"),
        ("a = no_diff f(a) + b;", "(= a (+ (no_diff (call f a)) b))"),
        ("f(expand each a);", "(call f (expand (each a)))"),
        ("new S(a, b).x;", "(. (new S a b) x)"),
        ("new vector<int, 3>();", "(new (<> vector int 3))"),
        (
            "int x[] = { 1, { 2, 3, }, };",
            "(var x (index int) = (list 1 (list 2 3)))",
        ),
        (
            "let y = spirv_asm { OpX $$a; result:$$int = OpY };",
            "(let y auto = (spirv_asm (OpX ($$ a)) (result : ($$ int) = OpY)))",
        ),
    ]);
}

#[test]
fn a_block_of_spirv_is_a_list_of_instructions() {
    check(&[
        (
            r#"spirv_asm { OpExtension "SPV_a"; %6 = OpConstant $$uint 0x10 };"#,
            r#"(spirv_asm (OpExtension "SPV_a") (%6 = OpConstant ($$ uint) 16))"#,
        ),
        (
            "spirv_asm { OpStore &a[1].x $(b + 1) Volatile | 2; OpImageWrite $t.a %c !f };",
            "(spirv_asm (OpStore (& (. (index a 1) x)) ($ (paren (+ b 1))) Volatile | 2) (OpImageWrite ($ (. t a)) %c (! f)))",
        ),
        (
            "spirv_asm [__assumeValidResourceOperands] { OpX glsl450 debugPrintf __entryPoint result; __truncate $$Array<T, 2> };",
            "(spirv_asm assume_valid (OpX glsl450 debug_printf entry_point result) (truncate ($$ (<> Array T 2))))",
        ),
        (
            r#"__intrinsic_asm "g($[0])", 1, float;"#,
            r#"(intrinsic_asm "g($[0])" 1 float)"#,
        ),
        (
            "spirv_asm { OpX builtin(Position:float4) builtin(Layer : $$int) __sampledType(T) __imageType(t[0]) __sampledImageType(t) __convertTexel(a, b) };",
            "(spirv_asm (OpX (built_in Position float4) (built_in Layer int) (sampled_type T) (image_type (index t 0)) (sampled_image_type t) (convert_texel (, a b))))",
        ),
        (
            "spirv_asm { OpX __rayPayloadFromLocation(1) __rayAttributeFromLocation(a) __rayCallableFromLocation((a)) };",
            "(spirv_asm (OpX (payload_at 1) (attribute_at a) (callable_at (paren a))))",
        ),
        ("spirv_asm { };", "(spirv_asm)"),
    ]);
}

#[test]
fn lambdas_have_parameters_and_a_body() {
    check(&[
        (
            "let h = (int x, float y) => x + y;",
            "(let h auto = (lambda ((param x int) (param y float)) (return (+ x y))))",
        ),
        (
            "f((int x) => { return x; });",
            "(call f (lambda ((param x int)) {(return x)}))",
        ),
        ("f(() => 1);", "(call f (lambda () (return 1)))"),
    ]);
}

#[test]
fn declarations_are_told_from_expressions() {
    check(&[
        ("int x;", "(var x int)"),
        ("x y;", "(var y x)"),
        ("a * y;", "(* a y)"),
        // Nothing is known about `x`, and a product without a use makes no sense.
        ("x * y;", "(var y (ptr x))"),
        ("int* y;", "(var y (ptr int))"),
        ("x.y z;", "(var z (. x y))"),
        ("x::y<int> z;", "(var z (<> (:: x y) int))"),
        ("x[3] y;", "(var y (index x 3))"),
        ("x[3] = y;", "(= (index x 3) y)"),
        (
            "int x[2][3], *y = nullptr;",
            "(var x (index (index int 3) 2)) (var y (ptr int) = nullptr)",
        ),
        (
            "Array<int, 3> x = { 1 };",
            "(var x (<> Array int 3) = (list 1))",
        ),
        (
            "const static uint x = 1;",
            "(var x [const static] uint = 1)",
        ),
        ("let x = a; var y : int;", "(let x auto = a) (var y int)"),
        ("groupshared int x;", "(var x [groupshared] int)"),
        (
            "struct P { int x; } p = { 1 };",
            "(struct P {(var x int)}) (var p P = (list 1))",
        ),
        ("typealias A = int;", "(typealias A int)"),
        (
            "functype (int, out T) -> int x;",
            "(var x (functype (int (type [out] T)) int))",
        ),
        ("using namespace x::y;", "(using (:: x y))"),
    ]);
}

#[test]
fn a_keyword_can_be_a_name() {
    check(&[
        (
            "int uniform = 3; uniform + 1;",
            "(var uniform int = 3) (+ uniform 1)",
        ),
        (
            "int linear = 1; linear = 2;",
            "(var linear int = 1) (= linear 2)",
        ),
        ("a.if; a.case.this;", "(. a if) (. (. a case) this)"),
        // Nobody has declared this one, which is for others to report.
        ("point.x += 1;", "(= + (. point x) 1)"),
        (
            "float4 sample = 1; sample.x;",
            "(var sample float4 = 1) (. sample x)",
        ),
    ]);
}

#[test]
fn statements_have_their_parts() {
    check(&[
        ("if (a) b; else c;", "(if a b c)"),
        ("if (a) if (b) c; else d;", "(if a (if b c d))"),
        ("if (a) {} else if (b) {} else {}", "(if a {} (if b {} {}))"),
        ("if (let x = f(a)) x;", "(if (let x = (call f a)) x)"),
        ("if (a * b) c;", "(if (* a b) c)"),
        ("if (int(a)) c;", "(if (call int a) c)"),
        ("if (x < b && b > c) d;", "(if (&& (< x b) (> b c)) d)"),
        ("while (a) { b; }", "(while a {b})"),
        ("do { a; } while (b);", "(do {a} b)"),
        ("for (;;) ;", "(for _ _ _ ;)"),
        (
            "for (int i = 0, j = 1; i < 3; i++, j--) {}",
            "(for (var i int = 0) (var j int = 1) (< i 3) (, (post++ i) (post-- j)) {})",
        ),
        (
            "return; return a, b; discard;",
            "(return) (return (, a b)) (discard)",
        ),
        ("defer { a; } throw b;", "(defer {a}) (throw b)"),
        (
            "do { a; } catch (e : int) { b; } catch { c; }",
            "(catch (catch {a} (param e int) {b}) {c})",
        ),
        (
            "x: for (;;) { break x; continue; }",
            "(label x (for _ _ _ {(break x) (continue)}))",
        ),
        (
            "[unroll] [loop(3)] while (a) {}",
            "(with [(@ unroll) (@ loop 3)] (while a {}))",
        ),
        ("[[vk::x]] int y;", "(var y [(@ vk::x)] int)"),
        ("$for (x in Range(1, 4)) f(x);", "($for x 1 4 (call f x))"),
        ("{ { } ; }", "{{} ;}"),
    ]);
}

#[test]
fn a_switch_groups_its_labels() {
    check(&[
        (
            "switch (a) { case 1: case 2 + 3: b; break; default: c; case 4: }",
            "(switch a (case 1 (+ 2 3) {b (break)}) (case default {c}) (case 4 {}))",
        ),
        (
            "__target_switch { case hlsl: case spirv: return a; default: b; }",
            "(target_switch (case hlsl spirv {(return a)}) (case default {b}))",
        ),
        (
            "__stage_switch { case fragment: { } }",
            "(stage_switch (case fragment {{}}))",
        ),
    ]);
}

#[test]
fn the_core_library_has_statements_of_its_own() {
    check(&[
        (
            r#"__intrinsic_asm "f($0)", a;"#,
            r#"(intrinsic_asm "f($0)" a)"#,
        ),
        (
            "__requireCapability(spvInt64);",
            "(require_capability spvInt64)",
        ),
    ]);
}

#[test]
fn hlsl_has_forms_that_slang_has_not() {
    check_as(
        HLSL,
        &[
            (
                "if (int x = f(a)) x; else x + 1;",
                "(if (var x int = (call f a)) x (+ x 1))",
            ),
            // The variable of a condition is visible in the `else`, and not after the last one.
            (
                "if (int T = a) {} else if ((T) - 1) {} (T) - 1;",
                "(if (var T int = a) {} (if (- (paren T) 1) {})) (cast T (- 1))",
            ),
            ("while (bool x = a) {}", "(while (var x bool = a) {})"),
            ("if (T (x) = a) {}", "(if (var x T = a) {})"),
            ("if (f(x) = a) {}", "(if (= (call f x) a) {})"),
            // No value begins with a modifier, so this declares although nothing is known about the type.
            (
                "if (const A::B (x) = a) {}",
                "(if (var x [const] (:: A B) = a) {})",
            ),
            ("unsigned int x;", "(var x (type [unsigned] int))"),
            (
                "class P { int x; }; P p;",
                "(struct P {(var x int)}) (var p P)",
            ),
            // The variable of a loop stays visible after it.
            (
                "for (int T = 0;;) {} (T) - 1;",
                "(for (var T int = 0) _ _ {}) (- (paren T) 1)",
            ),
        ],
    );
}

#[test]
fn a_new_loop_walks_through_a_sequence() {
    let new = slag_syntax::Options {
        version: 2027,
        ..SLANG
    };
    check_as(new, &[("for (x in a) x;", "(for-in x a x)")]);
}
