//! Declarations, in the form that `dump` gives them.

mod common;

use common::*;
use slag_syntax::{DeclKind, Options};

#[track_caller]
fn check(cases: &[(&str, &str)]) {
    for (source, tree) in cases {
        assert_eq!(module(source), *tree, "{source}");
    }
}

#[track_caller]
fn check_as(options: Options, cases: &[(&str, &str)]) {
    for (source, tree) in cases {
        let (found, problems) = module_as(source, options);
        assert_eq!(
            (found.trim_end(), problems.as_str()),
            (*tree, ""),
            "{source}"
        );
    }
}

#[test]
fn variables_are_declared_in_two_styles() {
    check(&[
        ("int x;", "(var x int)"),
        (
            "static const float x = 1.0, y;",
            "(var x [static const] float = 1.0)\n(var y [static const] float)",
        ),
        (
            "int a[3], *b, c[2][4], *d[5];",
            "(var a (index int 3))\n(var b (ptr int))\n(var c (index (index int 4) 2))\n(var d (index (ptr int) 5))",
        ),
        ("let x : int = 3;", "(let x int = 3)"),
        ("var y = 3;", "(var y auto = 3)"),
        (
            "RWStructuredBuffer<float4> b : register(u3, space1);",
            "(var b [(register u 3 u3 space1)] (<> RWStructuredBuffer float4))",
        ),
        (
            "[vk::binding(0, 1)] Texture2D<unorm float4> t;",
            "(var t [(@ vk::binding 0 1)] (<> Texture2D (type [unorm] float4)))",
        ),
        ("float4 (*x)[3];", "(var x (ptr (index float4 3)))"),
        (
            "functype(int) -> float f;",
            "(var f (functype (int) float))",
        ),
        (
            "groupshared uint x[4];",
            "(var x [groupshared] (index uint 4))",
        ),
        (
            "row_major float4x4 m;",
            "(var m (type [row_major] float4x4))",
        ),
    ]);
}

#[test]
fn a_declaration_can_use_the_variables_before_it() {
    check(&[
        (
            "const int T = 4, m = (T) - 1;",
            "(var T [const] int = 4)\n(var m [const] int = (- (paren T) 1))",
        ),
        (
            "const int g = 1, n = g < 2;",
            "(var g [const] int = 1)\n(var n [const] int = (< g 2))",
        ),
    ]);
}

#[test]
fn functions_are_declared_in_two_styles() {
    check(&[
        ("void f() { a; b; }", "(func f () -> void {})"),
        ("void f(void);", "(func f () -> void)"),
        (
            "float4 f(float4 p : POSITION, out int x = 3) : SV_Target1 { }",
            "(func f [(: SV_Target 1)] ((param p [(: POSITION 0)] float4) (param x [out] int = 3)) -> float4 {})",
        ),
        (
            "func f(a : int, float b) -> float { }",
            "(func f ((param a int) (param b float)) -> float {})",
        ),
        (
            "func f(x : int) throws E;",
            "(func f ((param x int)) throws E)",
        ),
        ("int f() throws E { }", "(func f () -> int throws E {})"),
        (
            "float operator+(S a, S b);",
            "(func + ((param a S) (param b S)) -> float)",
        ),
        (
            "[numthreads(8, 8, 1)] [shader(\"compute\")] void main() {}",
            "(func main [(@ numthreads 8 8 1) (@ shader \"compute\")] () -> void {})",
        ),
        (
            "void f(int, float2 uv[3]);",
            "(func f ((param int) (param uv (index float2 3))) -> void)",
        ),
        (
            "void f(triangle V input[3], inout TriangleStream<V> s);",
            "(func f ((param input [triangle] (index V 3)) (param s [inout] (<> TriangleStream V))) -> void)",
        ),
    ]);
}

#[test]
fn generic_parameters_have_constraints_and_defaults() {
    check(&[
        ("T f<T>(T x);", "(func f <(type T)> ((param x T)) -> T)"),
        (
            "struct S<T : I & J = int, let N : int = 3, uint M = 2> {}",
            "(struct S <(type T : (& I J) = int) (value N int = 3) (value M uint = 2)> {})",
        ),
        (
            "void f<each T, let each N : int>(expand each T x);",
            "(func f <(types T) (values N int)> ((param x (expand (each T)))) -> void)",
        ),
        (
            "__generic<T, U : I> struct S { T x; }",
            "(struct S <(type T) (type U : I)> {(var x T)})",
        ),
        (
            "void f<T, U>() where T : I, J where T == U where T(int) implicit where optional U : K;",
            "(func f <(type T) (type U)> () -> void (where : T I J) (where == T U) (where from implicit T int) (where optional : U K))",
        ),
        (
            "void f<each T, each U>() where countof(T) == countof(U) where nonempty(T);",
            "(func f <(types T) (types U)> () -> void (where countof T (countof U)) (where nonempty T))",
        ),
        (
            "Array<Array<int, 2>, 3> x;",
            "(var x (<> Array (<> Array int 2) 3))",
        ),
    ]);
}

