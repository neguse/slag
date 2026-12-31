//! Reading and writing textures.

use crate::common::*;
use slag_interp::*;
use slag_ir::{Format, Mono, TexShape};

fn format(name: &str) -> Format {
    Format::from_name(name).unwrap()
}

/// An image of 32-bit floats with one component, filled from its first level on.
fn image(shape: TexShape, size: [u32; 3], layers: u32, levels: u32, texels: &[f32]) -> Image {
    let mut i = Image::new(shape, format("r32f"), size, layers, levels, 1).unwrap();
    assert_eq!(i.texels.len(), texels.len() * 4);
    i.texels = list(&floats(texels));
    i
}

/// Runs lines that each compute one value from the texture `%1` and the sampler `%2`, and gives the results in the order of the lines.
fn read_as(
    shader_type: &str,
    tex: Bind,
    sampler: Sampler,
    result: &str,
    lines: &[&str],
) -> (Vec<f32>, Report) {
    let compare = if lines.iter().any(|l| l.contains(".compare")) {
        "_cmp"
    } else {
        ""
    };
    // Without a level the threads are compared, and one alone has nobody.
    let threads = match lines.iter().any(|l| l.starts_with("tex_sample %")) {
        true => 4,
        false => 1,
    };
    let width = result
        .chars()
        .last()
        .and_then(|c| c.to_digit(10))
        .unwrap_or(1)
        .min(4) as usize;
    let mut body = String::new();
    for (k, l) in lines.iter().enumerate() {
        body += &format!(
            "  %{} = {l} : {result}\n  byte_store %0, uint({}), %{}\n",
            k + 3,
            k * width * 4,
            k + 3
        );
    }
    let ir = format!(
        "param @out: bytes<rw> in handle
param @t: {shader_type} in handle
param @s: sampler{compare} in handle
fn main() -> void {{
  %0 = load @out : bytes<rw>
  %1 = load @t : {shader_type}
  %2 = load @s : sampler{compare}
{body}  return
}}
entry compute \"main\" main threads {threads} 1 1"
    );
    let binds = [
        ("out", room(lines.len() * width)),
        ("t", tex),
        ("s", Bind::Sampler(sampler)),
    ];
    let out = run(&ir, [1; 3], &binds);
    (out.floats("out"), out.report)
}

fn read(shader_type: &str, tex: Image, sampler: Sampler, result: &str, lines: &[&str]) -> Vec<f32> {
    let (values, report) = read_as(shader_type, Bind::Image(tex), sampler, result, lines);
    assert!(report.events.is_empty(), "{:?}", report.events);
    values
}

fn linear() -> Sampler {
    Sampler {
        min: Filter::Linear,
        mag: Filter::Linear,
        ..Sampler::default()
    }
}

fn row(texels: &[f32]) -> Image {
    image(TexShape::D1, [texels.len() as u32, 1, 1], 1, 1, texels)
}

const T1: &str = "tex<1d, float>";
const T2: &str = "tex<2d, float>";

#[test]
fn addresses_outside_of_a_texture() {
    let at = |s: Sampler, x: f32| {
        read(
            T1,
            row(&[1.0, 2.0, 3.0, 4.0]),
            s,
            "float",
            &[&format!("tex_sample.zero %1, %2, float({x:?})")],
        )[0]
    };
    let all = |s: Sampler, xs: &[f32]| xs.iter().map(|&x| at(s, x)).collect::<Vec<f32>>();
    let with = |address: Address| Sampler {
        address: [address; 3],
        border: [9.0; 4],
        ..Sampler::default()
    };
    // The middles of the texels -6 to 9, of which 0 to 3 exist.
    let xs: Vec<f32> = (-6..10).map(|i| (i as f32 + 0.5) / 4.0).collect();
    let expected = |s: &str| s.bytes().map(|b| (b - b'0') as f32).collect::<Vec<f32>>();
    assert_eq!(all(with(Address::Wrap), &xs), expected("3412341234123412"));
    assert_eq!(
        all(with(Address::Mirror), &xs),
        expected("3443211234432112")
    );
    assert_eq!(all(with(Address::Clamp), &xs), expected("1111111234444444"));
    assert_eq!(
        all(with(Address::Border), &xs),
        expected("9999991234999999")
    );
    assert_eq!(
        all(with(Address::MirrorOnce), &xs),
        expected("4443211234444444")
    );
    // A linear filter mixes with what the address mode finds next to the edge.
    let edge = |a| {
        at(
            Sampler {
                address: [a; 3],
                border: [9.0; 4],
                ..linear()
            },
            0.0,
        )
    };
    assert_eq!(edge(Address::Wrap), 2.5);
    assert_eq!(edge(Address::Clamp), 1.0);
    assert_eq!(edge(Address::Border), 5.0);
    assert_eq!(at(linear(), 0.25), 1.5);
    assert_eq!(at(linear(), 0.3125), 1.75);
    // Not a number, and too far away to count.
    assert_eq!(at(with(Address::Clamp), 1e30), 4.0);
    assert!(at(linear(), f32::MAX) > 0.0);
}

