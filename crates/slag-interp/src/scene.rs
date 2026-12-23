//! What rays can hit, and where they hit it.
//!
//! A ray is tested against everything in the scene, one thing after the other.
//! That is slow for large scenes, but nothing can be missed, and the order is the same on every machine.
//! Devices meet the candidates in an order of their own, so a correct shader does not rely on it.

use crate::scalar;
use slag_base::List;
use slag_ir::Scalar;

type Point = [f32; 3];

/// From one space to another, in rows. The fourth column is added to the result.
pub type Transform = [[f32; 4]; 3];
/// The same as calculations use it, where rounding to 32 bits would make neighbours of what touches.
type Exact = [[f64; 4]; 3];

#[derive(Clone, PartialEq, Debug)]
pub enum Primitives {
    /// The corners of each triangle.
    Triangles(List<[Point; 3]>),
    /// The smallest and the largest corner of each box. What is inside is for the shader to find out.
    Boxes(List<[Point; 2]>),
}

impl Primitives {
    pub fn len(&self) -> usize {
        match self {
            Primitives::Triangles(all) => all.len(),
            Primitives::Boxes(all) => all.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Primitives with the same properties.
#[derive(Clone, PartialEq, Debug)]
pub struct Geometry {
    pub primitives: Primitives,
    /// A hit of a triangle counts at once, without asking the shader.
    pub is_opaque: bool,
}

/// Geometries at a place in the world.
#[derive(Clone, PartialEq, Debug)]
pub struct Instance {
    /// The position in [`Scene::models`].
    pub model: u32,
    /// From the space of the model to the world.
    pub transform: Transform,
    /// What `InstanceID` gives. The position of the instance is what `InstanceIndex` gives.
    pub id: u32,
    /// A ray only meets the instances that have one of the bits of its own mask.
    pub mask: u8,
    /// What the instance adds to the number of the record with the shaders of a hit.
    pub record_offset: u32,
    /// Replaces what the geometries say about being opaque.
    pub is_opaque: Option<bool>,
    /// Rays that leave out one side of the triangles do not do so here.
    pub is_two_sided: bool,
    /// The front of a triangle is where its corners go against the clock, and not with it.
    pub is_flipped: bool,
}

impl Default for Instance {
    fn default() -> Instance {
        Instance {
            model: 0,
            transform: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
            ],
            id: 0,
            mask: 0xff,
            record_offset: 0,
            is_opaque: None,
            is_two_sided: false,
            is_flipped: false,
        }
    }
}

/// The content of an acceleration structure.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Scene {
    /// The geometries of each model. Any number of instances can show the same model.
    pub models: List<List<Geometry>>,
    pub instances: List<Instance>,
}

/// A scene with what every ray needs to know about it.
#[derive(Clone, Debug)]
pub(crate) struct Placed {
    pub scene: Scene,
    /// From the world to the space of the model, for each instance. `None` when the instance is flat, so that no ray can meet it.
    inverses: List<Option<Exact>>,
}

/// Which primitive of a scene. The fields are positions, and the first one that differs decides the order.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) struct Place {
    pub instance: u32,
    pub geometry: u32,
    pub primitive: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Ray {
    origin: [f64; 3],
    direction: [f64; 3],
}

/// Where a ray meets a triangle.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Meeting {
    /// In lengths of the direction, which is the same number in every space.
    pub distance: f64,
    /// The parts that the second and the third corner have in the point.
    pub weights: [f64; 2],
    /// Whether the corners go with the clock, seen from the origin of the ray with the axes of Direct3D.
    pub is_clockwise: bool,
}

/// Rounds to 32 bits. Nothing depends on the machine, not even the bits of NaN.
pub(crate) fn round(x: f64) -> f32 {
    f32::from_bits(scalar::from_f64(Scalar::F32, x) as u32)
}

fn wide<const N: usize>(p: [f32; N]) -> [f64; N] {
    p.map(|x| x as f64)
}

impl Ray {
    pub fn new(origin: Point, direction: Point) -> Ray {
        Ray {
            origin: wide(origin),
            direction: wide(direction),
        }
    }
    fn moved_by(&self, by: &Exact) -> Ray {
        let along = |r: &[f64; 4], p: [f64; 3]| r[0] * p[0] + r[1] * p[1] + r[2] * p[2];
        Ray {
            origin: by.map(|r| along(&r, self.origin) + r[3]),
            direction: by.map(|r| along(&r, self.direction)),
        }
    }
    pub fn origin(&self) -> Point {
        self.origin.map(round)
    }
    pub fn direction(&self) -> Point {
        self.direction.map(round)
    }

