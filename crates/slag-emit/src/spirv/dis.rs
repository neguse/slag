//! SPIR-V as text, exactly as `spirv-dis --no-color` of SPIRV-Tools writes it.
//!
//! Tests and tools compare this text, so every space counts.

use super::names::{fp_encoding, op};
use super::read::{Inst, Number, Operand, Reader};
use core::fmt::Write;
use slag_base::{Map, Set, Text, text};
use slag_ir::spirv;
use slag_ir::spirv::grammar::kind;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TextOptions {
    /// Names ids after `OpName` and after what they are. Without it ids are numbers, as with `--raw-id`.
    pub friendly_names: bool,
    /// The comment lines at the start. Without them the text is that of `--no-header`.
    pub header: bool,
    /// An empty line and the name of the section where one starts, and the decorations of a result behind it, as with `--comment`.
    /// The comments are not in one column, and the numbers of ids are left out.
    pub comments: bool,
}

impl Default for TextOptions {
    fn default() -> Self {
        TextOptions {
            friendly_names: true,
            header: true,
            comments: false,
        }
    }
}

/// The column of `Op` in every line.
const INDENT: usize = 15;

/// Writes a module as text. The error says at which word the module stops making sense.
pub fn disassemble(words: &[u32], options: TextOptions) -> Result<Text, Text> {
    let mut names = Friendly::default();
    if options.friendly_names {
        let mut r = Reader::new(words)?;
        while let Some(i) = r.next()? {
            names.see(&i);
        }
    }
    let mut decorations: Map<u32, Text> = Map::new();
    if options.comments {
        let mut r = Reader::new(words)?;
        while let Some(i) = r.next()? {
            if !matches!(i.op, op::Decorate | op::DecorateId) {
                continue;
            }
            let said = decorations.get_or_insert_with(i.words[1], Text::new);
            let mut before = if said.is_empty() { " ; " } else { ", " };
            for o in &i.operands[1..] {
                said.push_str(before);
                operand(&i, o, &names, said);
                before = " ";
            }
        }
    }
    let mut r = Reader::new(words)?;
    let mut out = Text::new();
    if options.header {
        header(words, &mut out);
    }
    let mut section = "";
    while let Some(i) = r.next()? {
        if options.comments {
            begin_section(&i, &names, &mut section, &mut out);
        }
        let start = out.len();
        if i.result != 0 {
            let id = names.get(i.result);
            let _ = write!(
                out,
                "{:pad$}%{id} = ",
                "",
                pad = (INDENT - 4).saturating_sub(id.len())
            );
        } else {
            let _ = write!(out, "{:INDENT$}", "");
        }
        debug_assert!(out.len() - start >= INDENT);
        let _ = write!(out, "Op{}", i.name);
        for o in i.operands.iter().filter(|o| o.kind != kind::IdResult) {
            out.push(' ');
            operand(&i, o, &names, &mut out);
        }
        // Whoever reads what is done with an id wants to know this too, and the decorations are far away.
        if let Some(said) = decorations.get(&i.result) {
            out.push_str(said);
        }
        out.push('\n');
    }
    Ok(out)
}

/// Writes a heading when an instruction begins another section than the one before.
fn begin_section(i: &Inst, names: &Friendly, last: &mut &'static str, out: &mut Text) {
    let section = match i.name {
        "Function" => {
            let _ = writeln!(out, "\n; Function {}", names.get(i.result));
            *last = "Function";
            return;
        }
        _ if *last == "Function" => return,
        "String" | "Source" | "SourceContinued" | "SourceExtension" | "Name" | "MemberName"
        | "ModuleProcessed" => "Debug Information",
        n if n.contains("Decorat") => "Annotations",
        "Variable" | "Undef" | "ExtInst" => "Types, variables and constants",
        n if n.starts_with("Type") || n.contains("Constant") => "Types, variables and constants",
        _ => return,
    };
    if section != *last {
        let _ = writeln!(out, "\n; {section}");
        *last = section;
    }
}