#[test]
fn a_linear_filter_mixes_all_neighbours() {
    let two = image(TexShape::D2, [2, 2, 1], 1, 1, &[0.0, 1.0, 2.0, 4.0]);
    let lines = [
        "tex_sample.zero %1, %2, const<float2>{float(0.5), float(0.5)}",
        "tex_sample.zero %1, %2, const<float2>{float(0.375), float(0.25)}",
    ];
    assert_eq!(read(T2, two, linear(), "float", &lines), [1.75, 0.25]);
    let cube: Vec<f32> = (0..8).map(|i| i as f32).collect();
    let three = image(TexShape::D3, [2, 2, 2], 1, 1, &cube);
    let line = "tex_sample.zero %1, %2, const<float3>{float(0.5), float(0.25), float(0.5)}";
    assert_eq!(
        read("tex<3d, float>", three, linear(), "float", &[line]),
        [2.5]
    );
}

/// A 4x4 texture whose levels are full of 10, 20 and 30.
fn levels() -> Image {
    let texels = [vec![10.0; 16], vec![20.0; 4], vec![30.0; 1]].concat();
    image(TexShape::D2, [4, 4, 1], 1, 3, &texels)
}

#[test]
fn levels_are_chosen_and_mixed() {
    let c = "const<float2>{float(0.5), float(0.5)}";
    let lines = [
        format!("tex_sample.level %1, %2, {c}, float(0.0)"),
        format!("tex_sample.level %1, %2, {c}, float(0.75)"),
        format!("tex_sample.level %1, %2, {c}, float(9.0)"),
        format!("tex_sample.level %1, %2, {c}, float(-1.0)"),
        // Two texels in x and one in y for a step: level 1.
        format!(
            "tex_sample.grad %1, %2, {c}, const<float2>{{float(0.5), float(0.0)}}, const<float2>{{float(0.0), float(0.25)}}"
        ),
        format!("tex_sample.grad %1, %2, {c}, zero<float2>, zero<float2>"),
        // Every thread has the same coordinate, so only the bias lifts the level from the lowest one.
        format!("tex_sample %1, %2, {c}"),
        format!("tex_sample.level.min %1, %2, {c}, float(0.0), float(1.0)"),
    ];
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let mixed = Sampler {
        mip: Filter::Linear,
        ..linear()
    };
    assert_eq!(
        read(T2, levels(), mixed, "float", &lines),
        [10.0, 17.5, 30.0, 10.0, 20.0, 10.0, 10.0, 20.0]
    );
    assert_eq!(
        read(T2, levels(), linear(), "float", &lines)[..4],
        [10.0, 20.0, 30.0, 10.0]
    );
    let limits = Sampler {
        min_lod: 0.5,
        max_lod: 1.25,
        ..mixed
    };
    assert_eq!(
        read(T2, levels(), limits, "float", &lines[..3]),
        [15.0, 17.5, 22.5]
    );
    let bias = Sampler {
        lod_bias: 1.0,
        ..mixed
    };
    assert_eq!(read(T2, levels(), bias, "float", &lines[..2]), [20.0, 27.5]);
}

