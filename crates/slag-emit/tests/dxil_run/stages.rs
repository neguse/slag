//! What the stages around tessellation, geometry and mesh shaders give each other, by the semantics of their values.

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
            4 => read(
                x.inputs.get(self.num(t, a[3])? as usize),
                self.spot(t, 0, a)?,
            ),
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
            _ => Ok(None),
        }
    }
}