fn header(words: &[u32], out: &mut Text) {
    let (version, generator) = (words[1], words[2]);
    let _ = writeln!(out, "; SPIR-V");
    let _ = writeln!(
        out,
        "; Version: {}.{}",
        version >> 16 & 0xff,
        version >> 8 & 0xff
    );
    let _ = write!(out, "; Generator: ");
    let _ = match generator_name(generator >> 16) {
        Some(n) => write!(out, "{n}"),
        None => write!(out, "Unknown({})", generator >> 16),
    };
    let _ = writeln!(out, "; {}", generator & 0xffff);
    let _ = writeln!(out, "; Bound: {}", words[3]);
    let _ = writeln!(out, "; Schema: {}", words[4]);
}

/// The tools that Khronos has given a number to.
fn generator_name(n: u32) -> Option<&'static str> {
    Some(match n {
        0 => "Khronos",
        1 => "LunarG",
        2 => "Valve",
        3 => "Codeplay",
        4 => "NVIDIA",
        5 => "ARM",
        6 => "Khronos LLVM/SPIR-V Translator",
        7 => "Khronos SPIR-V Tools Assembler",
        8 => "Khronos Glslang Reference Front End",
        9 => "Qualcomm",
        10 => "AMD",
        11 => "Intel",
        12 => "Imagination",
        13 => "Google Shaderc over Glslang",
        14 => "Google spiregg",
        15 => "Google rspirv",
        16 => "X-LEGEND Mesa3D GLSL-IR/SPIR-V Translator",
        17 => "Khronos SPIR-V Tools Linker",
        18 => "Wine VKD3D Shader Compiler",
        19 => "Tellusim Clay Shader Compiler",
        20 => "W3C WebGPU Group WHLSL Shader Translator",
        21 => "Google Clspv",
        22 => "LLVM MLIR SPIR-V Serializer",
        23 => "Google Tint Compiler",
        24 => "Google ANGLE Shader Compiler",
        25 => "Netease Games Messiah Shader Compiler",
        26 => "Xenia Xenia Emulator Microcode Translator",
        27 => "Embark Studios Rust GPU Compiler Backend",
        28 => "gfx-rs community Naga",
        29 => "Mikkosoft Productions MSP Shader Compiler",
        30 => "SpvGenTwo community SpvGenTwo SPIR-V IR Tools",
        31 => "Google Skia SkSL",
        32 => "TornadoVM Beehive SPIRV Toolkit",
        33 => "DragonJoker ShaderWriter",
        34 => "Rayan Hatout SPIRVSmith",
        35 => "Saarland University Shady",
        36 => "Taichi Graphics Taichi",
        37 => "heroseh Hero C Compiler",
        38 => "Meta SparkSL",
        39 => "SirLynix Nazara ShaderLang Compiler",
        40 => "Khronos Slang Compiler",
        41 => "Zig Software Foundation Zig Compiler",
        42 => "Rendong Liang spq",
        43 => "LLVM LLVM SPIR-V Backend",
        44 => "Robert Konrad Kongruent",
        45 => "Kitsunebi Games Nuvk SPIR-V Emitter and DLSL compiler",
        46 => "Nintendo",
        47 => "ARM",
        48 => "Goopax",
        49 => "Icyllis Milica Arc3D Shader Compiler",
        50 => "Isochron Pred",
        51 => "apilatosba Apila Jai Compiler",
        _ => return None,
    })
}