    /// Follows Woop, Benthin and Wald, "Watertight Ray/Triangle Intersection".
    /// Two triangles calculate the same number for an edge that they share, so no ray goes through between them.
    pub fn meet_triangle(&self, corners: &[Point; 3]) -> Option<Meeting> {
        let d = self.direction;
        let size = d.map(|x| if x < 0.0 { -x } else { x });
        let z = match size {
            [x, y, z] if x > y && x > z => 0,
            [_, y, z] if y > z => 1,
            _ => 2,
        };
        // With the other two axes in this order the winding is that of the triangle, also for rays that go backwards.
        let (x, y) = match d[z] < 0.0 {
            false => ((z + 1) % 3, (z + 2) % 3),
            true => ((z + 2) % 3, (z + 1) % 3),
        };
        // The space in which the ray starts at zero and goes along z.
        let [a, b, c] = corners.map(|p| {
            let p = [0, 1, 2].map(|k| p[k] as f64 - self.origin[k]);
            let far = p[z] / d[z];
            [p[x] - d[x] * far, p[y] - d[y] * far, far]
        });
        let area = |p: [f64; 3], q: [f64; 3]| p[0] * q[1] - p[1] * q[0];
        let parts = [area(c, b), area(a, c), area(b, a)];
        if parts.iter().any(|p| *p < 0.0) && parts.iter().any(|p| *p > 0.0) {
            return None;
        }
        let whole = parts[0] + parts[1] + parts[2];
        // What is not a number fails later, where the distance is compared with the range of the ray.
        (whole != 0.0).then(|| Meeting {
            distance: (parts[0] * a[2] + parts[1] * b[2] + parts[2] * c[2]) / whole,
            weights: [parts[1] / whole, parts[2] / whole],
            is_clockwise: whole > 0.0,
        })
    }

    /// Whether the part of the ray between two distances touches a box.
    pub fn meets_box(&self, corners: &[Point; 2], (from, to): (f32, f32)) -> bool {
        let (mut from, mut to) = (from as f64, to as f64);
        for k in 0..3 {
            let (o, d) = (self.origin[k], self.direction[k]);
            let (low, high) = (corners[0][k] as f64, corners[1][k] as f64);
            if d == 0.0 {
                if !(low <= o && o <= high) {
                    return false;
                }
                continue;
            }
            let (a, b) = ((low - o) / d, (high - o) / d);
            let (near, far) = if d < 0.0 { (b, a) } else { (a, b) };
            // Also false when one of them is not a number, or when the box is turned inside out.
            let is_met = near <= far;
            if !is_met {
                return false;
            }
            (from, to) = (
                if near > from { near } else { from },
                if far < to { far } else { to },
            );
        }
        // Rounded, because a ray through an edge of the box may enter and leave at distances that differ in their last bits.
        round(from) <= round(to)
    }
}

/// The way back, or nothing when space has become flat or a number is missing.
fn invert(m: &Transform) -> Option<Exact> {
    let m = m.map(wide);
    let minor = |r: usize, c: usize| {
        // The order of the rows and columns gives the sign.
        let (r0, r1) = ((r + 1) % 3, (r + 2) % 3);
        let (c0, c1) = ((c + 1) % 3, (c + 2) % 3);
        m[r0][c0] * m[r1][c1] - m[r0][c1] * m[r1][c0]
    };
    let whole = m[0][0] * minor(0, 0) + m[0][1] * minor(0, 1) + m[0][2] * minor(0, 2);
    if whole == 0.0 || !whole.is_finite() {
        return None;
    }
    Some([0, 1, 2].map(|r| {
        let [a, b, c] = [0, 1, 2].map(|c| minor(c, r) / whole);
        // Subtracted from zero, so that something that has not moved does not move by -0.
        let back = 0.0 - (a * m[0][3] + b * m[1][3] + c * m[2][3]);
        [a, b, c, back]
    }))
}

