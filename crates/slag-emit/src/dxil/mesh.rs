//! Mesh shaders, which give vertices and primitives by their numbers, and amplification shaders, which start them.
//!
//! One passes the other a payload. It is the only thing here that is a struct in memory, because both shaders have to lay it out in the same way.
//! They can come from different compilers, so the struct is the one that DXC makes: a vector is an array, and so is a matrix, in the order that its type names.

use super::depend::deciders;
use super::emit::{Emitter, Known};
use super::io::{Among, Spot};
use super::ir::{self as ll, Binary, BlockId, Function, InstId as LlInst, MdId, Ty, TyId, Value};
use super::memory::{Cell, Place};
use super::signature::{Element, Side};
use super::table::op;
use slag_base::{Id, List, Loc, Map, Set, Text, list, text};
use slag_ir::*;

/// Threads of a group in each direction, and all together.
pub const THREADS: u32 = 128;
/// The most vertices, and the most primitives.
const PARTS: u32 = 256;
const PAYLOAD: u32 = 1 << 14;
/// Bytes of everything that a group gives, also together with what it receives.
const GIVEN: u32 = 1 << 15;
const EXCHANGED: u32 = 47 << 10;
/// Registers of a vertex and a primitive together.
pub const ROWS: u32 = 32;

/// A parameter of a mesh shader that takes vertices, primitives or the numbers of vertices.
#[derive(Debug)]
pub struct Taker {
    param: ValueId,
    kind: Outlet,
    spots: List<Spot>,
}

/// A part of what a taker holds.
#[derive(Clone, Copy, Debug)]
pub struct Given {
    taker: u32,
    /// Which vertex or primitive it is.
    number: Value,
    /// The first of its numbers among those of the vertex.
    pub first: u32,
    /// How many registers it is behind the place of the first number, where that is known only when the code runs.
    behind: Option<Value>,
}

/// A part of a payload.
#[derive(Clone, Debug)]
pub struct Packed {
    pub ptr: Value,
    /// The steps from the whole struct to the part.
    path: List<Value>,
    /// For a row of a matrix, its number and the shape of the matrix. Its numbers need not follow each other.
    row: Option<(Value, Shape)>,
}

/// How a matrix lies in a payload or a record.
#[derive(Clone, Copy, Debug)]
struct Shape {
    rows: u32,
    cols: u32,
    by_rows: bool,
}

/// The numbers of a matrix lie as its type says, because other shaders look for them there.
fn shape_of(ty: Type) -> Option<Shape> {
    let Type::Matrix {
        rows, cols, major, ..
    } = ty
    else {
        return None;
    };
    Some(Shape {
        rows: rows as u32,
        cols: cols as u32,
        by_rows: major == Major::Row,
    })
}

/// The parts of a mesh, or what starts one.
#[derive(Default, Debug)]
pub struct Mesh {
    pub takers: List<Taker>,
    /// The globals that an amplification shader sends as its payload, with their memory once somebody has asked for it.
    payloads: Map<GlobalId, Option<Value>>,
    /// Bytes of the payload.
    pub payload: u32,
    /// Where in the source the instructions with numbers from the first up to the second come from.
    places: List<(usize, usize, Loc)>,
}

