//! Random shaders compute the same on a GPU as they do in the interpreter.
//!
//! The programs `metal-run` and `vulkan-run` of the folder `tools` run them. `METAL_RUN` and `VULKAN_RUN` hold their paths, and `VULKAN_DRIVER` those of the drivers, as for the tool that judges conformance.

use crate::compare::passes::{host::Bound, random};
use crate::compare::{
    Kind, Outcome, Place, Shader, compare_all, differences, errors, finish, folder, is_known,
    places,
};
use slag_base::Diags;
use slag_emit::{spirv, text};
use slag_interp::Handle;
use slag_ir::*;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A program that runs a shader with the resources that a plan describes.
struct Machine {
    lang: Lang,
    program: PathBuf,
    driver: Option<PathBuf>,
    /// Begins the names of its files, so that two machines can work at the same time.
    name: String,
    /// Whether this is SwiftShader, which crashes for two things that a shader may do.
    /// One is a variable that holds an address of the device.
    /// The other is an index of a resource that is marked as one that can differ between threads.
    /// SwiftShader then follows the indices of all four lanes, and those of the lanes in which no thread runs lead anywhere.
    is_swiftshader: bool,
}

impl Machine {
    fn metal(program: PathBuf) -> Machine {
        Machine {
            lang: Lang::Metal,
            program,
            driver: None,
            name: "metal".into(),
            is_swiftshader: false,
        }
    }
    fn vulkan(program: PathBuf, driver: PathBuf) -> Machine {
        let mut asked = Command::new(&program);
        let said = said(&asked.arg("--name").arg(&driver).output().unwrap());
        println!("{}: {}", driver.display(), said.trim());
        Machine {
            lang: Lang::Spirv,
            program,
            name: driver.file_stem().unwrap().to_str().unwrap().into(),
            driver: Some(driver),
            is_swiftshader: said.contains("SwiftShader"),
        }
    }

    /// Shaders with everything that this machine can run.
    fn mixed(&self, seed: u64) -> Kind {
        Kind::Mixed(random::Options {
            size: [6, 15, 30][seed as usize % 3],
            functions: 1 + seed as usize % 3,
            resources: seed.is_multiple_of(2),
            shader: true,
            pointers: !self.is_swiftshader,
            marks: !self.is_swiftshader,
            push: true,
            undefined: false,
            lists: [0, 40][(seed / 3 % 2) as usize],
            exact: true,
            ..Default::default()
        })
    }

    /// Short shaders that do little but look for numbers in lists.
    fn lists(&self, seed: u64) -> Kind {
        Kind::Mixed(random::Options {
            size: [4, 8, 12][seed as usize % 3],
            functions: 1,
            shader: true,
            undefined: false,
            lists: 75,
            calls: 4,
            exact: true,
            ..Default::default()
        })
    }

    /// Runs one random shader in the interpreter and on this machine. Gives what is wrong.
    fn compare(&self, seed: u64, kind: Kind) -> Result<Outcome, String> {
        let platform = Platform::new(self.lang);
        // All threads of a random shader write to the same places. The interpreter runs one after the other, but a GPU does not.
        crate::compare::shader(seed, kind, &platform, [1, 1, 1], |shader| {
            let file = folder().join(format!("{}-{}-{seed}", kind.name(), self.name));
            self.run(&file, &platform, &shader).map_err(|why| {
                let file = file.display();
                format!("{file}: {why}\n{}", shader.print())
            })
        })
    }

    /// Leaves its files where the first name says when something is wrong.
    fn run(&self, file: &Path, platform: &Platform, shader: &Shader) -> Result<Outcome, String> {
        let new = &shader.new;
        let code = match self.emit(platform, shader) {
            Ok(code) => code,
            Err(why) if is_known(&why) => return Ok(Outcome::Refused),
            Err(why) => return Err(why),
        };
        let [made, plan] = [self.lang.name(), "plan"].map(|e| file.with_extension(e));
        std::fs::write(&made, &code).unwrap();
        let mut bound = shader.source.bind_target(new);
        let mut lines = Plan::new(&bound);
        match self.lang {
            Lang::Spirv => {
                validate(&made)?;
                lines.vulkan(new, &mut bound, &made);
            }
            _ => lines.metal(new, &mut bound, &made, &String::from_utf8(code).unwrap()),
        }
        std::fs::write(&plan, lines.finish()).unwrap();
        let mut outcome = self.judge(&plan, file, &mut bound, shader);
        if outcome.is_err() && self.lang == Lang::Spirv {
            let code = std::fs::read(&made).unwrap();
            if let Some(other) = without_unrolling(&code) {
                std::fs::write(&made, other).unwrap();
                match self.judge(&plan, file, &mut bound, shader) {
                    Ok(Outcome::Compared) => outcome = Ok(Outcome::Theirs),
                    _ => std::fs::write(&made, code).unwrap(),
                }
            }
        }
        let outcome = outcome?;
        for file in [made, plan] {
            std::fs::remove_file(file).unwrap();
        }
        Ok(outcome)
    }

