//! What only a stage or a device has: inputs computed for another place, clocks, and the end of a program.

use super::func::Body;
use super::names::{capability, decoration, glsl, op, scope};
use super::types::{Marked, like};
use slag_base::{List, text};
use slag_ir::*;

impl Body<'_, '_> {
    /// Computes an input for another place. The address is that of the input itself.
    pub fn attribute(&mut self, i: &Inst, args: &[Val], t: Type) -> u32 {
        let f = match Attribute::from_bits(i.data) {
            Attribute::Centroid => glsl::InterpolateAtCentroid,
            Attribute::Sample => glsl::InterpolateAtSample,
            Attribute::Snapped => glsl::InterpolateAtOffset,
            Attribute::Vertex => {
                self.e
                    .internal(text!("the value at a vertex is not a load from an array"));
                return 0;
            }
        };
        self.e.capability(capability::InterpolationFunction);
        if t.scalar().is_some_and(|s| s.bits() == 16) {
            // The instructions are for 32 bits, and only this extension changes that.
            self.e.w.extension("SPV_AMD_gpu_shader_half_float");
        }
        let place = self.place(args[0]);
        let mut words = List::from([self.pointer(&place)]);
        words.extend(args[1..].iter().map(|a| self.id(*a)));
        self.glsl(f, t, &words)
    }
    pub fn clock(&mut self, i: &Inst, t: Type) -> u32 {
        self.e.capability(capability::ShaderClockKHR);
        let scope = match Scope::from_bits(i.data) {
            Scope::Device => scope::Device,
            _ => scope::Subgroup,
        };
        let scope = self.e.uint(scope);
        self.op(op::ReadClockKHR, t, &[scope])
    }
    pub fn debug_break(&mut self) {
        const DEBUG_BREAK: u32 = 1;
        let set = self.e.nonsemantic("NonSemantic.DebugBreak");
        let void = self.e.ty(Type::Void);
        self.op_as(op::ExtInst, void, &[set, DEBUG_BREAK]);
    }
    /// Ends the program with a struct that contains the text, four bytes in each number, and the values.
    pub fn abort(&mut self, args: &[Val]) {
        let Some(&Const::String(format)) = args.first().and_then(|a| self.const_of(*a)) else {
            self.e.unsupported("abort without a message");
            return;
        };
        if self.is_step() {
            self.e.unsupported("abort in the step of a loop");
            return;
        }
        self.e.capability(capability::AbortKHR);
        let uint = Type::Scalar(Scalar::U32);
        let mut bytes: List<u8> = self.e.names.get(format).bytes().collect();
        bytes.push(0);
        let words: List<u32> = bytes
            .chunks(4)
            .map(|c| {
                let word = c.iter().rev().fold(0, |w, b| w << 8 | u32::from(*b));
                self.e.uint(word)
            })
            .collect();
        let uint_id = self.e.ty(uint);
        let text = self.e.array(uint_id, words.len() as u32, 4);
        let mut types = List::from([text]);
        let mut offsets = List::from([0]);
        let mut parts = List::from([self.e.w.declare(op::ConstantComposite, Some(text), &words)]);
        let mut end = 4 * words.len() as u32;
        for &a in &args[1..] {
            let (mut id, mut t) = (self.id(a), self.type_of(a));
            if t.scalar() == Some(Scalar::Bool) {
                let to = like(t, Scalar::U32);
                let [one, zero] = [1, 0].map(|n| self.integer(to, n));
                id = self.op(op::Select, to, &[id, one, zero]);
                t = to;
            }
            let size = t.scalar().map_or(4, |s| s.bits() / 8);
            let at = end.next_multiple_of(size);
            end = at + size * t.width().unwrap_or(1);
            types.push(self.e.ty(t));
            offsets.push(at);
            parts.push(id);
        }
        let ty = self.e.message(types, &offsets);
        let message = self.op_as(op::CompositeConstruct, ty, &parts);
        self.stmt(op::AbortKHR, &[ty, message]);
        self.block = 0;
    }
}

impl super::emit::Emitter<'_> {
    /// The struct for the message of a program that ends itself.
    fn message(&mut self, types: List<u32>, offsets: &[u32]) -> u32 {
        self.marked(Marked::Message(types.clone()), |e| {
            let id = e.w.declare_new(op::TypeStruct, None, &types);
            e.w.name(id, "AbortMessage");
            for (k, o) in offsets.iter().enumerate() {
                e.w.decorate_member(id, k as u32, decoration::Offset, &[*o]);
            }
            id
        })
    }
}
