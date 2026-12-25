//! What shaders give each other: stages by the semantics of their values, and rays and nodes in memory.

use super::*;

/// The numbers of one vertex, point or patch: by the semantic with its number, and by the component.
pub type Values = BTreeMap<(String, u32), u64>;

/// What comes into a stage and goes out of it.
#[derive(Clone, Default, Debug)]
pub struct Exchange {
    /// For each vertex or point what the stage before it gave.
    pub inputs: Vec<Values>,
    /// The points that the first function of a hull shader made.
    pub points: Vec<Values>,
    /// What exists once for the patch.
    pub patch: Values,
    pub outputs: Values,
    /// The vertices of a geometry shader, with their streams. A strip ends where there is `None`.
    pub vertices: Vec<(u32, Option<Values>)>,
    /// Which point of the patch or which run of a geometry shader it is.
    pub number: u32,
    pub primitive: u32,
    pub place: [f32; 3],
    /// Which group of a mesh or amplification shader it is.
    pub group: [u32; 3],
    /// The numbers that an amplification shader sends to its mesh shaders, one after the other.
    pub payload: Vec<u64>,
    /// How many groups an amplification shader starts, or how many vertices and primitives a mesh has.
    pub counts: Vec<u32>,
    /// The vertices and primitives of a mesh, and the vertices of each primitive.
    pub parts: [BTreeMap<u32, Values>; 2],
    pub indices: BTreeMap<u32, [u32; 3]>,
    /// The numbers that go to the other shaders of a ray, or into the records of other nodes.
    pub handed: Vec<Vec<u64>>,
    /// The numbers that come back with a ray or from a shader that is called. Without them nothing changes.
    pub answer: Vec<u64>,
    /// The operation that ended the shader of a hit.
    pub end: Option<u32>,
    pub records: Vec<Records>,
}

/// Records that come into a node or go out of it.
#[derive(Clone, Debug)]
pub struct Records {
    count: usize,
    /// It is there from the first use of the records on, because only that says how large they are.
    memory: Option<usize>,
}

/// A value that a stage gets or gives.
#[derive(Clone, PartialEq, Debug)]
pub struct Element {
    /// The semantic with its number.
    pub name: String,
    pub components: u32,
    pub is_float: bool,
}

/// What comes into the entry point of a module (0), goes out of it (1), or is there once for a patch or for each primitive (2).
pub fn elements(m: &Module, side: usize) -> R<Vec<Element>> {
    const FLOATS: [u64; 3] = [8, 9, 10];
    let mut buffers = Buffers::new();
    let machine = Machine::new(m, &mut buffers)?;
    let signature = machine.node(machine.entry)?[2];
    let Some(list) = signature.and_then(|s| machine.node(Some(s)).ok()?[side]) else {
        return Ok(Vec::new());
    };
    let mut all = Vec::new();
    for &e in machine.node(Some(list))? {
        let e = machine.node(e)?;
        let Some(Md::Text(name)) = e[1].map(|n| &m.metadata[n]) else {
            return Err("an element has no name".into());
        };
        for &index in machine.node(e[4])? {
            all.push(Element {
                name: format!("{name}{}", machine.int(index)?),
                components: machine.int(e[7])? as u32,
                is_float: FLOATS.contains(&machine.int(e[2])?),
            });
        }
    }
    Ok(all)
}

/// Runs a function of a stage with primitives once: the one for the patch of a hull shader, or else the entry point.
pub fn run_stage(m: &Module, is_fold: bool, e: &mut Exchange, buffers: &mut Buffers) -> R<()> {
    let mut machine = Machine::new(m, buffers)?;
    machine.read_metadata()?;
    if is_fold {
        const HULL: u64 = 3;
        let entry = machine.node(machine.entry)?;
        let mut pairs = machine.node(entry[4])?.chunks(2);
        let hull = pairs.find(|p| machine.int(p[0]) == Ok(HULL));
        let hull = machine.node(hull.ok_or("it is no hull shader")?[1])?;
        let Some(&Md::Value(_, Value::Func(f))) = hull[0].map(|f| &m.metadata[f]) else {
            return Err("there is no function for the patch".into());
        };
        machine.f = &m.funcs[f];
    }
    machine.exchange = std::mem::take(e);
    machine.group = machine.exchange.group;
    machine.run_group()?;
    if let Some(sent) = machine.sent {
        // The mesh shaders start when all threads are done.
        machine.exchange.payload = machine.memory[sent].clone();
    }
    *e = std::mem::take(&mut machine.exchange);
    Ok(())
}

