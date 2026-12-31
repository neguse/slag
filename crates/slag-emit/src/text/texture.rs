//! Instructions on textures.
//!
//! The languages agree on what a texture is and on little else: the array index is part of the coordinate or not,
//! the level is a function name or an argument, and a comparison is a type of texture, of sampler or of function.

use super::Emitter;
use super::expr::{Expr, Prec};
use super::globals::Traits;
use super::literal;
use super::ops::{swizzle_text, with_scalar};
use super::types::{scalar_name, vector_name};
use crate::formats::unusual_format;
use slag_base::{Diag, List, Text, text};
use slag_ir::*;

/// The operands of a texture instruction by their meaning.
struct Parts<'a> {
    texture: &'a Expr,
    sampler: Option<&'a Expr>,
    coord: &'a Expr,
    reference: Option<&'a Expr>,
    /// The bias or the level.
    level: Option<&'a Expr>,
    gradient: Option<[&'a Expr; 2]>,
    offsets: &'a [Expr],
    /// Whether the compiler can compute the offsets.
    fixed_offsets: bool,
    min_level: Option<&'a Expr>,
}

const COMPONENTS: [&str; 4] = ["x", "y", "z", "w"];
const ONLY_COMPARES: &str =
    "way to read a texture without a comparison when its own sampler compares";
const TWO_SAMPLERS: &str =
    "declare a 'Texture2D' with a 'SamplerState' and a 'SamplerComparisonState'";
/// What does the same as an offset.
const FARTHER: &str = "add the offset to the coordinate, divided by the size of the texture";

