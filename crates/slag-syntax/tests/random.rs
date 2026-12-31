//! Shaders with random mistakes: nothing may panic or hang, and no mistake may pass in silence.

use crate::common::*;
use slag_syntax::{DeclKind, Expr, Options, Stmt, dump, dump_stmt, parse_body};

const SHADERS: &[(&str, Options)] = &[
    (
        r#"#language slang 2018
module shapes;
import scene.lights;
#define SQUARE(x) ((x) * (x))
#define NAME(a, b) a##b
#if defined(SQUARE) && SQUARE(2) == 4
/* The camera. */
cbuffer Camera : register(b0) { float4x4 view; float3 eye : packoffset(c4.x); };
#else
#error "no squares"
#endif
[[vk::binding(0, 1)]] StructuredBuffer<Array<float4, 4>> points;
interface IShape { associatedtype Point; float area<let N : int>(Point p, float x[N]); }
struct Circle<T : __BuiltinFloatingPointType> : IShape where T : IFloat
{
    typealias Point = vector<T, 3>;
    T radius = T(1.5e-3f), NAME(in, ner);
    property T size { get { return radius * 2; } set(value) { radius = value / 2; } }
    __subscript(int i) -> T { get { return i > 0 ? radius : inner; } }
    __init(T r) { this.radius = r; }
    static T operator+(Circle<T> a, Circle<T> b) { return a.radius + b.radius; }
    [mutating] func grow(by : T) -> void { radius += by; }
}
extension<T> Circle<T> : IPrintable { }
"#,
        SLANG,
    ),
    (
        r#"enum class Mode : uint { Off, On = 1 << 3, Both = Off | On, }
namespace a.b { using namespace c; typedef float3 Color; }
struct Hit { float4 position : SV_Position; nointerpolation uint id : ID0; };
groupshared uint counts[64][2];
RWStructuredBuffer<uint> result : register(u0, space1);
[shader("compute")] [numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID, uniform Texture2D<float4> image, inout int n = 0)
{
    float4 c = image.Load(int3(id.xy, 0)), d = (float4)0;
    var f = (int x, int y) => x < y;
    for (int i = 0; i < 4 && i * 2 > n; ++i) { if (c.x > d.x) continue; else if (!n) break; c += d[i]; }
    outer: while (true) { do { n--; } while (n >= 0); break outer; }
    switch (n) { case 0: case 1: { return; } default: discard; }
    let p = Array<Optional<int>, 4>(max(a, b), g<int, 3>(c)); let q = a < b && c > d;
    result[id.x] = sizeof(Hit) + (n is int ? 1u : 0x1Fu) + countof(expand each p);
    defer { InterlockedAdd(counts[0][1], 1); }
    if (let hit = trace(c)) { __target_switch { case spirv: spirv_asm { OpNop; }; default: break; } }
}
"#,
        HLSL,
    ),
    (
        r#"#version 450
precision highp float;
layout(binding = 0, set = 1) uniform Block { mat4 view; vec4 tint[2]; } block;
layout(local_size_x = 8) in;
layout(location = 0) out vec4 color;
buffer Data { uint values[]; };
void main() { color = block.tint[0] * vec4(1.0, .5, 2., 1e3); values[0] = 07u; }
"#,
        GLSL,
    ),
];

/// What is put into the source, besides its own parts.
const PARTS: &[&str] = &[
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    "<",
    ">",
    ",",
    ";",
    ":",
    "=",
    "\n",
    "\\\n",
    "\"",
    "'",
    "/*",
    "#",
    "\0",
    "é",
    "\u{fffd}",
    "struct ",
    "enum ",
    "func ",
    "let ",
    "if (",
    "else ",
    "case ",
    "return ",
    "=> ",
    "0x",
    "1.0e",
    "#if 1\n",
    "#endif\n",
    "#define A(x) x\n",
    "SQUARE(",
];

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % n
    }
    fn pick<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.below(all.len())]
    }
}

/// Cuts a source into words, spaces and signs, all of which together are the source again.
fn cut(source: &str) -> Vec<&str> {
    let class = |c: char| match c {
        c if c.is_alphanumeric() || c == '_' => 1,
        c if c.is_whitespace() => 2,
        _ => 0,
    };
    let mut out = Vec::new();
    let mut rest = source;
    while let Some(first) = rest.chars().next() {
        let same = |&(_, c): &(usize, char)| class(c) != class(first) || class(c) == 0;
        let end = rest.char_indices().skip(1).find(same);
        let (part, after) = rest.split_at(end.map_or(rest.len(), |(i, _)| i));
        out.push(part);
        rest = after;
    }
    out
}

/// Deletes, doubles, swaps, replaces and adds some parts, or cuts the end off.
fn damage(source: &str, random: &mut Random) -> String {
    let mut parts = cut(source);
    for _ in 0..=random.below(4) {
        let (i, j) = (random.below(parts.len()), random.below(parts.len()));
        match random.below(12) {
            0..3 => parts[i] = "",
            3..5 => parts.insert(i, parts[j]),
            5..7 => parts.swap(i, j),
            7..9 => parts[i] = random.pick(PARTS),
            9..11 => parts.insert(i, random.pick(PARTS)),
            _ => parts.truncate(i + 1),
        }
    }
    parts.concat()
}

/// Reads everything there is in a source, and says what came out.
fn read(source: &str, options: Options) -> String {
    let mut s = Session::new();
    let tokens = s.tokens(source);
    let module = s.module(&tokens, options);
    let mut out = dump(&module, &s.names).to_string();
    let mut errors = module.decls.iter().any(|(_, d)| d.kind == DeclKind::Error);
    errors |= module.exprs.iter().any(|(_, e)| *e == Expr::Error);
    for (_, decl) in module.decls.iter() {
        use DeclKind as K;
        let is_function = matches!(
            decl.kind,
            K::Func | K::Ctor | K::Deinit | K::Get | K::Set | K::Ref | K::FuncExtension
        );
        let Some(range) = decl.body.filter(|_| is_function) else {
            continue;
        };
        let mut known = Known::new(&mut s.names);
        let (ast, body) = parse_body(&tokens, range, options, &mut known, &mut s.cx()).unwrap();
        errors |= ast.exprs.iter().any(|(_, e)| *e == Expr::Error);
        errors |= ast.stmts.iter().any(|(_, s)| *s == Stmt::Error);
        out += &dump_stmt(&ast, body, &s.names);
    }
    assert!(!errors || s.diags.has_errors(), "a silent mistake");
    out + &s.problems()
}

#[test]
fn the_shaders_have_no_mistakes() {
    for (source, options) in SHADERS {
        let found = read(source, *options);
        let problems: Vec<_> = found.lines().filter(|l| l.starts_with('E')).collect();
        assert!(problems.is_empty(), "{problems:#?}");
    }
}

#[test]
fn random_mistakes_are_harmless() {
    let number = |name, usual| std::env::var(name).map_or(usual, |n| n.parse().expect(name));
    let first: u64 = number("SLAG_FIRST_PROGRAM", 0);
    for seed in first..first + number("SLAG_RANDOM_PROGRAMS", 3000) {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let (source, options) = SHADERS[random.below(SHADERS.len())];
        let source = damage(source, &mut random);
        let result = std::panic::catch_unwind(|| read(&source, options));
        assert!(
            result.is_ok(),
            "seed {seed}: this source is the problem:\n{source}"
        );
    }
}

#[test]
fn the_same_source_gives_the_same_tree_and_problems() {
    let mut random = Random(7);
    for (source, options) in SHADERS {
        let source = damage(source, &mut random);
        assert_eq!(read(&source, *options), read(&source, *options));
    }
}