/// Integers have no mean, so a sampler with a linear filter reads the nearest one.
#[test]
fn integers_are_sampled_without_a_filter() {
    let words = [5, -16_i32 as u32];
    for (name, ty) in [("r32ui", "uint"), ("r32i", "int")] {
        let texels = || {
            let mut i = Image::new(TexShape::D2, format(name), [2, 1, 1], 1, 1, 1).unwrap();
            i.texels = list(&bytes(&words));
            i
        };
        let bits = |found: Vec<f32>| -> Vec<u32> { found.iter().map(|v| v.to_bits()).collect() };
        let shader_type = format!("tex<2d, {ty}>");
        let lines = [
            "tex_sample.level %1, %2, const<float2>{float(0.3), float(0.5)}, float(0)",
            "tex_sample.level %1, %2, const<float2>{float(0.6), float(0.5)}, float(0)",
        ];
        let found = read(&shader_type, texels(), linear(), ty, &lines);
        assert_eq!(bits(found), words, "{name}");
        let lines = ["tex_gather.red %1, %2, const<float2>{float(0.5), float(0.5)}"];
        let four = format!("{ty}4");
        let found = read(&shader_type, texels(), linear(), &four, &lines);
        assert_eq!(
            bits(found),
            [words[0], words[1], words[1], words[0]],
            "{name}"
        );
    }
}

#[test]
fn levels_follow_from_the_neighbours() {
    // The four threads step two texels in x and one in y.
    let ir = "param @out: bytes<rw> in handle
param @t: tex<2d, float> in handle
param @s: sampler in handle
fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {
  %1 = bitand %0, uint(1) : uint
  %2 = shr %0, uint(1) : uint
  %3 = make %1, %2 : uint2
  %4 = cast %3 : float2
  %5 = mul %4, const<float2>{float(0.5), float(0.25)} : float2
  %6 = load @t : tex<2d, float>
  %7 = load @s : sampler
  %8 = tex_sample %6, %7, %5 : float
  %9 = tex_sample.bias %6, %7, %5, float(-0.5) : float
  %10 = tex_lod %6, %7, %5 : float
  %11 = mul %5, const<float2>{float(16.0), float(1.0)} : float2
  %12 = tex_lod.1 %6, %7, %11 : float
  %13 = make %8, %9, %10, %12 : float4
  %14 = load @out : bytes<rw>
  %15 = mul %0, uint(16) : uint
  byte_store %14, %15, %13
  return
}
entry compute \"main\" main threads 4 1 1";
    let mixed = Sampler {
        mip: Filter::Linear,
        ..linear()
    };
    let out = run(
        ir,
        [1; 3],
        &[
            ("out", room(16)),
            ("t", Bind::Image(levels())),
            ("s", Bind::Sampler(mixed)),
        ],
    );
    assert_eq!(out.floats("out"), [20.0, 15.0, 1.0, 5.0].repeat(4));
}

#[test]
fn comparisons_with_a_depth() {
    let t = || image(TexShape::D2, [2, 1, 1], 1, 1, &[0.25, 0.75]);
    let ty = "tex<2d, float, depth>";
    let line = |r: f32| {
        format!(
            "tex_sample.zero.compare %1, %2, const<float2>{{float(0.5), float(0.5)}}, float({r:?})"
        )
    };
    let results = |compare: Compare| {
        let s = Sampler {
            compare,
            ..linear()
        };
        let lines = [line(0.0), line(0.25), line(0.5), line(0.75), line(1.0)];
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        read(ty, t(), s, "float", &lines)
    };
    // Half of the filter sees 0.25 and the other half 0.75.
    assert_eq!(results(Compare::Less), [1.0, 0.5, 0.5, 0.0, 0.0]);
    assert_eq!(results(Compare::LessEqual), [1.0, 1.0, 0.5, 0.5, 0.0]);
    assert_eq!(results(Compare::Greater), [0.0, 0.0, 0.5, 0.5, 1.0]);
    assert_eq!(results(Compare::GreaterEqual), [0.0, 0.5, 0.5, 1.0, 1.0]);
    assert_eq!(results(Compare::Equal), [0.0, 0.5, 0.0, 0.5, 0.0]);
    assert_eq!(results(Compare::NotEqual), [1.0, 0.5, 1.0, 0.5, 1.0]);
    assert_eq!(results(Compare::Always), [1.0; 5]);
    assert_eq!(results(Compare::Never), [0.0; 5]);
}