impl Emitter<'_> {
    /// The type of a texture. Whether it is compared, read or written decides between some types.
    pub fn texture_type(&mut self, t: &Texture, traits: Traits) -> Text {
        let elem = self.m.ty(t.elem);
        let s = elem.scalar().unwrap_or(Scalar::F32);
        let depth = t.depth || traits.compare;
        let array = if t.array { "_array" } else { "" };
        if !self.has_texture(t, depth) {
            let storage = if t.is_storage() { "storage " } else { "" };
            let depth = if depth { "depth " } else { "" };
            let ms = if t.multisample { "multisampled " } else { "" };
            let array = if t.array { "arrays of " } else { "" };
            let (shape, lang) = (t.shape.name(), self.lang.title());
            self.lacks(
                41400,
                text!("{lang} has no {array}{storage}{depth}{ms}textures of the shape {shape}"),
                text!("use another kind of texture when compiling for {lang}"),
            );
        }
        if t.combined && self.lang != Lang::Glsl {
            self.unsupported(format_args!(
                "a texture with its own sampler in {}",
                self.lang.title()
            ));
        }
        match self.lang {
            Lang::Metal => {
                let shape = match t.shape {
                    TexShape::D1 => "1d",
                    TexShape::D2 => "2d",
                    TexShape::D3 => "3d",
                    TexShape::Cube => "cube",
                    TexShape::Buffer => "_buffer",
                    TexShape::Subpass => unreachable!("a pass has made it an input"),
                };
                let ms = if t.multisample { "_ms" } else { "" };
                let access = match (t.is_storage(), traits.reads, traits.writes) {
                    (true, true, true) => "read_write",
                    (true, false, true) => "write",
                    (true, ..) => "read",
                    _ if t.multisample || t.shape == TexShape::Buffer => "read",
                    _ => "sample",
                };
                let kind = if depth { "depth" } else { "texture" };
                if s.bits() == 1 {
                    let help = "use a texture of 'uint', and compare its texels with zero";
                    self.absent(format_args!("textures of '{}'", s.name()), help);
                }
                text!(
                    "{kind}{shape}{ms}{array}<{}, access::{access}>",
                    scalar_name(self.lang, s)
                )
            }
            Lang::Wgsl => {
                let wide = if s == Scalar::F16 { Scalar::F32 } else { s };
                if s.bits() != 32 && s != Scalar::F16 {
                    let help = "use a texture of 'float', 'int' or 'uint'";
                    self.absent(format_args!("textures of '{}'", s.name()), help);
                }
                let shape = match t.shape {
                    TexShape::D1 => "1d",
                    TexShape::D2 => "2d",
                    TexShape::D3 => "3d",
                    TexShape::Cube => "cube",
                    TexShape::Buffer => {
                        self.lacks(
                            55200,
                            "WGSL has no buffers of texels".into(),
                            "use a 'StructuredBuffer', or read from a texture".into(),
                        );
                        "1d"
                    }
                    TexShape::Subpass => {
                        let help = "declare a 'Texture2D', and read it with 'Load' at the place of the pixel";
                        self.absent("subpass inputs", help);
                        "2d"
                    }
                };
                if t.is_storage() {
                    if t.multisample {
                        self.lacks(
                            41400,
                            "WGSL has no multisampled textures that a shader writes".into(),
                            "write to a texture array with one layer for each sample".into(),
                        );
                    }
                    let format = self.format_wgsl(t, elem);
                    if traits.reads && traits.writes && !takes_both(&format) {
                        let what = text!(
                            "texture format '{format}' does not support 'read_write' access for storage textures in WGSL"
                        );
                        let d = match &*format {
                            "rgba16float" => Diag::error(56106, self.span, what),
                            // Slang takes the others, and WebGPU rejects them only when the host makes a pipeline.
                            _ => Diag::warning(56106, self.span, what),
                        };
                        self.diags.push(d.help(
                            "read from one texture and write to another, or use the format 'r32f'",
                        ));
                    }
                    let access = match (traits.reads, traits.writes) {
                        (true, true) => "read_write",
                        (true, false) => "read",
                        _ => "write",
                    };
                    return text!("texture_storage_{shape}{array}<{format}, {access}>");
                }
                let ms = if t.multisample { "multisampled_" } else { "" };
                if depth {
                    return text!("texture_depth_{ms}{shape}{array}");
                }
                text!(
                    "texture_{ms}{shape}{array}<{}>",
                    scalar_name(self.lang, wide)
                )
            }
            Lang::Hlsl => {
                let shape = match t.shape {
                    TexShape::D1 => "Texture1D",
                    TexShape::D2 => "Texture2D",
                    TexShape::D3 => "Texture3D",
                    TexShape::Cube => "TextureCube",
                    TexShape::Buffer => "Buffer",
                    TexShape::Subpass => "SubpassInput",
                };
                let access = match t.access {
                    Access::Read => "",
                    Access::Ordered => "RasterizerOrdered",
                    _ => "RW",
                };
                let ms = if t.multisample { "MS" } else { "" };
                let array = if t.array { "Array" } else { "" };
                if t.access.is_feedback() {
                    let kind = match t.access {
                        Access::MinMip => "SAMPLER_FEEDBACK_MIN_MIP",
                        _ => "SAMPLER_FEEDBACK_MIP_REGION_USED",
                    };
                    return text!("Feedback{shape}{array}<{kind}>");
                }
                let elem = self.type_name(t.elem);
                let norm = match t.norm {
                    Some(n) => text!("{} ", n.name()),
                    None => Text::new(),
                };
                match t.samples {
                    0 => text!("{access}{shape}{ms}{array}<{norm}{elem}>"),
                    n => text!("{access}{shape}{ms}{array}<{norm}{elem}, {n}>"),
                }
            }
            _ if t.shape == TexShape::Subpass => {
                text!("{}{}", self.prefix_glsl(s), shape_glsl(t))
            }
            _ => {
                let kind = if t.is_storage() {
                    "image"
                } else if t.combined {
                    "sampler"
                } else {
                    "texture"
                };
                let shadow = if t.combined && depth { "Shadow" } else { "" };
                text!("{}{kind}{}{shadow}", self.prefix_glsl(s), shape_glsl(t))
            }
        }
    }
    /// Whether the language has a type for such textures. Typed buffers are reported where their type is written.
    fn has_texture(&self, t: &Texture, depth: bool) -> bool {
        use TexShape::*;
        let flat = matches!(t.shape, D2 | Cube);
        match self.lang {
            _ if t.array && t.shape == D3 => false,
            Lang::Wgsl if t.is_storage() => t.shape != Cube && !(t.shape == D1 && t.array),
            Lang::Wgsl => {
                !(t.multisample && t.array) && !(t.shape == D1 && t.array) && (flat || !depth)
            }
            Lang::Metal => flat || !depth,
            _ => true,
        }
    }
    fn prefix_glsl(&mut self, s: Scalar) -> &'static str {
        match s {
            Scalar::U64 | Scalar::I64 => {
                self.extension("GL_EXT_shader_image_int64");
                self.extension("GL_EXT_shader_explicit_arithmetic_types_int64");
                if s == Scalar::U64 { "u64" } else { "i64" }
            }
            s if s.is_float() => "",
            s if s.is_unsigned() => "u",
            _ => "i",
        }
    }
    /// The word for the format of a storage image. Without a format, it has the components that the shader sees.
    pub fn format_glsl(&mut self, t: &Texture) -> Option<&'static str> {
        let elem = self.m.ty(t.elem);
        let n = elem.width().unwrap_or(1);
        let format = t.stored_format(n);
        let name = format.name();
        if name == "bgra8" {
            self.extension("GL_EXT_shader_image_load_formatted");
            let d = unusual_format(self.lang, format, self.span);
            self.diags.push(d);
            return None;
        }
        if format.is_known() {
            return Some(name);
        }
        // No format has three components.
        let by_width = |names: [&'static str; 3]| names[(n as usize - 1).min(2)];
        Some(match elem.scalar() {
            Some(Scalar::F16) => by_width(["r16f", "rg16f", "rgba16f"]),
            Some(Scalar::I16) => by_width(["r16i", "rg16i", "rgba16i"]),
            Some(Scalar::U16) => by_width(["r16ui", "rg16ui", "rgba16ui"]),
            Some(Scalar::I8) => by_width(["r8i", "rg8i", "rgba8i"]),
            Some(Scalar::U8) => by_width(["r8ui", "rg8ui", "rgba8ui"]),
            Some(Scalar::U64) => "r64ui",
            Some(Scalar::I64) => "r64i",
            Some(s) if s.is_float() => by_width(["r32f", "rg32f", "rgba32f"]),
            Some(s) if s.is_unsigned() => by_width(["r32ui", "rg32ui", "rgba32ui"]),
            _ => by_width(["r32i", "rg32i", "rgba32i"]),
        })
    }
    fn format_wgsl(&mut self, t: &Texture, elem: Type) -> Text {
        let format = t.stored_format(elem.width().unwrap_or(1));
        if !format.is_known() {
            let n = [1, 2, 4][(elem.width().unwrap_or(1) as usize - 1).min(2)];
            let channels = &"rgba"[..n];
            let ty = match elem.scalar() {
                Some(Scalar::F16) => "16float",
                Some(s) if s.is_float() => "32float",
                Some(s) if s.is_unsigned() => "32uint",
                _ => "32sint",
            };
            return text!("{channels}{ty}");
        }
        let name = format.name();
        let is_common = match name.trim_start_matches(|c: char| c.is_ascii_alphabetic()) {
            "8" | "8_snorm" => name.starts_with("rgba") || name == "bgra8",
            "8i" | "8ui" | "16f" | "16i" | "16ui" => name.starts_with("rgba"),
            digits => digits.starts_with("32"),
        };
        if !is_common {
            let d = unusual_format(self.lang, format, self.span);
            self.diags.push(d);
        }
        match name {
            "r11f_g11f_b10f" => return "rg11b10ufloat".into(),
            "rgb10_a2" => return "rgb10a2unorm".into(),
            "rgb10_a2ui" => return "rgb10a2uint".into(),
            _ => {}
        }
        if name.contains("64") {
            let help = "use a texture of 'uint2', whose parts hold the halves of a number";
            self.absent("textures of integers with 64 bits", help);
        }
        if let Some(base) = name.strip_suffix("_snorm") {
            return text!("{base}snorm");
        }
        let digits = name.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        let kind = match &name[digits.len()..] {
            "f" => "float",
            "i" => "sint",
            "ui" => "uint",
            _ => "unorm",
        };
        text!("{digits}{kind}")
    }

    /// Whether the text of a texture instruction contains an operand more than once.
    pub fn texture_repeats(&self, body: &Body<Target>, i: InstId, k: usize) -> bool {
        let Type::Texture(t) = self.val_type(body, body.args(i)[0]) else {
            return false;
        };
        let inst = &body.insts[i];
        let sampled = matches!(inst.op, Op::TexSample | Op::TexGather);
        let coord = if sampled && !t.combined { 2 } else { 1 };
        let apart = matches!(self.lang, Lang::Metal | Lang::Wgsl);
        let gathers = Sample::from_bits(inst.data).offsets && apart;
        let retries = inst.op == Op::TexAtomic && k == 3 && self.lang == Lang::Metal;
        k == coord && t.array && apart || gathers && k >= coord || retries
    }

    /// Finds out which operand is what.
    fn parts<'e>(&mut self, i: InstId, args: &'e [Expr]) -> Parts<'e> {
        let body = self.body();
        let inst = &body.insts[i];
        let s = Sample::from_bits(inst.data);
        let combined =
            matches!(self.val_type(body, body.args(i)[0]), Type::Texture(t) if t.combined);
        let mut at = 1;
        let mut next = |present: bool| {
            let e = if present { args.get(at) } else { None };
            at += present as usize;
            e
        };
        let sampler = next(!combined);
        let coord = next(true).unwrap_or(&args[0]);
        let reference = next(s.compare);
        let level = next(matches!(s.level, Level::Bias | Level::Explicit));
        let dx = next(s.level == Level::Gradient);
        let dy = next(s.level == Level::Gradient);
        let n = if s.offsets { 4 } else { s.offset as usize };
        let offsets = args.get(at..at + n).unwrap_or(&[]);
        let fixed_offsets = body.args(i)[at..]
            .iter()
            .take(n)
            .all(|a| a.as_const::<ConstId>().is_some());
        let min_level = args.get(at + n).filter(|_| s.min_level);
        Parts {
            texture: &args[0],
            sampler,
            coord,
            reference,
            level,
            gradient: dx.zip(dy).map(|(x, y)| [x, y]),
            offsets,
            fixed_offsets,
            min_level,
        }
    }

    pub fn texture(&mut self, i: InstId, args: &[Expr], types: &[Type], result: Type) -> Expr {
        let body = self.body();
        let inst = &body.insts[i];
        let Type::Texture(t) = types[0] else {
            return args[0].clone();
        };
        let mut traits = self.traits_of(body, body.args(i)[0]);
        traits.compare |= t.depth;
        match inst.op {
            Op::TexSample => {
                let s = Sample::from_bits(inst.data);
                let p = self.parts(i, args);
                self.check_comparison(&t, s);
                let e = match self.lang {
                    Lang::Metal => self.sample_metal(&t, s, &p),
                    Lang::Wgsl => self.sample_wgsl(&t, s, &p, traits),
                    Lang::Hlsl => self.sample_hlsl(&t, s, &p),
                    _ => self.sample_glsl(&t, s, &p),
                };
                let single =
                    s.compare || traits.compare && matches!(self.lang, Lang::Metal | Lang::Wgsl);
                self.texel(e, &t, single, result)
            }
            Op::TexGather => {
                let s = Sample::from_bits(inst.data);
                let p = self.parts(i, args);
                self.check_comparison(&t, s);
                let e = self.gather(&t, s, &p, traits);
                self.narrowed(e, &t, result)
            }
            Op::TexLoad => {
                let s = Sample::from_bits(inst.data);
                let e = self.fetch(i, &t, s, args, types[1]);
                let single = traits.compare
                    && !t.is_storage()
                    && matches!(self.lang, Lang::Metal | Lang::Wgsl);
                self.texel(e, &t, single, result)
            }
            Op::TexStore => self.texture_store(&t, args, types, traits),
            Op::TexFeedback => self.feedback(Sample::from_bits(inst.data), args),
            Op::SubpassLoad => {
                let sample: List<Text> = args[1..].iter().map(|a| a.arg(self.lang)).collect();
                if self.lang == Lang::Hlsl {
                    return method(&args[0], "SubpassLoad", &sample);
                }
                let mut all = List::from([args[0].text.clone()]);
                all.extend(sample.into_iter().map(|s| text!("int({s})")));
                let texel = Expr::call("subpassLoad", &all);
                self.texel(texel, &t, false, result)
            }
            Op::TexSize => self.texture_size(&t, args, result),
            Op::TexLevels => match self.lang {
                Lang::Metal if t.shape == TexShape::D1 => {
                    literal::scalar(self.lang, Scalar::U32, 1)
                }
                Lang::Metal => method(&args[0], "get_num_mip_levels", &[]),
                Lang::Wgsl => Expr::call("textureNumLevels", &[args[0].text.clone()]),
                _ => {
                    let x = self.sizeable_glsl(&t, &args[0]);
                    Expr::atom(text!("uint(textureQueryLevels({x}))"))
                }
            },
            Op::TexSamples => match self.lang {
                Lang::Metal => method(&args[0], "get_num_samples", &[]),
                Lang::Wgsl => Expr::call("textureNumSamples", &[args[0].text.clone()]),
                _ if t.is_storage() => Expr::atom(text!("uint(imageSamples({}))", args[0].text)),
                _ => {
                    let x = self.sizeable_glsl(&t, &args[0]);
                    Expr::atom(text!("uint(textureSamples({x}))"))
                }
            },
            Op::TexSamplePosition => {
                if self.lang != Lang::Hlsl {
                    let help = "write the places of the samples into the shader, or let the host pass them";
                    self.absent("function that gives the place of a sample", help);
                }
                method(&args[0], "GetSamplePosition", &[args[1].text.clone()])
            }
            Op::TexLod => {
                let clamped = inst.data == 0;
                let sampler = (!t.combined).then(|| &args[1]);
                let c = &args[args.len() - 1];
                match self.lang {
                    Lang::Metal if t.shape == TexShape::D1 => {
                        let help = "use a two-dimensional texture with a height of one texel";
                        self.absent("levels of a one-dimensional texture to choose from", help);
                        literal::float(self.lang, Scalar::F32, 0.0)
                    }
                    Lang::Metal => {
                        let f = if clamped {
                            "calculate_clamped_lod"
                        } else {
                            "calculate_unclamped_lod"
                        };
                        method(&args[0], f, &[args[1].text.clone(), c.text.clone()])
                    }
                    Lang::Hlsl => {
                        let f = if clamped {
                            "CalculateLevelOfDetail"
                        } else {
                            "CalculateLevelOfDetailUnclamped"
                        };
                        if let Type::Sampler { compare: true } = types[1]
                            && t.shape == TexShape::D3
                        {
                            let what = text!(
                                "HLSL has no '{f}' of a three-dimensional texture for a sampler that compares"
                            );
                            let help = "use a 'SamplerState', which gives the same level";
                            self.diags
                                .push(Diag::warning(55204, self.span, what).help(help));
                        }
                        method(&args[0], f, &[args[1].text.clone(), c.text.clone()])
                    }
                    Lang::Glsl => {
                        let x = self.combined_glsl(&t, &args[0], sampler, false);
                        let part = if clamped { "x" } else { "y" };
                        Expr::new(
                            text!("textureQueryLod({x}, {}).{part}", c.text),
                            Prec::Postfix,
                        )
                    }
                    _ => {
                        let help = "compute it from 'ddx' and 'ddy' of the coordinate and from the size of the texture";
                        self.absent("function that gives the level of a sample", help);
                        literal::float(self.lang, Scalar::F32, 0.0)
                    }
                }
            }
            _ => self.texture_atomic(&t, Atomic::from_bits(inst.data), args, types),
        }
    }

    /// Reports textures that cannot be compared, and those of GLSL that can only be compared.
    fn check_comparison(&mut self, t: &Texture, s: Sample) {
        if s.compare && t.shape == TexShape::D3 {
            let help = "read the texel, and compare it in the shader";
            self.absent("comparison with a three-dimensional texture", help);
        }
        if !s.compare && t.combined && t.depth && self.lang == Lang::Glsl {
            self.absent(ONLY_COMPARES, TWO_SAMPLERS);
        }
    }
    /// The components that the source asked for, of the four that every texture gives.
    fn texel(&mut self, e: Expr, t: &Texture, single: bool, result: Type) -> Expr {
        let n = result.width().unwrap_or(1);
        let e = if self.lang == Lang::Hlsl || n == 4 && !single {
            e
        } else if single {
            if n != 1 {
                let what = text!(
                    "texture with {n} components that can be compared with a reference value"
                );
                self.absent(
                    what,
                    "declare the texture with one component, such as 'Texture2D<float>'",
                );
            }
            e
        } else {
            let mut all = [0, 1, 2, 3];
            all[n as usize - 1..].fill(n - 1);
            let part = swizzle_text(Swizzle::new(&all[..n as usize]));
            Expr::new(text!("{}.{part}", e.text), Prec::Postfix)
        };
        self.narrowed(e, t, result)
    }
    /// The number that the program asked for. WGSL and GLSL have no textures of small numbers, so there every texel has 32 bits.
    fn narrowed(&mut self, e: Expr, t: &Texture, result: Type) -> Expr {
        let is_small = self.m.ty(t.elem).scalar().is_some_and(|s| s.bits() < 32);
        if is_small && matches!(self.lang, Lang::Wgsl | Lang::Glsl) {
            let name = self.shape_name(result);
            return Expr::call(&name, &[e.text]);
        }
        e
    }

    /// Takes the array index off a coordinate. MSL and WGSL want it as an argument of its own.
    fn split(&mut self, t: &Texture, c: &Expr) -> (Text, Option<Text>) {
        if !t.array {
            return (c.arg(self.lang), None);
        }
        let n = t.shape.coords();
        let p = c.primary();
        let place = text!("{p}.{}", &"xyz"[..n as usize]);
        let index = text!("{p}.{}", COMPONENTS[n as usize]);
        // The nearest layer is meant, and a conversion to an integer would cut the fraction off.
        let index = match self.lang {
            Lang::Metal => text!("uint(rint({index}))"),
            _ => text!("i32(round({index}))"),
        };
        (place, Some(index))
    }

    fn sample_metal(&mut self, t: &Texture, s: Sample, p: &Parts) -> Expr {
        let mut args: List<Text> = List::new();
        args.extend(p.sampler.map(|s| s.text.clone()));
        let (place, index) = self.split(t, p.coord);
        args.push(place);
        args.extend(index);
        args.extend(p.reference.map(|r| r.text.clone()));
        // One-dimensional textures have a single level, so there is nothing to choose.
        if t.shape != TexShape::D1 {
            match (s.level, p.level, p.gradient) {
                (Level::Bias, Some(b), _) => args.push(text!("bias({})", b.text)),
                (Level::Explicit, Some(l), _) => args.push(text!("level({})", l.text)),
                (Level::Zero, ..) => args.push("level(0.0f)".into()),
                (_, _, Some([dx, dy])) => {
                    let kind = match t.shape {
                        TexShape::Cube => "cube",
                        TexShape::D3 => "3d",
                        _ => "2d",
                    };
                    args.push(text!("gradient{kind}({}, {})", dx.text, dy.text));
                }
                _ => {}
            }
        }
        args.extend(p.min_level.map(|m| text!("min_lod_clamp({})", m.text)));
        self.offsets_metal(t, p, &mut args);
        let f = if s.compare {
            "sample_compare"
        } else {
            "sample"
        };
        method(p.texture, f, &args)
    }
    fn offsets_metal(&mut self, t: &Texture, p: &Parts, args: &mut List<Text>) {
        if let [offset] = p.offsets {
            if t.shape == TexShape::Cube || t.shape == TexShape::D1 {
                self.absent("offset for a coordinate of this kind of texture", FARTHER);
            }
            args.push(offset.text.clone());
        }
    }

    fn sample_wgsl(&mut self, t: &Texture, s: Sample, p: &Parts, traits: Traits) -> Expr {
        let mut args: List<Text> = List::new();
        args.push(p.texture.text.clone());
        args.extend(p.sampler.map(|s| s.text.clone()));
        let (place, index) = self.split(t, p.coord);
        args.push(place);
        args.extend(index);
        args.extend(p.reference.map(|r| r.arg(Lang::Wgsl)));
        let zero = if traits.compare { "i32(0)" } else { "0.0f" };
        // Only fragment shaders may call a function that lets neighbours choose the level, and compilers check that.
        let f = match (s.compare, s.level) {
            (true, Level::Implicit) => "textureSampleCompare",
            (true, Level::Zero) => "textureSampleCompareLevel",
            (true, _) => {
                let help = "read the texel with 'SampleLevel', and compare it in the shader";
                self.absent("comparison with a level other than the first one", help);
                "textureSampleCompareLevel"
            }
            (false, Level::Implicit) => "textureSample",
            (false, Level::Bias) => {
                args.extend(p.level.map(|l| l.arg(Lang::Wgsl)));
                "textureSampleBias"
            }
            (false, Level::Zero) => {
                args.push(zero.into());
                "textureSampleLevel"
            }
            (false, Level::Explicit) => {
                args.extend(p.level.map(|l| {
                    if traits.compare {
                        // Depth textures are read from a whole level.
                        text!("i32({})", l.text)
                    } else {
                        l.arg(Lang::Wgsl)
                    }
                }));
                "textureSampleLevel"
            }
            (false, Level::Gradient) => {
                args.extend(p.gradient.into_iter().flatten().map(|g| g.arg(Lang::Wgsl)));
                "textureSampleGrad"
            }
        };
        if traits.compare && matches!(s.level, Level::Bias | Level::Gradient) {
            let help = "choose the level with 'SampleLevel'";
            self.absent("bias or gradient for a depth texture", help);
        }
        if t.shape == TexShape::D1 && matches!(s.level, Level::Bias | Level::Gradient) {
            let help = "use a two-dimensional texture with a height of one texel";
            self.absent("bias or gradient for a one-dimensional texture", help);
        }
        if p.min_level.is_some() {
            let help =
                "set the smallest level in the sampler, or choose the level with 'SampleLevel'";
            self.absent("smallest level for a sample", help);
        }
        self.offsets_wgsl(t, p, &mut args);
        Expr::call(f, &args)
    }
    fn offsets_wgsl(&mut self, t: &Texture, p: &Parts, args: &mut List<Text>) {
        if let [offset] = p.offsets {
            if matches!(t.shape, TexShape::Cube | TexShape::D1) {
                self.absent("offset for a coordinate of this kind of texture", FARTHER);
            } else if !p.fixed_offsets {
                self.absent("offset that only the running shader knows", FARTHER);
            }
            args.push(offset.text.clone());
        }
    }

    fn sample_hlsl(&mut self, t: &Texture, s: Sample, p: &Parts) -> Expr {
        let mut args: List<Text> = List::new();
        args.extend(p.sampler.map(|s| s.text.clone()));
        args.push(p.coord.text.clone());
        args.extend(p.reference.map(|r| r.text.clone()));
        let f = match (s.compare, s.level) {
            (false, Level::Implicit) => "Sample",
            (false, Level::Bias) => "SampleBias",
            (false, Level::Explicit) => "SampleLevel",
            (false, Level::Gradient) => "SampleGrad",
            (false, Level::Zero) => {
                args.push("0.0f".into());
                "SampleLevel"
            }
            (true, Level::Implicit) => "SampleCmp",
            (true, Level::Explicit) => "SampleCmpLevel",
            (true, Level::Bias) => "SampleCmpBias",
            (true, Level::Gradient) => "SampleCmpGrad",
            (true, Level::Zero) => "SampleCmpLevelZero",
        };
        args.extend(p.level.map(|l| l.text.clone()));
        args.extend(p.gradient.into_iter().flatten().map(|g| g.text.clone()));
        if let [offset] = p.offsets {
            args.push(offset.text.clone());
        } else if p.min_level.is_some() && t.shape != TexShape::Cube {
            // The offset comes first, so it has to be there, except for cubes, which have none.
            let ty = Type::Vector(Scalar::I32, t.shape.coords() as u8);
            args.push(match t.shape.coords() {
                1 => "int(0)".into(),
                _ => text!(
                    "({})int(0)",
                    vector_name(Lang::Hlsl, Scalar::I32, ty.width().unwrap_or(2))
                ),
            });
        }
        args.extend(p.min_level.map(|m| m.text.clone()));
        method(p.texture, f, &args)
    }

    /// A texture and a sampler as one value.
    pub fn combined_glsl(
        &mut self,
        t: &Texture,
        texture: &Expr,
        sampler: Option<&Expr>,
        compare: bool,
    ) -> Text {
        let Some(sampler) = sampler else {
            return texture.text.clone();
        };
        let s = self.m.ty(t.elem).scalar().unwrap_or(Scalar::F32);
        let shadow = if compare { "Shadow" } else { "" };
        let prefix = self.prefix_glsl(s);
        text!(
            "{prefix}sampler{}{shadow}({}, {})",
            shape_glsl(t),
            texture.text,
            sampler.text
        )
    }
    fn sample_glsl(&mut self, t: &Texture, s: Sample, p: &Parts) -> Expr {
        let x = self.combined_glsl(t, p.texture, p.sampler, s.compare);
        let mut args = List::from([x]);
        let mut last = None;
        match p.reference {
            None => args.push(p.coord.text.clone()),
            Some(r) if t.coords() == 4 => {
                args.push(p.coord.text.clone());
                args.push(r.text.clone());
            }
            // The coordinate of a one-dimensional texture has an unused component before the reference.
            Some(r) if t.coords() == 1 => {
                args.push(text!("vec3({}, 0.0, {})", p.coord.text, r.text));
            }
            Some(r) => args.push(joined(p.coord, r, |c, r| {
                text!("vec{}({c}, {r})", t.coords() + 1)
            })),
        }
        let mut name = Text::from("texture");
        match s.level {
            Level::Implicit => {}
            Level::Bias => last = p.level.map(|l| l.text.clone()),
            Level::Explicit | Level::Zero => {
                name.push_str("Lod");
                args.push(p.level.map_or("0.0".into(), |l| l.text.clone()));
            }
            Level::Gradient => {
                name.push_str("Grad");
                args.extend(p.gradient.into_iter().flatten().map(|g| g.text.clone()));
            }
        }
        if s.needs_shadow_lod(t) {
            self.extension("GL_EXT_texture_shadow_lod");
        }
        if let [offset] = p.offsets {
            if t.shape == TexShape::Cube {
                self.absent("offset for a coordinate of this kind of texture", FARTHER);
            } else if !p.fixed_offsets {
                self.absent("offset that only the running shader knows", FARTHER);
            }
            name.push_str("Offset");
            args.push(offset.text.clone());
        }
        if let Some(m) = p.min_level {
            self.extension("GL_ARB_sparse_texture_clamp");
            name.push_str("ClampARB");
            args.push(m.text.clone());
        }
        args.extend(last);
        Expr::call(&name, &args)
    }

    fn gather(&mut self, t: &Texture, s: Sample, p: &Parts, traits: Traits) -> Expr {
        let c = s.component as usize & 3;
        let one = |e: &mut Self, offset: Option<&Expr>| -> Expr {
            let p = Parts {
                offsets: offset.map_or(&[][..], core::slice::from_ref),
                ..*p
            };
            let (place, index) = e.split(t, p.coord);
            let mut args: List<Text> = List::new();
            if e.lang == Lang::Metal {
                args.extend(p.sampler.map(|s| s.text.clone()));
                args.push(place);
                args.extend(index);
                args.extend(p.reference.map(|r| r.text.clone()));
                e.offsets_metal(t, &p, &mut args);
                if c > 0 && !traits.compare {
                    if p.offsets.is_empty() && t.shape != TexShape::Cube {
                        args.push("int2(0)".into());
                    }
                    args.push(text!("component::{}", COMPONENTS[c]));
                }
                let f = if s.compare {
                    "gather_compare"
                } else {
                    "gather"
                };
                return method(p.texture, f, &args);
            }
            if !traits.compare {
                args.push(text!("i32({c})"));
            }
            args.push(p.texture.text.clone());
            args.extend(p.sampler.map(|s| s.text.clone()));
            args.push(place);
            args.extend(index);
            args.extend(p.reference.map(|r| r.arg(Lang::Wgsl)));
            e.offsets_wgsl(t, &p, &mut args);
            let f = if s.compare {
                "textureGatherCompare"
            } else {
                "textureGather"
            };
            Expr::call(f, &args)
        };
        match self.lang {
            Lang::Metal | Lang::Wgsl => {
                if c > 0 && traits.compare {
                    let help = "read the texels with 'Gather', and compare them in the shader";
                    self.absent("comparison with other components than the first one", help);
                }
                if p.offsets.len() < 2 {
                    return one(self, p.offsets.first());
                }
                // Each component of the result comes from a gather of its own, and there it is the last one.
                let parts: List<Text> = p
                    .offsets
                    .iter()
                    .map(|o| text!("{}.w", one(self, Some(o)).text))
                    .collect();
                let s = self.m.ty(t.elem).scalar().unwrap_or(Scalar::F32);
                Expr::call(&vector_name(self.lang, s, 4), &parts)
            }
            Lang::Hlsl => {
                let mut f = Text::from(if s.compare { "GatherCmp" } else { "Gather" });
                if c > 0 || p.offsets.len() > 1 {
                    f.push_str(["Red", "Green", "Blue", "Alpha"][c]);
                }
                let mut args: List<Text> = List::new();
                args.extend(p.sampler.map(|s| s.text.clone()));
                args.push(p.coord.text.clone());
                args.extend(p.reference.map(|r| r.text.clone()));
                args.extend(p.offsets.iter().map(|o| o.text.clone()));
                method(p.texture, &f, &args)
            }
            _ => {
                let x = self.combined_glsl(t, p.texture, p.sampler, s.compare);
                let mut args = List::from([x, p.coord.text.clone()]);
                args.extend(p.reference.map(|r| r.text.clone()));
                let f = match p.offsets {
                    [] => "textureGather",
                    [o] => {
                        args.push(o.text.clone());
                        "textureGatherOffset"
                    }
                    all => {
                        if !p.fixed_offsets {
                            self.unsupported("offsets that are not constants in GLSL");
                        }
                        let texts: List<Text> = all.iter().map(|o| o.text.clone()).collect();
                        args.push(Expr::call("ivec2[4]", &texts).text);
                        "textureGatherOffsets"
                    }
                };
                if c > 0 {
                    args.push(text!("{c}"));
                }
                Expr::call(f, &args)
            }
        }
    }

    /// The arguments of a texel coordinate: the place, and the array index where it is separate.
    /// An offset does not move the array index.
    fn texel_place(
        &mut self,
        t: &Texture,
        c: &Expr,
        ty: Type,
        offset: Option<&Expr>,
    ) -> List<Text> {
        let lang = self.lang;
        let n = t.shape.texel_coords();
        let plus = |a: &Expr, o: &Expr| Expr::infix(lang, "+", Prec::Additive, a, o);
        let mut c = c.clone();
        let mut offset = offset.map(|o| {
            let from = match n {
                1 => Type::Scalar(Scalar::I32),
                n => Type::Vector(Scalar::I32, n as u8),
            };
            self.cast(
                o,
                from,
                with_scalar(from, ty.scalar().unwrap_or(Scalar::I32)),
            )
        });
        // A side of a cube is like a layer of an array.
        let layered = t.array || t.shape == TexShape::Cube;
        let apart = layered && matches!(lang, Lang::Metal | Lang::Wgsl);
        if !apart && let Some(o) = offset.take() {
            let o = if t.array {
                let zero = self.shape_name(ty);
                Expr::call(&zero, &[o.text, "0".into()])
            } else {
                o
            };
            c = plus(&c, &o);
        }
        // The place in a layer, where the layer is an argument of its own.
        let within = |p: &str| {
            let place = Expr::new(text!("{p}.{}", &"xyz"[..n as usize]), Prec::Postfix);
            match &offset {
                Some(o) => plus(&place, o).text,
                None => place.text,
            }
        };
        let signed = ty.scalar() == Some(Scalar::I32);
        let to = |s: Scalar, n: u32| vector_name(lang, s, n);
        match lang {
            Lang::Metal => {
                let uint = ty.scalar() == Some(Scalar::U32);
                if !layered {
                    let e = if uint {
                        c.text.clone()
                    } else {
                        text!("{}({})", to(Scalar::U32, n), c.text)
                    };
                    return List::from([e]);
                }
                let p = c.primary();
                let place = within(&p);
                let index = text!("{p}.{}", COMPONENTS[n as usize]);
                if uint {
                    List::from([place, index])
                } else {
                    List::from([
                        text!("{}({place})", to(Scalar::U32, n)),
                        text!("uint({index})"),
                    ])
                }
            }
            Lang::Wgsl => {
                if !t.array {
                    return List::from([c.arg(lang)]);
                }
                let p = c.primary();
                List::from([within(&p), text!("{p}.{}", COMPONENTS[n as usize])])
            }
            Lang::Hlsl => List::from([c.text.clone()]),
            _ => {
                let n = t.shape.texel_coords() + t.array as u32;
                List::from([if signed {
                    c.text.clone()
                } else {
                    text!("{}({})", to(Scalar::I32, n), c.text)
                }])
            }
        }
    }

    /// A load or sample that also tells whether its texels were in memory.
    pub fn with_status(&mut self, i: InstId, args: &[Expr]) {
        let body = self.body();
        let inst = &body.insts[i];
        match (self.lang, self.val_type(body, body.args(i)[0])) {
            (Lang::Hlsl, _) => self.with_status_hlsl(i, args),
            (Lang::Glsl, Type::Texture(t)) if inst.op == Op::TexLoad && t.is_storage() => {
                self.with_status_glsl(i, &t, args);
            }
            _ => {
                self.unsupported("telling whether a texture is resident");
                for v in inst.results.iter() {
                    self.stand_for(v, "0");
                }
            }
        }
    }
    /// The status is what the function gives, and the texel comes through its last argument.
    fn with_status_glsl(&mut self, i: InstId, t: &Texture, args: &[Expr]) {
        let body = self.body();
        let inst = &body.insts[i];
        let coord = self.val_type(body, body.args(i)[1]);
        let load = self.fetch(i, t, Sample::from_bits(inst.data), args, coord);
        let place = load.text.strip_prefix("imageLoad(");
        let place = place.and_then(|p| p.strip_suffix(')'));
        let place = place.expect("an image is read with 'imageLoad'");
        self.extension("GL_ARB_sparse_texture2");
        let s = match self.m.ty(t.elem).scalar() {
            Some(s) if s.bits() >= 32 => s,
            Some(s) if s.is_float() => Scalar::F32,
            Some(s) if s.is_unsigned() => Scalar::U32,
            _ => Scalar::I32,
        };
        let status = self.declare_result_of(inst.results.at(1));
        let texel = self.namer.temp();
        let four = vector_name(self.lang, s, 4);
        self.put(text!("{four} {texel};"));
        self.put(text!(
            "{status} = uint(sparseImageLoadARB({place}, {texel}));"
        ));
        let v = inst.results.at(0);
        let e = self.texel(Expr::atom(texel), t, false, self.m.ty(body.values[v]));
        self.frame.values.insert(v, e);
    }
    /// The status comes through a last argument.
    fn with_status_hlsl(&mut self, i: InstId, args: &[Expr]) {
        let body = self.body();
        let inst = &body.insts[i];
        let op = inst.op;
        let types = [self.val_type(body, body.args(i)[0])];
        let status = self.declare_result_of(inst.results.at(1));
        let mut e = match inst.op {
            Op::BufLoadStatus => {
                let result = self.m.ty(self.body().values[inst.results.at(0)]);
                self.load_with_status(&args[0], &args[1], result, i)
            }
            _ => self.instruction(i, args),
        };
        let Some(open) = e.text.strip_suffix(')') else {
            self.unsupported("the status of this instruction in HLSL");
            return;
        };
        let s = Sample::from_bits(body.insts[i].data);
        let between = match types[0] {
            // The status comes after the offset, which has gone into the coordinate if it is no constant.
            Type::Texture(t)
                if op == Op::TexLoad && t.shape != TexShape::Buffer && !t.is_storage() =>
            {
                let n = t.shape.coords();
                let last = args.len() - 1;
                let fixed = body.args(i)[last].as_const::<ConstId>().is_some();
                match s.offset && fixed {
                    true => Text::new(),
                    false => text!(", ({})0", vector_name(self.lang, Scalar::I32, n)),
                }
            }
            // Where the smallest level can be an argument, it stands before the status.
            // Without it DXC takes the status for this level, and says nothing.
            Type::Texture(_)
                if op == Op::TexSample
                    && !s.min_level
                    && !matches!(s.level, Level::Explicit | Level::Zero) =>
            {
                ", 0.0f".into()
            }
            _ => Text::new(),
        };
        e.text = text!("{open}{between}, {status})");
        self.name_value(inst.results.at(0), e, false);
    }
    fn load_with_status(&mut self, buffer: &Expr, at: &Expr, result: Type, i: InstId) -> Expr {
        let body = self.body();
        let from = self.val_type(body, body.args(i)[0]);
        let at = at.arg(self.lang);
        if !matches!(from, Type::ByteBuffer { .. }) {
            return method(buffer, "Load", &[at]);
        }
        let name = match result {
            Type::Scalar(Scalar::U32) => "Load".into(),
            Type::Vector(Scalar::U32, n) => text!("Load{n}"),
            _ => {
                self.unsupported("the status of loading this type from a raw buffer");
                "Load".into()
            }
        };
        method(buffer, &name, &[at])
    }
    /// Notes what a sample would read.
    fn feedback(&mut self, s: Sample, args: &[Expr]) -> Expr {
        let name = match s.level {
            Level::Bias => "WriteSamplerFeedbackBias",
            Level::Explicit => "WriteSamplerFeedbackLevel",
            Level::Gradient => "WriteSamplerFeedbackGrad",
            _ => "WriteSamplerFeedback",
        };
        let rest: List<Text> = args[1..].iter().map(|a| a.arg(self.lang)).collect();
        method(&args[0], name, &rest)
    }
    /// What a sample would read, in GLSL.
    pub fn footprint(&mut self, i: InstId, args: &[Expr]) {
        let body = self.body();
        let inst = &body.insts[i];
        let Type::Texture(t) = self.val_type(body, body.args(i)[0]) else {
            return;
        };
        if self.lang != Lang::Glsl {
            self.unsupported(format_args!(
                "the footprint of a texture in {}",
                self.lang.title()
            ));
            // Without any text for the results, each use of them would look like a defect of the compiler.
            for v in inst.results.iter() {
                self.frame.values.insert(v, Expr::atom("0"));
            }
            return;
        }
        self.extension("GL_NV_shader_texture_footprint");
        let s = Sample::from_bits(inst.data);
        let mut rest = args[2..].iter().map(|a| a.text.clone());
        let mut next = || rest.next().unwrap_or_default();
        let mut list = List::from([self.combined_glsl(&t, &args[0], Some(&args[1]), false)]);
        list.push(next());
        let mut name = Text::from("textureFootprint");
        let mut bias = None;
        match s.level {
            Level::Bias => bias = Some(next()),
            Level::Explicit => {
                name.push_str("Lod");
                list.push(next());
            }
            Level::Gradient => {
                name.push_str("Grad");
                list.push(next());
                list.push(next());
            }
            _ => {}
        }
        if s.min_level {
            self.extension("GL_ARB_sparse_texture_clamp");
            name.push_str("Clamp");
            list.push(next());
        }
        name.push_str("NV");
        list.push(text!("int({})", next()));
        list.push(next());
        let print = self.namer.temp();
        let n = t.shape.coords();
        self.put(text!("gl_TextureFootprint{n}DNV {print};"));
        list.push(print.clone());
        list.extend(bias);
        let e = Expr::call(&name, &list);
        self.name_value(inst.results.at(0), e, false);
        let parts = ["anchor", "offset", "mask", "lod", "granularity"];
        for (k, part) in parts.into_iter().enumerate() {
            let v = inst.results.at(k + 1);
            if self.frame.plan.uses[v] > 0 {
                let e = Expr::new(text!("{print}.{part}"), Prec::Postfix);
                self.name_value(v, e, false);
            }
        }
    }

    fn fetch(&mut self, i: InstId, t: &Texture, s: Sample, args: &[Expr], coord: Type) -> Expr {
        let lang = self.lang;
        let body = self.body();
        let leveled = t.multisample || !t.is_storage() && t.shape != TexShape::Buffer;
        let level = leveled.then(|| &args[2]);
        let offset = s.offset.then(|| &args[args.len() - 1]);
        let fixed = body.args(i)[args.len() - 1].as_const::<ConstId>().is_some();
        // Where there is no operand for an offset, or only one for constants, it is added to the coordinate.
        let has_operand = lang == Lang::Hlsl || lang == Lang::Glsl && !t.multisample;
        let apart = has_operand && fixed && !t.is_storage();
        let added = offset.filter(|_| !apart);
        let offset = offset.filter(|_| apart);
        let mut list = self.texel_place(t, &args[1], coord, added);
        match lang {
            Lang::Metal => {
                if let Some(l) = level
                    && t.shape != TexShape::D1
                {
                    let signed = self.val_type(body, body.args(i)[2]) != Type::Scalar(Scalar::U32);
                    list.push(if signed {
                        text!("uint({})", l.text)
                    } else {
                        l.text.clone()
                    });
                }
                method(&args[0], "read", &list)
            }
            Lang::Wgsl => {
                list.insert(0, args[0].text.clone());
                list.extend(level.map(|l| l.arg(lang)));
                Expr::call("textureLoad", &list)
            }
            Lang::Hlsl => {
                if t.is_storage() && !s.status {
                    return texel_hlsl(t, args, &list[0]);
                }
                match level {
                    Some(l) if !t.multisample => {
                        let n = t.texel_coords() + 1;
                        let place = match added {
                            Some(_) => Expr::new(list[0].clone(), Prec::Additive),
                            None => args[1].clone(),
                        };
                        list = List::from([joined(&place, l, |c, l| text!("int{n}({c}, {l})"))]);
                    }
                    l => list.extend(l.map(|l| l.text.clone())),
                }
                list.extend(offset.map(|o| o.text.clone()));
                method(&args[0], "Load", &list)
            }
            _ => {
                list.insert(0, args[0].text.clone());
                let level = level.map(|l| signed_glsl(l, self.val_type(body, body.args(i)[2])));
                if t.is_storage() {
                    list.extend(level);
                    return Expr::call("imageLoad", &list);
                }
                if !t.combined {
                    self.extension("GL_EXT_samplerless_texture_functions");
                } else if t.depth {
                    // No function reads single texels of the types that compare.
                    self.absent(ONLY_COMPARES, TWO_SAMPLERS);
                }
                list.extend(level);
                if let Some(o) = offset {
                    list.push(o.text.clone());
                    return Expr::call("texelFetchOffset", &list);
                }
                Expr::call("texelFetch", &list)
            }
        }
    }

    fn texture_store(
        &mut self,
        t: &Texture,
        args: &[Expr],
        types: &[Type],
        traits: Traits,
    ) -> Expr {
        let lang = self.lang;
        let mut list = self.texel_place(t, &args[1], types[1], None);
        let given = t.place_operands();
        let data = &args[given];
        if lang == Lang::Hlsl {
            let place = texel_hlsl(t, args, &list[0]);
            return Expr::new(text!("{} = {}", place.text, data.text), Prec::Braces);
        }
        let elem = types[given];
        let mut s = elem.scalar().unwrap_or(Scalar::F32);
        if s.bits() < 32 && lang != Lang::Metal {
            s = match s {
                s if s.is_float() => Scalar::F32,
                s if s.is_unsigned() => Scalar::U32,
                _ => Scalar::I32,
            };
        }
        let four = vector_name(lang, s, 4);
        let value = match elem.width().unwrap_or(1) {
            4 if elem.scalar() == Some(s) => data.arg(lang),
            4 => text!("{four}({})", data.text),
            n => {
                let mut v = text!("{four}(");
                if elem.scalar() == Some(s) {
                    v.push_str(&data.arg(lang));
                } else {
                    v.push_str(&text!("{}({})", vector_name(lang, s, n), data.text));
                }
                for k in n..4 {
                    let bits = match lang.filler() {
                        Filler::Opaque if k == 3 && s.is_float() => s.float_bits(1.0),
                        Filler::Opaque if k == 3 => 1,
                        _ => 0,
                    };
                    v.push_str(&text!(", {}", literal::scalar(lang, s, bits).text));
                }
                v.push(')');
                v
            }
        };
        match lang {
            Lang::Metal => {
                if t.multisample {
                    self.lacks(
                        41404,
                        "cannot write to multisampled texture".into(),
                        "write to a texture array that has one layer for each sample".into(),
                    );
                }
                list.insert(0, value);
                let e = method(&args[0], "write", &list);
                if traits.reads {
                    // Without the first fence the thread might see the new value where it has read before.
                    // Without the second one it might not see it afterwards.
                    let fence = method(&args[0], "fence", &[]);
                    self.put(text!("{};", fence.text));
                    self.put(text!("{};", e.text));
                    return fence;
                }
                e
            }
            Lang::Wgsl => {
                list.insert(0, args[0].text.clone());
                list.push(value);
                Expr::call("textureStore", &list)
            }
            _ => {
                list.insert(0, args[0].text.clone());
                list.extend((2..given).map(|k| signed_glsl(&args[k], types[k])));
                list.push(value);
                Expr::call("imageStore", &list)
            }
        }
    }

    /// What the functions for sizes take in GLSL.
    fn sizeable_glsl(&mut self, t: &Texture, x: &Expr) -> Text {
        if !t.combined && !t.is_storage() {
            self.extension("GL_EXT_samplerless_texture_functions");
        }
        x.text.clone()
    }
    fn texture_size(&mut self, t: &Texture, args: &[Expr], result: Type) -> Expr {
        let lang = self.lang;
        let n = t.shape.texel_coords() as usize;
        let level = args.get(1);
        let name = self.shape_name(result);
        match lang {
            Lang::Metal => {
                let l: List<Text> = level
                    .filter(|_| t.shape != TexShape::D1)
                    .map(|l| l.text.clone())
                    .into_iter()
                    .collect();
                let mut parts: List<Text> = ["get_width", "get_height", "get_depth"][..n]
                    .iter()
                    .map(|f| method(&args[0], f, &l).text)
                    .collect();
                if t.array {
                    parts.push(method(&args[0], "get_array_size", &[]).text);
                }
                match &parts[..] {
                    [one] => Expr::atom(one.clone()),
                    parts => Expr::call(&name, parts),
                }
            }
            Lang::Wgsl => {
                let mut list = List::from([args[0].text.clone()]);
                list.extend(level.map(|l| l.arg(lang)));
                let e = Expr::call("textureDimensions", &list);
                if !t.array {
                    return e;
                }
                let layers = text!("textureNumLayers({})", args[0].text);
                Expr::call(&name, &[e.text, layers])
            }
            _ => {
                let mut list = List::from([self.sizeable_glsl(t, &args[0])]);
                if t.is_storage() {
                    return Expr::atom(text!("{name}(imageSize({}))", list[0]));
                }
                if !t.multisample && t.shape != TexShape::Buffer {
                    list.push(level.map_or("0".into(), |l| text!("int({})", l.text)));
                }
                let e = Expr::call("textureSize", &list);
                Expr::call(&name, &[e.text])
            }
        }
    }

    /// Questions about resources in HLSL, which answers all of them with one method that fills variables.
    pub fn dimensions_hlsl(&mut self, i: InstId) {
        let body = self.body();
        let inst = &body.insts[i];
        let args: List<Expr> = body.args(i).iter().map(|&a| self.val(a)).collect();
        let result = self.declare_result(i);
        let mut list: List<Text> = List::new();
        let Type::Texture(t) = self.val_type(body, body.args(i)[0]) else {
            list.push(result);
            if matches!(
                self.val_type(body, body.args(i)[0]),
                Type::StructuredBuffer { .. }
            ) {
                list.push(self.unused_uint());
            }
            let e = method(&args[0], "GetDimensions", &list);
            self.put(text!("{};", e.text));
            return;
        };
        let n = t.texel_coords() as usize;
        if t.access.is_feedback() {
            // The compiler of Direct3D has nothing but the writing functions for these textures.
            self.unsupported("the size of a feedback texture");
            return;
        }
        let leveled = !t.multisample
            && !t.is_storage()
            && t.shape != TexShape::Buffer
            && (args.len() > 1 || inst.op == Op::TexLevels);
        if leveled {
            list.push(args.get(1).map_or("0U".into(), |l| l.text.clone()));
        }
        if inst.op == Op::TexSize {
            for c in &COMPONENTS[..n] {
                list.push(if n == 1 {
                    result.clone()
                } else {
                    text!("{result}.{c}")
                });
            }
        } else {
            for _ in 0..n {
                list.push(self.unused_uint());
            }
            list.push(result);
        }
        if inst.op == Op::TexSize && (leveled || t.multisample) {
            list.push(self.unused_uint());
        }
        let e = method(&args[0], "GetDimensions", &list);
        self.put(text!("{};", e.text));
    }
    /// A variable for something that a function gives and nobody reads.
    fn unused_uint(&mut self) -> Text {
        let name = self.namer.temp();
        self.put(text!("uint {name};"));
        name
    }

    /// Atomic instructions on storage textures. HLSL and the compare-exchange of MSL are written by `threads`.
    fn texture_atomic(&mut self, t: &Texture, op: Atomic, args: &[Expr], types: &[Type]) -> Expr {
        let lang = self.lang;
        let mut list = self.texel_place(t, &args[1], types[1], None);
        let s = self.m.ty(t.elem).scalar().unwrap_or(Scalar::U32);
        match lang {
            Lang::Metal => {
                let f = match op {
                    Atomic::Load => "atomic_load",
                    Atomic::Store => "atomic_store",
                    Atomic::Exchange => "atomic_exchange",
                    Atomic::Add => "atomic_fetch_add",
                    Atomic::Sub => "atomic_fetch_sub",
                    Atomic::And => "atomic_fetch_and",
                    Atomic::Or => "atomic_fetch_or",
                    Atomic::Xor => "atomic_fetch_xor",
                    // There are only these two for 64 bits, and they give nothing.
                    Atomic::Min if s == Scalar::U64 => "atomic_min",
                    Atomic::Max if s == Scalar::U64 => "atomic_max",
                    Atomic::Min => "atomic_fetch_min",
                    Atomic::Max => "atomic_fetch_max",
                    Atomic::CompareExchange => "",
                };
                let value = args.get(2);
                let value = value.map(|v| text!("{}({})", vector_name(lang, s, 4), v.text));
                match op {
                    // Only this method takes the value first, like `write`.
                    Atomic::Store => list.insert(0, value.unwrap_or_default()),
                    _ => list.extend(value),
                }
                let e = method(&args[0], f, &list);
                if op == Atomic::Store || s == Scalar::U64 {
                    e
                } else {
                    Expr::new(text!("{}.x", e.text), Prec::Postfix)
                }
            }
            _ => {
                list.insert(0, args[0].text.clone());
                let given = t.place_operands();
                list.extend((2..given).map(|k| signed_glsl(&args[k], types[k])));
                if s.is_float() {
                    self.extension("GL_EXT_shader_atomic_float");
                }
                if s.is_float() && matches!(op, Atomic::Min | Atomic::Max) {
                    self.extension("GL_EXT_shader_atomic_float2");
                }
                let mut value = args.get(given).cloned().unwrap_or_else(|| Expr::atom("0"));
                let f = match op {
                    Atomic::Load => {
                        return {
                            let e = Expr::call("imageLoad", &list);
                            Expr::new(text!("{}.x", e.text), Prec::Postfix)
                        };
                    }
                    Atomic::Store | Atomic::Exchange => "imageAtomicExchange",
                    Atomic::Add => "imageAtomicAdd",
                    Atomic::Sub => {
                        value = Expr::new(text!("-{}", value.primary()), Prec::Prefix);
                        "imageAtomicAdd"
                    }
                    Atomic::And => "imageAtomicAnd",
                    Atomic::Or => "imageAtomicOr",
                    Atomic::Xor => "imageAtomicXor",
                    Atomic::Min => "imageAtomicMin",
                    Atomic::Max => "imageAtomicMax",
                    Atomic::CompareExchange => {
                        list.push(args[given + 1].text.clone());
                        "imageAtomicCompSwap"
                    }
                };
                list.push(value.text);
                Expr::call(f, &list)
            }
        }
    }
    /// The arguments that name a texel, for instructions that are written elsewhere.
    pub fn texel_args(&mut self, t: &Texture, c: &Expr, ty: Type) -> List<Text> {
        self.texel_place(t, c, ty, None)
    }

    pub fn stages(&self) -> u32 {
        self.frame
            .func
            .and_then(|f| self.stages.get(&f).copied())
            .unwrap_or(0)
    }
    /// Whether the function runs only in fragment shaders.
    pub fn only_fragments(&self) -> bool {
        self.stages() == 1 << Stage::Fragment as u32
    }
}

