//! Compares the derivatives of random programs with differences between nearby values.
//!
//! Every program computes one number from three. Forward and reverse derivatives have to agree with each other,
//! and with `(f(x + h) - f(x - h)) / 2h`, which needs no derivative at all.
//! How much this changes with twice the `h` says how exact it is.
//! `SLAG_FIRST_PROGRAM` is the first number, and `SLAG_RANDOM_PROGRAMS` says how many follow.

use slag::ir::{Lang, Platform};
use slag::{Code, CodeTarget, Target};
use std::fmt::Write;

/// The next number depends only on the ones before, so that every machine makes the same programs.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
    fn pick<'a, T>(&mut self, all: &'a [T]) -> &'a T {
        &all[self.below(all.len() as u64) as usize]
    }
    fn constant(&mut self) -> String {
        format!("{}.{}", self.below(2), 1 + self.below(9))
    }
}

/// A function that later ones can call.
#[derive(Clone)]
struct Function {
    name: String,
    /// One letter for each parameter: `r` for a number, `s` for a struct, `i` for `inout` and `o` for `out` numbers, `t` for an `inout` struct.
    params: String,
    /// `r` or `s`, or `v` for no result.
    result: char,
}

struct Generator {
    rng: Rng,
    out: String,
    functions: Vec<Function>,
    indent: usize,
    /// Variables that can be read and written, and integers that can be read.
    numbers: Vec<String>,
    structs: Vec<String>,
    arrays: Vec<String>,
    integers: Vec<String>,
    names: usize,
    /// Around the place that is being written.
    loops: usize,
    in_switch: bool,
    /// What the function gives back.
    result: char,
    /// How many statements may still be written.
    budget: usize,
}

impl Generator {
    fn new(seed: u64) -> Generator {
        Generator {
            rng: Rng(seed),
            out: String::from(HEAD),
            functions: Vec::new(),
            indent: 0,
            numbers: Vec::new(),
            structs: Vec::new(),
            arrays: Vec::new(),
            integers: Vec::new(),
            names: 0,
            loops: 0,
            in_switch: false,
            result: 'r',
            budget: 0,
        }
    }
    fn line(&mut self, text: &str) {
        let _ = writeln!(self.out, "{:1$}{text}", "", self.indent * 4);
    }
    fn open(&mut self, text: &str) {
        self.line(&format!("{text} {{"));
        self.indent += 1;
    }
    fn close(&mut self) {
        self.indent -= 1;
        self.line("}");
    }
    fn new_name(&mut self, start: &str) -> String {
        self.names += 1;
        format!("{start}{}", self.names)
    }

    // Expressions. Their values stay small, and they have derivatives almost everywhere.