#[test]
fn gathering_goes_around_the_square() {
    let texels: Vec<f32> = (0..16).map(|i| i as f32).collect();
    let t = || image(TexShape::D2, [4, 4, 1], 1, 1, &texels);
    let c = "const<float2>{float(0.5), float(0.5)}";
    let offset = |x: i32, y: i32| format!("const<int2>{{int({x}), int({y})}}");
    let lines = [
        format!("tex_gather.red %1, %2, {c}"),
        format!("tex_gather.offset.red %1, %2, {c}, {}", offset(1, 0)),
        format!(
            "tex_gather.offsets.red %1, %2, {c}, {}, {}, {}, {}",
            offset(0, 0),
            offset(1, 0),
            offset(-1, 0),
            offset(0, 1)
        ),
        format!("tex_gather.green %1, %2, {c}"),
    ];
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let expected = [
        [9.0, 10.0, 6.0, 5.0],
        [10.0, 11.0, 7.0, 6.0],
        [5.0, 6.0, 4.0, 9.0],
        [0.0; 4],
    ];
    assert_eq!(
        read(T2, t(), Sampler::default(), "float4", &lines),
        expected.concat()
    );
    let line = format!("tex_gather.compare.red %1, %2, {c}, float(6.0)");
    let s = Sampler {
        compare: Compare::LessEqual,
        ..Sampler::default()
    };
    assert_eq!(
        read("tex<2d, float, depth>", t(), s, "float4", &[&line]),
        [1.0, 1.0, 1.0, 0.0]
    );
}

#[test]
fn the_smallest_and_largest_value_under_a_filter() {
    let t = || image(TexShape::D2, [2, 2, 1], 1, 1, &[4.0, 1.0, 2.0, 3.0]);
    let at = |x: f32| format!("tex_sample.zero %1, %2, const<float2>{{float({x:?}), float(0.5)}}");
    let read = |reduction| {
        read(
            T2,
            t(),
            Sampler {
                reduction,
                ..linear()
            },
            "float",
            &[&at(0.5), &at(0.25)],
        )
    };
    assert_eq!(read(Reduction::Min), [1.0, 2.0]);
    assert_eq!(read(Reduction::Max), [4.0, 4.0]);
}

#[test]
fn an_anisotropic_filter_reads_along_the_longer_side() {
    // The step covers four texels in x and one in y. One sample would come from level 2, four come from level 0.
    let mut texels: Vec<f32> = (0..8).flat_map(|_| (0..8).map(|x| x as f32)).collect();
    texels.extend(vec![100.0; 16 + 4 + 1]);
    let t = || image(TexShape::D2, [8, 8, 1], 1, 4, &texels);
    let line = "tex_sample.grad %1, %2, const<float2>{float(0.5), float(0.5)}, const<float2>{float(0.5), float(0.0)}, const<float2>{float(0.0), float(0.125)}";
    let with = |max_anisotropy| {
        read(
            T2,
            t(),
            Sampler {
                max_anisotropy,
                ..linear()
            },
            "float",
            &[line],
        )[0]
    };
    assert_eq!(with(1), 100.0);
    assert_eq!(with(4), 3.5);
}

#[test]
fn cubes_have_six_faces_without_seams() {
    // The texels of a face hold its number times 10 plus their own.
    let texels: Vec<f32> = (0..24).map(|i| (i / 4 * 10 + i % 4) as f32).collect();
    let t = || image(TexShape::Cube, [2, 2, 1], 6, 1, &texels);
    let ty = "tex<cube, float>";
    let at = |x: f32, y: f32, z: f32| {
        format!("tex_sample.zero %1, %2, const<float3>{{float({x:?}), float({y:?}), float({z:?})}}")
    };
    let read = |s: Sampler, lines: &[String]| {
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        read(ty, t(), s, "float", &lines)
    };
    let lines = [
        // The upper left texel of each face, by the tables of the graphics interfaces.
        at(1.0, 0.5, 0.5),
        at(-1.0, 0.5, -0.5),
        at(-0.5, 1.0, -0.5),
        at(-0.5, -1.0, 0.5),
        at(-0.5, 0.5, 1.0),
        at(0.5, 0.5, -1.0),
        // The lower right one of the first face.
        at(1.0, -0.5, -0.5),
    ];
    assert_eq!(
        read(Sampler::default(), &lines),
        [0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 3.0]
    );
    // In the middle of a face.
    assert_eq!(read(linear(), &[at(1.0, 0.0, 0.0)]), [1.5]);
    // On the edge between +X and +Z, half of the weight is on each side: 0 and 2, and 41 and 43.
    assert_eq!(
        read(linear(), &[at(1.0, 0.0, 1.0)]),
        [(0.0 + 2.0 + 41.0 + 43.0) / 4.0]
    );
    // At the corner of +X, +Y and +Z three texels meet.
    assert_eq!(
        read(linear(), &[at(1.0, 1.0, 1.0)]),
        [((0.0 + 41.0 + 23.0) / 3.0) as f32]
    );
}