pub fn method(object: &Expr, name: &str, args: &[Text]) -> Expr {
    let e = Expr::call(name, args);
    Expr::atom(text!("{}.{}", object.primary(), e.text))
}

/// The number of a sample or a level, which the functions of GLSL take only as an `int`.
fn signed_glsl(e: &Expr, t: Type) -> Text {
    match t {
        Type::Scalar(Scalar::I32) => e.text.clone(),
        _ => text!("int({})", e.text),
    }
}
/// A texel of a storage texture as a place that code reads and writes.
fn texel_hlsl(t: &Texture, args: &[Expr], at: &str) -> Expr {
    match t.multisample {
        true => {
            let all = Expr::atom(text!("{}.sample", args[0].primary()));
            all.index(&args[2].text).index(at)
        }
        false => args[0].index(at),
    }
}

fn shape_glsl(t: &Texture) -> Text {
    let shape = match t.shape {
        TexShape::D1 => "1D",
        TexShape::D2 => "2D",
        TexShape::D3 => "3D",
        TexShape::Cube => "Cube",
        TexShape::Buffer => "Buffer",
        TexShape::Subpass => "subpassInput",
    };
    let ms = if t.multisample { "MS" } else { "" };
    let array = if t.array { "Array" } else { "" };
    text!("{shape}{ms}{array}")
}

/// Puts a value behind a coordinate. `v.xy` and `v.z` are `v.xyz`, which is most often what the source said.
fn joined(c: &Expr, last: &Expr, other: impl FnOnce(&str, &str) -> Text) -> Text {
    if let (Some((a, first)), Some((b, one))) =
        (c.text.rsplit_once('.'), last.text.rsplit_once('.'))
        && a == b
        && c.prec == Prec::Postfix
        && last.prec == Prec::Postfix
        && let Some(whole) = ["xy", "xyz", "xyzw"]
            .iter()
            .find(|w| w.strip_prefix(first) == Some(one))
    {
        return text!("{a}.{whole}");
    }
    other(&c.text, &last.text)
}

/// Whether a shader of WebGPU can both read and write images of a format, at least with a feature of the device.
fn takes_both(format: &str) -> bool {
    let (letters, bits) = format.split_at(format.find(|c: char| c.is_ascii_digit()).unwrap_or(0));
    match bits {
        "32float" | "32sint" | "32uint" | "8unorm" | "8sint" | "8uint" | "16sint" | "16uint" => {
            matches!(letters, "r" | "rgba")
        }
        _ => format == "r16float",
    }
}