impl Machine<'_> {
    /// The semantic and the component that an operation names. `side` counts inputs, outputs and values of the patch.
    fn spot(&self, t: &Thread, side: usize, a: &[Value]) -> R<(String, u32)> {
        let id = self.num(t, a[0])?;
        let (row, col) = (self.num(t, a[1])?, self.num(t, a[2])?);
        let entry = self.node(self.entry)?;
        let elements = self.node(self.node(entry[2])?[side])?;
        let e = self.node(elements[id as usize])?;
        let Some(Md::Text(name)) = e[1].map(|n| &self.m.metadata[n]) else {
            return Err("an element has no name".into());
        };
        let index = self.int(self.node(e[4])?[row as usize])?;
        if col >= self.int(e[7])? {
            return Err(format!("{name}{index} has no component {col}"));
        }
        Ok((format!("{name}{index}"), col as u32))
    }
    /// Does an operation of a stage with primitives. `None` means that it is another one.
    pub fn exchange(&mut self, t: &Thread, op: u32, a: &[Value]) -> R<Option<Done>> {
        let read = |from: Option<&Values>, spot: (String, u32)| {
            let v = from.and_then(|v| v.get(&spot)).copied();
            let v = v.ok_or(format!("nobody gave {}.{}", spot.0, spot.1))?;
            Ok::<_, String>(Some(Done::Value(V::Bits(v))))
        };
        let x = &self.exchange;
        match op {
            4 => {
                // A stage without primitives does not say which vertex it means.
                let which = if self.is_undef(a[3]) {
                    0
                } else {
                    self.num(t, a[3])?
                };
                read(x.inputs.get(which as usize), self.spot(t, 0, a)?)
            }
            5 => {
                let v = self.num(t, a[3])?;
                let spot = self.spot(t, 1, a)?;
                self.exchange.outputs.insert(spot, v);
                Ok(Some(Done::Nothing))
            }
            97 | 98 => {
                let stream = self.num(t, a[0])? as u32;
                // After a vertex its values are not defined any more.
                let vertex = (op == 97).then(|| std::mem::take(&mut self.exchange.outputs));
                self.exchange.vertices.push((stream, vertex));
                Ok(Some(Done::Nothing))
            }
            100 | 107 => Ok(Some(Done::Value(V::Bits(x.number as u64)))),
            103 => read(
                x.points.get(self.num(t, a[3])? as usize),
                self.spot(t, 1, a)?,
            ),
            104 => read(Some(&x.patch), self.spot(t, 2, a)?),
            105 => {
                let v = x.place[self.num(t, a[0])? as usize];
                Ok(Some(Done::Value(V::Bits(v.to_bits() as u64))))
            }
            106 => {
                let v = self.num(t, a[3])?;
                let spot = self.spot(t, 2, a)?;
                self.exchange.patch.insert(spot, v);
                Ok(Some(Done::Nothing))
            }
            168 => {
                let counts = [self.num(t, a[0])?, self.num(t, a[1])?];
                self.exchange.counts = counts.map(|n| n as u32).into();
                Ok(Some(Done::Nothing))
            }
            169 => {
                let mut all = [0; 4];
                for (to, &v) in all.iter_mut().zip(a) {
                    *to = self.num(t, v)? as u32;
                }
                let [which, vertices @ ..] = all;
                self.exchange.indices.insert(which, vertices);
                Ok(Some(Done::Nothing))
            }
            170 => {
                let copy = self.exchange.payload.clone();
                self.memory.push(copy);
                Ok(Some(Done::Value(V::Place(self.memory.len() - 1, 0))))
            }
            171 | 172 => {
                let of_primitives = (op == 172) as usize;
                let spot = self.spot(t, 1 + of_primitives, a)?;
                let (v, which) = (self.num(t, a[3])?, self.num(t, a[4])? as u32);
                let part = self.exchange.parts[of_primitives].entry(which);
                part.or_default().insert(spot, v);
                Ok(Some(Done::Nothing))
            }
            173 => {
                let mut counts = Vec::new();
                for &v in &a[..3] {
                    counts.push(self.num(t, v)? as u32);
                }
                self.exchange.counts = counts;
                let V::Place(memory, 0) = self.value(t, a[3])? else {
                    return Err("a payload is wanted".into());
                };
                self.sent = Some(memory);
                Ok(Some(Done::Nothing))
            }
            108 => Ok(Some(Done::Value(V::Bits(x.primitive as u64)))),
            155 | 156 => {
                self.exchange.end = Some(op);
                Ok(Some(Done::Stop(Stop::Done)))
            }
            157..=159 => {
                let sent = *a.last().ok_or("nothing is handed on")?;
                let count = self.pointee(sent)?;
                let answer = x.answer.clone();
                let cells = self.cells(t, sent, count)?;
                let before = cells.to_vec();
                // A hit takes its attributes and gives nothing back.
                if op != 158 {
                    cells.iter_mut().zip(answer).for_each(|(to, n)| *to = n);
                }
                self.exchange.handed.push(before);
                Ok(Some(match op {
                    158 => Done::Value(V::Bits(1)),
                    _ => Done::Nothing,
                }))
            }
            _ => self.node_records(t, op, a),
        }
    }
    /// How many numbers there are behind an address.
    fn pointee(&self, ptr: Value) -> R<usize> {
        match self.m.type_in(self.f, ptr).map(|t| self.m.ty(t)) {
            Some(&Ty::Ptr(t, _)) => Ok(self.numbers_of(t)),
            _ => Err("an address is wanted".into()),
        }
    }
    /// Does an operation of a node.
    fn node_records(&mut self, t: &Thread, op: u32, a: &[Value]) -> R<Option<Done>> {
        let new = |x: &mut Exchange, count| {
            x.records.push(Records {
                count,
                memory: None,
            });
            V::Records(x.records.len() - 1)
        };
        Ok(Some(Done::Value(match op {
            238 => {
                let count = self.num(t, a[1])? as usize;
                new(&mut self.exchange, count)
            }
            // The first records are those that come in.
            250 => match self.exchange.records.is_empty() {
                true => new(&mut self.exchange, 1),
                false => V::Records(0),
            },
            247 => V::Node(self.num(t, a[0])? as u32),
            249 | 251 => self.value(t, a[0])?,
            239 => {
                let V::Records(k) = self.value(t, a[0])? else {
                    return Err("records are wanted".into());
                };
                let Records { count, memory } = self.exchange.records[k];
                let index = self.num(t, a[1])? as usize;
                if index >= count {
                    return Err(format!("there is no record {index}"));
                }
                let size = self.record;
                let memory = memory.unwrap_or_else(|| {
                    let given = self.exchange.payload.clone();
                    let is_input = k == 0 && !given.is_empty();
                    let all = if is_input {
                        given
                    } else {
                        vec![POISON; count * size]
                    };
                    self.memory.push(all);
                    self.memory.len() - 1
                });
                self.exchange.records[k].memory = Some(memory);
                V::Place(memory, (index * size) as i64)
            }
            241 => {
                let V::Records(k) = self.value(t, a[0])? else {
                    return Err("records are wanted".into());
                };
                let memory = self.exchange.records[k].memory;
                let all = memory.map(|m| self.memory[m].clone());
                self.exchange.handed.push(all.unwrap_or_default());
                return Ok(Some(Done::Nothing));
            }
            _ => return Ok(None),
        })))
    }
}