#[test]
fn arrays_choose_the_nearest_layer() {
    let t = || image(TexShape::D1, [1, 1, 1], 3, 1, &[5.0, 6.0, 7.0]);
    let at = |l: f32| format!("tex_sample.zero %1, %2, const<float2>{{float(0.5), float({l:?})}}");
    let lines = [at(0.4), at(0.6), at(1.5), at(-3.0), at(9.0)];
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    assert_eq!(
        read(
            "tex<1d, float, array>",
            t(),
            Sampler::default(),
            "float",
            &lines
        ),
        [5.0, 6.0, 7.0, 5.0, 7.0]
    );
}

#[test]
fn texels_are_loaded_by_number() {
    let t = || {
        let texels: Vec<f32> = (0..20).map(|i| i as f32).collect();
        image(TexShape::D2, [4, 4, 1], 1, 2, &texels)
    };
    let at = |x: i32, y: i32, l: i32| {
        format!("tex_load %1, const<int2>{{int({x}), int({y})}}, int({l})")
    };
    let lines = [
        at(3, 2, 0),
        at(1, 1, 1),
        "tex_load.offset %1, const<int2>{int(0), int(0)}, int(0), const<int2>{int(2), int(1)}"
            .to_string(),
        at(4, 0, 0),
        at(-1, 0, 0),
        at(0, 0, 2),
        at(2, 0, 1),
    ];
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let (values, report) = read_as(T2, Bind::Image(t()), Sampler::default(), "float", &lines);
    assert_eq!(values, [11.0, 19.0, 6.0, 0.0, 0.0, 0.0, 0.0]);
    assert_eq!(report.times(Event::ReadOutside), 4);
}

#[test]
fn textures_know_their_size() {
    let ir = "param @out: bytes<rw> in handle
param @a: tex<2d, float, array> in handle
param @c: tex<cube, float, array> in handle
param @m: tex<2d, float, ms> in handle
param @b: tex<buffer, float> in handle
fn main() -> void {
  %0 = load @out : bytes<rw>
  %1 = load @a : tex<2d, float, array>
  %2 = tex_size %1, uint(1) : uint3
  byte_store %0, uint(0), %2
  %3 = tex_levels %1 : uint
  byte_store %0, uint(12), %3
  %4 = tex_size %1, uint(3) : uint3
  byte_store %0, uint(16), %4
  %5 = load @c : tex<cube, float, array>
  %6 = tex_size %5 : uint3
  byte_store %0, uint(28), %6
  %7 = load @m : tex<2d, float, ms>
  %8 = tex_samples %7 : uint
  byte_store %0, uint(40), %8
  %9 = tex_load %7, const<int2>{int(1), int(0)}, int(3) : float
  %10 = cast %9 : uint
  byte_store %0, uint(44), %10
  %11 = load @b : tex<buffer, float>
  %12 = tex_size %11 : uint
  byte_store %0, uint(48), %12
  %13 = tex_load %11, int(2) : float
  %14 = cast %13 : uint
  byte_store %0, uint(52), %14
  return
}
entry compute \"main\" main threads 1 1 1";
    let r32f = format("r32f");
    let array = Image::new(TexShape::D2, r32f, [5, 3, 1], 7, 3, 1).unwrap();
    let cubes = Image::new(TexShape::Cube, r32f, [4, 4, 1], 12, 1, 1).unwrap();
    let mut samples = Image::new(TexShape::D2, r32f, [2, 1, 1], 1, 1, 4).unwrap();
    samples.texels = list(&floats(&[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]));
    let buffer = image(TexShape::Buffer, [3, 1, 1], 1, 1, &[1.0, 2.0, 3.0]);
    let out = run(
        ir,
        [1; 3],
        &[
            ("out", room(14)),
            ("a", Bind::Image(array)),
            ("c", Bind::Image(cubes)),
            ("m", Bind::Image(samples)),
            ("b", Bind::Image(buffer)),
        ],
    );
    assert_eq!(out.words("out"), [2, 1, 7, 3, 0, 0, 0, 4, 4, 2, 4, 7, 3, 3]);
    assert!(out.report.events.is_empty());
}