fn operand(i: &Inst, o: &Operand, names: &Friendly, out: &mut Text) {
    let word = i.words[o.at as usize];
    match o.kind {
        kind::IdResultType | kind::IdRef | kind::IdScope | kind::IdMemorySemantics => {
            let _ = write!(out, "%{}", names.get(word));
        }
        kind::LiteralInteger => _ = write!(out, "{word}"),
        kind::LiteralFloat => float(out, word as u64, 32, None),
        kind::LiteralContextDependentNumber => number(i, o, out),
        kind::LiteralString => {
            out.push('"');
            for c in i.text(o).chars() {
                if c == '"' || c == '\\' {
                    out.push('\\');
                }
                out.push(c);
            }
            out.push('"');
        }
        kind::LiteralExtInstInteger => match spirv::ext_row(i.set, word) {
            Some(r) => out.push_str(r.name),
            None => _ = write!(out, "{word}"),
        },
        kind::LiteralSpecConstantOpInteger => {
            out.push_str(spirv::op_row(word).map_or("", |r| r.name));
        }
        k if spirv::is_mask(k) && word != 0 => {
            let mut separator = "";
            for bit in (0..32).map(|b| 1 << b).filter(|b| word & b != 0) {
                out.push_str(separator);
                out.push_str(spirv::enum_row(k, bit).map_or("", |r| r.name));
                separator = "|";
            }
        }
        k => out.push_str(spirv::enum_row(k, word).map_or("", |r| r.name)),
    }
}

fn number(i: &Inst, o: &Operand, out: &mut Text) {
    let at = o.at as usize;
    // Only one and two words are written, like in SPIRV-Tools.
    let bits = match i.words[at..at + o.len as usize] {
        [w] => w as u64,
        [low, high] => low as u64 | (high as u64) << 32,
        _ => return,
    };
    let _ = match (o.number, o.len) {
        (Some(Number::Int { signed: true, .. }), 1) => write!(out, "{}", bits as u32 as i32),
        (Some(Number::Int { signed: true, .. }), _) => write!(out, "{}", bits as i64),
        (Some(Number::Int { signed: false, .. }), _) => write!(out, "{bits}"),
        (
            Some(Number::Float {
                bits: size,
                encoding,
            }),
            _,
        ) => {
            float(out, bits, size, encoding);
            Ok(())
        }
        (None, _) => Ok(()),
    };
}

/// 32 and 64 bits are decimal with enough digits to read the same value back. All others are hexadecimal.
fn float(out: &mut Text, bits: u64, size: u32, encoding: Option<u32>) {
    let x = f64::from_bits(bits);
    let y = f32::from_bits(bits as u32);
    match size {
        64 if x == 0.0 || x.is_normal() => decimal(out, &text!("{x:.16e}"), 17),
        32 if y == 0.0 || y.is_normal() => decimal(out, &text!("{y:.8e}"), 9),
        _ => hex_float(out, bits, Number::float_parts(size, encoding)),
    }
}

/// Turns `d.ddde±x` into what `%g` of C prints for that many digits.
fn decimal(out: &mut Text, scientific: &str, digits: i32) {
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let mantissa = match mantissa.strip_prefix('-') {
        Some(m) => {
            out.push('-');
            m
        }
        None => mantissa,
    };
    let trimmed = mantissa.trim_end_matches('0').trim_end_matches('.');
    if exponent < -4 || exponent >= digits {
        let sign = if exponent < 0 { '-' } else { '+' };
        let _ = write!(out, "{trimmed}e{sign}{:02}", exponent.abs());
        return;
    }
    let all = trimmed.bytes().filter(|&c| c != b'.');
    if exponent < 0 {
        out.push_str("0.");
        for _ in 1..-exponent {
            out.push('0');
        }
        all.for_each(|c| out.push(c as char));
        return;
    }
    let whole = exponent as usize + 1;
    let mut count = 0;
    for c in all {
        if count == whole {
            out.push('.');
        }
        out.push(c as char);
        count += 1;
    }
    for _ in count..whole {
        out.push('0');
    }
}