    /// Runs what a plan says, and compares what that leaves in the buffers with the interpreter.
    fn judge(
        &self,
        plan: &Path,
        file: &Path,
        bound: &mut Bound,
        shader: &Shader,
    ) -> Result<Outcome, String> {
        let mut command = Command::new(&self.program);
        let Some(ran) = finish(command.arg(plan).args(&self.driver), file) else {
            return Err("the shader does not come to an end".into());
        };
        match ran.status.code() {
            Some(0) => {
                let written = String::from_utf8(ran.stdout).unwrap();
                read_back(bound, &written);
                let got = bound.written();
                let floats = shader.floats();
                let mut wrong = differences(&[&shader.wanted], &got, floats);
                if !wrong.is_empty() {
                    // A device can take denormal numbers for zero in some operations and not in others.
                    let flushed = shader.flushed();
                    wrong = differences(&[&shader.wanted, &flushed], &got, floats);
                }
                match wrong.is_empty() {
                    true => Ok(Outcome::Compared),
                    false => Err(wrong),
                }
            }
            // The device does not have what the shader needs.
            Some(4) => Ok(Outcome::Skipped),
            _ => Err(format!("{}\n{}", ran.status, said(&ran))),
        }
    }

    fn emit(&self, platform: &Platform, shader: &Shader) -> Result<Vec<u8>, String> {
        let new = &shader.new;
        let entries: Vec<EntryId> = new.entries.ids().collect();
        let names = shader.source.names;
        let mut diags = Diags::new();
        let code: Option<Vec<u8>> = match self.lang {
            Lang::Spirv => {
                let options = spirv::Options::default();
                let words = spirv::emit(
                    new,
                    platform,
                    &entries,
                    &options,
                    &mut Room::unlimited(),
                    names,
                    &mut diags,
                );
                words.map(|w| w.iter().flat_map(|w| w.to_le_bytes()).collect())
            }
            _ => {
                let options = text::Options::default();
                let text = text::emit(
                    new,
                    platform,
                    &entries,
                    &options,
                    &mut Room::unlimited(),
                    names,
                    &mut diags,
                );
                text.map(|t| t.as_bytes().to_vec())
            }
        };
        code.ok_or_else(|| errors(&diags))
    }
}

fn said(ran: &Output) -> String {
    let all = [&ran.stdout, &ran.stderr].map(|s| String::from_utf8_lossy(s));
    all.concat()
}

/// Asks `spirv-val`, if `SLAG_SPIRV_VAL` names it, because code that is not valid can do anything on a machine.
fn validate(file: &Path) -> Result<(), String> {
    let Some(program) = std::env::var_os("SLAG_SPIRV_VAL") else {
        return Ok(());
    };
    let mut command = Command::new(program);
    command.args(["--target-env", "vulkan1.3", "--scalar-block-layout"]);
    let ran = command.arg(file).output().unwrap();
    match ran.status.success() {
        true => Ok(()),
        false => Err(said(&ran)),
    }
}

/// The same SPIR-V with the request at each loop not to unroll it.
///
/// This request never changes a result, so a machine that is only right with it contradicts itself, and the code is not to blame.
/// But code that reads what nothing has set may have any result, and then it is. So there is nothing for code with an undefined value, or with a variable that starts without one.
fn without_unrolling(code: &[u8]) -> Option<Vec<u8>> {
    const UNDEF: u32 = 1;
    const VARIABLE: u32 = 59;
    const LOOP_MERGE: u32 = 246;
    const DONT_UNROLL: u32 = 2;
    // The storage classes that belong to the shader alone.
    const OWN: [u32; 3] = [4, 6, 7];
    let words = code.as_chunks().0.iter();
    let mut words: Vec<u32> = words.map(|w| u32::from_le_bytes(*w)).collect();
    let (mut at, mut loops) = (5, 0);
    while at < words.len() {
        let (op, len) = (words[at] & 0xffff, words[at] >> 16);
        match op {
            UNDEF => return None,
            VARIABLE if len == 4 && OWN.contains(&words[at + 3]) => return None,
            LOOP_MERGE => {
                words[at + 3] = DONT_UNROLL;
                loops += 1;
            }
            _ => {}
        }
        at += len as usize;
    }
    (loops > 0).then(|| words.iter().flat_map(|w| w.to_le_bytes()).collect())
}