#[test]
fn types_have_members() {
    check(&[
        (
            "struct S : A, B { int x; void f() { } }",
            "(struct S : A B {(var x int) (func f () -> void {})})",
        ),
        ("struct S;", "(struct S)"),
        ("struct S { }", "(struct S {})"),
        ("struct S { }\nint x;", "(struct S {})\n(var x int)"),
        (
            "struct S { int x; } s, t[2];",
            "(struct S {(var x int)})\n(var s S)\n(var t (index S 2))",
        ),
        (
            "struct S { struct { int x; } y; };",
            "(struct S {(struct SLANG_anonymous_0 {(var x int)}) (var y SLANG_anonymous_0)})",
        ),
        (
            "class C { int x; __deinit { } }",
            "(class C {(var x int) (deinit {})})",
        ),
        (
            "enum E : uint { A, B = 3, C, }",
            "(enum E : uint {(case A) (case B = 3) (case C)})",
        ),
        ("enum class E { A }", "(enum E [enum class] {(case A)})"),
        (
            "enum { A, B } x;",
            "(enum SLANG_anonymous_0 [(@ UnscopedEnum)] {(case A) (case B)})\n(var x SLANG_anonymous_0)",
        ),
        (
            "extension S : I { __init(int x) { } }",
            "(extension : I S {(init ((param x int)) {})})",
        ),
        (
            "extension<T : I> S<T> { }",
            "(extension <(type T : I)> (<> S T) {})",
        ),
    ]);
}

#[test]
fn interfaces_have_requirements() {
    check(&[
        (
            "interface I : J { associatedtype T : K; static const int N; T f(This x); __constraint T : L; }",
            "(interface I : J {(associatedtype T : K) (var N [static const] int) (func f ((param x This)) -> T) (constraint (where : T L))})",
        ),
        (
            "interface I { property float x { get; set; } __subscript(int i) -> float { get; } }",
            "(interface I {(property x float {(accessor get) (accessor set)}) (subscript ((param i int)) -> float {(accessor get)})})",
        ),
    ]);
}

#[test]
fn properties_have_accessors() {
    check(&[
        (
            "struct S { property x : int { get { return 1; } set(v) { } } property int y { [mutating] get { } } }",
            "(struct S {(property x int {(accessor get {}) (accessor set ((param v auto)) {})}) (property y int {(accessor get [(@ mutating)] {})})})",
        ),
        (
            "struct S { __subscript(int a, int b) -> int { ref { } } }",
            "(struct S {(subscript ((param a int) (param b int)) -> int {(accessor ref {})})})",
        ),
    ]);
}

#[test]
fn the_module_has_parts_with_names() {
    check(&[
        (
            "import a.b_c; import \"d/e.slang\"; __exported import f;",
            "(import a/b_c)\n(import d/e.slang)\n(import f [__exported])",
        ),
        (
            "module m; __include n; implementing m;",
            "(module m)\n(include n)\n(implementing m)",
        ),
        (
            "namespace a::b.c { int x; } using namespace a::b;",
            "(namespace a {(namespace b {(namespace c {(var x int)})})})\n(using (:: a b))",
        ),
        (
            "typedef float2 V[3]; typealias W<T> = Array<T, 2>;",
            "(typealias V (index float2 3))\n(typealias W <(type T)> (<> Array T 2))",
        ),
        (
            "type_param T : I; __generic_value_param N : int = 3;",
            "(type_param T : I)\n(value_param N int = 3)",
        ),
        (
            "cbuffer C : register(b1) { float4 x : packoffset(c1.z); }",
            "(cbuffer C [(register b 1 b1)] {(var x [(packoffset packoffset 6)] float4)})",
        ),
        (
            "cbuffer C { float4 x : packoffset(c); }",
            "(cbuffer C {(var x [(packoffset packoffset 0)] float4)})",
        ),
        (
            "struct S { uint a : 3; uint b : 5; }",
            "(struct S {(var a [(bits 3)] uint) (var b [(bits 5)] uint)})",
        ),
        (";", ""),
    ]);
}

