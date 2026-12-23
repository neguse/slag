//! Queries: a shader starts a ray, and goes through what it may hit.
//!
//! The state of a query lies in its variable, as the numbers of a [`Query`], so threads and copies of a query have nothing in common.

use crate::compute::{each, unsupported};
use crate::host::Handle;
use crate::machine::{Code, Strand, World};
use crate::scene::{Place, Placed, Primitives, Ray, round};
use crate::{Event, Fault};
use slag_base::Meter;
use slag_ir::rays::COMMITTED;
use slag_ir::*;

/// The numbers of a query.
pub const SLOTS: usize = 30;

/// The bits of [`RayValue::Flags`], which are the same in Direct3D and Vulkan.
mod flag {
    pub const FORCE_OPAQUE: u32 = 0x1;
    pub const FORCE_NON_OPAQUE: u32 = 0x2;
    pub const ACCEPT_FIRST: u32 = 0x4;
    pub const CULL_BACK: u32 = 0x10;
    pub const CULL_FRONT: u32 = 0x20;
    pub const CULL_OPAQUE: u32 = 0x40;
    pub const CULL_NON_OPAQUE: u32 = 0x80;
    pub const SKIP_TRIANGLES: u32 = 0x100;
    pub const SKIP_BOXES: u32 = 0x200;
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    None,
    Triangle,
    Box,
}

/// A candidate, or the closest hit so far.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Hit {
    kind: Kind,
    place: Place,
    distance: f32,
    weights: [f32; 2],
    is_front: bool,
}

const NOTHING: Hit = Hit {
    kind: Kind::None,
    place: Place {
        instance: 0,
        geometry: 0,
        primitive: 0,
    },
    distance: 0.0,
    weights: [0.0; 2],
    is_front: false,
};

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    /// The variable exists, but no ray has started.
    New,
    Searching,
    Done,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Query {
    scene: u64,
    state: State,
    flags: u32,
    mask: u32,
    origin: [f32; 3],
    from: f32,
    direction: [f32; 3],
    to: f32,
    /// What comes after the candidate.
    next: Place,
    candidate: Hit,
    committed: Hit,
}

type Words = [u64; SLOTS];

fn bits(x: f32) -> u64 {
    x.to_bits() as u64
}

impl Hit {
    fn words(&self) -> [u64; 8] {
        let p = self.place;
        [
            self.kind as u64,
            p.instance as u64,
            p.geometry as u64,
            p.primitive as u64,
            bits(self.distance),
            bits(self.weights[0]),
            bits(self.weights[1]),
            self.is_front as u64,
        ]
    }
    fn read(mut next: impl FnMut() -> u64) -> Hit {
        let kind = match next() {
            0 => Kind::None,
            1 => Kind::Triangle,
            _ => Kind::Box,
        };
        let [instance, geometry, primitive] = [(); 3].map(|_| next() as u32);
        let mut float = || f32::from_bits(next() as u32);
        Hit {
            kind,
            place: Place {
                instance,
                geometry,
                primitive,
            },
            distance: float(),
            weights: [(); 2].map(|_| float()),
            is_front: next() != 0,
        }
    }
}

impl Query {
    fn words(&self) -> Words {
        let [ox, oy, oz] = self.origin.map(bits);
        let [dx, dy, dz] = self.direction.map(bits);
        let n = self.next;
        let own = [
            self.scene,
            // The mask has only 8 bits that matter.
            self.state as u64 | (self.mask as u64 & 0xff) << 8,
            self.flags as u64,
            ox,
            oy,
            oz,
            bits(self.from),
            dx,
            dy,
            dz,
            bits(self.to),
            n.instance as u64,
            n.geometry as u64,
            n.primitive as u64,
        ];
        let mut out = [0; SLOTS];
        let hits = [self.candidate, self.committed].map(|h| h.words());
        let all = own.iter().chain(hits.as_flattened());
        out.iter_mut().zip(all).for_each(|(to, from)| *to = *from);
        out
    }
    fn read(words: &Words) -> Query {
        let mut all = words.iter().copied();
        let mut next = || all.next().unwrap_or(0);
        let scene = next();
        let state = next();
        let flags = next() as u32;
        let mut float = || f32::from_bits(next() as u32);
        Query {
            scene,
            state: match state & 0xff {
                0 => State::New,
                1 => State::Searching,
                _ => State::Done,
            },
            mask: (state >> 8) as u32,
            flags,
            origin: [(); 3].map(|_| float()),
            from: float(),
            direction: [(); 3].map(|_| float()),
            to: float(),
            next: {
                let [instance, geometry, primitive] = [(); 3].map(|_| next() as u32);
                Place {
                    instance,
                    geometry,
                    primitive,
                }
            },
            candidate: Hit::read(&mut next),
            committed: Hit::read(&mut next),
        }
    }