    /// Where a number can be read and written.
    fn place(&mut self) -> String {
        match self.rng.below(6) {
            0 if !self.structs.is_empty() => {
                let s = self.rng.pick(&self.structs).clone();
                format!(
                    "{s}.{}",
                    self.rng.pick(&["a", "b.x", "b.y", "c[0]", "c[1]"])
                )
            }
            1 if !self.arrays.is_empty() => {
                let a = self.rng.pick(&self.arrays).clone();
                let i = self.index();
                format!("{a}[{i}]")
            }
            _ => self.rng.pick(&self.numbers).clone(),
        }
    }
    fn index(&mut self) -> String {
        match self.integers.is_empty() || self.rng.chance(50) {
            true => format!("{}", self.rng.below(3)),
            false => format!("({} % 3)", self.rng.pick(&self.integers)),
        }
    }
    fn condition(&mut self) -> String {
        if !self.integers.is_empty() && self.rng.chance(50) {
            let i = self.rng.pick(&self.integers).clone();
            return format!("{i} % {} == {}", 2 + self.rng.below(2), self.rng.below(2));
        }
        let (a, c) = (self.number(1), self.rng.constant());
        format!("{a} {} {c}", self.rng.pick(&["<", ">"]))
    }
    fn number(&mut self, depth: u32) -> String {
        if depth == 0 || self.rng.chance(15) {
            return match self.rng.below(8) {
                0 => self.rng.constant(),
                1 if !self.integers.is_empty() => {
                    format!("R({})", self.rng.pick(&self.integers))
                }
                _ => self.place(),
            };
        }
        let kind = self.rng.below(16);
        let a = self.number(depth - 1);
        let mut b = || self.number(depth - 1);
        match kind {
            0 | 1 => format!("({a} + {})", b()),
            2 => format!("({a} - {})", b()),
            3 | 4 => format!("sin({a}) * {}", b()),
            5 => format!("({a} / (1.5 + cos({})))", b()),
            // The derivative of `tanh` divides by a value that grows without limits.
            6 => format!("tanh(sin({a}) * sin({}))", b()),
            7 => format!("exp(-abs({a}))"),
            8 => format!("sqrt(1 + {a} * {a})"),
            9 => format!("max({a}, {})", b()),
            10 => format!("(-{a})"),
            11 => format!("dot(R2({a}, 0.5), R2({}, {a}))", b()),
            12 => {
                let c = self.condition();
                format!("({c} ? {a} : {})", self.number(depth - 1))
            }
            _ => self.call('r', depth).unwrap_or(a),
        }
    }
    fn structure(&mut self, depth: u32) -> String {
        match self.rng.below(3) {
            0 if !self.structs.is_empty() => self.rng.pick(&self.structs).clone(),
            1 if depth > 0 => match self.call('s', depth) {
                Some(c) => c,
                None => self.structure(0),
            },
            _ => {
                let (a, b, c) = (self.number(depth), self.number(0), self.number(0));
                format!("make({a}, {b}, {c}, {})", self.rng.below(4))
            }
        }
    }
    /// A call of a function that writes to none of its arguments.
    fn call(&mut self, result: char, depth: u32) -> Option<String> {
        let is_pure = |f: &&Function| f.result == result && !f.params.contains(WRITTEN);
        let all: Vec<Function> = self.functions.iter().filter(is_pure).cloned().collect();
        // Loops around calls of functions with loops take long.
        if all.is_empty() || self.loops > 1 {
            return None;
        }
        let f = self.rng.pick(&all).clone();
        Some(self.call_of(&f, depth))
    }
    fn call_of(&mut self, f: &Function, depth: u32) -> String {
        let mut used: Vec<String> = Vec::new();
        let args: Vec<String> = f
            .params
            .chars()
            .map(|p| match p {
                'r' => self.number(depth.saturating_sub(1)),
                's' => self.structure(depth.saturating_sub(1)),
                _ => {
                    // Two arguments must not be the same variable, because then the order of writing matters.
                    let all = if p == 't' {
                        &self.structs
                    } else {
                        &self.numbers
                    };
                    let free: Vec<&String> = all.iter().filter(|n| !used.contains(n)).collect();
                    let n = self.rng.pick(&free).to_string();
                    used.push(n.clone());
                    n
                }
            })
            .collect();
        format!("{}({})", f.name, args.join(", "))
    }

    // Statements.