/// `0x1.8p+0` for a float with the given number of bits in its exponent and its fraction.
fn hex_float(out: &mut Text, bits: u64, (exponent_bits, fraction_bits): (u32, u32)) {
    if bits >> (exponent_bits + fraction_bits) & 1 != 0 {
        out.push('-');
    }
    let biased = bits >> fraction_bits & ((1 << exponent_bits) - 1);
    let mut fraction = bits & ((1 << fraction_bits) - 1);
    let mut exponent = biased as i32 - ((1 << (exponent_bits - 1)) - 1);
    let zero = biased == 0 && fraction == 0;
    if zero {
        exponent = 0;
    } else if biased == 0 {
        // A denormal number is written with a leading 1 like the others.
        let shift = fraction_bits - (63 - fraction.leading_zeros());
        fraction = fraction << shift & ((1 << fraction_bits) - 1);
        exponent = exponent + 1 - shift as i32;
    }
    let _ = write!(out, "0x{}", !zero as u32);
    let mut nibbles = fraction_bits.div_ceil(4);
    fraction <<= nibbles * 4 - fraction_bits;
    while nibbles > 0 && fraction & 0xf == 0 {
        fraction >>= 4;
        nibbles -= 1;
    }
    if nibbles > 0 {
        let _ = write!(out, ".{fraction:0width$x}", width = nibbles as usize);
    }
    let _ = write!(out, "p{exponent:+}");
}

/// Names for ids: that of `OpName`, or one that tells what the id is.
#[derive(Default)]
struct Friendly {
    names: Map<u32, Text>,
    used: Set<Text>,
    /// The first number to try behind a name that is taken.
    next: Map<Text, u32>,
}

