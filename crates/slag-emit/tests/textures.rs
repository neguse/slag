//! Every form of the instructions on textures, for all shapes of textures, in all languages.

mod common;

use common::{LANGS, accepts, print};
use slag_ir::Lang;
use std::fmt::Write;

struct Row {
    texture: &'static str,
    op: &'static str,
    /// The operands after the texture:
    ///
    /// | | |
    /// |---|---|
    /// | `s`, `c` | A sampler, a sampler that compares |
    /// | `1` to `4` | A coordinate or a derivative with that many components |
    /// | `r` | A `float` |
    /// | `i1` to `i3`, `u1` to `u3` | A coordinate in integers, signed or not |
    /// | `l` | A constant number as a level or sample |
    /// | `o1` to `o3` | A constant offset |
    /// | `p2` | An offset that is not a constant |
    /// | `v` | What was read last |
    args: &'static str,
    /// The type of the result, or nothing.
    result: &'static str,
    /// The languages that cannot express it, by their first letters.
    missing: &'static str,
}

const fn row(
    texture: &'static str,
    op: &'static str,
    args: &'static str,
    result: &'static str,
    missing: &'static str,
) -> Row {
    Row {
        texture,
        op,
        args,
        result,
        missing,
    }
}

#[rustfmt::skip]
const ROWS: &[Row] = &[
    row("tex<1d, float4>", "tex_sample", "s 1", "float4", ""),
    row("tex<2d, float4>", "tex_sample", "s 2", "float4", ""),
    row("tex<2d, float>", "tex_sample", "s 2", "float", ""),
    row("tex<2d, float3>", "tex_sample", "s 2", "float3", ""),
    row("tex<2d, half4>", "tex_sample", "s 2", "half4", ""),
    row("tex<2d, float4, array>", "tex_sample", "s 3", "float4", ""),
    row("tex<3d, float4>", "tex_sample", "s 3", "float4", ""),
    row("tex<cube, float4>", "tex_sample", "s 3", "float4", ""),
    row("tex<cube, float4, array>", "tex_sample", "s 4", "float4", ""),
    row("tex<2d, float4>", "tex_sample.offset", "s 2 o2", "float4", ""),
    row("tex<2d, float4>", "tex_sample.offset", "s 2 p2", "float4", "mwg"),
    row("tex<2d, float4>", "tex_sample.offset.min", "s 2 o2 r", "float4", "w"),
    row("tex<2d, float4>", "tex_sample.min", "s 2 r", "float4", "w"),
    row("tex<2d, float4>", "tex_sample.bias", "s 2 r", "float4", ""),
    row("tex<2d, float4, array>", "tex_sample.bias.offset", "s 3 r o2", "float4", ""),
    row("tex<2d, float4>", "tex_sample.level", "s 2 r", "float4", ""),
    row("tex<2d, float4>", "tex_sample.zero", "s 2", "float4", ""),
    row("tex<2d, float4, array>", "tex_sample.level.offset", "s 3 r o2", "float4", ""),
    row("tex<cube, float4>", "tex_sample.level", "s 3 r", "float4", ""),
    row("tex<cube, float4, array>", "tex_sample.level", "s 4 r", "float4", ""),
    row("tex<2d, float4>", "tex_sample.grad", "s 2 2 2", "float4", ""),
    row("tex<cube, float4>", "tex_sample.grad", "s 3 3 3", "float4", ""),
    row("tex<3d, float4>", "tex_sample.grad.offset", "s 3 3 3 o3", "float4", ""),
    row("tex<2d, float4, array>", "tex_sample.grad", "s 3 2 2", "float4", ""),
    row("tex<2d, float>", "tex_sample.compare", "c 2 r", "float", ""),
    row("tex<2d, float>", "tex_sample.compare.offset", "c 2 r o2", "float", ""),
    row("tex<2d, float>", "tex_sample.zero.compare", "c 2 r", "float", ""),
    row("tex<2d, float>", "tex_sample.level.compare", "c 2 r r", "float", "w"),
    row("tex<2d, float, array>", "tex_sample.compare", "c 3 r", "float", ""),
    row("tex<2d, float, array>", "tex_sample.zero.compare", "c 3 r", "float", ""),
    row("tex<cube, float>", "tex_sample.compare", "c 3 r", "float", ""),
    row("tex<cube, float>", "tex_sample.zero.compare", "c 3 r", "float", ""),
    row("tex<cube, float, array>", "tex_sample.compare", "c 4 r", "float", ""),
    row("tex<2d, float, depth>", "tex_sample", "s 2", "float", ""),
    row("tex<2d, float, depth>", "tex_sample.level", "s 2 r", "float", ""),
    row("tex<2d, float, depth>", "tex_sample.zero", "s 2", "float", ""),
    row("tex<1d, float4, array>", "tex_sample", "s 2", "float4", "w"),
    row("tex<3d, float>", "tex_sample.zero.compare", "c 3 r", "float", "mwhg"),
    row("tex<2d, float4, combined>", "tex_sample", "2", "float4", "mwh"),
    row("tex<2d, float, depth, combined>", "tex_sample", "2", "float", "mwhg"),
    row("tex<2d, float, depth, combined>", "tex_sample.compare", "2 r", "float", "mwh"),

    row("tex<2d, float4>", "tex_gather", "s 2", "float4", ""),
    row("tex<2d, float4>", "tex_gather.green.offset", "s 2 o2", "float4", ""),
    row("tex<2d, float4, array>", "tex_gather.blue", "s 3", "float4", ""),
    row("tex<2d, float4>", "tex_gather.offsets", "s 2 o2 o2 o2 o2", "float4", ""),
    row("tex<cube, float4>", "tex_gather.alpha", "s 3", "float4", ""),
    row("tex<2d, float>", "tex_gather.compare", "c 2 r", "float4", ""),
    row("tex<2d, float, array>", "tex_gather.compare", "c 3 r", "float4", ""),
    row("tex<2d, uint4>", "tex_gather", "s 2", "uint4", ""),

    row("tex<2d, float4>", "tex_load", "i2 l", "float4", ""),
    row("tex<2d, float2>", "tex_load", "u2 l", "float2", ""),
    row("tex<2d, float4>", "tex_load.offset", "i2 l o2", "float4", ""),
    row("tex<2d, float4>", "tex_load.offset", "u2 l p2", "float4", ""),
    row("tex<2d, float4, array>", "tex_load", "i3 l", "float4", ""),
    row("tex<2d, float4, array>", "tex_load.offset", "i3 l o2", "float4", ""),
    row("tex<2d, float4, array>", "tex_load.offset", "i3 l p2", "float4", ""),
    row("tex<2d, float4, array>", "tex_load.offset", "u3 l p2", "float4", ""),
    row("tex<2d, float4, ms>", "tex_load.offset", "i2 l o2", "float4", ""),
    row("tex<2d, float4, rw>", "tex_load.offset", "i2 o2", "float4", ""),
    row("tex<1d, float4, array>", "tex_load", "i2 l", "float4", "w"),
    row("tex<3d, float, depth>", "tex_load", "i3 l", "float", "mw"),
    row("tex<3d, float4>", "tex_load", "i3 l", "float4", ""),
    row("tex<1d, float4>", "tex_load", "i1 l", "float4", ""),
    row("tex<2d, float4, ms>", "tex_load", "i2 l", "float4", ""),
    row("tex<2d, float4, array, ms>", "tex_load", "i3 l", "float4", "w"),
    row("tex<2d, int4>", "tex_load", "i2 l", "int4", ""),
    row("tex<2d, uint>", "tex_load", "i2 l", "uint", ""),
    row("tex<2d, float, depth>", "tex_load", "i2 l", "float", ""),
    row("tex<buffer, float4>", "tex_load", "i1", "float4", "w"),
    row("tex<buffer, uint>", "tex_load", "u1", "uint", "w"),

    row("tex<2d, float4, rw>", "tex_load", "i2", "float4", ""),
    row("tex<2d, float4, rw>", "tex_store", "u2 v", "", ""),
    row("tex<2d, float, rw>", "tex_load", "i2", "float", ""),
    row("tex<2d, float, rw>", "tex_store", "i2 v", "", ""),
    row("tex<2d, uint, rw>", "tex_load", "u2", "uint", ""),
    row("tex<2d, uint, rw>", "tex_store", "u2 v", "", ""),
    row("tex<2d, float4, array, wo, format rgba8>", "tex_store", "u3 v", "", ""),
    row("tex<3d, float2, wo>", "tex_store", "u3 v", "", ""),
    row("tex<1d, int, rw>", "tex_store", "u1 v", "", ""),
    row("tex<buffer, uint, rw>", "tex_store", "u1 v", "", "w"),

    row("tex<2d, float4>", "tex_size", "", "uint2", ""),
    row("tex<2d, float4>", "tex_size", "l", "uint2", ""),
    row("tex<2d, float4, array>", "tex_size", "l", "uint3", ""),
    row("tex<3d, float4>", "tex_size", "", "uint3", ""),
    row("tex<cube, float4>", "tex_size", "", "uint2", ""),
    row("tex<cube, float4, array>", "tex_size", "l", "uint3", ""),
    row("tex<1d, float4>", "tex_size", "", "uint", ""),
    row("tex<2d, float4, ms>", "tex_size", "", "uint2", ""),
    row("tex<2d, float4, wo>", "tex_size", "", "uint2", ""),
    row("tex<buffer, float4>", "tex_size", "", "uint", "w"),
    row("tex<2d, float4>", "tex_levels", "", "uint", ""),
    row("tex<cube, float4, array>", "tex_levels", "", "uint", ""),
    row("tex<2d, float4, ms>", "tex_samples", "", "uint", ""),
    row("tex<2d, float4>", "tex_lod", "s 2", "float", "w"),
    row("tex<2d, float4>", "tex_lod.1", "s 2", "float", "w"),

    row("tex<2d, uint, rw>", "tex_atomic.add", "u2 v", "uint", "w"),
    row("tex<2d, uint, rw>", "tex_atomic.sub", "u2 v", "uint", "w"),
    row("tex<2d, int, rw>", "tex_atomic.max", "i2 v", "int", "w"),
    row("tex<2d, uint, rw>", "tex_atomic.exchange", "u2 v", "uint", "w"),
    row("tex<2d, uint, rw>", "tex_atomic.compare_exchange", "u2 v v", "uint", "w"),
    row("tex<2d, uint, rw>", "tex_atomic.load", "u2 v", "uint", "w"),
];