    fn statements(&mut self, most: u64) {
        let known = (
            self.numbers.len(),
            self.structs.len(),
            self.arrays.len(),
            self.integers.len(),
        );
        for _ in 0..1 + self.rng.below(most) {
            if self.budget == 0 {
                break;
            }
            self.budget -= 1;
            self.statement();
        }
        self.numbers.truncate(known.0);
        self.structs.truncate(known.1);
        self.arrays.truncate(known.2);
        self.integers.truncate(known.3);
    }
    fn statement(&mut self) {
        let is_nested = self.indent > 3;
        match self.rng.below(20) {
            0 | 1 => {
                let (n, e) = (self.new_name("v"), self.number(2));
                self.line(&format!("R {n} = {e};"));
                self.numbers.push(n);
            }
            2 => {
                let (n, e) = (self.new_name("s"), self.structure(2));
                self.line(&format!("S {n} = {e};"));
                self.structs.push(n);
            }
            3 => {
                let items: Vec<String> = (0..3).map(|_| self.number(1)).collect();
                let n = self.new_name("a");
                self.line(&format!("R {n}[3] = {{ {} }};", items.join(", ")));
                self.arrays.push(n);
            }
            4 if !self.structs.is_empty() => {
                let e = self.structure(2);
                let s = self.rng.pick(&self.structs).clone();
                self.line(&format!("{s} = {e};"));
            }
            5 | 6 => {
                let writes = |f: &&Function| f.params.contains(WRITTEN);
                let all: Vec<Function> = self.functions.iter().filter(writes).cloned().collect();
                let has_places = self.numbers.len() > 2 && !self.structs.is_empty();
                if self.loops < 2 && !all.is_empty() && has_places {
                    let f = self.rng.pick(&all).clone();
                    let c = self.call_of(&f, 2);
                    self.line(&format!("{c};"));
                }
            }
            7..=9 if !is_nested => {
                let c = self.condition();
                self.open(&format!("if ({c})"));
                self.statements(3);
                self.leave(35);
                self.close();
                if self.rng.chance(50) {
                    self.open("else");
                    self.statements(3);
                    self.leave(15);
                    self.close();
                }
            }
            10 | 11 if !is_nested && self.loops < 2 => {
                let (n, most) = (self.new_name("i"), 2 + self.rng.below(3));
                self.open(&format!("for (int {n} = 0; {n} < {most}; {n}++)"));
                self.repeat(n);
            }
            12 if !is_nested && self.loops < 2 => {
                let (n, most) = (self.new_name("k"), 1 + self.rng.below(4));
                self.line(&format!("int {n} = 0;"));
                let c = self.condition();
                self.line(&format!("[MaxIters({})]", most + 1));
                match self.rng.chance(50) {
                    true => {
                        self.open(&format!("while ({n} < {most} && {c})"));
                        self.line(&format!("{n}++;"));
                        self.repeat(n);
                    }
                    false => {
                        self.open("do");
                        self.line(&format!("{n}++;"));
                        self.repeat(n.clone());
                        // The condition stands outside of the body.
                        let end = self.out.trim_end().len();
                        self.out.truncate(end);
                        let _ = writeln!(self.out, " while ({n} < {most} && {c});");
                    }
                }
            }
            13 if !is_nested && !self.integers.is_empty() => {
                let i = self.rng.pick(&self.integers).clone();
                self.open(&format!("switch ({i} % 3)"));
                let was = std::mem::replace(&mut self.in_switch, true);
                for label in ["case 0:", "case 1:", "default:"] {
                    self.open(label);
                    self.statements(2);
                    self.leave(15);
                    self.line("break;");
                    self.close();
                }
                self.in_switch = was;
                self.close();
            }
            n => {
                let (p, e) = (self.place(), self.number(3));
                match (n % 3, self.loops > 0) {
                    // Values that only grow would hide the derivatives of everything else.
                    (0, true) => self.line(&format!("{p} = sin({e});")),
                    (0, false) => self.line(&format!("{p} = {e};")),
                    (1, _) => self.line(&format!("{p} += tanh(sin({e}));")),
                    _ => self.line(&format!("{p} *= cos({e});")),
                }
            }
        }
    }
    /// The body of a loop that is already open, until its end.
    fn repeat(&mut self, counter: String) {
        let was = std::mem::replace(&mut self.in_switch, false);
        self.integers.push(counter);
        self.loops += 1;
        self.statements(4);
        self.loops -= 1;
        self.integers.pop();
        self.in_switch = was;
        self.close();
    }
    /// Sometimes a way out of the middle.
    fn leave(&mut self, percent: u64) {
        if !self.rng.chance(percent) {
            return;
        }
        match self.rng.below(3) {
            0 if self.loops > 0 && !self.in_switch => self.line("break;"),
            1 if self.loops > 0 => self.line("continue;"),
            _ => self.give(),
        }
    }
    fn give(&mut self) {
        match self.result {
            'r' => {
                let e = self.number(2);
                self.line(&format!("return {e};"));
            }
            's' => {
                let e = self.structure(2);
                self.line(&format!("return {e};"));
            }
            _ => self.line("return;"),
        }
    }
    fn function(&mut self, name: &str, params: &str, result: char) {
        let text = signature(name, params, result);
        self.body(&text, params, result, &[]);
        self.known(name, params, result);
    }
    fn known(&mut self, name: &str, params: &str, result: char) {
        self.functions.push(Function {
            name: name.into(),
            params: params.into(),
            result,
        });
    }
    /// A function that leaves its work to the method of one of two types behind an interface.
    fn dispatched(&mut self, name: &str, params: &str, result: char) {
        // Otherwise only the arguments of the method have derivatives.
        let is_own = self.rng.chance(60);
        let base = if is_own { " : IDifferentiable" } else { "" };
        let call = signature("call", params, result);
        self.open(&format!("interface I{name}{base}"));
        self.line(&format!("[Differentiable] {call};"));
        let grow = match is_own {
            true => "[Differentiable] [mutating] void grow(R by)",
            false => "[mutating] void grow(R by)",
        };
        self.line(&format!("{grow};"));
        self.close();
        for (i, (ty, fields)) in [("R", vec!["k"]), ("R2", vec!["k.x", "k.y"])]
            .into_iter()
            .enumerate()
        {
            self.open(&format!("struct {name}_{i} : I{name}"));
            self.line(&format!("{ty} k;"));
            if !is_own {
                self.line("[NoDiffThis]");
            }
            self.body(&call, params, result, &fields);
            let by = self.rng.pick(&["k * by", "k + by * 0.5", "sin(k) - by"]);
            self.line(&format!("{grow} {{ k = {by}; }}"));
            self.close();
        }
        self.line("[Differentiable]");
        self.open(&signature(name, params, result));
        let x = format!("p{}", 1 + params.find(['r']).unwrap());
        let k = if is_own { x.as_str() } else { "0.7" };
        self.line(&format!("I{name} o;"));
        let limit = 1 + self.rng.below(8);
        self.line(&format!(
            "if ({x} > 0.{limit}) o = {name}_0(R({k})); else o = {name}_1(R2({k}, 0.3));"
        ));
        if self.rng.chance(60) {
            let by = if is_own { "cos(p1x)" } else { "0.9" }.replace("p1x", &x);
            match self.rng.chance(50) {
                true => self.line(&format!("for (int i = 0; i < 2; i++) o.grow({by});")),
                false => self.line(&format!("o.grow({by});")),
            }
        }
        let args: Vec<String> = (1..=params.len()).map(|i| format!("p{i}")).collect();
        let back = if result == 'v' { "" } else { "return " };
        self.line(&format!("{back}o.call({});", args.join(", ")));
        self.close();
        self.known(name, params, result);
    }
    /// `fields` are further numbers that the function can read.
    fn body(&mut self, text: &str, params: &str, result: char, fields: &[&str]) {
        (self.names, self.budget, self.result) = (0, 14, result);
        self.numbers.clear();
        self.structs.clear();
        self.integers.clear();
        self.arrays.clear();
        for p in params.chars() {
            let n = self.new_name("p");
            match p {
                's' | 't' => self.structs.push(n),
                'o' => {}
                _ => self.numbers.push(n),
            }
        }
        self.line("[Differentiable]");
        self.open(text);
        for f in fields {
            let n = self.new_name("k");
            self.line(&format!("R {n} = {f};"));
            self.numbers.push(n);
        }
        for (i, p) in params.chars().enumerate() {
            if p == 'o' {
                // Nothing may read it before.
                let (n, e) = (format!("p{}", i + 1), self.number(1));
                self.line(&format!("{n} = {e};"));
                self.numbers.push(n);
            }
        }
        // Some variables have to be there for what follows.
        let e = self.number(2);
        self.line(&format!("R v0 = {e};"));
        self.numbers.push("v0".into());
        let known = (self.numbers.len(), self.structs.len());
        self.statements(9);
        self.numbers.truncate(known.0);
        self.structs.truncate(known.1);
        if result != 'v' {
            self.give();
        }
        self.close();
    }
    /// `is_twice` asks for the derivative of a function that computes a derivative itself.
    /// `is_dynamic` puts functions behind interfaces.
    fn program(mut self, is_twice: bool, is_dynamic: bool) -> String {
        for i in 0..self.rng.below(4) {
            let (params, result) = *self.rng.pick(&[
                ("rr", 'r'),
                ("sr", 'r'),
                ("rs", 's'),
                ("ri", 'v'),
                ("rio", 'v'),
                ("srr", 's'),
                ("rt", 'v'),
                ("tri", 'v'),
            ]);
            match is_dynamic && self.rng.chance(70) {
                true => self.dispatched(&format!("f{i}"), params, result),
                false => self.function(&format!("f{i}"), params, result),
            }
        }
        self.function("f", "rrr", 'r');
        self.out += if is_twice { TWICE } else { "" };
        self.out += "void main() {\n";
        for _ in 0..3 {
            // With as many digits as this, no value is exactly where a condition changes.
            let at: Vec<String> = (0..3)
                .map(|_| format!("{}.{:06}", self.rng.below(2), self.rng.below(1_000_000)))
                .collect();
            let _ = writeln!(self.out, "    test({});", at.join(", "));
        }
        self.out += "}\n";
        self.out
            .replace("// TESTS", if is_twice { SLOPE } else { VALUE })
    }
}