/// Puts what a machine has left in its buffers into those of the interpreter.
fn read_back(bound: &mut Bound, lines: &str) {
    for line in lines.lines() {
        let (name, bytes) = line.split_once(' ').unwrap();
        let handle = Handle(name[1..].parse().unwrap());
        let to = &mut bound.host.buffer_mut(handle).unwrap().bytes;
        // An argument buffer goes on behind the numbers in it.
        let len = to.len();
        to.copy_from_slice(&from_hex(bytes)[..len]);
    }
}

/// The lines that the programs of the folder `tools` read. Each buffer is called `b` and the number of its handle.
struct Plan {
    /// What each buffer contains, by its name.
    buffers: BTreeMap<String, Vec<u8>>,
    /// The places in buffers that hold the address of another one, and the distance behind this address.
    addresses: Vec<(String, u32, String, usize)>,
    job: String,
}

impl Plan {
    fn new(bound: &Bound) -> Plan {
        let mut plan = Plan {
            buffers: BTreeMap::new(),
            addresses: Vec::new(),
            job: String::new(),
        };
        for l in &bound.links {
            let [from, to] = [l.buffer, l.to.0].map(|h| plan.buffer(bound, h));
            plan.addresses.push((from, l.offset as u32, to, l.to.1));
        }
        plan
    }
    /// Notes a buffer of the interpreter and gives its name.
    fn buffer(&mut self, bound: &Bound, h: Handle) -> String {
        let name = format!("b{}", h.0);
        let bytes = || bound.host.buffer(h).unwrap().bytes.to_vec();
        self.buffers.entry(name.clone()).or_insert_with(bytes);
        name
    }
    fn vulkan(&mut self, m: &Module<Target>, bound: &mut Bound, file: &Path) {
        writeln!(self.job, "program p {}\ncompute j p 1 1 1", file.display()).unwrap();
        for p in places(m, bound) {
            let name = self.buffer(bound, p.handle);
            let b = m.globals[p.global].bindings.first().unwrap();
            match b.class {
                BindClass::PushConstant => writeln!(self.job, "push j {name}"),
                _ => writeln!(self.job, "set j {} {} {} {name}", b.set, b.index, p.element),
            }
            .unwrap();
        }
    }
    fn metal(&mut self, m: &Module<Target>, bound: &mut Bound, file: &Path, text: &str) {
        let function = text.split("[[kernel]] void ").nth(1).unwrap();
        let function = function.split('(').next().unwrap();
        let file = file.display();
        writeln!(
            self.job,
            "program p {file} safe\ncompute j p {function} 1 1 1 1 1 1"
        )
        .unwrap();
        // The buffers by the way to them. All but the last step lead through argument buffers, which can have numbers in them too.
        let mut ways = BTreeMap::new();
        for p in places(m, bound) {
            ways.insert(way(m, &p), self.buffer(bound, p.handle));
        }
        for way in ways.keys().cloned().collect::<Vec<_>>() {
            for n in 1..way.len() {
                let count = ways.len();
                let new = || format!("a{count}");
                let outer = ways.entry(way[..n].to_vec()).or_insert_with(new);
                let bytes = self.buffers.entry(outer.clone()).or_default();
                bytes.resize(bytes.len().max(way[n] as usize + 8), 0);
            }
        }
        for (way, name) in &ways {
            match way.split_last() {
                Some((at, [])) => writeln!(self.job, "set j c {at} {name}").unwrap(),
                Some((&at, outer)) => {
                    let outer = ways[outer].clone();
                    self.addresses.push((outer, at, name.clone(), 0));
                }
                None => unreachable!("every buffer has a number"),
            }
        }
    }
    fn finish(self) -> String {
        let mut out = String::new();
        for (name, bytes) in &self.buffers {
            write!(out, "buffer {name} {} ", bytes.len()).unwrap();
            for b in bytes {
                write!(out, "{b:02x}").unwrap();
            }
            out.push('\n');
        }
        for (from, at, to, distance) in &self.addresses {
            writeln!(out, "address {from} {at} {to} {distance}").unwrap();
        }
        out.push_str(&self.job);
        out.push_str("run j\n");
        for name in self.buffers.keys().filter(|n| n.starts_with('b')) {
            writeln!(out, "show {name}").unwrap();
        }
        out
    }
}

