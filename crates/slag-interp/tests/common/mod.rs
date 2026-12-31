//! Runs shaders written as IR text and compares what they leave in their buffers.

use slag_base::{List, Meter, Names, Shared};
use slag_interp::*;
use slag_ir::{Expanded, Mono, Scalar, parse_ok};

/// What a parameter is bound to.
#[derive(Clone)]
pub enum Bind {
    Buffer(Vec<u8>),
    /// A buffer that holds handles, each at an offset.
    Block(Vec<u8>, Vec<(usize, Bind)>),
    Image(Image),
    Sampler(Sampler),
    Both(Image, Sampler),
    /// The memory of the parameter itself.
    Data(Vec<u8>),
    /// The same with a size and handles, each at an offset.
    Handles(usize, Vec<(usize, Bind)>),
}

pub struct Out {
    pub host: Host,
    pub report: Report,
    handles: Vec<(String, Handle)>,
}

pub fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

pub fn floats(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// A buffer full of zeros.
pub fn room(words: usize) -> Bind {
    Bind::Buffer(vec![0; words * 4])
}

pub fn words(values: &[u32]) -> Bind {
    Bind::Buffer(bytes(values))
}

impl Out {
    pub fn handle(&self, name: &str) -> Handle {
        self.handles.iter().find(|h| h.0 == name).unwrap().1
    }
    pub fn bytes(&self, name: &str) -> &[u8] {
        &self.host.buffer(self.handle(name)).unwrap().bytes
    }
    pub fn words(&self, name: &str) -> Vec<u32> {
        let (words, _) = self.bytes(name).as_chunks();
        words.iter().map(|w| u32::from_le_bytes(*w)).collect()
    }
    pub fn floats(&self, name: &str) -> Vec<f32> {
        self.words(name).into_iter().map(f32::from_bits).collect()
    }
}

pub const ORDERS: [Order; 4] = [
    Order {
        reversed: false,
        by_wave: false,
    },
    Order {
        reversed: true,
        by_wave: false,
    },
    Order {
        reversed: false,
        by_wave: true,
    },
    Order {
        reversed: true,
        by_wave: true,
    },
];

fn add(host: &mut Host, bind: &Bind) -> Handle {
    match bind {
        Bind::Buffer(b) => host.add_buffer(b),
        Bind::Block(b, inner) => {
            let mut b = b.clone();
            for (at, bind) in inner {
                let handle = add(host, bind).0.to_le_bytes();
                b[*at..*at + 8].copy_from_slice(&handle);
            }
            host.add_buffer(&b)
        }
        Bind::Image(i) => host.add_image(i.clone()),
        Bind::Sampler(s) => host.add_sampler(*s),
        Bind::Both(i, s) => {
            let image = host.add_image(i.clone());
            image.with_sampler(host.add_sampler(*s))
        }
        Bind::Data(_) | Bind::Handles(..) => Handle::default(),
    }
}

pub fn set_up<P: Expanded>(
    p: &Program<P>,
    binds: &[(&str, Bind)],
) -> (Host, Vec<(String, Handle)>) {
    let mut host = Host::new();
    let mut handles = Vec::new();
    for (name, bind) in binds {
        let g = p
            .param(name)
            .unwrap_or_else(|| panic!("no parameter {name}"));
        let h = add(&mut host, bind);
        match bind {
            Bind::Data(d) => host.set(g, 0, d),
            Bind::Handles(size, inner) => {
                host.set(g, 0, &vec![0; *size]);
                for (at, bind) in inner {
                    let h = add(&mut host, bind);
                    host.bind(g, *at, h);
                }
            }
            _ => host.bind(g, 0, h),
        }
        handles.push((name.to_string(), h));
    }
    (host, handles)
}

/// Runs entry point `main` with these options.
pub fn run_as<P: Expanded>(
    ir: &str,
    groups: [u32; 3],
    binds: &[(&str, Bind)],
    options: &Options,
) -> Result<Out, Fault> {
    let mut names = Names::new();
    let module = parse_ok::<P>(ir, &mut names);
    let division = Division::own(&module);
    let program = Program::for_waves(
        &module,
        &names,
        Shared::new(Memory::own(&module)?),
        division,
        options.wave,
    )?;
    let entry = program.entry("main").expect("an entry point 'main'");
    let (mut host, handles) = set_up(&program, binds);
    let mut meter = Meter::unlimited();
    meter.begin_request(Some(1 << 24));
    let report = dispatch(&program, entry, groups, &mut host, options, &mut meter)?;
    Ok(Out {
        host,
        report,
        handles,
    })
}

/// Runs entry point `main` in every order. The buffer `out` and what was printed have to be the same in all of them.
pub fn run(ir: &str, groups: [u32; 3], binds: &[(&str, Bind)]) -> Out {
    let mut first: Option<Out> = None;
    for order in ORDERS {
        let options = Options {
            order,
            wave: 4,
            ..Options::default()
        };
        let out =
            run_as::<Mono>(ir, groups, binds, &options).unwrap_or_else(|e| panic!("{e:?}\n{ir}"));
        match &first {
            Some(f) => {
                assert_eq!(f.words("out"), out.words("out"), "{order:?} differs");
                assert_eq!(
                    f.report.text, out.report.text,
                    "{order:?} prints something else"
                );
            }
            None => first = Some(out),
        }
    }
    first.unwrap()
}

/// The scalar that the name of a type starts with, and how wide it is in memory.
pub fn scalar_of(ty: &str) -> Scalar {
    let ty = ty.trim();
    *Scalar::ALL
        .iter()
        .filter(|s| ty.starts_with(s.name()))
        .max_by_key(|s| s.name().len())
        .unwrap_or_else(|| panic!("no scalar in '{ty}'"))
}

/// Reads a number as it is written in the tables: decimal, `inf`, `nan`, or the bits as `0x`.
pub fn bits_of(s: Scalar, text: &str) -> u64 {
    if let Some(hex) = text.strip_prefix("0x") {
        return u64::from_str_radix(hex, 16).unwrap();
    }
    match s {
        Scalar::Bool => text.parse::<bool>().unwrap() as u64,
        Scalar::F32 => match text {
            "nan" => 0x7fc0_0000,
            t => t.parse::<f32>().unwrap().to_bits() as u64,
        },
        Scalar::F64 => match text {
            "nan" => 0x7ff8 << 48,
            t => t.parse::<f64>().unwrap().to_bits(),
        },
        Scalar::F16 => match text {
            "nan" => 0x7e00,
            t => slag_base::float::to_f16_bits(t.parse().unwrap()) as u64,
        },
        s if s.is_signed() => s.wrap(text.parse::<i64>().unwrap() as u64),
        s => s.wrap(text.parse::<u64>().unwrap()),
    }
}

pub fn show(s: Scalar, bits: u64) -> String {
    let own = bits & (u64::MAX >> (64 - s.bits()));
    match s {
        Scalar::Bool => (bits != 0).to_string(),
        Scalar::F16 => format!(
            "{:?} (0x{own:x})",
            slag_base::float::from_f16_bits(own as u16)
        ),
        Scalar::F32 => format!("{:?} (0x{own:x})", f32::from_bits(own as u32)),
        Scalar::F64 => format!("{:?} (0x{own:x})", f64::from_bits(own)),
        s if s.is_signed() => (bits as i64).to_string(),
        _ => bits.to_string(),
    }
}

/// The largest value in the tables: a 4x4 matrix of doubles.
const PLACE: usize = 128;

/// Runs a table of instructions. A line is an instruction as in the IR text with its result after `=`; two results are separated by `;`.
pub fn table(lines: &str) {
    let lines: Vec<&str> = lines
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("//"))
        .collect();
    let mut body = String::new();
    let (mut value, mut at) = (1, 0);
    let mut expected = Vec::new();
    for line in &lines {
        let (inst, results) = line
            .rsplit_once(" = ")
            .unwrap_or_else(|| panic!("no result in: {line}"));
        let types = inst.rsplit_once(" : ").unwrap().1;
        let types: Vec<&str> = types.split(", ").collect();
        let names: Vec<String> = (0..types.len())
            .map(|k| format!("%{}", value + k))
            .collect();
        body += &format!("  {} = {inst}\n", names.join(", "));
        value += types.len();
        for ((ty, name), result) in types.iter().zip(&names).zip(results.split(';')) {
            body += &format!("  byte_store %0, uint({at}), {name}\n");
            let s = scalar_of(ty);
            let numbers: Vec<u64> = result.split_whitespace().map(|t| bits_of(s, t)).collect();
            expected.push((*line, at, s, numbers));
            at += PLACE;
        }
    }
    let ir = format!(
        "param @out: bytes<rw> in handle\nfn f() -> void {{\n  %0 = load @out : bytes<rw>\n{body}  return\n}}\nentry compute \"main\" f threads 1 1 1\n"
    );
    let out = run(&ir, [1; 3], &[("out", Bind::Buffer(vec![0xee; at]))]);
    let bytes = out.bytes("out");
    let mut wrong = String::new();
    for (line, at, s, numbers) in expected {
        // A `bool` in a raw buffer is a word.
        let size = match s {
            Scalar::Bool => 4,
            s => s.bits().div_ceil(8) as usize,
        };
        // One more than expected, to notice results that are too long.
        let got: Vec<u64> = (0..numbers.len())
            .map(|k| {
                let mut word = [0; 8];
                word[..size].copy_from_slice(&bytes[at + k * size..][..size]);
                s.wrap(u64::from_le_bytes(word))
            })
            .collect();
        let after = bytes.get(at + numbers.len() * size);
        if got != numbers || (after != Some(&0xee) && numbers.len() * size < PLACE) {
            let got: Vec<String> = got.iter().map(|&v| show(s, v)).collect();
            wrong += &format!("{line}\n    got {}\n", got.join(" "));
        }
    }
    assert!(wrong.is_empty(), "\n{wrong}");
}

pub fn list<T: Clone>(items: &[T]) -> List<T> {
    List::from(items)
}
