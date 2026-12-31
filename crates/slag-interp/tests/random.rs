//! Random programs with nested control flow, compared with a direct evaluation of one thread after the other.

use crate::common::*;

/// The state of one thread in the programs.
const VARS: usize = 3;

enum Stmt {
    /// `v[a] = v[b] * k + v[a]`
    Set(usize, usize, u32),
    /// The condition is `v[a] % m < k`.
    If(usize, u32, u32, Vec<Stmt>, Vec<Stmt>),
    /// Runs at most so many times. The step adds to a variable.
    Loop(u32, Vec<Stmt>, usize),
    /// `switch (v[a] % 5)`. A flag says whether a case falls through. The last case is the default.
    Switch(usize, Vec<(Vec<Stmt>, bool)>),
    /// Leaves so many constructs, counted from the innermost one.
    Break(usize),
    /// Goes on with the loop that is so many loops further out.
    Continue(usize),
    Return,
    Call(usize),
}

struct Random(u64);

impl Random {
    fn next(&mut self, n: u32) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as u32) % n
    }
}

/// What surrounds a statement: whether each construct is a loop, from the outermost to the innermost.
fn block(r: &mut Random, around: &mut Vec<bool>, depth: u32) -> Vec<Stmt> {
    let mut out = Vec::new();
    for _ in 0..1 + r.next(4) {
        let var = |r: &mut Random| r.next(VARS as u32) as usize;
        let nested = depth > 0;
        let s = match r.next(12) {
            0..=3 => Stmt::Set(var(r), var(r), r.next(9)),
            4..=6 if nested => {
                around.push(false);
                let s = Stmt::If(
                    var(r),
                    2 + r.next(5),
                    1 + r.next(3),
                    block(r, around, depth - 1),
                    block(r, around, depth - 1),
                );
                around.pop();
                s
            }
            7 | 8 if nested => {
                around.push(true);
                let s = Stmt::Loop(1 + r.next(5), block(r, around, depth - 1), var(r));
                around.pop();
                s
            }
            9 if nested => {
                around.push(false);
                let n = 2 + r.next(3);
                let cases = (0..n)
                    .map(|k| (block(r, around, depth - 1), k + 1 < n && r.next(2) == 0))
                    .collect();
                around.pop();
                Stmt::Switch(var(r), cases)
            }
            10 => Stmt::Call(var(r)),
            11 if !around.is_empty() => {
                let loops = around.iter().filter(|l| **l).count() as u32;
                out.push(match r.next(4) {
                    0 | 1 => Stmt::Break(r.next(around.len() as u32) as usize),
                    2 if loops > 0 => Stmt::Continue(r.next(loops) as usize),
                    _ => Stmt::Return,
                });
                return out;
            }
            _ => Stmt::Set(var(r), var(r), 1 + r.next(9)),
        };
        out.push(s);
    }
    out
}

/// Writes the program as IR text.
#[derive(Default)]
struct Writer {
    text: String,
    value: u32,
    inst: u32,
    /// The instruction numbers of the constructs around, and whether they are loops.
    around: Vec<(u32, bool)>,
}

