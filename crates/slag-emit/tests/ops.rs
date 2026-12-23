//! Every instruction that computes a value from values, for all types that it takes, in all languages.

mod common;

use common::{LANGS, accepts, print};
use slag_ir::{Lang, Platform, Scalar};
use std::fmt::Write;

/// The kinds of numbers an instruction takes.
const FLOATS: &[&str] = &["float", "half"];
const DOUBLES: &[&str] = &["double"];
const SIGNED: &[&str] = &["int", "int16_t", "int64_t"];
const UNSIGNED: &[&str] = &["uint", "uint16_t", "uint64_t"];

struct Row {
    /// The name of the instruction, with its data word.
    op: &'static str,
    /// The operands: `T` the type of the row, `S` its scalar, `B` a `bool` in its shape, `u` a `uint`, `b` a `bool`.
    args: &'static str,
    /// The results in the same form, with `U` and `I` for `uint` and `int` in the shape, and `F` for `float`.
    results: &'static str,
    kinds: &'static [&'static [&'static str]],
    shapes: &'static [&'static str],
}

const ANY: &[&str] = &["", "2", "3", "4"];
const WITH_MATRICES: &[&str] = &["", "2", "3", "4", "2x2", "3x4", "4x3"];
const SQUARE: &[&str] = &["2x2", "3x3", "4x4"];

const FLOAT: &[&[&str]] = &[FLOATS, DOUBLES];
const INT: &[&[&str]] = &[SIGNED, UNSIGNED];
const NUMBER: &[&[&str]] = &[FLOATS, DOUBLES, SIGNED, UNSIGNED];

const fn row(
    op: &'static str,
    args: &'static str,
    results: &'static str,
    kinds: &'static [&'static [&'static str]],
    shapes: &'static [&'static str],
) -> Row {
    Row {
        op,
        args,
        results,
        kinds,
        shapes,
    }
}

