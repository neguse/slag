//! What Direct3D 12 does not allow in any shader model.

use super::emit::Emitter;
use super::ir::{SHARED, Var};
use super::mesh;
use super::resource::{Detail, Record};
use super::signature::{Element, Placing, meaning, mode};
use super::tidy::used_variables;
use slag_base::{Diag, List, Loc, Span, Text, text};
use slag_ir::*;

/// Bytes of one element of a structured buffer.
const ELEMENT: u32 = 2048;
/// Bytes of a constant buffer.
const CONSTANTS: u32 = 1 << 16;
/// Bytes of all `groupshared` variables.
const SHARED_MEMORY: u32 = 1 << 15;
const SHARED_MEMORY_OF_MESH: u32 = 28 << 10;
/// Threads of a group in each direction, and all together.
const THREADS: [u32; 3] = [1024, 1024, 64];
const ALL_THREADS: u64 = 1024;
/// Characters of a semantic.
const SEMANTIC: usize = 64;
/// Textures that a fragment shader can write its results to.
const TARGETS: u32 = 8;

impl Emitter<'_> {
    pub fn exceeds(&mut self, what: Text, help: &str) {
        self.report(Diag::error(55204, self.span(), what).help(help));
    }
    /// Direct3D connects stages, buffers and render targets by semantics, so each has to be there once.
    fn check_semantics(&mut self) {
        let same = |a: &Element, b: &Element| {
            let end = |e: &Element| e.index as u64 + e.rows as u64;
            let meets = (a.index as u64) < end(b) && (b.index as u64) < end(a);
            meets && a.stream == b.stream && a.name.as_str().eq_ignore_ascii_case(b.name.as_str())
        };
        let to_targets = self.stage() == Stage::Fragment;
        let of_patch = match self.stage() {
            Stage::Mesh => "values of a primitive",
            _ => "values of a patch",
        };
        let mut found: List<(Text, &str)> = List::new();
        for (what, s) in [
            ("inputs", &self.inputs),
            ("outputs", &self.outputs),
            (of_patch, &self.patch),
        ] {
            for (k, e) in s.elements.iter().enumerate() {
                let name = text!("{}{}", e.name, e.index);
                if e.name.len() > SEMANTIC {
                    found.push((
                        text!("the semantic `{name}` has more than {SEMANTIC} characters"),
                        "choose a shorter name",
                    ));
                }
                if e.placing == Placing::Target && e.index >= TARGETS {
                    found.push((
                        text!("the output `{name}` needs a render target that does not exist, because Direct3D has {TARGETS}"),
                        "count the targets from 0 to 7",
                    ));
                }
                if to_targets && what == "outputs" && e.kind == 0 {
                    found.push((
                        text!("the output `{name}` of a fragment shader goes nowhere in Direct3D"),
                        "give it a semantic such as `SV_Target`",
                    ));
                }
                if s.elements[..k].iter().any(|o| same(o, e)) {
                    found.push((
                        text!("two {what} have the semantic `{name}`, and Direct3D knows them only by it"),
                        "give each of them a number of its own, as in `UV0` and `UV1`",
                    ));
                }
            }
        }
        let is_central =
            |e: &Element| e.kind == meaning::POSITION && e.mode == mode::NO_PERSPECTIVE;
        if to_targets
            && self
                .outputs
                .has(&[meaning::DEPTH_LESS_EQUAL, meaning::DEPTH_GREATER_EQUAL])
            && !self.inputs.runs_by_sample()
            && self.inputs.elements.iter().any(is_central)
        {
            found.push((
                text!("a fragment shader that promises on which side of the triangle its depth is needs its position at the centroid in Direct3D"),
                "write `centroid` before the input with `SV_Position`",
            ));
        }
        for (what, help) in found {
            self.exceeds(what, help);
        }
    }
    /// Checks the finished program.
    pub fn check_limits(&mut self) {
        for k in 0..self.bound.records.len() {
            let r = &self.bound.records[k];
            if !r.is_used {
                continue;
            }
            if r.ordered && self.stage() != Stage::Fragment {
                let g = &self.m.globals[r.global];
                let what = text!(
                    "`{}` orders the accesses of pixels, and a {} shader has none",
                    self.names.get(g.name),
                    self.stage().name()
                );
                self.loc = g.span.start;
                self.exceeds(what, "use the type that starts with `RW` instead");
                continue;
            }
            let detail = r.detail;
            let g = &self.m.globals[r.global];
            let name = self.names.get(g.name);
            self.loc = g.span.start;
            match detail {
                Detail::Structured { stride, .. } if stride > ELEMENT => self.exceeds(
                    text!("an element of the structured buffer `{name}` has {stride} bytes, and Direct3D allows {ELEMENT}"),
                    "split the element into several, or use a ByteAddressBuffer",
                ),
                Detail::Constant { size } if size > CONSTANTS => self.exceeds(
                    text!("the constant buffer `{name}` has {size} bytes, and Direct3D allows {CONSTANTS}"),
                    "move the large arrays into a structured buffer",
                ),
                _ => {}
            }
        }
        self.check_registers();
        self.loc = self.func.span.start;
        self.check_semantics();
        self.check_primitives();
        if self.has_groups() {
            self.check_threads();
            if !self.sent.is_empty() {
                self.exceeds(
                    text!(
                        "the function of a {} shader returns a value, which goes nowhere in Direct3D",
                        self.stage().name()
                    ),
                    "let it return `void`, and write the value to a buffer",
                );
            }
        }
        let used = used_variables(&self.build.f, &self.out);
        let shared = self.shared_bytes(used.iter().map(|&v| &self.out.vars[v]));
        let most = match self.stage() {
            Stage::Mesh => SHARED_MEMORY_OF_MESH,
            _ => SHARED_MEMORY,
        };
        if shared > most {
            self.exceeds(
                text!(
                    "the `groupshared` variables have {shared} bytes, and Direct3D allows {most}"
                ),
                "use smaller types or a buffer",
            );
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
        let (most, most_together) = match self.stage() {
            Stage::Compute => (THREADS, ALL_THREADS),
            _ => ([mesh::THREADS; 3], mesh::THREADS as u64),
        };
        let all = size.iter().map(|&n| n as u64).product::<u64>();
        let fits = size
            .iter()
            .zip(most)
            .all(|(&n, most)| (1..=most).contains(&n));
        if !fits || all > most_together {
            let [a, b, c] = most;
            self.exceeds(
                text!("a group has {x} * {y} * {z} threads, and Direct3D allows {most_together}"),
                &text!("choose at most {a}, {b} and {c} for the directions, and at most {most_together} for their product"),
            );
        }
        let has_quads = match (y, z) {
            (1, 1) => x % 4 == 0,
            _ => x % 2 == 0 && y % 2 == 0,
        };
        if let Some(at) = self.neighbours.filter(|_| !has_quads) {
            let stage = match self.stage() {
                Stage::Amplification => "an amplification",
                Stage::Mesh => "a mesh",
                _ => "a compute",
            };
            let what = text!(
                "{stage} shader with groups of this size has no neighbours to compare for a derivative"
            );
            let d = Diag::error(36107, Span::at(at, 1), what).help(
                "make the first number of `[numthreads]` a multiple of 4 and the others 1, or the first two multiples of 2",
            );
            self.report(d);
        }
    }
}