impl Writer {
    /// Adds an instruction and returns the number of its result.
    fn value(&mut self, inst: &str) -> u32 {
        let v = self.value;
        self.text += &format!("%{v} = {inst}\n");
        (self.value, self.inst) = (v + 1, self.inst + 1);
        v
    }
    fn plain(&mut self, inst: &str) {
        self.text += inst;
        self.text.push('\n');
        self.inst += 1;
    }
    fn begin(&mut self, is_loop: bool) -> u32 {
        self.around.push((self.inst, is_loop));
        self.inst += 1;
        self.inst - 1
    }
    fn load(&mut self, var: usize) -> u32 {
        self.value(&format!("load %{var} : uint"))
    }
    /// A region that ends with a jump, unless the statements already do.
    fn region(&mut self, body: &[Stmt], end: &str) {
        for s in body {
            self.stmt(s);
        }
        if !matches!(
            body.last(),
            Some(Stmt::Break(_) | Stmt::Continue(_) | Stmt::Return)
        ) {
            self.plain(end);
        }
    }
    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Set(a, b, k) => {
                let (x, y) = (self.load(*b), self.load(*a));
                let p = self.value(&format!("mul %{x}, uint({k}) : uint"));
                let r = self.value(&format!("add %{p}, %{y} : uint"));
                self.plain(&format!("store %{a}, %{r}"));
            }
            Stmt::If(a, m, k, yes, no) => {
                let x = self.load(*a);
                let x = self.value(&format!("rem %{x}, uint({m}) : uint"));
                let c = self.value(&format!("lt %{x}, uint({k}) : bool"));
                let id = self.begin(false);
                self.text += &format!("if^{id} %{c} {{\n");
                self.region(yes, &format!("break^{id}"));
                self.text += "} else {\n";
                self.region(no, &format!("break^{id}"));
                self.text += "}\n";
                self.around.pop();
            }
            Stmt::Loop(n, body, a) => {
                let id = self.begin(true);
                let i = self.value;
                self.value += 1;
                self.text += &format!("loop^{id} (%{i}: uint = uint(0)) {{\n");
                let c = self.value(&format!("lt %{i}, uint({n}) : bool"));
                let guard = self.inst;
                self.inst += 1;
                self.text += &format!("if^{guard} %{c} {{\n");
                self.plain(&format!("break^{guard}"));
                self.text += "} else {\n";
                self.plain(&format!("break^{id}"));
                self.text += "}\n";
                self.region(body, &format!("continue^{id}"));
                self.text += "} step () {\n";
                let x = self.load(*a);
                let x = self.value(&format!("add %{x}, uint(3) : uint"));
                self.plain(&format!("store %{a}, %{x}"));
                let next = self.value(&format!("add %{i}, uint(1) : uint"));
                self.plain(&format!("next^{id} %{next}"));
                self.text += "}\n";
                self.around.pop();
            }
            Stmt::Switch(a, cases) => {
                let x = self.load(*a);
                let x = self.value(&format!("rem %{x}, uint(5) : uint"));
                let id = self.begin(false);
                self.text += &format!("switch^{id} %{x} {{\n");
                for (k, (body, falls)) in cases.iter().enumerate() {
                    let last = k + 1 == cases.len();
                    self.text += &if last {
                        "case default {\n".to_string()
                    } else {
                        format!("case uint({k}) {{\n")
                    };
                    self.region(
                        body,
                        &if *falls {
                            "fallthrough".to_string()
                        } else {
                            format!("break^{id}")
                        },
                    );
                    self.text += "}\n";
                }
                self.text += "}\n";
                self.around.pop();
            }
            Stmt::Break(n) => {
                let id = self.around[self.around.len() - 1 - n].0;
                self.plain(&format!("break^{id}"));
            }
            Stmt::Continue(n) => {
                let loops = self.around.iter().rev().filter(|a| a.1);
                let id = loops.clone().nth(*n).unwrap().0;
                self.plain(&format!("continue^{id}"));
            }
            Stmt::Return => self.plain("return"),
            Stmt::Call(a) => self.plain(&format!("call g(%{a})")),
        }
    }
}

enum Flow {
    On,
    Break(usize),
    Continue(usize),
    Return,
}

type Vars = [u32; VARS];

/// Runs statements for one thread. `callee` is the function that `Call` runs.
fn eval(body: &[Stmt], v: &mut Vars, callee: &[Stmt]) -> Flow {
    for s in body {
        let flow = match s {
            Stmt::Set(a, b, k) => {
                v[*a] = v[*b].wrapping_mul(*k).wrapping_add(v[*a]);
                Flow::On
            }
            Stmt::If(a, m, k, yes, no) => inner(
                eval(if v[*a] % m < *k { yes } else { no }, v, callee),
                false,
            ),
            Stmt::Loop(n, body, a) => {
                let mut end = Flow::On;
                for _ in 0..*n {
                    match eval(body, v, callee) {
                        Flow::On | Flow::Continue(0) => v[*a] = v[*a].wrapping_add(3),
                        flow => {
                            end = inner(flow, true);
                            break;
                        }
                    }
                }
                end
            }
            Stmt::Switch(a, cases) => {
                let mut k = (v[*a] % 5) as usize;
                k = k.min(cases.len() - 1);
                loop {
                    match eval(&cases[k].0, v, callee) {
                        Flow::On if cases[k].1 => k += 1,
                        flow => break inner(flow, false),
                    }
                }
            }
            Stmt::Break(n) => Flow::Break(*n),
            Stmt::Continue(n) => Flow::Continue(*n),
            Stmt::Return => Flow::Return,
            Stmt::Call(a) => {
                let mut own = [v[*a], 1, 2];
                eval(callee, &mut own, &[]);
                v[*a] = own[0];
                Flow::On
            }
        };
        if !matches!(flow, Flow::On) {
            return flow;
        }
    }
    Flow::On
}