#[rustfmt::skip]
const ROWS: &[Row] = &[
    row("neg", "T", "T", &[FLOATS, DOUBLES, SIGNED], WITH_MATRICES),
    row("neg", "T", "T", &[UNSIGNED], ANY),
    row("add", "TT", "T", NUMBER, WITH_MATRICES),
    row("sub", "TT", "T", NUMBER, WITH_MATRICES),
    row("mul", "TT", "T", NUMBER, WITH_MATRICES),
    row("div", "TT", "T", NUMBER, WITH_MATRICES),
    row("rem", "TT", "T", NUMBER, ANY),
    row("mul!1", "TT", "T", FLOAT, WITH_MATRICES),
    row("bitnot", "T", "T", INT, ANY),
    row("bitand", "TT", "T", INT, ANY),
    row("bitor", "TT", "T", INT, ANY),
    row("bitxor", "TT", "T", INT, ANY),
    row("shl", "TT", "T", INT, ANY),
    row("shr", "TT", "T", INT, ANY),
    row("not", "B", "B", &[&["float"]], ANY),
    row("and", "BB", "B", &[&["float"]], ANY),
    row("or", "BB", "B", &[&["float"]], ANY),
    row("eq", "TT", "B", NUMBER, ANY),
    row("ne", "TT", "B", NUMBER, ANY),
    row("lt", "TT", "B", NUMBER, ANY),
    row("le", "TT", "B", NUMBER, ANY),
    row("gt", "TT", "B", NUMBER, ANY),
    row("ge", "TT", "B", NUMBER, ANY),
    row("eq", "BB", "B", &[&["float"]], ANY),
    row("ne", "BB", "B", &[&["float"]], ANY),
    row("select", "BTT", "T", NUMBER, ANY),
    row("select", "bTT", "T", NUMBER, WITH_MATRICES),
    row("any", "B", "b", &[&["float"]], ANY),
    row("all", "B", "b", &[&["float"]], ANY),
    row("cast", "T", "F", NUMBER, WITH_MATRICES),
    row("cast", "T", "I", NUMBER, ANY),
    row("cast", "T", "U", NUMBER, ANY),
    row("cast", "T", "B", NUMBER, ANY),
    row("cast", "B", "T", NUMBER, ANY),
    row("abs", "T", "T", &[FLOATS, DOUBLES, SIGNED], WITH_MATRICES),
    row("sign", "T", "T", &[FLOATS, DOUBLES, SIGNED], ANY),
    row("floor", "T", "T", FLOAT, WITH_MATRICES),
    row("ceil", "T", "T", FLOAT, ANY),
    row("round", "T", "T", FLOAT, ANY),
    row("trunc", "T", "T", FLOAT, ANY),
    row("frac", "T", "T", FLOAT, ANY),
    row("sqrt", "T", "T", FLOAT, ANY),
    row("rsqrt", "T", "T", FLOAT, ANY),
    row("rcp", "T", "T", FLOAT, ANY),
    row("exp", "T", "T", &[FLOATS], ANY),
    row("exp2", "T", "T", &[FLOATS], ANY),
    row("exp10", "T", "T", &[FLOATS], ANY),
    row("log", "T", "T", &[FLOATS], ANY),
    row("log2", "T", "T", &[FLOATS], ANY),
    row("log10", "T", "T", &[FLOATS], ANY),
    row("sin", "T", "T", &[FLOATS], ANY),
    row("cos", "T", "T", &[FLOATS], ANY),
    row("tan", "T", "T", &[FLOATS], ANY),
    row("asin", "T", "T", &[FLOATS], ANY),
    row("acos", "T", "T", &[FLOATS], ANY),
    row("atan", "T", "T", &[FLOATS], ANY),
    row("sinh", "T", "T", &[FLOATS], ANY),
    row("cosh", "T", "T", &[FLOATS], ANY),
    row("tanh", "T", "T", &[FLOATS], ANY),
    row("asinh", "T", "T", &[FLOATS], ANY),
    row("acosh", "T", "T", &[FLOATS], ANY),
    row("atanh", "T", "T", &[FLOATS], ANY),
    row("degrees", "T", "T", &[FLOATS], ANY),
    row("radians", "T", "T", &[FLOATS], ANY),
    row("saturate", "T", "T", FLOAT, WITH_MATRICES),
    row("isnan", "T", "B", FLOAT, ANY),
    row("isinf", "T", "B", FLOAT, ANY),
    row("isfinite", "T", "B", FLOAT, ANY),
    row("pow", "TT", "T", &[FLOATS], ANY),
    row("atan2", "TT", "T", &[FLOATS], ANY),
    row("min", "TT", "T", NUMBER, ANY),
    row("max", "TT", "T", NUMBER, WITH_MATRICES),
    row("step", "TT", "T", FLOAT, ANY),
    row("ldexp", "TT", "T", &[FLOATS], ANY),
    row("ldexp", "TI", "T", &[FLOATS], ANY),
    row("clamp", "TTT", "T", NUMBER, WITH_MATRICES),
    row("mad", "TTT", "T", NUMBER, ANY),
    row("fma", "TTT", "T", FLOAT, ANY),
    row("lerp", "TTT", "T", FLOAT, WITH_MATRICES),
    row("smoothstep", "TTT", "T", FLOAT, ANY),
    row("modf", "T", "TT", FLOAT, ANY),
    row("frexp", "T", "TI", FLOAT, ANY),
    row("dot", "TT", "S", NUMBER, ANY),
    row("cross", "TT", "T", FLOAT, &["3"]),
    row("length", "T", "S", FLOAT, ANY),
    row("distance", "TT", "S", FLOAT, ANY),
    row("normalize", "T", "T", FLOAT, ANY),
    row("reflect", "TT", "T", FLOAT, ANY),
    row("refract", "TTS", "T", FLOAT, ANY),
    row("faceforward", "TTT", "T", FLOAT, ANY),
    row("matmul", "TT", "T", FLOAT, SQUARE),
    row("transpose", "T", "T", FLOAT, SQUARE),
    row("determinant", "T", "S", FLOAT, SQUARE),
    row("inverse", "T", "T", FLOAT, SQUARE),
    row("countbits", "T", "U", INT, ANY),
    row("reversebits", "T", "T", INT, ANY),
    row("firstbithigh", "T", "U", INT, ANY),
    row("firstbitlow", "T", "I", INT, ANY),
    row("bitfield_extract", "Tuu", "T", INT, ANY),
    row("bitfield_insert", "TTuu", "T", INT, ANY),
    row("f32tof16", "T", "U", &[&["float"]], ANY),
    row("f16tof32", "T", "F", &[&["uint"]], ANY),
    row("bitcast", "T", "U", &[&["float", "int"]], ANY),
    row("bitcast", "T", "F", &[&["uint", "int"]], ANY),
    row("bitcast", "T", "I", &[&["float", "uint"]], ANY),
    row("mul_wide", "TT", "TT", &[&["int", "uint"]], ANY),
    row("pack.unorm4x8", "T", "u", &[&["float"]], &["4"]),
    row("pack.snorm4x8", "T", "u", &[&["float"]], &["4"]),
    row("pack.unorm2x16", "T", "u", &[&["float"]], &["2"]),
    row("pack.snorm2x16", "T", "u", &[&["float"]], &["2"]),
    row("pack.half2x16", "T", "u", &[&["float"]], &["2"]),
    row("pack.uint4x8", "T", "u", &[&["uint"]], &["4"]),
    row("pack.int4x8", "T", "u", &[&["int"]], &["4"]),
    row("pack.clamp_u8", "T", "u", &[&["int"]], &["4"]),
    row("pack.clamp_s8", "T", "u", &[&["int"]], &["4"]),
    row("unpack.unorm4x8", "u", "T", &[&["float"]], &["4"]),
    row("unpack.snorm4x8", "u", "T", &[&["float"]], &["4"]),
    row("unpack.unorm2x16", "u", "T", &[&["float"]], &["2"]),
    row("unpack.snorm2x16", "u", "T", &[&["float"]], &["2"]),
    row("unpack.half2x16", "u", "T", &[&["float"]], &["2"]),
    row("unpack.uint4x8", "u", "T", &[&["uint"]], &["4"]),
    row("unpack.int4x8", "u", "T", &[&["int"]], &["4"]),
];