#[test]
fn the_core_library_has_declarations_of_its_own() {
    check_as(
        Options {
            library: true,
            experimental: true,
            ..SLANG
        },
        &[
            (
                "syntax in : InModifier; syntax a = b;",
                "(syntax in InModifier)\n(syntax a = b)",
            ),
            (
                "attribute_syntax [unroll(count : int = 0)] : UnrollAttribute;",
                "(attribute [unroll] ((param count int = 0)) -> UnrollAttribute)",
            ),
            (
                "__require_capability a + b, c;",
                "(require_capability : a b c)",
            ),
            (
                "__intrinsic_op(cmpLT) bool operator<(int a, int b);",
                "(func < [(library __intrinsic_op cmpLT)] ((param a int) (param b int)) -> bool)",
            ),
            (
                "semantic SV_X { get : int; set : float; }",
                "(semantic SV_X {(accessor get int) (accessor set float)})",
            ),
        ],
    );
}

#[test]
fn a_module_can_declare_words() {
    check(&[(
        "syntax my_const = const; syntax my_other : OtherModifier; my_const my_other int x;",
        "(syntax my_const = const)\n(syntax my_other OtherModifier)\n(var x [my_const (library my_other)] int)",
    )]);
}

#[test]
fn glsl_has_layouts_and_blocks() {
    check_as(
        GLSL,
        &[
            (
                "layout(location = 0) in vec3 p;",
                "(var p [(layout location 0) in] vec3)",
            ),
            (
                "layout(std140, binding = 1) uniform B { vec4 a; } b;",
                "(block B [(layout std140) (layout binding 1) uniform] = b {(var a vec4)})",
            ),
            (
                "buffer B { int x[]; };",
                "(block B [buffer] {(var x (index int))})",
            ),
            (
                "layout(local_size_x = 8) in;",
                "(modifiers [(layout local_size_x 8) in])",
            ),
            (
                "precision highp float; flat in int i;",
                "(var i [flat in] int)",
            ),
            ("out gl_PerVertex { vec4 gl_Position; };", ""),
        ],
    );
}

#[test]
fn some_words_raise_the_language_version() {
    for (source, version) in [
        ("int x;", 2018),
        ("public int x;", 2025),
        ("module m;", 2025),
        ("__include a;", 2025),
    ] {
        let mut s = Session::new();
        let tokens = s.tokens(source);
        assert_eq!(s.module(&tokens, SLANG).version, version, "{source}");
    }
}

#[test]
fn every_declaration_knows_its_parent_and_its_place() {
    let source = "namespace n { struct S<T> { void f(int a) { } } }";
    let mut s = Session::new();
    let tokens = s.tokens(source);
    let ast = s.module(&tokens, SLANG);
    let find = |kind| {
        let id = (0..ast.decls.len() as u32).map(slag_syntax::DeclId);
        id.into_iter()
            .find(|&d| ast.decls[d].kind == kind)
            .expect("the source declares it")
    };
    let chain = [
        DeclKind::Param,
        DeclKind::Func,
        DeclKind::Struct,
        DeclKind::Namespace,
        DeclKind::Module,
    ];
    for pair in chain.windows(2) {
        assert_eq!(ast.decls[find(pair[0])].parent, Some(find(pair[1])));
    }
    let generic = ast.decls[find(DeclKind::TypeParam)].parent;
    assert_eq!(generic, Some(find(DeclKind::Struct)));
    let f = ast.decls[find(DeclKind::Func)];
    assert_eq!(s.sources.text(f.span), "void f(int a) { }");
    assert_eq!(s.sources.text(f.name_span), "f");
    let body = f.body.expect("the function has a body");
    assert_eq!(s.spell_range(&tokens, body), "{ }");
}

#[test]
fn functions_have_code_for_single_targets() {
    check(&[
        (
            "__target_intrinsic(hlsl, \"max($0,\" \"1)\") float f(float x);",
            "(func f [(library __target_intrinsic hlsl \"max($0, 1)\")] ((param x float)) -> float)",
        ),
        (
            "__target_intrinsic(glsl, texelFetch) float f(float x);",
            "(func f [(library __target_intrinsic glsl texelFetch)] ((param x float)) -> float)",
        ),
        (
            "__target_intrinsic(hlsl, integral(T), \"a\") T f<T>(T x);",
            "(func f [(library __target_intrinsic hlsl integral T \"a\")] <(type T)> ((param x T)) -> T)",
        ),
        (
            "__target_intrinsic float f(float x) { return x; }",
            "(func f [(library __target_intrinsic)] ((param x float)) -> float {})",
        ),
        (
            "__specialized_for_target(metal) void f() {}",
            "(func f [(library __specialized_for_target metal)] () -> void {})",
        ),
        (
            "__glsl_version(460) __glsl_extension(GL_A) __spirv_version(1.4) __wgsl_extension(f16) void f();",
            "(func f [(library __glsl_version \"460\") (library __glsl_extension GL_A) (library __spirv_version \"1.4\") (library __wgsl_extension f16)] () -> void)",
        ),
    ]);
}