/// How a function starts. Its parameters are `p1`, `p2` and so on.
fn signature(name: &str, params: &str, result: char) -> String {
    let list: Vec<String> = params
        .chars()
        .enumerate()
        .map(|(i, p)| match p {
            's' => format!("S p{}", i + 1),
            't' => format!("inout S p{}", i + 1),
            'i' => format!("inout R p{}", i + 1),
            'o' => format!("out R p{}", i + 1),
            _ => format!("R p{}", i + 1),
        })
        .collect();
    let word = match result {
        's' => "S",
        'v' => "void",
        _ => "R",
    };
    format!("{word} {name}({})", list.join(", "))
}

const WRITTEN: [char; 3] = ['i', 'o', 't'];
const HEAD: &str = "
typedef double R;
typedef double2 R2;
struct S : IDifferentiable { R a; R2 b; int n; R c[2]; }
[Differentiable] S make(R a, R x, R y, int n) {
    S s;
    s.a = a; s.b = R2(x, y); s.n = n; s.c[0] = x * y; s.c[1] = a;
    return s;
}
[Differentiable] R f(R x, R y, R z);
// TESTS
";
const VALUE: &str = "#define F f\n#include \"compare.slang\"";
const SLOPE: &str =
    "[Differentiable] R slope(R x, R y, R z);\n#define F slope\n#include \"compare.slang\"";