    /// How far a hit may be away to count.
    fn limit(&self) -> f32 {
        match self.committed.kind {
            Kind::None => self.to,
            _ => self.committed.distance,
        }
    }
    fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }
    fn is_opaque(&self, scene: &Placed, p: Place) -> bool {
        let forced = scene.instance(p).and_then(|i| i.is_opaque);
        let own = || scene.geometry(p).is_some_and(|g| g.is_opaque);
        match self.flags & (flag::FORCE_OPAQUE | flag::FORCE_NON_OPAQUE) {
            0 => forced.unwrap_or_else(own),
            f => f & flag::FORCE_OPAQUE != 0,
        }
    }

    fn commit(&mut self, hit: Hit) {
        self.committed = hit;
        if self.has(flag::ACCEPT_FIRST) {
            self.state = State::Done;
        }
    }

    /// Goes on to the next candidate that the shader has to judge.
    fn proceed(&mut self, scene: &Placed, meter: &mut Meter) -> Result<bool, Fault> {
        self.candidate = NOTHING;
        let ray = Ray::new(self.origin, self.direction);
        while self.state == State::Searching {
            meter.work(1);
            meter.check().map_err(Fault::Stop)?;
            let p = self.next;
            let Some(instance) = scene.instance(p) else {
                self.state = State::Done;
                break;
            };
            let next_instance = Place {
                instance: p.instance + 1,
                ..Place::default()
            };
            if instance.mask as u32 & self.mask == 0 {
                self.next = next_instance;
                continue;
            }
            let (Some(geometry), Some(ray)) = (scene.geometry(p), scene.in_model(&ray, p)) else {
                self.next = next_instance;
                continue;
            };
            let is_opaque = self.is_opaque(scene, p);
            let left_out = match is_opaque {
                true => flag::CULL_OPAQUE,
                false => flag::CULL_NON_OPAQUE,
            } | match geometry.primitives {
                Primitives::Triangles(_) => flag::SKIP_TRIANGLES,
                Primitives::Boxes(_) => flag::SKIP_BOXES,
            };
            if self.has(left_out) || p.primitive as usize >= geometry.primitives.len() {
                self.next = Place {
                    geometry: p.geometry + 1,
                    primitive: 0,
                    ..p
                };
                continue;
            }
            self.next.primitive += 1;
            match &geometry.primitives {
                Primitives::Triangles(all) => {
                    let Some(m) = ray.meet_triangle(&all[p.primitive as usize]) else {
                        continue;
                    };
                    let hit = Hit {
                        kind: Kind::Triangle,
                        place: p,
                        distance: round(m.distance),
                        weights: m.weights.map(round),
                        is_front: m.is_clockwise != instance.is_flipped,
                    };
                    let side = match hit.is_front {
                        true => flag::CULL_FRONT,
                        false => flag::CULL_BACK,
                    };
                    // The range of the ray has no ends for triangles.
                    // Without that, a ray that starts on a surface would meet the surface.
                    let is_inside = self.from < hit.distance && hit.distance < self.limit();
                    if !is_inside || self.has(side) && !instance.is_two_sided {
                        continue;
                    }
                    if is_opaque {
                        self.commit(hit);
                        continue;
                    }
                    self.candidate = hit;
                }
                Primitives::Boxes(all) => {
                    let range = (self.from, self.limit());
                    if !ray.meets_box(&all[p.primitive as usize], range) {
                        continue;
                    }
                    self.candidate = Hit {
                        kind: Kind::Box,
                        place: p,
                        ..NOTHING
                    };
                }
            }
            return Ok(true);
        }
        Ok(false)
    }

    /// Writes the numbers of an answer, whose places hold zeros before. Says whether there is an answer.
    fn answer(
        &self,
        scene: Option<&Placed>,
        what: RayValue,
        is_committed: bool,
        out: &mut [u64; 12],
    ) -> bool {
        use RayValue::*;
        let mut put = |at: usize, values: &[f32]| {
            for (to, v) in out[at..].iter_mut().zip(values) {
                *to = bits(*v);
            }
        };
        if self.state == State::New {
            return false;
        }
        match what {
            MinDistance => put(0, &[self.from]),
            WorldOrigin => put(0, &self.origin),
            WorldDirection => put(0, &self.direction),
            Flags => out[0] = self.flags as u64,
            HitType if is_committed => out[0] = self.committed.kind as u64,
            Distance if is_committed => put(0, &[self.limit()]),
            _ => {
                let hit = match is_committed {
                    true => self.committed,
                    false => self.candidate,
                };
                let is_triangle = hit.kind == Kind::Triangle;
                let place = hit.place;
                let Some(scene) = scene.filter(|_| hit.kind != Kind::None) else {
                    return false;
                };
                let Some(instance) = scene.instance(place) else {
                    return false;
                };
                match what {
                    HitType => out[0] = !is_triangle as u64,
                    InstanceIndex => out[0] = place.instance as u64,
                    InstanceId => out[0] = instance.id as u64,
                    GeometryIndex => out[0] = place.geometry as u64,
                    PrimitiveIndex => out[0] = place.primitive as u64,
                    RecordOffset => out[0] = instance.record_offset as u64,
                    ObjectToWorld => {
                        for (k, row) in instance.transform.iter().enumerate() {
                            (0..4).for_each(|r| put(r * 3 + k, &row[r..][..1]));
                        }
                    }
                    WorldToObject => {
                        let Some(back) = scene.to_model(place) else {
                            return false;
                        };
                        for (k, row) in back.iter().enumerate() {
                            (0..4).for_each(|r| put(r * 3 + k, &[round(row[r])]));
                        }
                    }
                    ObjectOrigin | ObjectDirection => {
                        let ray = Ray::new(self.origin, self.direction);
                        let Some(ray) = scene.in_model(&ray, place) else {
                            return false;
                        };
                        let is_origin = what == ObjectOrigin;
                        put(
                            0,
                            &if is_origin {
                                ray.origin()
                            } else {
                                ray.direction()
                            },
                        );
                    }
                    Distance if is_triangle => put(0, &[hit.distance]),
                    Barycentrics if is_triangle => put(0, &hit.weights),
                    FrontFace if is_triangle => out[0] = hit.is_front as u64,
                    TrianglePositions if is_triangle => {
                        let Some(Primitives::Triangles(all)) =
                            scene.geometry(place).map(|g| &g.primitives)
                        else {
                            return false;
                        };
                        put(0, all[place.primitive as usize].as_flattened());
                    }
                    NonOpaqueBox if hit.kind == Kind::Box => {
                        out[0] = !self.is_opaque(scene, place) as u64;
                    }
                    // Direct3D and Vulkan have this number for geometry that is in no cluster.
                    ClusterId => out[0] = u32::MAX as u64,
                    IsSphere | IsSwept => {}
                    _ => return false,
                }
            }
        }
        true
    }
}