/// Stores a value in an image and gives its bytes, and the value that a load finds there.
fn stored(name: &str, ty: &str, value: &str) -> (Vec<u8>, String) {
    let scalar = scalar_of(ty);
    let ir = format!(
        "param @out: bytes<rw> in handle
param @t: tex<2d, {ty}, rw, format {name}> in handle
fn main() -> void {{
  %0 = load @t : tex<2d, {ty}, rw, format {name}>
  tex_store %0, const<uint2>{{uint(1), uint(0)}}, {value}
  %1 = tex_load %0, const<uint2>{{uint(1), uint(0)}} : {ty}
  %2 = load @out : bytes<rw>
  byte_store %2, uint(0), %1
  return
}}
entry compute \"main\" main threads 1 1 1"
    );
    let t = Image::new(TexShape::D2, format(name), [2, 1, 1], 1, 1, 1).unwrap();
    let half = t.texels.len() / 2;
    let out = run(&ir, [1; 3], &[("out", room(8)), ("t", Bind::Image(t))]);
    let image = out.host.image(out.handle("t")).unwrap();
    assert!(image.texels[..half].iter().all(|b| *b == 0));
    let size = scalar.bits() as usize / 8;
    let count = ty
        .chars()
        .last()
        .unwrap()
        .to_digit(10)
        .filter(|n| *n < 5)
        .unwrap_or(1) as usize;
    let texts: Vec<String> = (0..count)
        .map(|k| {
            let mut word = [0; 8];
            word[..size].copy_from_slice(&out.bytes("out")[k * size..][..size]);
            let text = show(scalar, scalar.wrap(u64::from_le_bytes(word)));
            text.split(' ').next().unwrap().to_string()
        })
        .collect();
    (image.texels[half..].to_vec(), texts.join(" "))
}

#[test]
fn every_format_stores_and_loads() {
    let f4 = "const<float4>{float(0.5), float(-1.5), float(1.0), float(0.25)}";
    let f2 = "const<float2>{float(0.5), float(-1.5)}";
    let i4 = "const<int4>{int(-1), int(200), int(-40000), int(7)}";
    let u4 = "const<uint4>{uint(1), uint(300), uint(70000), uint(7)}";
    let cases: &[(&str, &str, &str, &[u8], &str)] = &[
        (
            "rgba32f",
            "float4",
            f4,
            &[
                0, 0, 0, 0x3f, 0, 0, 0xc0, 0xbf, 0, 0, 0x80, 0x3f, 0, 0, 0x80, 0x3e,
            ],
            "0.5 -1.5 1.0 0.25",
        ),
        // The type lacks the last component.
        (
            "rgba32f",
            "float3",
            "const<float3>{float(0.5), float(-1.5), float(1.0)}",
            &[
                0, 0, 0, 0x3f, 0, 0, 0xc0, 0xbf, 0, 0, 0x80, 0x3f, 0, 0, 0, 0,
            ],
            "0.5 -1.5 1.0",
        ),
        (
            "rgba16f",
            "float4",
            f4,
            &[0, 0x38, 0, 0xbe, 0, 0x3c, 0, 0x34],
            "0.5 -1.5 1.0 0.25",
        ),
        ("rg16f", "float2", f2, &[0, 0x38, 0, 0xbe], "0.5 -1.5"),
        // Red 0.5, green cut to zero because it has no sign, blue 1.
        (
            "r11f_g11f_b10f",
            "float4",
            f4,
            &0x7800_0380u32.to_le_bytes(),
            "0.5 0.0 1.0 1.0",
        ),
        (
            "rgba8",
            "float4",
            f4,
            &[128, 0, 255, 64],
            "0.5019608 0.0 1.0 0.2509804",
        ),
        (
            "rgba8",
            "half4",
            "const<half4>{half(1.0), half(0.0), half(1.0), half(0.0)}",
            &[255, 0, 255, 0],
            "1.0 0.0 1.0 0.0",
        ),
        (
            "rgba8_snorm",
            "float4",
            f4,
            &[64, 0x81, 127, 32],
            "0.503937 -1.0 1.0 0.2519685",
        ),
        ("rg16", "float2", f2, &[0, 0x80, 0, 0], "0.5000076 0.0"),
        ("r16_snorm", "float", "float(-1.0)", &[1, 0x80], "-1.0"),
        (
            "rgb10_a2",
            "float4",
            f4,
            &0x7ff0_0200u32.to_le_bytes(),
            "0.50048876 0.0 1.0 0.33333334",
        ),
        ("r8", "float", "float(0.1)", &[26], "0.101960786"),
        ("rgba8i", "int4", i4, &[0xff, 127, 0x80, 7], "-1 127 -128 7"),
        (
            "rgba16i",
            "int4",
            i4,
            &[0xff, 0xff, 200, 0, 0, 0x80, 7, 0],
            "-1 200 -32768 7",
        ),
        (
            "rgba32i",
            "int4",
            i4,
            &[
                0xff, 0xff, 0xff, 0xff, 200, 0, 0, 0, 0xc0, 0x63, 0xff, 0xff, 7, 0, 0, 0,
            ],
            "-1 200 -40000 7",
        ),
        ("rgba8ui", "uint4", u4, &[1, 255, 255, 7], "1 255 255 7"),
        (
            "rgb10_a2ui",
            "uint4",
            u4,
            &0xfff4_b001u32.to_le_bytes(),
            "1 300 1023 3",
        ),
        (
            "r32ui",
            "uint",
            "uint(4000000000)",
            &4_000_000_000u32.to_le_bytes(),
            "4000000000",
        ),
        (
            "r64ui",
            "uint64_t",
            "uint64_t(18446744073709551615)",
            &[0xff; 8],
            "18446744073709551615",
        ),
        (
            "r64i",
            "int64_t",
            "int64_t(-2)",
            &[0xfe, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff],
            "-2",
        ),
    ];
    for (name, ty, value, bytes, text) in cases {
        let (stored, loaded) = stored(name, ty, value);
        assert_eq!((&stored[..], loaded.as_str()), (*bytes, *text), "{name}");
    }
}

