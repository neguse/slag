//! What Direct3D 12 does not allow, as far as only the finished code shows it. The rest is in [`crate::limits`].

use super::emit::Emitter;
use super::ir::{SHARED, Var};
use super::resource::{Detail, Record};
use super::signature::{Element, Placing, meaning, mode};
use super::table::Row;
use super::tidy::used_variables;
use crate::limits;
use slag_base::{Diag, List, Loc, Span, Text, text};
use slag_ir::*;

/// Characters of a semantic.
const SEMANTIC: usize = 64;
/// Textures that a fragment shader can write its results to.
const TARGETS: u32 = 8;

impl Emitter<'_> {
    pub fn exceeds(&mut self, what: Text, help: &str) {
        self.report(limits::exceeds(self.span(), what, help));
    }
    /// Refuses an operation that the function cannot have.
    pub fn check_stage(&mut self, row: &Row) {
        if row.stages == 0 || row.stages & self.stage_bit() != 0 {
            return;
        }
        match self.stage() {
            Some(stage) => {
                self.unsupported(text!("'{}' of DXIL in {}", row.name, stage.title()));
            }
            None => self.exceeds(
                text!(
                    "'{}' of DXIL cannot be in an exported function, because Direct3D allows it only in the code of an entry point",
                    row.name
                ),
                "do this in the entry points that call the function, or remove 'export' if only this program calls it",
            ),
        }
    }
    fn check_semantics(&mut self) {
        let mut found: List<(Text, &str)> = List::new();
        for s in [&self.inputs, &self.outputs, &self.patch] {
            for e in &s.elements {
                let name = e.title();
                if e.name.len() > SEMANTIC {
                    found.push((
                        text!("the semantic `{name}` has more than {SEMANTIC} characters"),
                        "choose a shorter name",
                    ));
                }
                if e.kind == meaning::BARYCENTRICS && e.mode == mode::CONSTANT {
                    found.push((
                        text!("Direct3D does not take `{name}` with `nointerpolation`"),
                        "leave out `nointerpolation`, because these numbers say where in the triangle a pixel is",
                    ));
                }
                if e.placing == Placing::Target && e.index >= TARGETS {
                    found.push((
                        text!("the output `{name}` needs a render target that does not exist, because Direct3D has {TARGETS}"),
                        "count the targets from 0 to 7",
                    ));
                }
            }
        }
        let is_central =
            |e: &Element| e.kind == meaning::POSITION && e.mode == mode::NO_PERSPECTIVE;
        if self.stage() == Some(Stage::Fragment)
            && self
                .outputs
                .has(&[meaning::DEPTH_LESS_EQUAL, meaning::DEPTH_GREATER_EQUAL])
            && !self.inputs.runs_by_sample()
            && self.inputs.elements.iter().any(is_central)
        {
            self.report(limits::sided_depth(self.span()));
        }
        if self.receives(System::Coverage) && self.receives(System::InnerCoverage) {
            found.push((
                "Direct3D gives a shader either `SV_Coverage` or `SV_InnerCoverage`, but not both"
                    .into(),
                "remove one of the two inputs",
            ));
        }
        for (what, help) in found {
            self.exceeds(what, help);
        }
    }
    /// Checks what the function receives and gives. For this the code of its body does not have to be there.
    pub fn check_exchange(&mut self) {
        self.loc = self.func.span.start;
        self.check_semantics();
        self.check_primitives();
    }
    /// Checks the finished program.
    pub fn check_limits(&mut self) {
        for k in 0..self.bound.records.len() {
            let r = &self.bound.records[k];
            if !r.is_used {
                continue;
            }
            let g = &self.m.globals[r.global];
            let name = self.names.get(g.name);
            if r.ordered
                && let Some(d) = limits::ordered(name, self.stage(), g.span)
            {
                self.report(d);
                continue;
            }
            let detail = r.detail;
            let too_large = match detail {
                Detail::Structured { stride, .. } => limits::element(name, stride, g.span),
                Detail::Constant { size } => limits::constants(name, size, g.span),
                _ => None,
            };
            if let Some(d) = too_large {
                self.report(d);
            }
        }
        self.check_registers();
        self.check_exchange();
        // A hull shader is two functions, and no function calls another one any more.
        let fold = self.entry.and_then(|e| e.setup.patch);
        let bodies = [Some(self.b), fold.map(|f| &self.m.funcs[f].body)];
        for d in limits::counters(self.m, bodies.into_iter().flatten(), self.names) {
            self.report(d);
        }
        if self.has_groups() {
            self.check_threads();
            if !self.sent.is_empty() {
                self.exceeds(
                    text!(
                        "the function of {} returns a value, which goes nowhere in Direct3D",
                        self.title()
                    ),
                    "let it return `void`, and write the value to a buffer",
                );
            }
        }
        if self.stage() == Some(Stage::Node)
            && !self.has_groups()
            && let Some(at) = self.neighbours
        {
            let what = "a thread node has no neighbours to compare for a derivative";
            let d = Diag::error(36107, Span::at(at, 1), what);
            self.report(d.help("use 'SampleLevel' or 'SampleGrad', or a broadcasting node"));
        }
        let used = used_variables(&self.build.f, &self.out);
        let shared = self.shared_bytes(used.iter().map(|&v| &self.out.vars[v]));
        if shared > 0 && !self.can_share() {
            self.exceeds(
                text!(
                    "{} uses `groupshared` variables, but its threads are in no group",
                    self.title()
                ),
                "use a `static` variable or a buffer",
            );
        } else if let Some(d) = limits::shared(self.stage(), shared as u64, self.span()) {
            self.report(d);
        }
        self.loc = Loc::NONE;
    }
    /// The bytes of those variables that the threads of a group share.
    pub fn shared_bytes<'v>(&self, vars: impl Iterator<Item = &'v Var>) -> u32 {
        let shared = vars.filter(|v| v.space == SHARED);
        shared.fold(0, |n: u32, v| n.saturating_add(self.size_of(v.ty).0))
    }
    /// Checks that no two resources in use have the same place.
    pub fn check_registers(&mut self) {
        for k in 0..self.bound.records.len() {
            let r = &self.bound.records[k];
            if !r.is_used || r.in_heap {
                continue;
            }
            let meets = |o: &&Record| {
                let same = o.class == r.class && o.space == r.space && !o.in_heap;
                same && o.is_used && o.first <= r.last() && r.first <= o.last()
            };
            let Some(o) = self.bound.records[..k].iter().find(meets) else {
                continue;
            };
            let globals = [r, o].map(|r| &self.m.globals[r.global]);
            let [name, other] = globals.map(|g| self.names.get(g.name));
            let what = text!(
                "the registers of `{name}` and `{other}` overlap, which Direct3D does not allow"
            );
            self.loc = globals[0].span.start;
            self.exceeds(what, "give one of them another register or another space");
        }
    }
    fn check_threads(&mut self) {
        let size = self.group_size();
        let [x, y, z] = size;
        if let Some(d) = limits::threads(self.stage(), size, self.span()) {
            self.report(d);
        }
        let has_quads = match (y, z) {
            (1, 1) => x % 4 == 0,
            _ => x % 2 == 0 && y % 2 == 0,
        };
        if let Some(at) = self.neighbours.filter(|_| !has_quads) {
            let what = text!(
                "{} with groups of this size has no neighbours to compare for a derivative",
                self.title()
            );
            let d = Diag::error(36107, Span::at(at, 1), what).help(
                "make the first number of `[numthreads]` a multiple of 4 and the others 1, or the first two multiples of 2",
            );
            self.report(d);
        }
    }
}