impl Strand {
    /// Instructions on queries.
    pub fn query<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        c: Code<P>,
        id: InstId,
    ) -> Result<(), Fault> {
        let i = &c.body.insts[id];
        let args = c.body.args(id);
        let leaves = c.program.pointee_leaves(c.body, args[0]);
        let arg = |k: usize| args.get(k).map_or(0, |&a| self.slot(c, a));
        let all: [usize; 8] = core::array::from_fn(arg);
        let out = i.results.first().map_or(0, |v| self.value_slot(c, v));
        let slots = i
            .results
            .first()
            .map_or(0, |v| c.program.own.types[c.body.values[v]].slots as usize);
        if leaves.len() != SLOTS || slots > 12 {
            return Err(unsupported(i, "this query"));
        }
        each!(self, t, {
            let p = self.pointer(all[0], t);
            let is_start = i.op == Op::RayQuery && RayStep::from_bits(i.data) == RayStep::Trace;
            let mut words = [0; SLOTS];
            if !is_start && let Some(e) = self.load(w, p, leaves, t, |k, v| words[k] = v) {
                w.event(e, i.loc);
            }
            let mut q = Query::read(&words);
            // Whether what the shader asks for has a meaning at this moment.
            let mut is_defined = true;
            if i.op == Op::RayQueryGet {
                let what = RayValue::from_bits(i.data);
                let mut answer = [0; 12];
                let scene = w.host.scene(Handle(q.scene));
                is_defined = q.answer(scene, what, i.data & COMMITTED != 0, &mut answer);
                for (k, v) in answer[..slots].iter().enumerate() {
                    self.set(out + k, t, *v);
                }
            } else {
                let float = |k: usize| f32::from_bits(self.get(all[k], t) as u32);
                let point =
                    |k: usize| [0, 1, 2].map(|n| f32::from_bits(self.get(all[k] + n, t) as u32));
                match RayStep::from_bits(i.data) {
                    RayStep::Trace => {
                        q = Query {
                            scene: self.get(all[1], t),
                            state: State::Searching,
                            flags: self.get(all[2], t) as u32,
                            mask: self.get(all[3], t) as u32,
                            origin: point(4),
                            from: float(5),
                            direction: point(6),
                            to: float(7),
                            next: Place::default(),
                            candidate: NOTHING,
                            committed: NOTHING,
                        };
                        if w.host.scene(Handle(q.scene)).is_none() {
                            q.state = State::Done;
                            w.event(Event::MissingResource, i.loc);
                        }
                    }
                    RayStep::Proceed => {
                        is_defined = q.state != State::New;
                        let found = match w.host.scene(Handle(q.scene)) {
                            Some(scene) => q.proceed(scene, w.meter)?,
                            None => false,
                        };
                        self.set(out, t, found as u64);
                    }
                    RayStep::Abort => q.state = State::Done,
                    RayStep::CommitTriangle => {
                        is_defined = q.candidate.kind == Kind::Triangle;
                        if is_defined {
                            q.commit(q.candidate);
                        }
                    }
                    RayStep::CommitBox => {
                        let distance = float(1);
                        // Both ends belong to the range here, because the shader itself has found the point.
                        is_defined = q.candidate.kind == Kind::Box
                            && q.from <= distance
                            && distance <= q.limit();
                        if is_defined {
                            q.commit(Hit {
                                distance,
                                ..q.candidate
                            });
                        }
                    }
                }
                let words = q.words();
                self.store(w, p, leaves, t, i.loc, |_, k| Some(words[k]));
            }
            if !is_defined {
                w.event(Event::Undefined, i.loc);
            }
        });
        Ok(())
    }
}
