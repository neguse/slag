//! Stages that receive or make whole primitives: tessellation and geometry shaders.
//!
//! A hull shader is two functions. The first one makes the points of a patch, one in each run, and the second one runs once for the patch.
//! The second one is called the fold here. It sees what the first one received and made.

use super::emit::Emitter;
use super::io::{Among, Spot};
use super::ir::{Function, InstId as LlInst, MdId, Value};
use super::signature::{Element, STREAMS, Side, meaning};

use super::table::op;
use slag_base::{List, Map, Set, Text, list, text};
use slag_ir::*;

const FEWER_POINTS: &str = "use fewer points, and say how many with '[outputcontrolpoints]'";
/// The points or vertices that a patch or a stream can have.
const POINTS: u32 = 32;
const VERTICES: u32 = 1024;
/// The numbers that a run of a geometry shader can give, over all vertices.
const NUMBERS: u32 = 1024;
const RUNS: u32 = 32;
/// The most parts into which the hardware divides an edge.
const MOST_PARTS: f32 = 64.0;

/// The vertices of a primitive or the points of a patch, of which code can read any.
#[derive(Clone, Debug)]
pub struct Points {
    /// The operation that reads a number of one of them.
    op: u16,
    spots: List<Spot>,
}

/// A parameter of a geometry shader that takes vertices.
pub struct Stream {
    param: ValueId,
    kind: Outlet,
    spots: List<Spot>,
    /// Some code gives a vertex to it.
    is_used: bool,
}

/// The first function of a hull shader, while the second one is written.
pub struct Before {
    pub code: Function,
    /// The instructions that give handles, with the places of their resources in `Bound::records`.
    pub handles: Map<LlInst, u32>,
    pub used: Set<u32>,
    pub flags: u64,
    /// The description for tools.
    pub told: Option<MdId>,
}

