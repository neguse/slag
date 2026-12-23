//! What comes into the entry point and goes out of it.

use super::emit::Emitter;
use super::ir::Value;
use super::signature::{Element, Placing, interpolation, kind, mode};
use super::table::op;
use slag_base::{List, list, text};
use slag_ir::*;

impl Emitter<'_> {
    /// Gives the parameters of the entry point their values.
    pub fn receive(&mut self) {
        for (v, p) in self.b.params().iter().zip(&self.func.params) {
            let mut out = List::new();
            self.receive_value(self.b.values[v], p.io, &mut out);
            if !self.has_failed() {
                self.set_leaves(v, &out);
            }
        }
        if self.stage() == Stage::Fragment || self.stage() == Stage::Vertex {
            let t = self.func.result;
            self.declare_outputs(t, self.func.result_io);
        }
    }
    fn receive_value(&mut self, t: TypeId, io: Option<Io>, out: &mut List<Value>) {
        let ty = self.m.ty(t);
        if let (Type::Struct(s), None) = (ty, io) {
            let m = self.m;
            for f in &m.structs[s].fields {
                self.receive_value(f.ty, f.io, out);
            }
            return;
        }
        let Some(io) = io else {
            self.internal(text!("a parameter of the entry point has no semantic"));
            return;
        };
        if let Type::Array { elem, len, .. } = ty
            && io.interp.per_vertex
            && self.stage() == Stage::Fragment
        {
            self.receive_corners(self.m.ty(elem), len, &io, out);
            return;
        }
        if ty.width().is_none() {
            self.unsupported("a parameter of the entry point with this type in DXIL");
            return;
        }
        if let Some(s) = io.system
            && !self.is_element(s, false)
        {
            out.append(&mut self.system_value(s, ty));
            return;
        }
        let id = self.add_element(ty, &io, false);
        if io.system == Some(System::SampleIndex) {
            // The element only says that the shader runs for each sample.
            out.append(&mut self.system_value(System::SampleIndex, ty));
            return;
        }
        let (Some(id), Some(s)) = (id, ty.scalar()) else {
            return;
        };
        let from = self.exchanged(s);
        let llvm = self.t.scalar(from);
        let (row, axis) = (self.int(0), self.undef(self.t.int));
        let id = self.int(id);
        for c in 0..ty.width().unwrap_or(0) {
            let col = self.byte(c);
            let v = self.dx_call(op::LOAD_INPUT, llvm, &[id, row, col, axis]);
            out.push(self.convert(from, s, v));
        }
    }
    /// The values at each corner of the triangle, without interpolation.
    fn receive_corners(&mut self, t: Type, len: u32, io: &Io, out: &mut List<Value>) {
        let (Some(id), Some(s)) = (self.add_element(t, io, false), t.scalar()) else {
            return;
        };
        let from = self.exchanged(s);
        let llvm = self.t.scalar(from);
        let (id, row) = (self.int(id), self.int(0));
        for corner in 0..len {
            for c in 0..t.width().unwrap_or(0) {
                let (col, corner) = (self.byte(c), self.byte(corner));
                let v = self.dx_call(op::ATTRIBUTE_AT_VERTEX, llvm, &[id, row, col, corner]);
                out.push(self.convert(from, s, v));
            }
        }
    }
    /// The type of a number between two stages, which knows no single bits.
    fn exchanged(&mut self, s: Scalar) -> Scalar {
        match s {
            Scalar::Bool => Scalar::U32,
            s => {
                if s.bits() == 64 {
                    self.unsupported("numbers of 64 bits between two stages in DXIL");
                }
                s
            }
        }
    }
    /// Whether the value is listed in the signature. The others have operations of their own.
    fn is_element(&self, s: System, output: bool) -> bool {
        match (self.stage(), output) {
            (Stage::Vertex, false) => !matches!(
                s,
                System::ViewId
                    | System::StartVertex
                    | System::StartInstance
                    | System::WaveLaneCount
                    | System::WaveLaneIndex
                    | System::QuadLaneIndex
            ),
            (Stage::Fragment, false) => !matches!(
                s,
                System::ViewId
                    | System::Coverage
                    | System::InnerCoverage
                    | System::WaveLaneCount
                    | System::WaveLaneIndex
                    | System::QuadLaneIndex
            ),
            (Stage::Vertex | Stage::Fragment, true) => true,
            _ => false,
        }
    }
    fn placing(&mut self, io: &Io, output: bool) -> Placing {
        let Some(s) = io.system else {
            return Placing::Free;
        };
        let known = match (self.stage(), output) {
            (Stage::Vertex, false) => match s {
                System::VertexId | System::InstanceId => Some(Placing::System),
                // To the hardware that reads vertices, these are only names.
                System::Position
                | System::RenderTargetArrayIndex
                | System::ViewportArrayIndex
                | System::ClipDistance
                | System::CullDistance => Some(Placing::Free),
                _ => None,
            },
            (Stage::Vertex, true) | (Stage::Fragment, false) => match s {
                System::Position | System::RenderTargetArrayIndex | System::ViewportArrayIndex => {
                    Some(Placing::System)
                }
                System::ClipDistance | System::CullDistance => Some(Placing::Distance),
                System::InstanceId => Some(Placing::Free),
                System::ShadingRate => {
                    self.need(4, "the shading rate as a semantic");
                    Some(Placing::System)
                }
                System::PrimitiveId | System::IsFrontFace if !output => Some(Placing::Generated),
                System::SampleIndex if !output => Some(Placing::None),
                System::Barycentrics if !output => {
                    self.need(1, "`SV_Barycentrics`");
                    Some(Placing::None)
                }
                _ => None,
            },
            (_, true) => match s {
                System::Target => Some(Placing::Target),
                System::Depth
                | System::DepthLessEqual
                | System::DepthGreaterEqual
                | System::StencilRef
                | System::Coverage => Some(Placing::None),
                _ => None,
            },
            _ => None,
        };
        known.unwrap_or_else(|| {
            let what = if output { "output" } else { "input" };
            let stage = self.stage().name();
            self.unsupported(text!(
                "`{}` as an {what} of a {stage} shader in DXIL",
                s.name()
            ));
            Placing::Free
        })
    }
    /// Lists a value in the signature and gives its number.
    fn add_element(&mut self, t: Type, io: &Io, output: bool) -> Option<u32> {
        let scalar = t.scalar()?;
        let placing = self.placing(io, output);
        let system = io.system.filter(|_| {
            // As a mere name, a semantic of the hardware has no meaning.
            placing != Placing::Free
        });
        let name = match io.system {
            Some(s) => s.name().into(),
            None => self.name_of(io.semantic),
        };
        let from_buffers = self.stage() == Stage::Vertex && !output;
        let to_targets = self.stage() == Stage::Fragment && output;
        let mode = match from_buffers || to_targets {
            true => mode::UNDEFINED,
            false => interpolation(io.interp, scalar, system),
        };
        let e = Element {
            name,
            index: io.index,
            kind: kind(system),
            placing,
            scalar,
            cols: t.width()? as u8,
            mode,
            row: None,
            col: 0,
            used: 0,
        };
        let s = if output {
            &mut self.outputs
        } else {
            &mut self.inputs
        };
        s.elements.push(e);
        Some(s.elements.len() as u32 - 1)
    }
    fn declare_outputs(&mut self, t: TypeId, io: Option<Io>) {
        let m = self.m;
        match (m.ty(t), io) {
            (Type::Void, _) => {}
            (Type::Struct(s), None) => {
                for f in &m.structs[s].fields {
                    self.declare_outputs(f.ty, f.io);
                }
            }
            (t, Some(io)) if t.width().is_some() => {
                self.add_element(t, &io, true);
            }
            (_, None) => self.internal(text!("a result of the entry point has no semantic")),
            _ => self.unsupported("a result of the entry point with this type in DXIL"),
        }
    }
    /// Writes the results of the entry point.
    pub fn send(&mut self, values: &[Value]) {
        let mut values = values.iter().copied();
        for id in 0..self.outputs.elements.len() {
            let (s, cols) = {
                let e = &self.outputs.elements[id];
                (e.scalar, e.cols)
            };
            let to = self.exchanged(s);
            let ty = self.t.scalar(to);
            let (id, row) = (self.int(id as u32), self.int(0));
            for c in 0..cols {
                let Some(v) = values.next() else { return };
                let v = if self.is_undef(v) {
                    self.scalar(s, 0)
                } else {
                    v
                };
                let v = self.convert(s, to, v);
                let col = self.byte(c as u32);
                self.dx_call(op::STORE_OUTPUT, ty, &[id, row, col, v]);
            }
        }
    }
    /// A value that the hardware defines and that has an operation of its own.
    pub fn system_value(&mut self, s: System, t: Type) -> List<Value> {
        let to = t.scalar().unwrap_or(Scalar::U32);
        let n = t.width().unwrap_or(1);
        let int = self.t.int;
        let void = self.t.void;
        let (op, of) = match s {
            System::DispatchThreadId | System::GroupId | System::GroupThreadId => {
                let op = match s {
                    System::DispatchThreadId => op::THREAD_ID,
                    System::GroupId => op::GROUP_ID,
                    _ => op::THREAD_ID_IN_GROUP,
                };
                return (0..n)
                    .map(|c| {
                        let c = self.int(c);
                        let v = self.dx_call(op, int, &[c]);
                        self.convert(Scalar::U32, to, v)
                    })
                    .collect();
            }
            System::GroupIndex => (op::FLATTENED_THREAD_ID_IN_GROUP, int),
            System::SampleIndex => (op::SAMPLE_INDEX, int),
            System::Coverage => (op::COVERAGE, int),
            System::InnerCoverage => (op::INNER_COVERAGE, int),
            System::ViewId => (op::VIEW_ID, int),
            System::StartVertex => (op::START_VERTEX_LOCATION, int),
            System::StartInstance => (op::START_INSTANCE_LOCATION, int),
            System::WaveLaneCount => (op::WAVE_GET_LANE_COUNT, void),
            System::WaveLaneIndex => (op::WAVE_GET_LANE_INDEX, void),
            System::QuadLaneIndex => {
                // The lowest two bits of the number in the wave are the number in the square.
                let lane = self.dx_call(op::WAVE_GET_LANE_INDEX, void, &[]);
                let three = self.int(3);
                let v = self.bin(super::ir::Binary::And, lane, three);
                return list![self.convert(Scalar::U32, to, v)];
            }
            _ => {
                let stage = self.stage().name();
                self.unsupported(text!("`{}` in a {stage} shader in DXIL", s.name()));
                return List::new();
            }
        };
        let v = self.dx_call(op, of, &[]);
        list![self.convert(Scalar::U32, to, v)]
    }
}