/// What a language cannot express. These get a message instead of a text.
fn is_missing(lang: Lang, op: &str, kind: &str, shape: &str) -> bool {
    let platform = Platform::new(lang);
    let scalar = Scalar::ALL.into_iter().find(|s| s.name() == kind).unwrap();
    let bits = scalar.bits();
    let matrix = shape
        .split_once('x')
        .is_some_and(|(r, c)| !platform.has_matrix(scalar, r.parse().unwrap(), c.parse().unwrap()));
    if matrix || !platform.has_scalar(scalar) {
        return true;
    }
    match (lang, op) {
        (Lang::Metal | Lang::Wgsl | Lang::Hlsl, "inverse") => true,
        (Lang::Hlsl, "bitfield_insert") => bits != 32,
        (Lang::Hlsl, "rem" | "round" | "floor" | "ceil" | "trunc" | "frac" | "sqrt" | "rsqrt") => {
            bits == 64 && scalar.is_float()
        }
        (
            Lang::Hlsl,
            "isnan" | "isinf" | "isfinite" | "step" | "lerp" | "smoothstep" | "modf" | "frexp"
            | "cross" | "length" | "distance" | "normalize" | "reflect" | "refract" | "faceforward"
            | "determinant",
        ) => bits == 64,
        (
            Lang::Glsl,
            "countbits" | "reversebits" | "firstbithigh" | "firstbitlow" | "bitfield_extract"
            | "bitfield_insert",
        ) => bits != 32,
        _ => false,
    }
}