#[test]
fn every_format_has_a_size() {
    let sizes = |name: &str| {
        Image::new(TexShape::D1, format(name), [1, 1, 1], 1, 1, 1)
            .unwrap()
            .texels
            .len()
    };
    let all: Vec<usize> = (1..42).map(|k| sizes(Format(k).name())).collect();
    let expected = [
        16, 8, 8, 4, 4, 4, 2, 8, 4, 4, 4, 2, 2, 1, 8, 4, 4, 2, 2, 1, 16, 8, 4, 8, 4, 2, 4, 2, 1,
        16, 8, 4, 4, 8, 4, 2, 4, 2, 1, 8, 8,
    ];
    assert_eq!(all, expected);
    assert!(Image::new(TexShape::D1, Format::UNKNOWN, [1; 3], 1, 1, 1).is_none());
    assert!(Image::new(TexShape::D1, format("r8"), [2, 2, 1], 1, 1, 1).is_none());
    assert!(Image::new(TexShape::D2, format("r8"), [4, 4, 1], 1, 4, 1).is_none());
    assert!(Image::new(TexShape::Cube, format("r8"), [4, 4, 1], 5, 1, 1).is_none());
    assert!(
        Image::new(
            TexShape::D2,
            format("rgba32f"),
            [1 << 28, 1 << 28, 1],
            u32::MAX,
            1,
            u32::MAX
        )
        .is_none()
    );
}

#[test]
fn colours_of_srgb_are_decoded_before_filtering() {
    let mut t = Image::new(TexShape::D1, format("rgba8"), [2, 1, 1], 1, 1, 1).unwrap();
    t.srgb = true;
    t.texels = list(&[0, 128, 255, 128, 255, 128, 255, 128]);
    let line = "tex_sample.zero %1, %2, float(0.5)";
    let v = read("tex<1d, float4>", t, linear(), "float4", &[line]);
    assert_eq!(v, [0.5, 0.2158605, 1.0, 0.5019608]);
}

#[test]
fn a_texture_can_carry_its_sampler() {
    let t = image(TexShape::D2, [2, 1, 1], 1, 1, &[1.0, 3.0]);
    let ir = "param @out: structured<float, rw, c> in handle
param @t: tex<2d, float, combined> in handle
fn main() -> void {
  %0 = load @t : tex<2d, float, combined>
  %1, %2 = tex_sample.zero.status %0, const<float2>{float(0.5), float(0.5)} : float, uint
  %3 = cast %2 : float
  %4 = add %1, %3 : float
  %5 = load @out : structured<float, rw, c>
  %6 = buf_ptr %5, uint(0) : ptr<storage, float>
  store %6, %4
  return
}
entry compute \"main\" main threads 1 1 1";
    let out = run(
        ir,
        [1; 3],
        &[("out", room(1)), ("t", Bind::Both(t, linear()))],
    );
    assert_eq!(out.floats("out"), [3.0]);
}

