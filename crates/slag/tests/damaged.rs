//! Texts of programs with something wrong in them: `compile_mono` refuses them or makes code that can be read, and never panics.
//!
//! Everything about a text comes from its number, so a number names the same text on every machine.
//! `SLAG_FIRST_PROGRAM` is the first number, and `SLAG_RANDOM_PROGRAMS` says how many follow.
//! With `--nocapture`, the test says how the compiler has ended with them.

use crate::common;
use slag::base::{List, Severity};
use slag::emit::dxil;
use slag::emit::spirv::{self, TextOptions};
use slag::ir::{Lang, Op, Platform};
use slag::{Code, CodeTarget, Limits, Request, Status, Target, compile_mono};
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

struct Dice(u64);

impl Dice {
    fn new(number: u64) -> Dice {
        Dice(number.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16) % n as u64) as usize
    }
    fn one<'a, T: ?Sized>(&mut self, of: &[&'a T]) -> &'a T {
        of[self.below(of.len())]
    }
}

/// A text of `slagc -mono-ir`, and the request that it is for.
struct Whole {
    text: String,
    request: Request,
}

fn request(lang: Lang) -> Request {
    let target = CodeTarget {
        tells_mono: true,
        ..CodeTarget::new(Platform::new(lang))
    };
    Request {
        complete: true,
        experimental: true,
        targets: List::from([Target::Code(target)]),
        // One changed number can ask for an array that fills the memory of the machine.
        limits: Limits {
            bytes_per_session: Some(64 << 20),
            ..Limits::default()
        },
        ..Request::default()
    }
}

/// The texts of the programs of the tests for all languages.
fn wholes() -> Vec<Whole> {
    let mut all = Vec::new();
    for folder in ["programs", "targets", "reflection"] {
        let ask = |file: &str, _: &str| match folder {
            "programs" => common::request_to_run(file),
            _ => common::request(file),
        };
        common::for_all(folder, ask, |files, asked| {
            let mut session = common::session(files);
            for lang in Lang::ALL.into_iter().filter(|l| *l != Lang::Interp) {
                let request = request(lang);
                let answer = session.compile(&Request {
                    modules: asked.modules.clone(),
                    entries: asked.entries.clone(),
                    ..request.clone()
                });
                if let Some(text) = &answer.outputs[0].mono {
                    let text = text.to_string();
                    if text.lines().count() > 1 {
                        all.push(Whole { text, request });
                    }
                }
            }
        });
    }
    all
}

/// What kind of word it is. A word gives way to one of its kind most of the time, because most others only stop the reader.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Value,
    Number,
    Instruction,
    Type,
    Global,
    Other,
}

fn kind(word: &str) -> Kind {
    let rest = word.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    match word.as_bytes() {
        [b'%', ..] => Kind::Value,
        [b'@', ..] => Kind::Global,
        [b'$', ..] => Kind::Type,
        [b'0'..=b'9', ..] | [b'-', b'0'..=b'9', ..] => Kind::Number,
        _ if Op::from_name(word).is_some() => Kind::Instruction,
        _ if matches!(rest, "" | "2" | "3" | "4" | "16" | "64")
            && ["float", "int", "uint", "bool", "half", "double", "void"]
                .iter()
                .any(|t| word.starts_with(t)) =>
        {
            Kind::Type
        }
        _ => Kind::Other,
    }
}

/// The words of a line. The parts of an instruction such as `field.0` are words of their own.
fn words(line: &str) -> Vec<&str> {
    let is_word = |c: char| c.is_alphanumeric() || "_%@$#".contains(c);
    line.split(|c| !is_word(c))
        .filter(|w| !w.is_empty())
        .collect()
}

/// The type behind the last `:` of an instruction.
fn type_of(line: &str) -> Option<&str> {
    let (before, ty) = line.rsplit_once(" : ")?;
    (before.contains(" = ") && !ty.ends_with('{')).then_some(ty)
}

type Words<'a> = BTreeMap<Kind, Vec<&'a str>>;

/// Every word once, so that rare ones come as often as others.
fn sorted<'a>(lines: impl Iterator<Item = &'a str>) -> Words<'a> {
    let mut all: BTreeMap<Kind, BTreeSet<&str>> = BTreeMap::new();
    for w in lines.flat_map(words) {
        all.entry(kind(w)).or_default().insert(w);
    }
    let all = all.into_iter();
    all.map(|(k, w)| (k, w.into_iter().collect())).collect()
}

/// What a text gets from all others.
struct Stock<'a> {
    words: Words<'a>,
    types: Vec<&'a str>,
}