/// What is right in HLSL but unknown to glslang, the only free compiler of HLSL that runs everywhere.
fn is_unknown_to_glslang(op: &str, kind: &str, shape: &str) -> bool {
    kind == "double" && op == "saturate"
        || kind != "float" && shape.contains('x')
        || op == "mul" && shape.contains('x')
        || shape == EVERYWHERE
}

/// A matrix that is tried with everything that works element by element, which only D3D gets. glslang knows few of these functions.
const EVERYWHERE: &str = "2x3";

/// The shapes to try.
fn shapes(lang: Lang, r: &Row) -> Vec<&'static str> {
    // Slang has these only for vectors.
    let vectors = [
        "dot",
        "length",
        "distance",
        "normalize",
        "reflect",
        "refract",
        "faceforward",
        "mul_wide",
        "bitcast",
        "countbits",
        "reversebits",
        "firstbithigh",
        "firstbitlow",
        "bitfield_extract",
        "bitfield_insert",
        "f32tof16",
        "f16tof32",
    ];
    let mut shapes = r.shapes.to_vec();
    if lang == Lang::Hlsl && shapes == ANY && !vectors.contains(&r.op) {
        shapes.push(EVERYWHERE);
    }
    shapes
}

/// Writes instructions one after another and gives each result a place in a buffer.
#[derive(Default)]
struct Writer {
    text: String,
    values: u32,
    stores: u32,
}