impl Friendly {
    fn get(&self, id: u32) -> Text {
        self.names.get(&id).cloned().unwrap_or(text!("{id}"))
    }
    /// Gives a name to an id that has none yet.
    fn set(&mut self, id: u32, wanted: &str) {
        if self.names.contains_key(&id) {
            return;
        }
        let mut base = Text::new();
        if wanted.len() > 256 {
            let _ = write!(base, "{id}");
        } else if wanted.is_empty() {
            base.push('_');
        }
        // Every byte of a letter outside of ASCII is replaced on its own.
        for b in wanted.bytes().filter(|_| wanted.len() <= 256) {
            let plain = b.is_ascii_alphanumeric() || b == b'_';
            base.push(if plain { b as char } else { '_' });
        }
        let mut name = base.clone();
        while !self.used.insert(name.clone()) {
            let n = self.next.get_or_insert_with(base.clone(), || 0);
            name = text!("{base}_{n}");
            *n += 1;
        }
        self.names.insert(id, name);
    }
    fn see(&mut self, i: &Inst) {
        let Some(first) = i.operands.first() else {
            return;
        };
        let w = i.words;
        let word = |at: usize| w.get(at).copied().unwrap_or(0);
        let id = i.result;
        match i.op {
            op::Name => {
                if let Some(o) = i.operands.get(1) {
                    self.set(word(first.at as usize), &i.text(o));
                }
            }
            op::Decorate => {
                if let Some(o) = i.operands.get(2)
                    && o.kind == kind::BuiltIn
                    && let Some(n) = built_in_name(word(o.at as usize))
                {
                    self.set(w[1], &n);
                }
            }
            op::TypeVoid => self.set(id, "void"),
            op::TypeBool => self.set(id, "bool"),
            op::TypeInt => {
                let sign = if word(3) == 0 { "u" } else { "" };
                let n = match word(2) {
                    8 => text!("{sign}char"),
                    16 => text!("{sign}short"),
                    32 => text!("{sign}int"),
                    64 => text!("{sign}long"),
                    n => text!("{}{n}", if sign.is_empty() { "i" } else { sign }),
                };
                self.set(id, &n);
            }
            op::TypeFloat => {
                let special = w.get(3).and_then(|&e| {
                    Some(match e {
                        fp_encoding::BFloat16KHR => "bfloat16",
                        fp_encoding::Float8E4M3EXT => "fp8e4m3",
                        fp_encoding::Float8E5M2EXT => "fp8e5m2",
                        fp_encoding::Float6E2M3EXT => "fp6e2m3",
                        fp_encoding::Float6E3M2EXT => "fp6e3m2",
                        fp_encoding::Float4E2M1EXT => "fp4e2m1",
                        fp_encoding::Float8UnsignedE8M0EXT => "fp8e8m0",
                        fp_encoding::MXInt8EXT => "mxint8",
                        _ => return None,
                    })
                });
                match (special, word(2)) {
                    (Some(n), _) => self.set(id, n),
                    (None, 16) => self.set(id, "half"),
                    (None, 32) => self.set(id, "float"),
                    (None, 64) => self.set(id, "double"),
                    (None, n) => self.set(id, &text!("fp{n}")),
                }
            }
            op::TypeVector => self.set(id, &text!("v{}{}", word(3), self.get(word(2)))),
            op::TypeMatrix => self.set(id, &text!("mat{}{}", word(3), self.get(word(2)))),
            op::TypeArray => {
                let n = text!("_arr_{}_{}", self.get(word(2)), self.get(word(3)));
                self.set(id, &n);
            }
            op::TypeRuntimeArray => self.set(id, &text!("_runtimearr_{}", self.get(word(2)))),
            op::TypePointer | op::TypeUntypedPointerKHR => {
                let class = spirv::enum_row(kind::StorageClass, word(2)).map_or("", |r| r.name);
                let n = match i.op {
                    op::TypePointer => text!("_ptr_{class}_{}", self.get(word(3))),
                    _ => text!("_ptr_{class}"),
                };
                self.set(id, &n);
            }
            op::TypeOpaque => {
                let n = i.operands.get(1).map(|o| i.text(o)).unwrap_or_default();
                self.set(id, &text!("Opaque_{}", if n.is_empty() { "_" } else { &n }));
            }
            op::TypeEvent => self.set(id, "Event"),
            op::TypeDeviceEvent => self.set(id, "DeviceEvent"),
            op::TypeReserveId => self.set(id, "ReserveId"),
            op::TypeQueue => self.set(id, "Queue"),
            op::TypePipe => {
                let access = i.operands.get(1).map(|o| o.kind);
                let access = access.and_then(|k| spirv::enum_row(k, word(2)));
                self.set(id, &text!("Pipe{}", access.map_or("", |r| r.name)));
            }
            op::TypePipeStorage => self.set(id, "PipeStorage"),
            op::TypeNamedBarrier => self.set(id, "NamedBarrier"),
            op::TypeStruct => self.set(id, &text!("_struct_{id}")),
            op::ConstantTrue => self.set(id, "true"),
            op::ConstantFalse => self.set(id, "false"),
            op::Constant => {
                let mut value = Text::new();
                if let Some(o) = i.operands.get(2) {
                    number(i, o, &mut value);
                }
                let value: Text = value.chars().fold(Text::new(), |mut t, c| {
                    t.push(if c == '-' { 'n' } else { c });
                    t
                });
                self.set(id, &text!("{}_{value}", self.get(i.ty)));
            }
            // The number becomes taken, so that no other id gets it from OpName later.
            _ if id != 0 => self.set(id, &text!("{id}")),
            _ => {}
        }
    }
}

/// The name of a variable that holds a built-in value. Those of GLSL are preferred.
fn built_in_name(value: u32) -> Option<Text> {
    let name = spirv::enum_row(kind::BuiltIn, value)?.name;
    Some(match value {
        0..=29 => {
            let mut n = text!("gl_");
            let (stem, id) = match name.strip_suffix("Id") {
                Some(stem) => (stem, "ID"),
                None => (name, ""),
            };
            match stem.split_once("Workgroup") {
                Some((a, b)) => _ = write!(n, "{a}WorkGroup{b}{id}"),
                None => _ = write!(n, "{stem}{id}"),
            }
            n
        }
        30..=34 | 36..=41 => Text::from(name),
        42 | 43 | 4425 => text!("gl_{name}"),
        4416..=4420 => text!("{name}KHR"),
        _ => return None,
    })
}