impl Placed {
    pub fn new(scene: Scene) -> Placed {
        let inverses = scene.instances.iter().map(|i| invert(&i.transform));
        Placed {
            inverses: inverses.collect(),
            scene,
        }
    }
    pub fn instance(&self, p: Place) -> Option<&Instance> {
        self.scene.instances.get(p.instance as usize)
    }
    pub fn geometry(&self, p: Place) -> Option<&Geometry> {
        let model = self.instance(p)?.model;
        let model = self.scene.models.get(model as usize)?;
        model.get(p.geometry as usize)
    }
    pub fn to_model(&self, p: Place) -> Option<&Exact> {
        self.inverses.get(p.instance as usize)?.as_ref()
    }
    /// The ray as the model of an instance sees it.
    pub fn in_model(&self, ray: &Ray, p: Place) -> Option<Ray> {
        Some(ray.moved_by(self.to_model(p)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The corners go with the clock for someone who looks along +z with x to the right and y up.
    const TRIANGLE: [Point; 3] = [[0.0, 0.0, 0.5], [0.0, 1.0, 0.5], [1.0, 0.0, 0.5]];

    #[test]
    fn a_ray_meets_a_triangle_from_each_side() {
        let from = |z: f32, d: f32| Ray::new([0.125, 0.25, z], [0.0, 0.0, d]);
        let front = from(0.0, 2.0).meet_triangle(&TRIANGLE).unwrap();
        assert_eq!((front.distance, front.weights), (0.25, [0.25, 0.125]));
        assert!(front.is_clockwise);
        let back = from(2.5, -1.0).meet_triangle(&TRIANGLE).unwrap();
        assert_eq!((back.distance, back.weights), (2.0, [0.25, 0.125]));
        assert!(!back.is_clockwise);
        // Behind the origin. The range of the ray decides what this means.
        let behind = from(1.0, 1.0).meet_triangle(&TRIANGLE).unwrap();
        assert_eq!(behind.distance, -0.5);
    }

    #[test]
    fn the_side_does_not_depend_on_the_axis() {
        // Turning the axes and the ray together changes nothing about what the ray sees.
        for turn in 0..3 {
            let turned = |p: Point| [0, 1, 2].map(|k| p[(k + turn) % 3]);
            for (d, is_clockwise) in [(1.0, true), (-1.0, false)] {
                let ray = Ray::new(turned([0.1, 0.2, 0.5 - d]), turned([0.0, 0.0, d]));
                let m = ray.meet_triangle(&TRIANGLE.map(turned)).unwrap();
                assert_eq!((m.distance, m.is_clockwise), (1.0, is_clockwise));
            }
        }
    }

    #[test]
    fn no_ray_goes_through_between_two_triangles() {
        // Four corners that are not in one plane, and rays through the edge from the first to the third.
        let p = [
            [0.1, 0.3, 1.7],
            [0.9, 0.2, 1.1],
            [1.3, 1.1, 2.3],
            [0.2, 1.4, 1.9],
        ];
        let halves = [[p[0], p[1], p[2]], [p[0], p[2], p[3]]];
        for k in 1..1000 {
            let along = k as f32 / 1000.0;
            let at = [0, 1, 2].map(|i| p[0][i] + (p[2][i] - p[0][i]) * along);
            let from = [0.7f32, 0.4, -3.1];
            let ray = Ray::new(from, [0, 1, 2].map(|i| at[i] - from[i]));
            assert!(halves.iter().any(|t| ray.meet_triangle(t).is_some()), "{k}");
        }
    }

    #[test]
    fn rays_and_triangles_without_an_extent_do_not_meet() {
        let line = [TRIANGLE[0], TRIANGLE[1], TRIANGLE[1]];
        let nan = [TRIANGLE[0], TRIANGLE[1], [f32::NAN; 3]];
        let is_met = |d: Point, t: &[Point; 3]| {
            let m = Ray::new([0.0, 0.5, 0.0], d).meet_triangle(t);
            m.is_some_and(|m| m.distance > 0.0)
        };
        assert!(is_met([0.0, 0.0, 1.0], &TRIANGLE));
        assert!(!is_met([0.0; 3], &TRIANGLE));
        assert!(!is_met([f32::NAN; 3], &TRIANGLE));
        assert!(!is_met([0.0, 0.0, 1.0], &line));
        assert!(!is_met([0.0, 0.0, 1.0], &nan));
    }

    #[test]
    fn a_ray_touches_a_box_within_its_range() {
        let unit = [[0.0; 3], [1.0; 3]];
        let ray = Ray::new([0.5, 0.5, -1.0], [0.0, 0.0, 1.0]);
        assert!(ray.meets_box(&unit, (0.0, 10.0)));
        assert!(ray.meets_box(&unit, (1.5, 1.6)), "from the inside");
        assert!(!ray.meets_box(&unit, (0.0, 0.5)) && !ray.meets_box(&unit, (2.5, 9.0)));
        assert!(!ray.meets_box(&[[1.0; 3], [0.0; 3]], (0.0, 10.0)));
        assert!(!ray.meets_box(&[[f32::NAN; 3], [1.0; 3]], (0.0, 10.0)));
        let beside = Ray::new([1.5, 0.5, -1.0], [0.0, 0.0, 1.0]);
        assert!(!beside.meets_box(&unit, (0.0, 10.0)));
        // A corner, which the ray reaches along all three axes at the same distance.
        let corner = Ray::new([-0.1, -0.3, -0.7], [0.1, 0.3, 0.7]);
        assert!(corner.meets_box(&unit, (0.0, 10.0)));
    }

    #[test]
    fn the_way_back_undoes_a_transform() {
        let there = [
            [0.0, -2.0, 0.0, 3.0],
            [2.0, 0.0, 0.0, -1.0],
            [0.0, 0.0, 4.0, 0.5],
        ];
        let back = invert(&there).unwrap();
        let expected = [
            [0.0, 0.5, 0.0, 0.5],
            [-0.5, 0.0, 0.0, 1.5],
            [0.0, 0.0, 0.25, -0.125],
        ];
        assert_eq!(back, expected);
        let flat = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0; 4]];
        assert_eq!(invert(&flat), None);
        let own = invert(&Instance::default().transform).unwrap();
        assert!(own.iter().flatten().all(|x| x.is_sign_positive()));
    }
}