#[test]
fn atomics_work_on_texels() {
    let ir = "param @out: structured<uint, rw, c> in handle
param @t: tex<1d, uint, rw, format r32ui> in handle
fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {
  %1 = load @t : tex<1d, uint, rw, format r32ui>
  %2 = tex_atomic.add.device %1, uint(1), uint(5) : uint
  %3 = tex_atomic.compare_exchange.device %1, uint(0), uint(9), uint(0) : uint
  %4 = tex_atomic.add.device %1, uint(2), uint(5) : uint
  %5 = tex_atomic.max.device %1, uint(0), uint(4), int(0) : uint
  %6 = tex_atomic.compare_exchange.device %1, uint(0), uint(8), uint(9), int(0), int(0) : uint
  return
}
entry compute \"main\" main threads 3 1 1";
    let t = Image::new(TexShape::D1, format("r32ui"), [2, 1, 1], 1, 1, 1).unwrap();
    let out = run(ir, [1; 3], &[("out", room(1)), ("t", Bind::Image(t))]);
    let texels = &out.host.image(out.handle("t")).unwrap().texels;
    assert_eq!(texels[..], bytes(&[8, 15]));
    assert_eq!(out.report.times(Event::WriteOutside), 3);
}

#[test]
fn every_sample_of_a_pixel_is_a_texel_of_its_own() {
    let ir = "param @out: structured<uint, rw, c> in handle
param @t: tex<2d, uint, ms, rw, format r32ui> in handle
fn main() -> void {
  %1 = load @t : tex<2d, uint, ms, rw, format r32ui>
  tex_store %1, zero<int2>, int(1), uint(7)
  %2 = tex_atomic.add.device %1, zero<int2>, int(1), uint(5) : uint
  %3 = tex_atomic.compare_exchange.device %1, zero<int2>, int(0), uint(9), uint(0) : uint
  tex_store %1, zero<int2>, int(2), uint(7)
  %4 = tex_load %1, zero<int2>, int(1) : uint
  %5 = load @out : structured<uint, rw, c>
  %6 = buf_ptr %5, uint(0) : ptr<storage, uint>
  store %6, %4
  return
}
entry compute \"main\" main threads 1 1 1";
    let t = Image::new(TexShape::D2, format("r32ui"), [1, 1, 1], 1, 1, 2).unwrap();
    let out = run(ir, [1; 3], &[("out", room(1)), ("t", Bind::Image(t))]);
    let texels = &out.host.image(out.handle("t")).unwrap().texels;
    assert_eq!(texels[..], bytes(&[9, 12]));
    assert_eq!(out.words("out"), [12]);
    assert_eq!(out.report.times(Event::WriteOutside), 1);
}

#[test]
fn wrong_or_missing_textures() {
    let run = |tex: Bind, ty: &str| {
        let ir = format!(
            "param @t: {ty} in handle
param @s: sampler in handle
fn main() -> void {{
  %0 = load @t : {ty}
  %1 = load @s : sampler
  %2 = tex_sample.zero %0, %1, const<float2>{{float(0.5), float(0.5)}} : float
  return
}}
entry compute \"main\" main threads 1 1 1"
        );
        let binds = [("t", tex), ("s", Bind::Sampler(Sampler::default()))];
        run_as::<Mono>(&ir, [1; 3], &binds, &Options::default())
    };
    let message = |r: Result<Out, Fault>| match r.err() {
        Some(Fault::Diag(d)) => d[0].message.to_string(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        message(run(Bind::Image(row(&[1.0])), T2)),
        "a texture of shape '1d' is bound where the shader has '2d'"
    );
    let ints = Image::new(TexShape::D2, format("r32ui"), [1; 3], 1, 1, 1).unwrap();
    assert_eq!(
        message(run(Bind::Image(ints), T2)),
        "a texture of format 'r32ui' is bound where the shader reads 'float'"
    );
    let nothing = run(Bind::Data(vec![0; 8]), T2).unwrap();
    assert_eq!(nothing.report.times(Event::MissingResource), 1);
}