impl Emitter<'_> {
    /// Whether the function is the one of a hull shader that runs once for a patch.
    pub fn is_fold(&self) -> bool {
        self.before.is_some()
    }
    /// Receives a parameter that is not one value, if it is such a one.
    pub fn receive_primitive(&mut self, v: ValueId, p: &Param) -> bool {
        let io = p.io;
        match self.m.ty(self.b.values[v]) {
            Type::Outlet { of, kind } if kind.is_stream() => {
                let mut spots = List::new();
                self.enlist(of, io, Side::Output, &mut spots);
                self.streams.push(Stream {
                    param: v,
                    kind,
                    spots,
                    is_used: false,
                });
                true
            }
            Type::Outlet { of, kind } => {
                self.receive_taker(v, (of, kind), io);
                true
            }
            Type::Struct(_) if io.is_some_and(|io| io.system == Some(System::MeshPayload)) => {
                self.receive_payload(v);
                true
            }
            Type::Array { elem, len, .. }
                if p.patch.is_some() || self.stage() == Some(Stage::Geometry) =>
            {
                let made = self.is_fold() && p.patch == Some(Patch::Made);
                self.receive_points(v, (elem, len), io, made);
                true
            }
            _ => false,
        }
    }
    /// `made` tells that the same shader has made the points before.
    fn receive_points(&mut self, v: ValueId, (t, len): (TypeId, u32), io: Option<Io>, made: bool) {
        let (side, op) = match made {
            true => (Side::Output, op::LOAD_OUTPUT_CONTROL_POINT),
            false => (Side::Input, op::LOAD_INPUT),
        };
        let mut spots = List::new();
        self.enlist(t, io, side, &mut spots);
        if !made {
            self.points = self.points.max(len);
        }
        if len > POINTS {
            let mut params = self.b.params().iter().zip(&self.func.params);
            self.loc = match params.find(|(p, _)| *p == v) {
                Some((_, p)) => p.loc.or(self.func.span).start,
                None => self.func.span.start,
            };
            // The source chooses the length, so nothing may be done for each of them.
            if self.stage() == Some(Stage::Geometry) {
                self.exceeds(
                    text!("a geometry shader receives {len} vertices, and no primitive has more than 6"),
                    "write as many as the primitive has, such as 3 for 'triangle'",
                );
            } else {
                let what = self.too_many_points("receives", len);
                let help = match self.stage() {
                    Some(Stage::Domain) => "write a smaller number in its 'OutputPatch'",
                    _ => "write a smaller number in its 'InputPatch'",
                };
                self.exceeds(what, help);
            }
            return;
        }
        let mut leaves = List::new();
        for n in 0..len {
            let n = self.int(n);
            for &spot in &spots {
                leaves.push(self.receive_number(op, spot, &[n]));
            }
        }
        self.points_of.insert(v, Points { op, spots });
        if !self.has_failed() {
            self.set_leaves(v, &leaves);
        }
    }
    fn too_many_points(&self, does: &str, n: u32) -> Text {
        let shader = self.title();
        text!("{shader} {does} {n} points for each patch, and Direct3D allows from 1 to {POINTS}")
    }
    /// Reads the point with a number that is known only when the code runs, if the value is a parameter with points.
    pub fn point(&mut self, points: Val, index: Value) -> Option<List<Value>> {
        let Points { op, spots } = self.points_of.get(&points.as_value()?)?.clone();
        let read = |&spot| self.receive_number(op, spot, &[index]);
        Some(spots.iter().map(read).collect())
    }
    /// The element that the first function of a hull shader has already for a value of the second one.
    pub fn known_element(&mut self, side: Side, e: &Element) -> Option<u32> {
        if !self.is_fold() || side == Side::Patch {
            return None;
        }
        let elements = &self.side(side).elements;
        let same =
            |o: &Element| o.name.as_str().eq_ignore_ascii_case(&e.name) && o.index == e.index;
        let found = elements.iter().position(same);
        let fits = found.is_none_or(|k| {
            let o = &elements[k];
            (o.scalar, o.rows, o.cols) == (e.scalar, e.rows, e.cols)
        });
        let name = e.title();
        if !fits {
            self.exceeds(
                text!("the two functions of a hull shader have different types for '{name}'"),
                "use the same struct for the points in both",
            );
        } else if found.is_none() && side == Side::Output {
            self.exceeds(
                text!("the function for the patch reads '{name}', which the points do not have"),
                "use the struct that the hull shader returns",
            );
        }
        found.map(|k| k as u32)
    }

    // Geometry shaders.

    fn stream_of(&self, v: Val) -> Option<usize> {
        let v = v.as_value()?;
        self.streams.iter().position(|s| s.param == v)
    }
    pub fn stream_op(&mut self, i: &Inst, args: &[Val]) {
        let Some(n) = args.first().and_then(|&v| self.stream_of(v)) else {
            self.internal(text!("a vertex goes to something that is not a stream"));
            return;
        };
        let stream = self.byte(n as u32);
        if i.op == Op::EndStrip {
            self.dx_call(op::CUT_STREAM, self.t.void, &[stream]);
            return;
        }
        let values = self.leaves(args[1]);
        self.streams[n].is_used = true;
        let spots = self.streams[n].spots.clone();
        self.send_numbers(op::STORE_OUTPUT, &spots, &values, Among::default());
        self.dx_call(op::EMIT_STREAM, self.t.void, &[stream]);
    }
    /// Writes zeros to the streams that get no vertex. Without a vertex they go nowhere, but the validator wants every output written.
    pub fn close_streams(&mut self) {
        let unused = self.streams.iter().filter(|s| !s.is_used);
        let spots: List<Spot> = unused.flat_map(|s| s.spots.iter().copied()).collect();
        let zeros: List<Value> = spots.iter().map(|s| self.scalar(s.scalar, 0)).collect();
        self.send_numbers(op::STORE_OUTPUT, &spots, &zeros, Among::default());
    }

    // Hull shaders.

    /// Ends the first function of a hull shader. The caller goes on with the second one.
    pub fn leave_first(&mut self) -> Before {
        let empty = self.empty_function();
        let code = core::mem::replace(&mut self.build.f, empty);
        self.size += code.insts.len();
        let used = self.bound.records.iter().enumerate();
        Before {
            flags: self.function_needs(&code),
            used: used
                .filter(|(_, r)| r.is_used)
                .map(|(k, _)| k as u32)
                .collect(),
            handles: core::mem::take(&mut self.bound.made),
            told: self.options.lines.is_some().then(|| self.program()),
            code,
        }
    }
    /// Brings the first function up to date with what the second one has found out about the resources.
    pub fn join_first(&mut self) -> Option<Before> {
        let mut before = self.before.take()?;
        let own = core::mem::replace(&mut self.bound.made, core::mem::take(&mut before.handles));
        self.finish_properties(&mut before.code);
        self.number_handles(&mut before.code);
        self.bound.made = own;
        Some(before)
    }

    // What the stages say about themselves.

    /// The points of a patch that the shader receives. Direct3D has no hull shader without any.
    pub fn points(&self) -> u32 {
        match self.stage() {
            Some(Stage::Hull) => self.points.max(1),
            _ => self.points,
        }
    }

    /// The numbers that DXIL has for what a stage takes and gives.
    pub fn shape_of_stage(&self) -> Shape {
        let s = self.setup();
        Shape {
            takes: match s.takes {
                Some(Primitive::Point) => 1,
                Some(Primitive::Line) => 2,
                Some(Primitive::Triangle) => 3,
                Some(Primitive::LineAdj) => 6,
                Some(Primitive::TriangleAdj) => 7,
                Some(Primitive::TriangleCw | Primitive::TriangleCcw) | None => 0,
            },
            streams: match self.streams.first().map(|s| s.kind) {
                Some(Outlet::Points) => 1,
                Some(Outlet::Lines) => 3,
                Some(Outlet::Triangles) => 5,
                _ => 0,
            },
            divides: match s.domain {
                Some(Domain::Isoline) => 1,
                Some(Domain::Triangle) => 2,
                Some(Domain::Quad) => 3,
                None => 0,
            },
            rounds: match s.partitioning {
                Some(Partitioning::Integer) => 1,
                Some(Partitioning::Pow2) => 2,
                Some(Partitioning::FractionalOdd) => 3,
                Some(Partitioning::FractionalEven) => 4,
                None => 0,
            },
            divided: match s.gives {
                Some(Primitive::Point) => 1,
                Some(Primitive::Line) => 2,
                Some(Primitive::TriangleCw) => 3,
                Some(Primitive::TriangleCcw) => 4,
                _ => 0,
            },
        }
    }
    /// The properties of a stage in this file: the tag and what belongs to it.
    pub fn primitive_properties(&mut self, fold: Option<Value>) -> Option<(u32, MdId)> {
        const GEOMETRY: u32 = 1;
        const DOMAIN: u32 = 2;
        const HULL: u32 = 3;
        let (shape, points) = (self.shape_of_stage(), self.points());
        let (s, stage) = (self.setup(), self.stage());
        let mut numbers = |numbers: &[u32]| -> List<Option<MdId>> {
            let node = numbers.iter().map(|&n| Some(self.out.md_int(32, n)));
            node.collect()
        };
        let (tag, items) = match stage {
            Some(Stage::Geometry) => {
                let streams = (1 << self.streams.len()) - 1;
                let all = [
                    shape.takes,
                    s.vertices,
                    streams,
                    shape.streams,
                    s.instances.max(1),
                ];
                (GEOMETRY, numbers(&all))
            }
            Some(Stage::Domain) => (DOMAIN, numbers(&[shape.divides, points])),
            Some(Stage::Hull) => {
                let rest = [
                    points,
                    s.vertices,
                    shape.divides,
                    shape.rounds,
                    shape.divided,
                ];
                let mut rest = numbers(&rest);
                let fold = fold?;
                let ty = self.out.type_in(&self.build.f, fold)?;
                let mut items = list![Some(self.out.md_value(ty, fold))];
                items.append(&mut rest);
                let most = s.max_factor.unwrap_or(MOST_PARTS);
                let most = self.scalar(Scalar::F32, most.to_bits() as u64);
                items.push(Some(self.out.md_value(self.t.float, most)));
                (HULL, items)
            }
            _ => return None,
        };
        Some((tag, self.out.md_node(items)))
    }

    // Limits.

    /// Checks what Direct3D wants from a stage with primitives.
    pub fn check_primitives(&mut self) {
        let mut found: List<(Text, &str)> = List::new();
        let s = self.setup();
        let shape = self.shape_of_stage();
        match self.stage() {
            Some(Stage::Geometry) => {
                let numbers = self.outputs.numbers();
                let all = numbers.saturating_mul(s.vertices);
                if shape.takes == 0 {
                    found.push((
                        "a geometry shader does not say what it receives".into(),
                        "write 'point', 'line', 'triangle', 'lineadj' or 'triangleadj' before the array with the vertices",
                    ));
                }
                if self.streams.is_empty() {
                    found.push((
                        "a geometry shader has no stream for its vertices".into(),
                        "add a parameter such as 'inout TriangleStream<T> stream'",
                    ));
                }
                if s.vertices == 0 || s.vertices > VERTICES {
                    found.push((
                        text!("a geometry shader gives up to {} vertices, and Direct3D allows from 1 to {VERTICES}", s.vertices),
                        "write how many it gives at most, as in '[maxvertexcount(3)]'",
                    ));
                } else if all > NUMBERS {
                    found.push((
                        text!("a geometry shader gives up to {} vertices with {numbers} numbers each, which are {all}, and Direct3D allows {NUMBERS}", s.vertices),
                        "give fewer vertices, or fewer values with each",
                    ));
                }
                if s.instances > RUNS {
                    found.push((
                        text!("a geometry shader runs {} times for each primitive, and Direct3D allows {RUNS}", s.instances),
                        "choose a smaller number for '[instance]'",
                    ));
                }
                let is_point = |s: &Stream| s.kind == Outlet::Points;
                if self.streams.len() > 1 && !self.streams.iter().all(is_point) {
                    found.push((
                        "a geometry shader has several streams, and some of them are not made of points".into(),
                        "use only 'PointStream' when there is more than one",
                    ));
                }
                if self.streams.len() > STREAMS {
                    found.push((
                        text!("a geometry shader has more than {STREAMS} streams"),
                        "put the vertices into fewer streams",
                    ));
                }
            }
            Some(Stage::Hull | Stage::Domain) => self.check_patch(shape, &mut found),
            Some(Stage::Mesh | Stage::Amplification) => self.check_mesh(),
            _ => {}
        }
        for (what, help) in found {
            self.exceeds(what, help);
        }
    }
    fn check_patch(&self, shape: Shape, found: &mut List<(Text, &str)>) {
        let s = self.setup();
        let shader = self.title();
        let is_hull = self.stage() == Some(Stage::Hull);
        let mut missing =
            |what: &str, help| found.push((text!("{shader} does not say {what}"), help));
        if shape.divides == 0 {
            missing(
                "what it divides",
                "add an attribute such as '[domain(\"tri\")]'",
            );
        }
        if is_hull && shape.rounds == 0 {
            missing(
                "how it rounds the number of parts",
                "add an attribute such as '[partitioning(\"integer\")]'",
            );
        }
        if is_hull && shape.divided == 0 {
            missing(
                "what it makes",
                "add an attribute such as '[outputtopology(\"triangle_cw\")]'",
            );
        }
        // The output of a line is a line, and that of everything else a triangle.
        let is_line = shape.divides == 1;
        if is_hull && (is_line && shape.divided > 2 || !is_line && shape.divided == 2) {
            found.push((
                "a hull shader makes primitives that its domain cannot have".into(),
                "use 'line' with the domain 'isoline', and triangles with the others",
            ));
        }
        if s.vertices > POINTS || is_hull && s.vertices == 0 {
            found.push((self.too_many_points("makes", s.vertices), FEWER_POINTS));
        }
        if let Some(most) = s.max_factor
            && !(1.0..=MOST_PARTS).contains(&most)
        {
            found.push((
                text!("a hull shader divides edges into up to {most:?} parts, and Direct3D allows from 1 to {MOST_PARTS:?}"),
                "choose a number for '[maxtessfactor]' in this range",
            ));
        }
        // The factors are known when both functions are done, and nobody knows how many a missing domain needs.
        if is_hull && !self.is_fold() || shape.divides == 0 {
            return;
        }
        let (edges, inside) = match shape.divides {
            1 => (2, 0),
            2 => (3, 1),
            _ => (4, 2),
        };
        let has = |kind| {
            let mut elements = self.patch.elements.iter();
            let of_kind = elements.find(|e| e.kind == kind);
            of_kind.map_or(0, Element::numbers)
        };
        let is_wrong = |has: u32, needs: u32| has != needs && (is_hull || has != 0);
        let numbers = |n: u32| if n == 1 { "number" } else { "numbers" };
        let outer = has(meaning::TESS_FACTOR);
        let inner = has(meaning::INSIDE_TESS_FACTOR);
        let what = match (is_wrong(outer, edges), is_wrong(inner, inside)) {
            (false, false) => return,
            (true, false) => text!(
                "{shader} has {outer} {} for 'SV_TessFactor', and its domain needs {edges}",
                numbers(outer)
            ),
            (false, true) => text!(
                "{shader} has {inner} {} for 'SV_InsideTessFactor', and its domain needs {inside}",
                numbers(inner)
            ),
            // Another domain would repair both.
            (true, true) => text!(
                "{shader} has {outer} {} for 'SV_TessFactor' and {inner} for 'SV_InsideTessFactor', and its domain needs {edges} and {inside}",
                numbers(outer)
            ),
        };
        found.push((
            what,
            "use an array of 'float' with this length for the factors, or another domain",
        ));
    }
}

/// What a stage takes and gives, as numbers of DXIL. Zero stands for what is missing.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub takes: u32,
    pub streams: u32,
    pub divides: u32,
    pub rounds: u32,
    pub divided: u32,
}