/// What a jump means outside of the construct that it has just left.
fn inner(flow: Flow, is_loop: bool) -> Flow {
    match flow {
        Flow::Break(0) => Flow::On,
        Flow::Break(n) => Flow::Break(n - 1),
        Flow::Continue(n) if is_loop => Flow::Continue(n - 1),
        flow => flow,
    }
}

/// A function on variables that it copies from and to its parameters.
fn function(name: &str, body: &[Stmt]) -> String {
    let mut w = Writer {
        value: VARS as u32,
        ..Writer::default()
    };
    for s in body {
        w.stmt(s);
    }
    w.plain("return");
    let params: Vec<String> = (0..VARS)
        .map(|k| format!("%{k}: inout ptr<local, uint>"))
        .collect();
    format!(
        "fn {name}({}) -> void {{\n{}}}\n",
        params.join(", "),
        w.text
    )
}

#[test]
fn parted_threads_do_what_each_would_do_alone() {
    let mut returned = 0;
    let number = |name, usual| std::env::var(name).map_or(usual, |n| n.parse().expect(name));
    let first: u64 = number("SLAG_FIRST_PROGRAM", 0);
    for seed in first..first + number("SLAG_RANDOM_PROGRAMS", 300) {
        let mut r = Random(seed);
        let callee: Vec<Stmt> = block(&mut r, &mut Vec::new(), 2)
            .into_iter()
            .filter(|s| !calls(s))
            .collect();
        let body = block(&mut r, &mut Vec::new(), 4);
        let ir = format!(
            "param @out: structured<uint, rw, c> in handle
{}{}fn g(%0: inout ptr<local, uint>) -> void {{
  %1 = var : ptr<local, uint>
  %2 = var : ptr<local, uint>
  store %1, uint(1)
  store %2, uint(2)
  call callee(%0, %1, %2)
  return
}}
fn main(%0: uint sys(SV_GroupIndex 0)) -> void {{
  %1 = var : ptr<local, uint>
  %2 = var : ptr<local, uint>
  %3 = var : ptr<local, uint>
  store %1, %0
  %4 = mul %0, uint(7) : uint
  store %2, %4
  store %3, uint(1)
  call body(%1, %2, %3)
  %5 = load @out : structured<uint, rw, c>
  %6 = load %1 : uint
  %7 = load %2 : uint
  %8 = load %3 : uint
  %9 = mul %0, uint(3) : uint
  %10 = add %9, uint(1) : uint
  %11 = add %9, uint(2) : uint
  %12 = buf_ptr %5, %9 : ptr<storage, uint>
  store %12, %6
  %13 = buf_ptr %5, %10 : ptr<storage, uint>
  store %13, %7
  %14 = buf_ptr %5, %11 : ptr<storage, uint>
  store %14, %8
  return
}}
entry compute \"main\" main threads 32 1 1",
            function("callee", &callee),
            function("body", &body),
        );
        let out = run(&ir, [1; 3], &[("out", room(32 * VARS))]);
        let mut expected = Vec::new();
        for t in 0..32 {
            let mut v = [t, t * 7, 1];
            returned += matches!(eval(&body, &mut v, &callee), Flow::Return) as u32;
            expected.extend(v);
        }
        assert_eq!(out.words("out"), expected, "seed {seed}\n{ir}");
    }
    assert!(returned > 100, "the programs are too simple");
}

/// Whether a statement calls. The callee must not, because calls do not nest here.
fn calls(s: &Stmt) -> bool {
    let any = |b: &Vec<Stmt>| b.iter().any(calls);
    match s {
        Stmt::Call(_) => true,
        Stmt::If(.., a, b) => any(a) || any(b),
        Stmt::Loop(_, b, _) => any(b),
        Stmt::Switch(_, c) => c.iter().any(|c| any(&c.0)),
        _ => false,
    }
}