/// How a function of MSL finds a buffer: the number of a parameter, and then the place of a pointer in each argument buffer on the way.
fn way(m: &Module<Target>, p: &Place) -> Vec<u32> {
    let g = &m.globals[p.global];
    let mut steps: Vec<_> = (g.bindings.iter())
        .filter(|b| b.class == BindClass::MetalBuffer)
        .map(|b| (b.set, b.index))
        .collect();
    steps.sort();
    let mut way: Vec<u32> = steps.into_iter().map(|(_, at)| at).collect();
    let is_inside = way.len() > 1;
    *way.last_mut().unwrap() += match is_inside {
        true => offset(m, g.ty, p.element),
        false => p.element,
    };
    way
}

/// The place of one of the resources in an array of them, counted in bytes.
fn offset(m: &Module<Target>, ty: TypeId, element: u32) -> u32 {
    const HANDLE: u32 = 8;
    let Type::Array { elem, stride, .. } = m.ty(ty) else {
        return 0;
    };
    let mut inside = 1;
    let mut part = elem;
    while let Type::Array { elem, len, .. } = m.ty(part) {
        (part, inside) = (elem, inside * len);
    }
    let step = match stride {
        0 => inside * HANDLE,
        stride => stride,
    };
    element / inside * step + offset(m, elem, element % inside)
}

fn from_hex(text: &str) -> Vec<u8> {
    let digits = text.as_bytes().chunks(2);
    let byte = |d: &[u8]| u8::from_str_radix(std::str::from_utf8(d).unwrap(), 16).unwrap();
    digits.map(byte).collect()
}

/// The machines that the environment names a program for.
fn metal() -> Option<Machine> {
    let program = std::env::var_os("METAL_RUN");
    if program.is_none() {
        println!("skipped: METAL_RUN does not name the program");
    }
    Some(Machine::metal(program?.into()))
}
fn vulkan() -> Vec<Machine> {
    let Some(program) = std::env::var_os("VULKAN_RUN") else {
        println!("skipped: VULKAN_RUN does not name the program");
        return Vec::new();
    };
    let drivers = std::env::var_os("VULKAN_DRIVER").unwrap_or_default();
    let machine = |driver| Machine::vulkan(program.clone().into(), driver);
    std::env::split_paths(&drivers).map(machine).collect()
}

#[test]
fn random_shaders_compute_the_same_on_metal() {
    if let Some(m) = metal() {
        compare_all(|seed| m.compare(seed, m.mixed(seed)));
    }
}

#[test]
fn random_shaders_compute_the_same_on_vulkan() {
    for m in vulkan() {
        compare_all(|seed| m.compare(seed, m.mixed(seed)));
    }
}

#[test]
fn numbers_in_lists_are_the_same_on_metal() {
    if let Some(m) = metal() {
        compare_all(|seed| m.compare(seed, m.lists(seed)));
    }
}

#[test]
fn numbers_in_lists_are_the_same_on_vulkan() {
    for m in vulkan() {
        compare_all(|seed| m.compare(seed, m.lists(seed)));
    }
}

#[test]
fn integers_near_the_ends_of_their_types_are_the_same_on_metal() {
    if let Some(m) = metal() {
        compare_all(|seed| m.compare(seed, Kind::Edges));
    }
}

#[test]
fn integers_near_the_ends_of_their_types_are_the_same_on_vulkan() {
    for m in vulkan() {
        compare_all(|seed| m.compare(seed, Kind::Edges));
    }
}

#[test]
fn loops_of_all_threads_are_the_same_on_metal() {
    if let Some(m) = metal() {
        compare_all(|seed| m.compare(seed, Kind::Loops));
    }
}

#[test]
fn loops_of_all_threads_are_the_same_on_vulkan() {
    for m in vulkan() {
        compare_all(|seed| m.compare(seed, Kind::Loops));
    }
}