impl Emitter<'_> {
    /// Whether the threads of the shader run in groups that share memory.
    pub fn has_groups(&self) -> bool {
        match self.stage() {
            Some(Stage::Compute | Stage::Mesh | Stage::Amplification) => true,
            // Each record of such a node starts one thread, which is in no group.
            Some(Stage::Node) => {
                let node = self.setup().node;
                node.is_none_or(|n| n.launch != Launch::Thread)
            }
            _ => false,
        }
    }
    /// Whether the code may use what the threads of a group share. For an exported function its callers have to know this.
    pub fn can_share(&self) -> bool {
        self.has_groups() || self.stage().is_none()
    }

    // What a mesh shader gives.

    pub fn receive_taker(&mut self, v: ValueId, (of, kind): (TypeId, Outlet), io: Option<Io>) {
        let side = match kind {
            Outlet::Primitives => Side::Patch,
            _ => Side::Output,
        };
        let mut spots = List::new();
        if kind != Outlet::Indices
            && let Type::Array { elem, .. } = self.m.ty(of)
        {
            self.enlist(elem, io, side, &mut spots);
        }
        self.mesh.takers.push(Taker {
            param: v,
            kind,
            spots,
        });
    }
    pub fn mesh_op(&mut self, i: &Inst, args: &[Val]) {
        let start = self.build.f.insts.len();
        self.write_mesh_op(i, args);
        let end = self.build.f.insts.len();
        self.mesh.places.push((start, end, self.loc));
    }
    fn write_mesh_op(&mut self, i: &Inst, args: &[Val]) {
        match i.op {
            Op::MeshCounts => {
                let counts = [self.leaf(args[0]), self.leaf(args[1])];
                self.dx_call(op::SET_MESH_OUTPUT_COUNTS, self.t.void, &counts);
            }
            Op::DispatchMesh => {
                let mut all: List<Value> = args[..3].iter().map(|&n| self.leaf(n)).collect();
                let Some(Place::Packed(p)) = self.place(args[3]) else {
                    self.internal(text!("a payload is not in memory of its own"));
                    return;
                };
                all.push(p.ptr);
                let of = self.type_of(p.ptr);
                self.dx_call(op::DISPATCH_MESH, of, &all);
            }
            _ => {
                let taker = args[0].as_value();
                let taker = self.mesh.takers.iter().position(|t| Some(t.param) == taker);
                let Some(taker) = taker else {
                    self.internal(text!("a part of a mesh goes to something that takes none"));
                    return;
                };
                let given = Given {
                    taker: taker as u32,
                    number: self.index(args[1]),
                    first: 0,
                    behind: None,
                };
                if i.op == Op::OutletSet {
                    let values = self.leaves(args[2]);
                    self.give_part(given, &values);
                } else if let Some(r) = i.results.first() {
                    self.set(r, Known::Place(Place::Given(given)));
                }
            }
        }
    }
    /// Goes to an element of an array, a vector or a matrix. `size` is how many numbers it has.
    pub fn step_given(&mut self, p: &mut Given, size: u32, len: u32, index: Value) {
        if let Some(n) = self.out.as_int(index) {
            p.first = p.first.wrapping_add((n as u32).wrapping_mul(size));
            return;
        }
        // Only the register can be chosen while the code runs, so all elements have to look the same there.
        let spots = &self.mesh.takers[p.taker as usize].spots;
        let own = spots.get(p.first as usize..).unwrap_or(&[]);
        let own = own.get(..(size as usize).saturating_mul(len as usize));
        let own = own.unwrap_or(&[]);
        let rows = match (own.first(), own.get(size as usize)) {
            (Some(a), Some(b)) => b.row.wrapping_sub(a.row),
            _ => 0,
        };
        let fits = own.iter().enumerate().all(|(k, s)| {
            let (n, like) = (k as u32 / size, &own[k % size as usize]);
            (s.id, s.col) == (like.id, like.col)
                && s.row == like.row.wrapping_add(n.wrapping_mul(rows))
        });
        if own.is_empty() || !fits {
            self.unsupported(
                "a part of what a mesh shader gives that a variable chooses, except elements of an array, in DXIL",
            );
            return;
        }
        let rows = self.int(rows);
        let step = self.bin(Binary::Mul, index, rows);
        p.behind = Some(match p.behind {
            Some(before) => self.bin(Binary::Add, before, step),
            None => step,
        });
    }
    /// Gives some numbers of a vertex or a primitive.
    pub fn give_part(&mut self, p: Given, values: &[Value]) {
        let start = self.build.f.insts.len();
        self.write_part(p, values);
        let end = self.build.f.insts.len();
        self.mesh.places.push((start, end, self.loc));
    }
    fn write_part(&mut self, p: Given, values: &[Value]) {
        let taker = &self.mesh.takers[p.taker as usize];
        let op = match taker.kind {
            Outlet::Indices => {
                if p.first != 0 || !matches!(values.len(), 2 | 3) {
                    self.unsupported("giving a single number of a line or a triangle in DXIL");
                    return;
                }
                let mut all = list![p.number];
                all.extend_from_slice(values);
                all.resize(4, self.int(0));
                self.dx_call(op::EMIT_INDICES, self.t.void, &all);
                return;
            }
            Outlet::Primitives => op::STORE_PRIMITIVE_OUTPUT,
            _ => op::STORE_VERTEX_OUTPUT,
        };
        let spots = taker.spots.iter().skip(p.first as usize);
        let spots: List<Spot> = spots.copied().collect();
        let among = Among {
            behind: p.behind,
            number: Some(p.number),
        };
        self.send_numbers(op, &spots, values, among);
    }

    // Payloads.

    /// Finds the variables that go to mesh shaders. All code has to see them as the struct that is sent.
    ///
    /// A copy at the end would not do: threads may write different parts of it, and all of them are done only when the mesh shaders start.
    pub fn find_payloads(&mut self) {
        let sends = self
            .b
            .insts
            .iter()
            .filter(|(_, i)| i.op == Op::DispatchMesh);
        for (_, i) in sends {
            if let Some(g) = self.global_of(self.b.args.slice(i.args)[3]) {
                self.mesh.payloads.insert(g, None);
            }
        }
    }
    /// The type of a payload, a record or a part of them.
    pub fn packed_type(&mut self, t: TypeId) -> TyId {
        let m = self.m;
        let is_record = self.stage() == Some(Stage::Node);
        // Outside of libraries the validator refuses vectors in memory, and in records DXC has none either.
        let has_vectors = self.stage().is_none_or(Stage::is_of_rays);
        let (scalar, len) = match m.ty(t) {
            Type::Struct(id) => {
                let known = match is_record {
                    true => &self.records,
                    false => &self.rays.structs,
                };
                if let Some(&ty) = known.get(&id) {
                    return ty;
                }
                let s = &m.structs[id];
                let fields = s.fields.iter().map(|f| self.packed_type(f.ty)).collect();
                let name = text!("struct.{}", self.name_of(s.name));
                let ty = self.free_struct(&name, fields);
                let known = match is_record {
                    true => &mut self.records,
                    false => &mut self.rays.structs,
                };
                known.insert(id, ty);
                return ty;
            }
            Type::Array { elem, len, .. } => {
                let elem = self.packed_type(elem);
                return self.out.add_type(Ty::Array(len as u64, elem));
            }
            Type::Vector(s, n) if has_vectors => {
                let one = self.t.scalar(super::build::stored(s));
                self.note_16(one);
                return self.out.add_type(Ty::Vector(n as u32, one));
            }
            Type::Scalar(s) => (Some(s), None),
            ty => (ty.scalar(), Some(self.leaf_count(t))),
        };
        let Some(scalar) = scalar else {
            self.unsupported("a payload or a record with something that is not a number in DXIL");
            return self.t.int;
        };
        let one = self.t.scalar(super::build::stored(scalar));
        self.note_16(one);
        match len {
            Some(len) => self.out.add_type(Ty::Array(len, one)),
            None => one,
        }
    }
    /// A struct with a name that no other one has. The number is there in any case, as in what DXC makes of the text.
    fn free_struct(&mut self, name: &str, fields: List<TyId>) -> TyId {
        let is_taken = |whole: &Text| {
            let mut all = self.out.types.iter();
            let own = whole.strip_prefix("struct.").unwrap_or_default();
            // The types in the signatures of exported functions have to keep their names.
            all.any(|t| matches!(t, Ty::Struct { name, .. } if name == whole))
                || self.exported.structs.iter().any(|(_, name)| &**name == own)
        };
        let mut all = (0..).map(|n: u32| text!("{name}_{n}"));
        let free = all.find(|whole| !is_taken(whole)).unwrap_or_default();
        self.known_struct(&free, fields)
    }
    /// The memory from which mesh shaders get their payload, if the variable has it.
    pub fn sent_payload(&mut self, id: GlobalId) -> Option<Packed> {
        if let Some(ptr) = *self.mesh.payloads.get(&id)? {
            return Some(Packed::new(ptr));
        }
        let g = &self.m.globals[id];
        let ty = self.packed_type(g.ty);
        if !matches!(self.out.ty(ty), Ty::Struct { .. }) {
            self.unsupported("a payload that is not a struct in DXIL");
        }
        let (size, align) = self.size_of(ty);
        self.mesh.payload = size;
        let var = ll::Var {
            name: self.name_of(g.name),
            ty,
            ptr: self.out.ptr(ty, ll::SHARED),
            space: ll::SHARED,
            constant: false,
            init: Some(self.undef(ty)),
            linkage: ll::EXTERNAL,
            align: align.trailing_zeros() as u8 + 1,
            unnamed_addr: false,
        };
        let ptr = Value::Var(self.out.vars.push(var));
        self.mesh.payloads.insert(id, Some(ptr));
        Some(Packed::new(ptr))
    }
    pub fn receive_payload(&mut self, v: ValueId) {
        let ty = self.packed_type(self.b.values[v]);
        self.mesh.payload = self.size_of(ty).0;
        if self.has_failed() {
            return;
        }
        let of = self.out.ptr(ty, 0);
        let ptr = self.dx_call(op::GET_MESH_PAYLOAD, of, &[]);
        // Nobody changes it, so each part is read where the code needs it.
        self.set(v, Known::Place(Place::Packed(Packed::new(ptr))));
    }
    /// The part of a payload that a value is, if it is one that was not read yet.
    pub fn packed(&self, v: Val) -> Option<Packed> {
        match self.known(v) {
            Some(Known::Place(Place::Packed(p))) => Some(p.clone()),
            _ => None,
        }
    }
    /// Goes to an element of an array, a vector or a matrix.
    pub fn step_packed(&mut self, p: &mut Packed, whole: Type, index: Value) {
        if let Some(shape) = shape_of(whole) {
            p.row = Some((index, shape));
            return;
        }
        let index = match p.row.take() {
            Some((row, Shape { cols, by_rows, .. })) if by_rows => {
                let cols = self.int(cols);
                let start = self.bin(Binary::Mul, row, cols);
                self.bin(Binary::Add, start, index)
            }
            Some((row, Shape { rows, .. })) => {
                let rows = self.int(rows);
                let start = self.bin(Binary::Mul, index, rows);
                self.bin(Binary::Add, start, row)
            }
            None => index,
        };
        p.path.push(index);
    }
    /// The address of each number in a part of a payload, in the order in which code has them.
    fn visit_packed(&mut self, p: &Packed, t: TypeId, out: &mut List<(Packed, Scalar)>) {
        let m = self.m;
        let ty = m.ty(t);
        let steps = match ty {
            Type::Struct(s) => {
                for (k, f) in (0..).zip(&m.structs[s].fields) {
                    let field = p.field(self.int(k));
                    self.visit_packed(&field, f.ty, out);
                }
                return;
            }
            Type::Array { len, .. } => len,
            Type::Matrix { rows, cols, .. } => {
                let by_rows = shape_of(ty).is_some_and(|s| s.by_rows);
                for k in 0..rows as u32 * cols as u32 {
                    let (row, col) = (k / cols as u32, k % cols as u32);
                    let place = self.int(if by_rows { k } else { col * rows as u32 + row });
                    out.extend(ty.scalar().map(|s| (p.field(place), s)));
                }
                return;
            }
            Type::Vector(_, n) => n as u32,
            _ => {
                out.extend(ty.scalar().map(|s| (p.clone(), s)));
                return;
            }
        };
        for k in 0..steps {
            let index = self.int(k);
            let mut part = p.clone();
            self.step_packed(&mut part, ty, index);
            match ty {
                Type::Array { elem, .. } => self.visit_packed(&part, elem, out),
                _ => out.extend(ty.scalar().map(|s| (part, s))),
            }
        }
    }
    /// The address of a part that is a struct, as operations take it.
    pub fn packed_struct(&mut self, p: &Packed, t: TypeId) -> Value {
        let to = self.packed_type(t);
        self.packed_part(p, to)
    }
    pub fn packed_address(&mut self, p: &Packed, s: Scalar) -> Value {
        let to = self.t.scalar(super::build::stored(s));
        self.packed_part(p, to)
    }
    /// The address of a part, which has this type.
    pub fn packed_part(&mut self, p: &Packed, to: TyId) -> Value {
        if p.path.is_empty() {
            return p.ptr;
        }
        let Some(Ty::Ptr(whole, space)) = Some(self.out.ty(self.type_of(p.ptr)).clone()) else {
            return p.ptr;
        };
        let ptr = self.out.ptr(to, space);
        let mut args = list![p.ptr, self.int(0)];
        args.extend_from_slice(&p.path);
        let v = self.inst(ll::Op::Gep, ptr, &args, 0);
        if let Value::Inst(i) = v {
            self.build.f.insts[i].inner = Some(whole);
        }
        v
    }
    /// The numbers that code can have at once from a payload.
    fn parts_of_payload(&mut self, p: &Packed, t: TypeId) -> List<(Packed, Scalar)> {
        let mut parts = List::new();
        if self.leaf_count(t) > super::emit::MAX_LEAVES {
            self.unsupported("values with so many numbers in DXIL");
        } else {
            self.visit_packed(p, t, &mut parts);
        }
        parts
    }
    pub fn load_packed(&mut self, p: &Packed, t: TypeId) -> List<Value> {
        let mut out = List::new();
        for (part, s) in self.parts_of_payload(p, t) {
            let ptr = self.packed_address(&part, s);
            out.push(self.load_from(ptr, Cell::Number(s)));
        }
        out
    }
    pub fn store_packed(&mut self, p: &Packed, t: TypeId, values: &[Value]) {
        let parts = self.parts_of_payload(p, t);
        for ((part, s), &v) in parts.iter().zip(values) {
            if !self.is_undef(v) {
                let ptr = self.packed_address(part, *s);
                self.store_to(ptr, Cell::Number(*s), v);
            }
        }
    }
    /// The bytes that a type takes in memory, and the multiple at which it starts.
    pub fn size_of(&self, t: TyId) -> (u32, u32) {
        match self.out.ty(t) {
            Ty::Array(n, t) => {
                let (size, align) = self.size_of(*t);
                (size.saturating_mul(*n as u32), align)
            }
            // DXC starts a vector where one of its numbers can start.
            Ty::Vector(n, t) => {
                let (size, align) = self.size_of(*t);
                (size.saturating_mul(*n), align)
            }
            Ty::Struct { fields, .. } => {
                let mut size = 0u32;
                let mut most = 1;
                for &f in fields {
                    let (own, align) = self.size_of(f);
                    size = up_to(size, align).saturating_add(own);
                    most = most.max(align);
                }
                (up_to(size, most), most)
            }
            Ty::Half => (2, 2),
            Ty::Double => (8, 8),
            Ty::Int(n) => {
                let bytes = n.div_ceil(8).next_power_of_two();
                (bytes, bytes)
            }
            _ => (4, 4),
        }
    }

    // What the stages say about themselves.

    /// The number of DXIL for what the vertices of a mesh make together.
    pub fn topology(&self) -> u32 {
        match self.setup().gives {
            Some(Primitive::Line) => 1,
            Some(Primitive::Triangle | Primitive::TriangleCw | Primitive::TriangleCcw) => 2,
            _ => 0,
        }
    }
    /// The properties of a stage in this file: the tag and what belongs to it.
    pub fn mesh_properties(&mut self) -> Option<(u32, MdId)> {
        const MESH: u32 = 9;
        const AMPLIFICATION: u32 = 10;
        let s = self.setup();
        let (tag, rest): (u32, List<u32>) = match self.stage() {
            Some(Stage::Mesh) => {
                let topology = self.topology();
                (
                    MESH,
                    list![s.vertices, s.primitives, topology, self.mesh.payload],
                )
            }
            Some(Stage::Amplification) => (AMPLIFICATION, list![self.mesh.payload]),
            _ => return None,
        };
        let size = self.group_size();
        let size = size.iter().map(|&n| Some(self.out.md_int(32, n))).collect();
        let mut items = list![Some(self.out.md_node(size))];
        items.extend(rest.into_iter().map(|n| Some(self.out.md_int(32, n))));
        Some((tag, self.out.md_node(items)))
    }

    // Limits.

    /// Checks that the shader writes everything that it says it gives, once the finished code has told what it writes.
    pub fn check_written(&mut self) {
        let missing = |e: &&Element| e.used.count_ones() < e.cols as u32;
        let mut all = self.outputs.elements.iter().chain(&self.patch.elements);
        let Some(e) = all
            .find(missing)
            .filter(|_| self.stage() == Some(Stage::Mesh))
        else {
            return;
        };
        let what = text!(
            "a mesh shader never writes all of `{}{}`, and Direct3D does not allow that",
            e.name,
            e.index
        );
        self.loc = self.func.span.start;
        self.exceeds(
            what,
            "write it for each vertex or primitive, or remove it from the struct",
        );
    }
    /// Checks what Direct3D wants from a mesh or amplification shader.
    pub fn check_mesh(&mut self) {
        let bytes = self.mesh.payload;
        if bytes > PAYLOAD {
            self.exceeds(
                text!("the payload has {bytes} bytes, and Direct3D allows {PAYLOAD}"),
                "pass less, or put it into a buffer",
            );
        }
        if self.stage() == Some(Stage::Mesh) {
            self.check_parts();
        }
        let f = &self.build.f;
        let calls = |wanted: &[u16]| {
            let mut found = List::new();
            for (b, block) in f.blocks.iter() {
                for (k, &i) in block.iter().enumerate() {
                    if self.operation(f, i).is_some_and(|o| wanted.contains(&o.0)) {
                        found.push((b, k, self.place_of_part(i)));
                    }
                }
            }
            found
        };
        let found: Option<(Loc, Text, &str)> = if self.stage() == Some(Stage::Mesh) {
            let counts = calls(&[op::SET_MESH_OUTPUT_COUNTS]);
            let gives = calls(&[
                op::EMIT_INDICES,
                op::STORE_VERTEX_OUTPUT,
                op::STORE_PRIMITIVE_OUTPUT,
            ]);
            match counts[..] {
                [] if gives.is_empty() => None,
                [] => Some((
                    gives[0].2,
                    "a mesh shader gives something without saying how much".into(),
                    "call `SetMeshOutputCounts` before the first vertex or primitive",
                )),
                [(b, k, _)] => {
                    let open = without(f, b);
                    let mut early = gives.iter();
                    let early = early.find(|g| open.contains(&g.0) || g.0 == b && g.1 < k);
                    early.map(|g| {
                        (
                            g.2,
                            "a mesh shader can come to this output without having said how many there are".into(),
                            "call `SetMeshOutputCounts` before it, where every thread passes",
                        )
                    })
                }
                [_, (.., at), ..] => Some((
                    at,
                    "a mesh shader calls `SetMeshOutputCounts` in several places, and Direct3D allows one".into(),
                    "compute both numbers first, and call it once with them",
                )),
            }
        } else {
            match calls(&[op::DISPATCH_MESH])[..] {
                [(b, ..)] if deciders(f)[b].is_empty() => None,
                [(.., at)] => Some((
                    at,
                    "an amplification shader calls `DispatchMesh` only sometimes, and Direct3D wants it always".into(),
                    "call it once at the end, with zeros where nothing should be drawn",
                )),
                [] => Some((
                    Loc::NONE,
                    "an amplification shader never calls `DispatchMesh`".into(),
                    "call it once at the end",
                )),
                [_, (.., at), ..] => Some((
                    at,
                    "an amplification shader calls `DispatchMesh` in several places, and Direct3D allows one".into(),
                    "compute the numbers first, and call it once with them",
                )),
            }
        };
        if let Some((at, what, help)) = found {
            let own = self.loc;
            if at != Loc::NONE {
                self.loc = at;
            }
            self.exceeds(what, help);
            self.loc = own;
        }
    }
    /// Where in the source an instruction that belongs to a mesh comes from.
    fn place_of_part(&self, i: LlInst) -> Loc {
        let mut places = self.mesh.places.iter();
        let own = places.find(|(start, end, _)| (*start..*end).contains(&i.index()));
        own.map_or(Loc::NONE, |p| p.2)
    }
    /// Checks how much a mesh shader gives.
    fn check_parts(&mut self) {
        let s = self.setup();
        if self.topology() == 0 {
            self.exceeds(
                "a mesh shader makes something that is neither lines nor triangles".into(),
                "write `[outputtopology(\"triangle\")]` or `[outputtopology(\"line\")]`",
            );
        }
        for (n, what) in [(s.vertices, "vertices"), (s.primitives, "primitives")] {
            if n > PARTS {
                self.exceeds(
                    text!("a mesh shader gives up to {n} {what}, and Direct3D allows {PARTS}"),
                    "divide the mesh among more groups",
                );
            }
        }
        // The hardware reserves them in groups of 32.
        let bytes = |one: u32, n: u32| {
            let n = n.min(PARTS).next_multiple_of(32);
            one.saturating_mul(n).saturating_mul(4)
        };
        let given = bytes(self.outputs.numbers(), s.vertices);
        let given = given.saturating_add(bytes(self.patch.numbers(), s.primitives));
        let help = "give fewer vertices or primitives, or fewer values with each";
        if given > GIVEN {
            self.exceeds(
                text!("a mesh shader gives {given} bytes, and Direct3D allows {GIVEN}"),
                help,
            );
        } else if given.saturating_add(self.mesh.payload) > EXCHANGED {
            self.exceeds(
                text!("a mesh shader gives {given} bytes and receives {}, and Direct3D allows {EXCHANGED} together", self.mesh.payload),
                help,
            );
        }
    }
}

impl Packed {
    pub fn new(ptr: Value) -> Packed {
        Packed {
            ptr,
            path: List::new(),
            row: None,
        }
    }
    /// The part behind one step.
    pub fn field(&self, step: Value) -> Packed {
        let mut p = self.clone();
        p.path.push(step);
        p
    }
}

/// The next multiple of the alignment. A size that no memory has stays as it is.
fn up_to(size: u32, align: u32) -> u32 {
    size.checked_next_multiple_of(align).unwrap_or(size)
}

/// The blocks to which code comes without passing a certain one.
fn without(f: &Function, block: BlockId) -> Set<BlockId> {
    let mut seen: Set<BlockId> = Set::new();
    let mut todo = list![BlockId::new(0)];
    while let Some(b) = todo.pop() {
        if b != block && seen.insert(b) {
            todo.extend(f.successors(b).iter().copied());
        }
    }
    seen
}
