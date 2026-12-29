//! What comes into the entry point and goes out of it.

use super::emit::Emitter;
use super::ir::Value;
use super::signature::{Element, Placing, Side, interpolation, kind, meaning, mode};
use super::table::op;
use slag_base::{List, Table, list, text};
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

/// Where one number of an input or output is.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    /// The number of the element in its signature.
    pub id: u32,
    pub row: u32,
    pub col: u32,
    pub scalar: Scalar,
}

/// Which of several places an output goes to, where that is known only when the code runs.
#[derive(Clone, Copy, Default, Debug)]
pub struct Among {
    /// How many registers it is behind its first place.
    pub behind: Option<Value>,
    /// The vertex or the primitive of a mesh.
    pub number: Option<Value>,
}

impl Emitter<'_> {
    /// Gives the parameters of the function their values.
    pub fn receive(&mut self) {
        match self.stage() {
            None => return self.receive_arguments(),
            Some(stage) if stage.is_of_rays() => return self.receive_from_ray(),
            _ => {}
        }
        for (v, p) in self.b.params().iter().zip(&self.func.params) {
            if self.receive_node(v) || self.receive_primitive(v, p) {
                continue;
            }
            let mut out = List::new();
            self.receive_value(self.b.values[v], p.io, &mut out);
            if !self.has_failed() {
                self.set_leaves(v, &out);
            }
        }
        self.introduce(self.b.params());
        let side = match self.is_fold() {
            true => Side::Patch,
            false => Side::Output,
        };
        let mut sent = List::new();
        self.enlist(self.func.result, self.func.result_io, side, &mut sent);
        self.sent = sent;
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
            && self.stage() == Some(Stage::Fragment)
        {
            self.receive_corners(elem, len, &io, out);
            return;
        }
        if let Some(s) = io.system
            && !self.is_element(s)
        {
            out.append(&mut self.system_value(s, ty));
            return;
        }
        // What a domain shader has besides the points belongs to the whole patch.
        let (side, op) = match self.stage() {
            Some(Stage::Domain) => (Side::Patch, op::LOAD_PATCH_CONSTANT),
            _ => (Side::Input, op::LOAD_INPUT),
        };
        let mut spots = List::new();
        self.enlist(t, Some(io), side, &mut spots);
        if let Some(s) = io.system
            && matches!(
                (self.stage(), s),
                (Some(Stage::Fragment), System::SampleIndex)
                    | (Some(Stage::Geometry), System::PrimitiveId)
            )
        {
            // The element only says that the shader asks for the value.
            out.append(&mut self.system_value(s, ty));
            return;
        }
        // No vertex is meant where there is only one.
        let more = match side {
            Side::Input => list![self.undef(self.t.int)],
            _ => List::new(),
        };
        for spot in spots {
            out.push(self.receive_number(op, spot, &more));
        }
    }
    /// Reads one number of an input. `more` are the operands that say of which vertex it is.
    pub fn receive_number(&mut self, op: u16, spot: Spot, more: &[Value]) -> Value {
        let from = self.exchanged(spot.scalar);
        let llvm = self.t.scalar(from);
        let mut args = list![self.int(spot.id), self.int(spot.row), self.byte(spot.col)];
        args.extend_from_slice(more);
        let v = self.dx_call(op, llvm, &args);
        self.convert(from, spot.scalar, v)
    }
    /// Whether a value could ever go from one stage to the next, and an error if not.
    ///
    /// The source chooses the length of an array, so this has to come before anything that is done for each number.
    fn can_pass(&mut self, t: TypeId) -> bool {
        let n = self.leaf_count(t);
        if n > MOST_NUMBERS as u64 {
            self.exceeds(
                text!("a value that goes into or out of a stage has {n} numbers, and Direct3D passes 128 at most"),
                "pass less, or put it into a buffer",
            );
        }
        n <= MOST_NUMBERS as u64
    }
    /// The values at each corner of the triangle, without interpolation.
    fn receive_corners(&mut self, t: TypeId, len: u32, io: &Io, out: &mut List<Value>) {
        const CORNERS: u32 = 3;
        if len > CORNERS {
            self.exceeds(
                text!("this input has {len} values, and a triangle has {CORNERS} corners"),
                "write 3 as the length of the array",
            );
            return;
        }
        if !self.can_pass(t) {
            return;
        }
        let Some(shape) = self.shape(t) else {
            self.unsupported("a parameter of the entry point with this type in DXIL");
            return;
        };
        let id = self.add_element(&shape, io, Side::Input);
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
                self.refuse_other_position();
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
    pub fn refuse_other_position(&mut self) {
        self.exceeds(
            "Direct3D has `SV_Position` only for the place where the shader runs".into(),
            "pass the position a second time with a semantic of its own, and compute that",
        );
    }
    /// The meaning of an input that is a parameter or a member of one.
    pub fn meaning_of(&self, v: Val, defs: &Table<ValueId, Option<InstId>>) -> Option<System> {
        let v = v.as_value()?;
        let param = |v: ValueId| self.b.params().iter().position(|p| p == v);
        let Some(id) = defs[v] else {
            return self.func.params[param(v)?].io?.system;
        };
        let (i, of) = (&self.b.insts[id], self.b.args(id).first()?.as_value()?);
        match (i.op, self.m.ty(self.b.values[of])) {
            (Op::Field, Type::Struct(s)) if param(of).is_some() => {
                self.m.structs[s].fields[i.data as usize].io?.system
            }
            _ => None,
        }
    }
    /// The parameters that hold this value of the hardware, alone or in a struct.
    pub fn holders(&self, x: System) -> impl Iterator<Item = (&Param, ValueId)> {
        let is = move |io: Option<Io>| io.is_some_and(|io| io.system == Some(x));
        let params = self.func.params.iter().zip(self.b.params().iter());
        params.filter(move |&(p, v)| {
            let is_inside = || match self.m.ty(self.b.values[v]) {
                Type::Struct(s) => self.m.structs[s].fields.iter().any(|f| is(f.io)),
                _ => false,
            };
            is(p.io) || is_inside()
        })
    }
    /// Whether a parameter gets this value of the hardware.
    pub fn receives(&self, x: System) -> bool {
        self.holders(x).any(|(p, _)| matches!(p.mode, Mode::In))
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
            // A register holds a row or a column.
            Type::Matrix {
                scalar,
                rows,
                cols,
                major,
            } => {
                let is_by_row = major == Major::Row;
                let place = |r, c| if is_by_row { (r, c) } else { (c, r) };
                let row = |r| (0..cols as u32).map(move |c| place(r, c));
                let (lines, width) = if is_by_row {
                    (rows, cols)
                } else {
                    (cols, rows)
                };
                Shape {
                    scalar,
                    rows: lines as u32,
                    cols: width,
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
                    let help = "pass each number as two of 32 bits";
                    self.absent("numbers of 64 bits between two stages", help);
                }
                s
            }
        }
    }
    /// Whether a parameter is listed in a signature. The others have operations of their own.
    fn is_element(&self, s: System) -> bool {
        match self.stage() {
            Some(Stage::Vertex) => !matches!(
                s,
                System::ViewId
                    | System::StartVertex
                    | System::StartInstance
                    | System::WaveLaneCount
                    | System::WaveLaneIndex
                    | System::QuadLaneIndex
            ),
            Some(Stage::Fragment) => !matches!(
                s,
                System::ViewId
                    | System::Coverage
                    | System::InnerCoverage
                    | System::WaveLaneCount
                    | System::WaveLaneIndex
                    | System::QuadLaneIndex
            ),
            Some(Stage::Geometry) => s == System::PrimitiveId,
            Some(Stage::Domain) => !matches!(
                s,
                System::DomainLocation
                    | System::PrimitiveId
                    | System::ViewId
                    | System::WaveLaneCount
                    | System::WaveLaneIndex
                    | System::QuadLaneIndex
            ),
            _ => false,
        }
    }
    fn placing(&mut self, io: &Io, side: Side) -> Placing {
        let (Some(s), Some(stage)) = (io.system, self.stage()) else {
            return Placing::Free;
        };
        let is_input = side == Side::Input;
        // Where the hardware makes a triangle, it knows things that no vertex has.
        let of_triangle = match stage {
            Stage::Fragment => is_input,
            Stage::Geometry => !is_input,
            _ => false,
        };
        let to_pixels = stage == Stage::Fragment && is_input;
        let known = match (stage, side) {
            (Stage::Vertex, Side::Input) => match s {
                System::VertexId | System::InstanceId => Some(Placing::System),
                // To the hardware that reads vertices, these are only names.
                System::Position
                | System::RenderTargetArrayIndex
                | System::ViewportArrayIndex
                | System::ClipDistance
                | System::CullDistance => Some(Placing::Free),
                _ => None,
            },
            (Stage::Hull | Stage::Domain, Side::Patch) => match s {
                System::TessFactor | System::InsideTessFactor => Some(Placing::Factor),
                System::Position
                | System::RenderTargetArrayIndex
                | System::ViewportArrayIndex
                | System::ClipDistance
                | System::CullDistance => Some(Placing::Free),
                _ => None,
            },
            (Stage::Mesh, Side::Output) => match s {
                System::Position => Some(Placing::System),
                System::ClipDistance | System::CullDistance => Some(Placing::Distance),
                _ => None,
            },
            (Stage::Mesh, Side::Patch) => match s {
                System::RenderTargetArrayIndex
                | System::ViewportArrayIndex
                | System::PrimitiveId
                | System::ShadingRate => Some(Placing::System),
                System::CullPrimitive => Some(Placing::None),
                _ => None,
            },
            (Stage::Vertex | Stage::Hull | Stage::Domain | Stage::Geometry, _)
            | (Stage::Fragment, Side::Input) => match s {
                System::Position | System::RenderTargetArrayIndex | System::ViewportArrayIndex => {
                    Some(Placing::System)
                }
                System::ClipDistance | System::CullDistance => Some(Placing::Distance),
                System::InstanceId => Some(Placing::Free),
                System::ShadingRate => {
                    self.need(4, "the shading rate as a semantic");
                    Some(Placing::System)
                }
                System::PrimitiveId | System::IsFrontFace if of_triangle => {
                    Some(Placing::Generated)
                }
                System::PrimitiveId if stage == Stage::Geometry => Some(Placing::None),
                System::SampleIndex if to_pixels => Some(Placing::None),
                System::Barycentrics if to_pixels => {
                    self.need(1, "`SV_Barycentrics`");
                    Some(Placing::None)
                }
                _ => None,
            },
            (Stage::Fragment, _) => match s {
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
            let what = if is_input { "input" } else { "output" };
            self.unsupported(text!(
                "`{}` as an {what} of {} in DXIL",
                s.name(),
                stage.title()
            ));
            Placing::Free
        })
    }
    /// Lists a value in the signature and gives its number.
    fn add_element(&mut self, shape: &Shape, io: &Io, side: Side) -> u32 {
        let scalar = shape.scalar;
        let placing = self.placing(io, side);
        let system = io.system.filter(|_| {
            // As a mere name, a semantic of the hardware has no meaning.
            placing != Placing::Free
        });
        let name = match io.system {
            Some(s) => s.name().into(),
            None => self.name_of(io.semantic),
        };
        let mode = match (self.stage(), side) {
            // Nothing is between these and the memory, the patch or the program that reads them.
            (Some(Stage::Vertex), Side::Input)
            | (Some(Stage::Fragment), Side::Output)
            | (Some(Stage::Hull | Stage::Domain), Side::Patch) => mode::UNDEFINED,
            (Some(Stage::Geometry), Side::Input) if placing == Placing::None => mode::UNDEFINED,
            // All of a primitive has the same.
            (Some(Stage::Mesh), Side::Patch) => mode::CONSTANT,
            _ => interpolation(io.interp, scalar, system),
        };
        let scalar = match system {
            // The runtime wants this one as a whole word, although other values of the type `bool` keep it.
            Some(System::IsFrontFace) => Scalar::U32,
            _ => scalar,
        };
        let e = Element {
            name,
            index: io.index,
            kind: kind(system),
            placing,
            scalar,
            rows: shape.rows,
            cols: shape.cols,
            mode,
            row: None,
            col: 0,
            used: 0,
            chosen: 0,
            stream: match side {
                Side::Output => self.streams.len() as u8,
                _ => 0,
            },
        };
        if let Some(id) = self.known_element(side, &e) {
            return id;
        }
        let s = self.side_mut(side);
        s.elements.push(e);
        s.elements.len() as u32 - 1
    }
    /// Lists a value in a signature, and tells the place of each of its numbers.
    pub fn enlist(&mut self, t: TypeId, io: Option<Io>, side: Side, out: &mut List<Spot>) {
        let m = self.m;
        match (m.ty(t), io) {
            (Type::Void, _) => {}
            (Type::Struct(s), None) => {
                for f in &m.structs[s].fields {
                    self.enlist(f.ty, f.io, side, out);
                }
            }
            (_, Some(mut io)) => {
                if !self.can_pass(t) {
                    return;
                }
                if io.system.is_none()
                    && (self.stage(), side) == (Some(Stage::Fragment), Side::Output)
                {
                    // Nothing else receives it, so it goes to the render target of its location, as in the other languages.
                    io.index = io.location.unwrap_or(io.index);
                    io.system = Some(System::Target);
                }
                let Some(mut shape) = self.shape(t) else {
                    self.unsupported("an input or output with this type in DXIL");
                    return;
                };
                // Each render target is an element of its own.
                let is_split = io.system == Some(System::Target);
                let parts = if is_split { shape.rows } else { 1 };
                shape.rows /= parts;
                let mut ids = List::new();
                for k in 0..parts {
                    let index = io.index.wrapping_add(k);
                    ids.push(self.add_element(&shape, &Io { index, ..io }, side));
                }
                for &(row, col) in &shape.places {
                    let (id, row) = match is_split {
                        true => (ids[row as usize], 0),
                        false => (ids[0], row),
                    };
                    out.push(Spot {
                        id,
                        row,
                        col,
                        scalar: shape.scalar,
                    });
                }
            }
            (_, None) => self.internal(text!("an input or output has no semantic")),
        }
    }
    /// Writes the results of the entry point.
    pub fn send(&mut self, values: &[Value]) {
        let op = match self.is_fold() {
            true => op::STORE_PATCH_CONSTANT,
            false => op::STORE_OUTPUT,
        };
        let sent = core::mem::take(&mut self.sent);
        self.send_numbers(op, &sent, values, Among::default());
        self.sent = sent;
    }
    pub fn send_numbers(&mut self, op: u16, to: &[Spot], values: &[Value], among: Among) {
        for (spot, &v) in to.iter().zip(values) {
            let s = spot.scalar;
            let to = self.exchanged(s);
            let ty = self.t.scalar(to);
            let v = if self.is_undef(v) {
                self.scalar(s, 0)
            } else {
                v
            };
            let v = self.convert(s, to, v);
            let (id, mut row, col) = (self.int(spot.id), self.int(spot.row), self.byte(spot.col));
            if let Some(behind) = among.behind {
                row = self.bin(super::ir::Binary::Add, behind, row);
            }
            let mut args = list![id, row, col, v];
            args.extend(among.number);
            self.dx_call(op, ty, &args);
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
            System::DomainLocation => {
                let float = self.t.float;
                return (0..n)
                    .map(|c| {
                        let c = self.byte(c);
                        let v = self.dx_call(op::DOMAIN_LOCATION, float, &[c]);
                        self.convert(Scalar::F32, to, v)
                    })
                    .collect();
            }
            System::PrimitiveId => (op::PRIMITIVE_ID, int),
            System::GsInstanceId => (op::GS_INSTANCE_ID, int),
            System::OutputControlPointId => (op::OUTPUT_CONTROL_POINT_ID, int),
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
                self.unsupported(text!("`{}` in {} in DXIL", s.name(), self.title()));
                return List::new();
            }
        };
        let v = self.dx_call(op, of, &[]);
        list![self.convert(Scalar::U32, to, v)]
    }
}