#[derive(Default)]
struct Writer {
    globals: String,
    text: String,
    values: u32,
    textures: Vec<&'static str>,
    stores: u32,
}

impl Writer {
    fn value(&mut self, line: impl std::fmt::Display, ty: &str) -> String {
        let v = self.values;
        self.values += 1;
        writeln!(self.text, "  %{v} = {line} : {ty}").unwrap();
        format!("%{v}")
    }
    fn start() -> Writer {
        let mut w = Writer::default();
        w.value("system_value.SV_Position ", "float4");
        w.value("cast %0", "int4");
        w.value("cast %0", "uint4");
        w.value("load @linear", "sampler");
        w.value("load @shadow", "sampler_cmp");
        w.value("load @out", "structured<float4, rw, std430>");
        w
    }
    fn row(&mut self, r: &Row) {
        // Reading and writing one texture is what decides how it is declared, so equal types share one.
        let k = match self.textures.iter().position(|t| *t == r.texture) {
            Some(k) => k,
            None => {
                self.textures.push(r.texture);
                self.textures.len() - 1
            }
        };
        let elem = r.texture.split([',', '>']).nth(1).unwrap().trim();
        let class = if r.texture.contains("rw") || r.texture.contains("wo") {
            "u"
        } else {
            "t"
        };
        if k + 1 == self.textures.len() && !self.globals.contains(&format!("@t{k}:")) {
            writeln!(
                self.globals,
                "param @t{k}: {} in handle bind(descriptor 0 {}) bind({class} 0 {}) bind(texture 0 {k})",
                r.texture,
                k + 3,
                k + 1
            )
            .unwrap();
        }
        let mut args = vec![self.value(format!("load @t{k}"), r.texture)];
        for a in r.args.split_whitespace() {
            let shape = |n: &str| {
                if n == "1" {
                    String::new()
                } else {
                    n.to_string()
                }
            };
            let letters = |n: &str| "xyzw"[..n.parse().unwrap()].to_string();
            args.push(match a {
                "s" => "%3".into(),
                "c" => "%4".into(),
                "r" => self.value("swizzle.w %0", "float"),
                "l" => "int(0)".into(),
                "v" => {
                    let (scalar, n) = match elem.find(|c: char| c.is_ascii_digit()) {
                        Some(at) => elem.split_at(at),
                        None => (elem, "1"),
                    };
                    let from = match scalar {
                        "int" => "%1",
                        "uint" => "%2",
                        _ => "%0",
                    };
                    self.value(format!("swizzle.{} {from}", letters(n)), elem)
                }
                _ => {
                    let (kind, n) = a.split_at(a.len() - 1);
                    match kind {
                        "" => self.value(
                            format!("swizzle.{} %0", letters(n)),
                            &format!("float{}", shape(n)),
                        ),
                        "i" => self.value(
                            format!("swizzle.{} %1", letters(n)),
                            &format!("int{}", shape(n)),
                        ),
                        "u" => self.value(
                            format!("swizzle.{} %2", letters(n)),
                            &format!("uint{}", shape(n)),
                        ),
                        "p" => self.value(
                            format!("swizzle.{} %1", letters(n)),
                            &format!("int{}", shape(n)),
                        ),
                        _ => {
                            let ones = vec!["int(1)"; n.parse().unwrap()].join(", ");
                            format!("const<int{n}>{{ {ones} }}")
                        }
                    }
                }
            });
        }
        let args = args.join(", ");
        if r.result.is_empty() {
            writeln!(self.text, "  {} {args}", r.op).unwrap();
            return;
        }
        let v = self.value(format!("{} {args}", r.op), r.result);
        let n = r
            .result
            .trim_start_matches(|c: char| c.is_ascii_alphabetic());
        let mut v = if r.result.starts_with("float") {
            v
        } else {
            self.value(format!("cast {v}"), &format!("float{n}"))
        };
        v = match n {
            "" => self.value(format!("splat {v}"), "float4"),
            "2" => self.value(format!("swizzle.xyxy {v}"), "float4"),
            "3" => self.value(format!("swizzle.xyzx {v}"), "float4"),
            _ => v,
        };
        let k = self.stores;
        self.stores += 1;
        let p = self.value(format!("buf_ptr %5, uint({k})"), "ptr<storage, float4>");
        writeln!(self.text, "  store {p}, {v}").unwrap();
    }
    fn module(&self) -> String {
        format!(
            "param @linear: sampler in handle bind(descriptor 0 0) bind(s 0 0) bind(sampler 0 0)
param @shadow: sampler_cmp in handle bind(descriptor 0 1) bind(s 0 1) bind(sampler 0 1)
param @out: structured<float4, rw, std430> in handle bind(descriptor 0 2) bind(u 0 0) bind(buffer 0 0)
{}fn f() -> void {{
{}  return
}}
entry fragment \"fs\" f
",
            self.globals, self.text
        )
    }
}

#[test]
fn every_texture_instruction_is_written_or_reported() {
    let mut wrong = String::new();
    for lang in LANGS {
        let mut all = Writer::start();
        for r in ROWS {
            let missing = r.missing.contains(&lang.name()[..1]);
            let mut one = Writer::start();
            one.row(r);
            match print(&one.module(), lang) {
                // The only free compiler of HLSL that runs everywhere knows neither of these.
                Ok(_)
                    if !missing
                        && lang == Lang::Hlsl
                        && (r.op.ends_with("min") || r.op.ends_with("level.compare")) => {}
                Ok(_) if !missing => all.row(r),
                Err(e) if missing && ["S0001", "E5", "E41400"].iter().any(|n| e.starts_with(n)) => {
                }
                other => {
                    let what = other.map_or_else(|e| e, |_| "expected a message\n".into());
                    let lang = lang.name();
                    write!(wrong, "{} {} in {lang}: {what}", r.texture, r.op).unwrap();
                }
            }
        }
        let source = all.module();
        match print(&source, lang) {
            Ok(text) => {
                if let Err(e) = accepts(lang, "textures", &source, &text) {
                    wrong.push_str(&e);
                }
            }
            Err(e) => wrong.push_str(&e),
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}