const TWICE: &str = "[Differentiable]
R slope(R x, R y, R z) {
    return fwd_diff(f)(diffPair(x, 1.0), diffPair(y, 0.5), diffPair(z, -0.25)).d;
}
";
/// Prints the derivatives of `F` for each argument, as computed in the three ways.
const COMPARE: &str = "
void test(R x, R y, R z) {
    const R h = 0.00001;
    var a = diffPair(x); var b = diffPair(y); var c = diffPair(z);
    bwd_diff(F)(a, b, c, 1.0);
    R back[3] = { a.d, b.d, c.d };
    for (int i = 0; i < 3; i++) {
        R dx = i == 0 ? 1.0 : 0.0, dy = i == 1 ? 1.0 : 0.0, dz = i == 2 ? 1.0 : 0.0;
        R forth = fwd_diff(F)(diffPair(x, dx), diffPair(y, dy), diffPair(z, dz)).d;
        R near[2];
        for (int j = 0; j < 2; j++) {
            R d = h * (j + 1);
            R after = F(x + d * dx, y + d * dy, z + d * dz), before = F(x - d * dx, y - d * dy, z - d * dz);
            near[j] = (after - before) / (2 * d);
        }
        printf(\"%.17g %.17g %.17g %.17g\\n\", forth, back[i], near[0], near[1]);
    }
}
";

fn check(seed: u64) {
    let source = Generator::new(seed).program(seed % 4 == 3, seed % 3 == 2);
    let files = [("test.slang", source.as_str()), ("compare.slang", COMPARE)];
    let answer =
        crate::common::session(&files).compile(&crate::common::request_to_run("test.slang"));
    let fail = |why: &str| -> ! { panic!("seed {seed}: {why}\n{source}") };
    if answer.status != slag::Status::Ok {
        let pages = crate::common::pages(&answer);
        // Loops in loops can keep more for the way back than fits into a value of an interface.
        if pages.matches("error[").count() == pages.matches("bytes, such as '__ContextOf").count() {
            return;
        }
        fail(&pages);
    }
    let printed = std::panic::catch_unwind(|| crate::common::run(&answer));
    let printed = printed.unwrap_or_else(|_| fail("it cannot run"));
    for line in printed.lines() {
        let v: Vec<f64> = line.split(' ').map(|n| n.parse().unwrap()).collect();
        let (forth, back, near) = (v[0], v[1], v[2]);
        let size = 1.0 + forth.abs();
        // Where a value changes much, rounding grows, and the two places are too far from each other.
        let is_same = (forth - back).abs() < 1e-9 * size || forth.abs() > 1e8;
        let is_steep = forth.abs() > 1e4;
        let is_near = (forth - near).abs() < 1e-5 * size + 3.0 * (near - v[3]).abs();
        if !(is_same && (is_near || is_steep)) {
            fail(&format!(
                "forward {forth}, reverse {back}, differences {near}"
            ));
        }
    }
}

#[test]
fn derivatives_agree_with_differences() {
    let number = |name, usual| std::env::var(name).map_or(usual, |n| n.parse().expect(name));
    let first = number("SLAG_FIRST_PROGRAM", 0);
    for seed in first..first + number("SLAG_RANDOM_PROGRAMS", 60) {
        check(seed);
    }
}

/// Such a function only gets a warning, so its derivatives have to be whole functions.
#[test]
fn functions_may_end_without_a_result() {
    let printed = crate::common::run_source(
        "[Differentiable] float f(float x) { if (x > 1) return x * x; }
        [Differentiable] float g(float x) { }
        void main() {
            printf(\"%f\\n\", fwd_diff(f)(diffPair(3.0f, 1.0f)).d);
            var p = diffPair(3.0f); bwd_diff(f)(p, 1.0f); printf(\"%f\\n\", p.d);
            var q = diffPair(3.0f); bwd_diff(g)(q, 1.0f); printf(\"%f\\n\", q.d);
        }",
    );
    assert_eq!(printed, "6.000000\n6.000000\n0.000000\n");
}

/// An extension can make whole numbers differentiable, but no derivative goes through a calculation with them.
/// What only such a derivative would need must not take memory on the way back.
#[test]
fn whole_numbers_keep_nothing_for_the_way_back() {
    let code = |extension: &str| {
        let source = format!(
            "{extension}
            [Differentiable] float f(float x)
            {{
                int2 a = int2(int(x), int(x + 1));
                a.x = int(x);
                float2 r = float2(a);
                return dot(r, float2(x, x));
            }}
            RWStructuredBuffer<float> r;
            [shader(\"compute\")] [numthreads(1, 1, 1)]
            void start() {{ var p = diffPair(r[0]); bwd_diff(f)(p, 1.0); r[1] = p.d; }}"
        );
        let mut request = crate::common::request("test.slang");
        let target = CodeTarget::new(Platform::new(Lang::Hlsl));
        request.targets = [Target::Code(target)].into_iter().collect();
        let answer = crate::common::session(&[("test.slang", source)]).compile(&request);
        match &answer.outputs[0].code[..] {
            [Code::Text(text)] => text.as_str().to_owned(),
            _ => panic!("{}", crate::common::pages(&answer)),
        }
    };
    assert_eq!(code("extension int : IDifferentiable { }"), code(""));
}

/// These only show when the derivative is made, not when the function is checked.
#[test]
fn derivatives_that_cannot_be_made_are_reported() {
    let recursion = "[Differentiable] float f(float x, int n)
        {
            if (n <= 0) return 0;
            return x + f(x * 0.5, n - 1);
        }
        void main() { var p = diffPair(2.0f); bwd_diff(f)(p, 3, 1.0f); }";
    let mixed = "struct Place : IDifferentiablePtrType { typealias Differential = Place; uint at; }
        typedef DifferentialPtrPair<Place> Places;
        [ForwardDerivative(d)] float f(inout Place p, float x) { return x; }
        DifferentialPair<float> d(inout Places p, DifferentialPair<float> x) { return x; }
        [ForwardDifferentiable] float g(float x) { Place p = { 2 }; return f(p, x); }
        void main() { fwd_diff(g)(diffPair(1.0f, 1.0f)); }";
    let misfit = "struct Two : IDifferentiable { float a; int b; }
        struct Box<T : IDifferentiable> : IDifferentiable
        {
            typedef Box<T> Differential;
            T v;
            [Differentiable] static Box<T> dzero() { return {}; }
            [Differentiable] static Box<T> dadd(Box<T> a, Box<T> b) { return a; }
        }
        [Differentiable] float f(Box<Two> b) { return b.v.a; }
        void main() { Box<Two> b, d; fwd_diff(f)(diffPair(b, d)); }";
    // The first function calls one that only matters because of what it calls in turn.
    let circle = "float leaf(float x) { return x * x; }
        [BackwardDerivativeOf(leaf)] void back(inout DifferentialPair<float> x, float d) { }
        [Differentiable] float f(float x, int n);
        [Differentiable] float g(float x, int n) { if (n > 0) f(x, n - 1); return x; }
        [Differentiable] float f(float x, int n) { g(x, n); leaf(x); return x; }
        [Differentiable] float h(float x, int n) { f(x, n); return x; }
        void main() { var p = diffPair(3.0f); bwd_diff(h)(p, 2, 1.0f); }";
    let negative = "[Differentiable] float f(float x, int n)
        {
            float r = x;
            [MaxIters(-3)] for (;;) { if (n-- <= 0) break; r *= x; }
            return r;
        }
        void main() { var p = diffPair(3.0f); bwd_diff(f)(p, 2, 1.0f); }";
    let hidden = "interface IFoo { [Differentiable] float f(float x, int n); }
        struct A : IFoo { [Differentiable] float f(float x, int n) { return x * x; } }
        struct B : IFoo { [Differentiable] float f(float x, int n) { return g(n % 2, x * 0.5, n - 1); } }
        [Differentiable] float g(int which, float x, int n)
        {
            IFoo o;
            if (which == 0 || n <= 0) o = A(); else o = B();
            return o.f(x, n);
        }
        void main() { var p = diffPair(3.0f); bwd_diff(g)(1, p, 5, 1.0f); }";
    for (code, source) in [
        ("E55201", recursion),
        ("E55201", circle),
        ("E55201", hidden),
        ("E30510", negative),
        ("E30118", mixed),
        ("S0001", misfit),
    ] {
        let request = crate::common::request_to_run("a.slang");
        let answer = crate::common::session(&[("a.slang", source)]).compile(&request);
        let pages = crate::common::pages(&answer);
        assert!(pages.contains(&format!("error[{code}]")), "{pages}");
    }
}