impl<'a> Stock<'a> {
    fn new(all: &'a [Whole]) -> Stock<'a> {
        let lines = || all.iter().flat_map(|w| w.text.lines().skip(1));
        let mut words = sorted(lines());
        let numbers = "0 1 2 3 4 7 16 31 32 64 255 -1 65536 2147483647 2147483648 4294967295";
        words.insert(Kind::Number, numbers.split(' ').collect());
        words.insert(
            Kind::Instruction,
            Op::ALL.iter().map(|o| o.name()).collect(),
        );
        // A struct of another text is not there.
        let types = lines().filter_map(type_of).filter(|t| !t.contains('$'));
        let types: BTreeSet<&str> = types.collect();
        Stock {
            words,
            types: types.into_iter().collect(),
        }
    }
}

/// Changes a few lines of a text, but not the first, which says for which target it is.
fn damage(text: &str, stock: &Stock, dice: &mut Dice) -> String {
    let own = sorted(text.lines().skip(1));
    let own_types: BTreeSet<&str> = text.lines().filter_map(type_of).collect();
    let own_types: Vec<&str> = own_types.into_iter().collect();
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    for _ in 0..1 + dice.below(3) {
        let at = 1 + dice.below(lines.len() - 1);
        let line = lines[at].clone();
        let all = words(&line);
        // Without one of these, only the reader has something to say.
        let is_simple = !line.ends_with('{') && !line.ends_with('}');
        let near = at.saturating_sub(8).max(1);
        let one_type = |dice: &mut Dice| match dice.below(2) == 0 && !own_types.is_empty() {
            true => dice.one(&own_types).to_string(),
            false => dice.one(&stock.types).to_string(),
        };
        match dice.below(12) {
            0 if is_simple && lines.len() > 2 => {
                lines.remove(at);
            }
            1 if is_simple => lines.insert(at, line),
            2 if is_simple => {
                let other = near + dice.below(at + 1 - near);
                let indent = |l: &str| l.len() - l.trim_start().len();
                if indent(&lines[other]) == indent(&line) && !lines[other].ends_with(['{', '}']) {
                    lines.swap(at, other);
                }
            }
            3 | 4 if type_of(&line).is_some() => {
                let start = line.len() - type_of(&line).unwrap().len();
                lines[at] = format!("{}{}", &line[..start], one_type(dice));
            }
            _ if !all.is_empty() => {
                // A value with another name is missing where it is used.
                let old = match line.split_once(" = ") {
                    Some((_, made)) => dice.one(&words(made)),
                    None => dice.one(&all),
                };
                let start = old.as_ptr() as usize - line.as_ptr() as usize;
                let of = match dice.below(20) {
                    0 => Kind::Other,
                    _ => kind(old),
                };
                let new = match of {
                    Kind::Value if dice.below(4) == 0 => {
                        let what = ["zero", "undef"][dice.below(2)];
                        format!("{what}<{}>", one_type(dice))
                    }
                    // One from nearby is more often of use.
                    Kind::Value => {
                        let values = lines[near..at].iter().flat_map(|l| words(l));
                        let mut values: Vec<&str> =
                            values.filter(|w| kind(w) == Kind::Value).collect();
                        values.push(old);
                        dice.one(&values).to_string()
                    }
                    Kind::Number | Kind::Instruction => dice.one(&stock.words[&of]).to_string(),
                    _ if dice.below(8) == 0 => dice.one(&stock.words[&of]).to_string(),
                    _ => dice.one(own.get(&of).unwrap_or(&all)).to_string(),
                };
                lines[at] = format!("{}{new}{}", &line[..start], &line[start + old.len()..]);
            }
            _ => {}
        }
    }
    lines.join("\n")
}

/// How the compiler ends with a text.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum End {
    /// The reader refuses it.
    Unreadable,
    /// The verifier refuses it.
    Broken,
    /// The back half reports something.
    Refused,
    /// There is code.
    Taken,
    /// The back half says that slag has made a mistake.
    Mistake,
    /// There is code that cannot be read.
    Defect,
    Panic,
}

/// Why nobody can read what has been written, which `slagc` finds when somebody asks for a listing.
fn defect(code: &Code) -> Option<String> {
    match code {
        Code::Spirv(words) => spirv::disassemble(words, TextOptions::default())
            .err()
            .map(|why| why.to_string()),
        Code::Dxil(bytes) => {
            let bitcode = dxil::container::bitcode(bytes).unwrap_or_default();
            dxil::read(bitcode).err().map(|why| why.to_string())
        }
        Code::Text(_) => None,
    }
}

