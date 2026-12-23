//! What Direct3D 12 does not allow in any shader model.

use super::emit::Emitter;
use super::ir::{SHARED, Ty};
use super::resource::Detail;
use slag_base::{Diag, Loc, Span, Text, text};
use slag_ir::*;

/// Bytes of one element of a structured buffer.
const ELEMENT: u32 = 2048;
/// Bytes of a constant buffer.
const CONSTANTS: u32 = 1 << 16;
/// Bytes of all `groupshared` variables.
const SHARED_MEMORY: u64 = 1 << 15;
/// Threads of a group in each direction, and all together.
const THREADS: [u32; 3] = [1024, 1024, 64];
const ALL_THREADS: u64 = 1024;

impl Emitter<'_> {
    fn exceeds(&mut self, what: Text, help: &str) {
        self.report(Diag::error(55204, self.span(), what).help(help));
    }
    /// Checks the finished program.
    pub fn check_limits(&mut self) {
        for k in 0..self.bound.records.len() {
            let r = &self.bound.records[k];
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
        self.loc = self.func.span.start;
        if self.stage() == Stage::Compute {
            self.check_threads();
        }
        let mut shared = 0u64;
        for (_, v) in self.out.vars.iter().filter(|(_, v)| v.space == SHARED) {
            let (len, elem) = match self.out.ty(v.ty) {
                Ty::Array(n, t) => (*n, *t),
                _ => (1, v.ty),
            };
            let bytes = match self.out.ty(elem) {
                Ty::Half => 2,
                Ty::Double => 8,
                Ty::Int(n) => *n as u64 / 8,
                _ => 4,
            };
            shared += len * bytes;
        }
        if shared > SHARED_MEMORY {
            self.exceeds(
                text!("the `groupshared` variables have {shared} bytes, and Direct3D allows {SHARED_MEMORY}"),
                "use smaller types or a buffer",
            );
        }
        self.loc = Loc::NONE;
    }
    fn check_threads(&mut self) {
        let size = self.group_size();
        let [x, y, z] = size;
        let all = size.iter().map(|&n| n as u64).product::<u64>();
        let fits = size
            .iter()
            .zip(THREADS)
            .all(|(&n, most)| (1..=most).contains(&n));
        if !fits || all > ALL_THREADS {
            let [a, b, c] = THREADS;
            self.exceeds(
                text!("a group has {x} * {y} * {z} threads, and Direct3D allows {ALL_THREADS}"),
                &text!("choose at most {a}, {b} and {c} for the directions, and at most {ALL_THREADS} for their product"),
            );
        }
        let has_quads = match (y, z) {
            (1, 1) => x % 4 == 0,
            _ => x % 2 == 0 && y % 2 == 0,
        };
        if let Some(at) = self.neighbours.filter(|_| !has_quads) {
            let what = "a compute shader with groups of this size has no neighbours to compare for a derivative";
            let d = Diag::error(36107, Span::at(at, 1), what).help(
                "make the first number of `[numthreads]` a multiple of 4 and the others 1, or the first two multiples of 2",
            );
            self.report(d);
        }
    }
}