impl Writer {
    fn value(&mut self, line: impl std::fmt::Display, ty: &str) -> String {
        let v = self.values;
        self.values += 1;
        writeln!(self.text, "  %{v} = {line} : {ty}").unwrap();
        format!("%{v}")
    }
    /// A value of the type from a number of the input.
    fn make(&mut self, scalar: &str, shape: &str, k: usize) -> String {
        let p = self.value(format!("buf_ptr %0, uint({k})"), "ptr<storage, float4>");
        let x = self.value(format!("load {p}"), "float4");
        let vector = |w: &mut Self, letters: &str, n: &str| {
            let part = if letters == "xyzw" {
                x.clone()
            } else {
                w.value(format!("swizzle.{letters} {x}"), &format!("float{n}"))
            };
            if scalar == "float" {
                part
            } else {
                w.value(format!("cast {part}"), &format!("{scalar}{n}"))
            }
        };
        let Some((rows, cols)) = shape.split_once('x') else {
            let n = shape.parse().unwrap_or(1);
            return vector(self, &"xyzw"[..n], shape);
        };
        let n: usize = cols.parse().unwrap();
        let rows: Vec<String> = (0..rows.parse().unwrap())
            .map(|r: usize| vector(self, &"xyzwxyz"[r..r + n], cols))
            .collect();
        self.value(
            format!("make {}", rows.join(", ")),
            &format!("{scalar}{shape}"),
        )
    }
    fn store(&mut self, v: &str, scalar: &str, shape: &str) {
        let mut v = v.to_string();
        let mut n = shape;
        if let Some((_, cols)) = shape.split_once('x') {
            v = self.value(format!("elem {v}, uint(1)"), &format!("{scalar}{cols}"));
            n = cols;
        }
        if scalar != "float" {
            v = self.value(format!("cast {v}"), &format!("float{n}"));
        }
        let wide = match n {
            "" => self.value(format!("splat {v}"), "float4"),
            "2" => self.value(format!("swizzle.xyxy {v}"), "float4"),
            "3" => self.value(format!("swizzle.xyzx {v}"), "float4"),
            _ => v,
        };
        let k = self.stores;
        self.stores += 1;
        let p = self.value(format!("buf_ptr %1, uint({k})"), "ptr<storage, float4>");
        writeln!(self.text, "  store {p}, {wide}").unwrap();
    }
    fn row(&mut self, r: &Row, kind: &str, shape: &str) {
        let ty = |c: char| match c {
            'T' => (kind.to_string(), shape.to_string()),
            'S' => (kind.to_string(), String::new()),
            'B' => ("bool".into(), shape.into()),
            'b' => ("bool".into(), String::new()),
            'u' => ("uint".into(), String::new()),
            'U' => ("uint".into(), shape.into()),
            'I' => ("int".into(), shape.into()),
            _ => ("float".into(), shape.into()),
        };
        writeln!(self.text, "  // {} {kind}{shape}", r.op).unwrap();
        // Every operand is a different part of the input, so that their order matters.
        let mut args = Vec::new();
        for (k, c) in r.args.chars().enumerate() {
            let (scalar, shape) = ty(c);
            args.push(if scalar == "bool" {
                let a = self.make("float", &shape, k);
                let b = self.make("float", &shape, k + 1);
                self.value(format!("lt {a}, {b}"), &format!("bool{shape}"))
            } else {
                self.make(&scalar, &shape, k)
            });
        }
        let results: Vec<(String, String)> = r.results.chars().map(ty).collect();
        let types: Vec<String> = results.iter().map(|(s, n)| format!("{s}{n}")).collect();
        let names: Vec<String> = results
            .iter()
            .map(|_| {
                self.values += 1;
                format!("%{}", self.values - 1)
            })
            .collect();
        writeln!(
            self.text,
            "  {} = {} {} : {}",
            names.join(", "),
            r.op,
            args.join(", "),
            types.join(", ")
        )
        .unwrap();
        for (v, (scalar, shape)) in names.iter().zip(&results) {
            self.store(v, scalar, shape);
        }
    }
    fn module(&self) -> String {
        format!(
            "param @in: structured<float4, ro, std430> in handle bind(descriptor 0 0) bind(t 0 0) bind(buffer 0 0)
param @out: structured<float4, rw, std430> in handle bind(descriptor 0 1) bind(u 0 0) bind(buffer 0 1)
fn f() -> void {{
{}  return
}}
entry compute \"cs\" f threads 1 1 1
",
            self.text
        )
    }
    fn start() -> Writer {
        let mut w = Writer::default();
        w.value("load @in", "structured<float4, ro, std430>");
        w.value("load @out", "structured<float4, rw, std430>");
        w
    }
}

#[test]
fn every_operation_is_written_or_reported() {
    let mut wrong = String::new();
    for lang in LANGS {
        let kinds = [FLOATS, DOUBLES, SIGNED, UNSIGNED].concat();
        for kind in kinds {
            let mut all = Writer::start();
            for r in ROWS {
                if !r.kinds.iter().any(|k| k.contains(&kind)) {
                    continue;
                }
                for shape in shapes(lang, r) {
                    let mut one = Writer::start();
                    one.row(r, kind, shape);
                    let source = one.module();
                    let op = r.op.split(['!', ' ']).next().unwrap();
                    let missing = is_missing(lang, op, kind, shape);
                    match print(&source, lang) {
                        Ok(_) if !missing => {
                            if lang != Lang::Hlsl || !is_unknown_to_glslang(op, kind, shape) {
                                all.row(r, kind, shape);
                            }
                        }
                        Err(e) if missing && (e.starts_with("S0001") || e.starts_with("E5")) => {}
                        other => {
                            let what = other.map_or_else(|e| e, |_| "expected a message\n".into());
                            let lang = lang.name();
                            write!(wrong, "{} for {kind}{shape} in {lang}: {what}", r.op).unwrap();
                        }
                    }
                }
            }
            if all.stores > 0 {
                let source = all.module();
                let text = print(&source, lang).unwrap();
                if let Err(e) = accepts(lang, &format!("ops-{kind}"), &source, &text) {
                    wrong.push_str(&e);
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}