/// The end, and the first line of what is said about it.
fn end(text: &str, request: &Request) -> (End, String) {
    let work = || {
        let answer = compile_mono("damaged.mono-ir", text, request);
        let defect = answer.outputs.iter().flat_map(|o| &o.code).find_map(defect);
        (answer, defect)
    };
    let Ok((answer, defect)) = catch_unwind(AssertUnwindSafe(work)) else {
        return (End::Panic, "a panic".into());
    };
    if let Some(why) = defect {
        return (End::Defect, why);
    }
    let mut messages = answer.messages.iter();
    let error = messages.find(|m| m.severity == Severity::Error);
    let said = error.map_or("", |m| m.page.lines().next().unwrap());
    let has = |code: &str| said.starts_with(&format!("error[{code}]"));
    let end = match answer.status {
        _ if has("S0400") => End::Unreadable,
        _ if has("S0401") => End::Broken,
        _ if has("S0002") => End::Mistake,
        Status::Ok => End::Taken,
        _ => End::Refused,
    };
    (end, said.into())
}

fn number(variable: &str, usual: u64) -> u64 {
    std::env::var(variable).map_or(usual, |n| n.parse().expect(variable))
}

#[test]
fn a_damaged_text_never_leads_to_a_panic() {
    let all = wholes();
    let stock = Stock::new(&all);
    // One thread of a WebAssembly machine takes much longer for each.
    let usual = if cfg!(target_family = "wasm") {
        400
    } else {
        4000
    };
    let first = number("SLAG_FIRST_PROGRAM", 1);
    let after = first + number("SLAG_RANDOM_PROGRAMS", usual);
    // A text that ends the whole process stays there, too.
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("damaged");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let next = AtomicU64::new(first);
    let ends: Mutex<BTreeMap<End, u64>> = Mutex::default();
    let wrong: Mutex<BTreeMap<u64, String>> = Mutex::default();
    let work = || {
        loop {
            let n = next.fetch_add(1, Ordering::Relaxed);
            if n >= after {
                break;
            }
            let mut dice = Dice::new(n);
            let whole = &all[dice.below(all.len())];
            let text = damage(&whole.text, &stock, &mut dice);
            let file = folder.join(format!("{n}.mono-ir"));
            std::fs::write(&file, &text).unwrap();
            let (end, said) = end(&text, &whole.request);
            *ends.lock().unwrap().entry(end).or_default() += 1;
            if end < End::Mistake {
                std::fs::remove_file(file).unwrap();
            } else {
                wrong.lock().unwrap().insert(n, said);
            }
        }
    };
    if cfg!(target_family = "wasm") {
        work();
    } else {
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        std::thread::scope(|s| (0..threads).for_each(|_| drop(s.spawn(work))));
    }
    let ends = ends.into_inner().unwrap();
    println!("{} texts: {ends:?}", after - first);
    for (n, said) in wrong.into_inner().unwrap() {
        println!("{}: {said}", folder.join(format!("{n}.mono-ir")).display());
    }
    // Sources can lead to a mistake of slag as well, so a message about one is no failure here.
    assert!(
        !ends.contains_key(&End::Panic) && !ends.contains_key(&End::Defect),
        "the texts are in {folder:?}"
    );
}

/// The front half refuses these types, so no source leads there, and the passes would put rows and structs in the place of numbers.
#[test]
fn factors_that_are_no_numbers_are_refused() {
    let source =
        "struct Factors { float edges[3] : SV_TessFactor; float inside : SV_InsideTessFactor; }
struct Point { float4 place : SV_Position; }
[shader(\"domain\")]
[domain(\"tri\")]
Point surface(Factors f, float3 at : SV_DomainLocation, const OutputPatch<Point, 3> all)
{
    return all[0];
}";
    let mut session = common::session(&[("a.slang", source)]);
    for lang in [Lang::Spirv, Lang::Glsl, Lang::Hlsl, Lang::Dxil] {
        let request = request(lang);
        let answer = session.compile(&Request {
            modules: common::request("a.slang").modules,
            ..request.clone()
        });
        let text = answer.outputs[0].mono.as_ref().unwrap();
        assert_eq!(end(text, &request).0, End::Taken);
        for other in ["float2x3", "float2x3[2]", "$Point[3]"] {
            let changed = text.replace("edges: float[3]", &format!("edges: {other}"));
            let (end, said) = end(&changed, &request);
            assert_eq!(end, End::Broken, "{other} for {}: {said}", lang.name());
            assert!(said.contains("struct Factors: factors are"), "{said}");
        }
    }
}
