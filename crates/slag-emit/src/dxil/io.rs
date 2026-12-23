//! What comes into the entry point and goes out of it.

use super::emit::Emitter;
use super::ir::Value;
use super::signature::{Element, Placing, interpolation, kind, meaning, mode};
use super::table::op;
use slag_base::{List, list, text};
use slag_ir::*;

/// More numbers than all registers hold.
const MOST_NUMBERS: usize = 256;

/// A value that goes from one stage to the next.
struct Shape {
    scalar: Scalar,
    rows: u32,
    cols: u8,
    /// The row and the column of each number, in the order in which code has them.
    places: List<(u32, u32)>,
}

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
        self.introduce(self.b.params());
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
            self.receive_corners(elem, len, &io, out);
            return;
        }
        if let Some(s) = io.system
            && !self.is_element(s, false)
        {
            out.append(&mut self.system_value(s, ty));
            return;
        }
        let Some(shape) = self.shape(t) else {
            self.unsupported("a parameter of the entry point with this type in DXIL");
            return;
        };
        let id = self.add_element(&shape, &io, false);
        if io.system == Some(System::SampleIndex) {
            // The element only says that the shader runs for each sample.
            out.append(&mut self.system_value(System::SampleIndex, ty));
            return;
        }
        let from = self.exchanged(shape.scalar);
        let llvm = self.t.scalar(from);
        let (id, axis) = (self.int(id), self.undef(self.t.int));
        for &(row, col) in &shape.places {
            let (row, col) = (self.int(row), self.byte(col));
            let v = self.dx_call(op::LOAD_INPUT, llvm, &[id, row, col, axis]);
            out.push(self.convert(from, shape.scalar, v));
        }
    }
    /// The values at each corner of the triangle, without interpolation.
    fn receive_corners(&mut self, t: TypeId, len: u32, io: &Io, out: &mut List<Value>) {
        let Some(shape) = self.shape(t) else {
            self.unsupported("a parameter of the entry point with this type in DXIL");
            return;
        };
        let id = self.add_element(&shape, io, false);
        for corner in 0..len {
            for &place in &shape.places {
                out.push(self.at_corner(id, place, corner, shape.scalar));
            }
        }
    }
    fn at_corner(&mut self, id: u32, (row, col): (u32, u32), corner: u32, s: Scalar) -> Value {
        let from = self.exchanged(s);
        let llvm = self.t.scalar(from);
        let (id, row) = (self.int(id), self.int(row));
        let (col, corner) = (self.byte(col), self.byte(corner));
        let v = self.dx_call(op::ATTRIBUTE_AT_VERTEX, llvm, &[id, row, col, corner]);
        self.convert(from, s, v)
    }
    /// The element, the row and the column of the input that a number is.
    fn input_of(&self, v: Value) -> Option<(u32, u32, u32)> {
        let f = &self.build.f;
        let Value::Inst(mut i) = v else { return None };
        if let (super::ir::Op::Cmp(_), Some(&Value::Inst(from))) =
            (f.insts[i].op, f.args(i).first())
        {
            // A `bool` comes as a whole word.
            i = from;
        }
        let (op, args) = self.operation(f, i)?;
        let number = |k: usize| Some(self.out.as_int(*args.get(k)?)? as u32);
        (op == op::LOAD_INPUT).then_some(())?;
        Some((number(0)?, number(1)?, number(2)?))
    }
    /// Computes an input for another place than the pixel.
    pub fn attribute(&mut self, i: &Inst, args: &[Val]) {
        let how = Attribute::from_bits(i.data);
        let s = self.result_scalar(i);
        let place = match args.get(1) {
            Some(&v) => self.leaves(v),
            None => List::new(),
        };
        let mut out = List::new();
        for v in self.leaves(args[0]) {
            let Some((id, row, col)) = self.input_of(v) else {
                self.unsupported("evaluating a part of an input that a variable chooses in DXIL");
                return;
            };
            let Some((mode, kind)) = self
                .inputs
                .elements
                .get(id as usize)
                .map(|e| (e.mode, e.kind))
            else {
                return;
            };
            if how == Attribute::Vertex {
                if mode != mode::CONSTANT {
                    self.unsupported(
                        "reading an input at a vertex that is not `nointerpolation` in DXIL",
                    );
                    return;
                }
                self.need(1, "`GetAttributeAtVertex`");
                out.push(self.at_vertex(id, (row, col), place[0], s));
                continue;
            }
            if mode == mode::CONSTANT {
                // Without interpolation it is the same everywhere.
                out.push(v);
                continue;
            }
            if kind == meaning::POSITION {
                self.unsupported("evaluating `SV_Position` for another place in DXIL");
                return;
            }
            let ty = self.t.scalar(s);
            let mut args = list![self.int(id), self.int(row), self.byte(col)];
            args.extend_from_slice(&place);
            let op = match how {
                Attribute::Centroid => op::EVAL_CENTROID,
                Attribute::Sample => op::EVAL_SAMPLE_INDEX,
                _ => op::EVAL_SNAPPED,
            };
            out.push(self.dx_call(op, ty, &args));
        }
        self.give(i, &out);
    }
    /// The value at a corner, which the operation takes only as a constant.
    fn at_vertex(&mut self, id: u32, place: (u32, u32), corner: Value, s: Scalar) -> Value {
        if let Some(n) = self.out.as_int(corner) {
            return self.at_corner(id, place, n as u32, s);
        }
        let mut v = self.at_corner(id, place, 0, s);
        for n in 1..3 {
            let next = self.at_corner(id, place, n, s);
            let n = self.int(n);
            let hit = self.cmp(super::ir::Pred::Eq, corner, n);
            v = self.select(hit, next, v);
        }
        v
    }
    /// How the numbers of a value lie in registers, or `None` if it cannot go from stage to stage.
    fn shape(&self, t: TypeId) -> Option<Shape> {
        let ty = self.m.ty(t);
        Some(match ty {
            Type::Array { len: 0, .. } => return None,
            Type::Array { elem, len, .. } => {
                let one = self.shape(elem)?;
                let places = (0..len).flat_map(|k| {
                    let places = one.places.iter();
                    places.map(move |&(row, col)| (k.saturating_mul(one.rows) + row, col))
                });
                Shape {
                    rows: one.rows.saturating_mul(len),
                    // The registers are counted later, and there are only few of them.
                    places: places.take(MOST_NUMBERS).collect(),
                    ..one
                }
            }
            // A register holds a column, because this is what HLSL does if nobody says anything else.
            Type::Matrix {
                scalar, rows, cols, ..
            } => {
                let row = |r| (0..cols as u32).map(move |c| (c, r));
                Shape {
                    scalar,
                    rows: cols as u32,
                    cols: rows,
                    places: (0..rows as u32).flat_map(row).collect(),
                }
            }
            _ => Shape {
                scalar: ty.scalar()?,
                rows: 1,
                cols: ty.width()? as u8,
                places: (0..ty.width()?).map(|c| (0, c)).collect(),
            },
        })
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
    fn add_element(&mut self, shape: &Shape, io: &Io, output: bool) -> u32 {
        let scalar = shape.scalar;
        let placing = self.placing(io, output);
        let system = io.system.filter(|_| {
            // As a mere name, a semantic of the hardware has no meaning.
            placing != Placing::Free
        });
        let name = match io.system {
            Some(s) => s.name().into(),
            None => self.name_of(io.semantic),
        };
        let own = if output { &self.outputs } else { &self.inputs };
        let mut index = io.index;
        if io.system == Some(System::Barycentrics) {
            // With and without perspective they are two inputs, which the source need not number.
            let taken = |n| {
                let mut all = own.elements.iter();
                all.any(|e| e.kind == kind(io.system) && e.index == n)
            };
            while taken(index) {
                index = index.wrapping_add(1);
            }
        }
        let from_buffers = self.stage() == Stage::Vertex && !output;
        let to_targets = self.stage() == Stage::Fragment && output;
        let mode = match from_buffers || to_targets {
            true => mode::UNDEFINED,
            false => interpolation(io.interp, scalar, system),
        };
        let scalar = match system {
            // The runtime wants this one as a whole word, although other values of the type `bool` keep it.
            Some(System::IsFrontFace) => Scalar::U32,
            _ => scalar,
        };
        let e = Element {
            name,
            index,
            kind: kind(system),
            placing,
            scalar,
            rows: shape.rows,
            cols: shape.cols,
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
        s.elements.len() as u32 - 1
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
            (_, Some(io)) => {
                let Some(mut shape) = self.shape(t) else {
                    self.unsupported("a result of the entry point with this type in DXIL");
                    return;
                };
                // Each render target is an element of its own.
                let is_target = io.system == Some(System::Target);
                let targets = if is_target { shape.rows } else { 1 };
                shape.rows /= targets;
                let first = self.outputs.elements.len() as u32;
                for k in 0..targets {
                    let index = io.index.wrapping_add(k);
                    self.add_element(&shape, &Io { index, ..io }, true);
                }
                for &(row, col) in &shape.places {
                    self.sent.push(match is_target {
                        true => (first + row, 0, col),
                        false => (first, row, col),
                    });
                }
            }
            (_, None) => self.internal(text!("a result of the entry point has no semantic")),
        }
    }
    /// Writes the results of the entry point.
    pub fn send(&mut self, values: &[Value]) {
        for (k, &v) in values.iter().enumerate() {
            let Some(&(id, row, col)) = self.sent.get(k) else {
                return;
            };
            let Some(s) = self.outputs.elements.get(id as usize).map(|e| e.scalar) else {
                return;
            };
            let to = self.exchanged(s);
            let ty = self.t.scalar(to);
            let v = if self.is_undef(v) {
                self.scalar(s, 0)
            } else {
                v
            };
            let v = self.convert(s, to, v);
            let (id, row, col) = (self.int(id), self.int(row), self.byte(col));
            self.dx_call(op::STORE_OUTPUT, ty, &[id, row, col, v]);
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
