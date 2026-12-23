//! Tessellation and geometry shaders in DXIL do what they should.

mod common;
#[path = "../../slag-emit/tests/dxil_run/mod.rs"]
mod dxil_run;

use dxil_run::stages::{Exchange, Values, run_stage};
use dxil_run::{Buffer, Buffers, CONSTANT, READ, UNORDERED};
use slag::base::Text;
use slag::emit::dxil::{self, ir::Module};
use slag::ir::{Lang, Platform, Stage};
use slag::{Code, CodeTarget, EntryRequest, Target};

fn compile(source: &str, name: &str, stage: Stage, minor: u8) -> Module {
    let mut request = common::request("main.slang");
    request.entries.push(EntryRequest {
        module: 0,
        name: Text::from(name),
        stage: Some(stage),
        arguments: Default::default(),
    });
    let platform = Platform {
        version: (6, minor),
        ..Platform::new(Lang::Dxil)
    };
    request.targets = [Target::Code(CodeTarget::new(platform))].into();
    let answer = common::session(&[("main.slang", source)]).compile(&request);
    let [Code::Dxil(container)] = &answer.outputs[0].code[..] else {
        panic!("{}", common::pages(&answer));
    };
    dxil::read(dxil::container::bitcode(container).unwrap()).unwrap()
}

fn run(m: &Module, is_fold: bool, e: &mut Exchange, buffers: &mut Buffers) {
    if let Err(why) = run_stage(m, is_fold, e, buffers) {
        panic!("{why}\n{}", dxil::print(m));
    }
}

/// The components of a value.
fn value(name: &str, numbers: &[f32]) -> Values {
    let numbers = (0..).zip(numbers);
    let one = |(k, n): (u32, &f32)| ((name.to_string(), k), n.to_bits() as u64);
    numbers.map(one).collect()
}

fn values(all: &[(&str, &[f32])]) -> Values {
    all.iter().flat_map(|(n, v)| value(n, v)).collect()
}

fn real(v: &Values, name: &str) -> Vec<f32> {
    let own = v.iter().filter(|(k, _)| k.0 == name);
    own.map(|(_, &bits)| f32::from_bits(bits as u32)).collect()
}

fn words(all: &[f32]) -> Buffer {
    let bytes = all.iter().flat_map(|x| x.to_le_bytes()).collect();
    Buffer { bytes, counter: 0 }
}

const PATCH: &str = r#"
struct Corner { float4 place : SV_Position; float2 uv : UV; };
struct Point { float3 place : PLACE; float2 uv : UV; };
struct Factors
{
    float edges[3] : SV_TessFactor;
    float inside : SV_InsideTessFactor;
    float2 middle : MIDDLE;
    float3 more[2] : MORE;
};
cbuffer Settings { float detail; uint which; }
StructuredBuffer<float> heights;
RWStructuredBuffer<uint> count;

Factors divide(InputPatch<Corner, 3> from, OutputPatch<Point, 4> made, uint id : SV_PrimitiveID)
{
    Factors f;
    f.edges = { detail, 2, id };
    f.inside = made[which].place.y;
    f.middle = (from[0].uv + from[1].uv + from[2].uv) / 3;
    f.more = { made[3].place, float3(heights[id]) };
    count[1] = id;
    return f;
}

[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(4)]
[patchconstantfunc("divide")]
Point points(InputPatch<Corner, 3> from, uint i : SV_OutputControlPointID)
{
    count[0] += 1;
    Point p;
    p.place = i < 3 ? from[i].place.xyz * detail : (from[0].place + from[1].place + from[2].place).xyz;
    p.uv = from[(i + 1) % 3].uv;
    return p;
}

[shader("domain")]
[domain("tri")]
Corner surface(Factors f, float3 at : SV_DomainLocation, const OutputPatch<Point, 4> of)
{
    Corner c;
    float3 place = 0;
    for (int i = 0; i < 3; i++)
        place += of[i].place * at[i];
    c.place = float4(place + f.more[1], f.inside);
    c.uv = of[which].uv + f.middle;
    return c;
}
"#;

#[test]
fn a_patch_goes_through_tessellation() {
    // Handles name their resources in another way from shader model 6.6 on.
    for minor in [0, 6] {
        let mut buffers = Buffers::new();
        let settings = [2.0, f32::from_bits(1)];
        buffers.insert((CONSTANT, 0, 0), words(&settings));
        buffers.insert((READ, 0, 0), words(&[0.0, 0.0, 0.25]));
        buffers.insert((UNORDERED, 0, 0), words(&[0.0, 0.0]));
        let corner = |x: f32| {
            values(&[
                ("SV_Position0", &[x, x + 1.0, 0.0, 1.0]),
                ("UV0", &[x, 3.0]),
            ])
        };
        let corners: Vec<Values> = [1.0, 2.0, 6.0].map(corner).into();

        let hull = compile(PATCH, "points", Stage::Hull, minor);
        let mut patch = Exchange {
            inputs: corners,
            primitive: 2,
            ..Exchange::default()
        };
        for i in 0..4 {
            patch.number = i;
            run(&hull, false, &mut patch, &mut buffers);
            let point = std::mem::take(&mut patch.outputs);
            patch.points.push(point);
        }
        assert_eq!(real(&patch.points[2], "PLACE0"), [12.0, 14.0, 0.0]);
        assert_eq!(real(&patch.points[2], "UV0"), [1.0, 3.0]);
        assert_eq!(real(&patch.points[3], "PLACE0"), [9.0, 12.0, 0.0]);
        run(&hull, true, &mut patch, &mut buffers);
        let factor = |n: u32| real(&patch.patch, &format!("SV_TessFactor{n}"));
        assert_eq!([0, 1, 2].map(factor), [[2.0], [2.0], [2.0]]);
        assert_eq!(real(&patch.patch, "SV_InsideTessFactor0"), [6.0]);
        assert_eq!(real(&patch.patch, "MIDDLE0"), [3.0, 3.0]);
        assert_eq!(real(&patch.patch, "MORE0"), [9.0, 12.0, 0.0]);
        // The entry point ran four times, and the other function once.
        assert_eq!(buffers[&(UNORDERED, 0, 0)].bytes, [4, 0, 0, 0, 2, 0, 0, 0]);

        let domain = compile(PATCH, "surface", Stage::Domain, minor);
        let mut place = Exchange {
            inputs: patch.points,
            patch: patch.patch,
            place: [0.5, 0.25, 0.25],
            ..Exchange::default()
        };
        run(&domain, false, &mut place, &mut buffers);
        assert_eq!(
            real(&place.outputs, "SV_Position0"),
            [5.25, 7.25, 0.25, 6.0]
        );
        assert_eq!(real(&place.outputs, "UV0"), [9.0, 6.0]);
    }
}

const STREAMS: &str = r#"
struct Corner { float4 place : SV_Position; uint id : ID; };
struct Mark { float2 at : AT; uint id : SV_PrimitiveID; };
int last;

[shader("geometry")]
[maxvertexcount(8)]
[instance(2)]
void marks(
    line Corner ends[2],
    uint id : SV_PrimitiveID,
    inout PointStream<Mark> first,
    uint run : SV_GSInstanceID,
    inout PointStream<Corner> second)
{
    for (int i = last; i >= 0; i--)
    {
        Mark m;
        m.at = ends[i].place.xy;
        m.id = id + run;
        first.Append(m);
        if (ends[i].id == 7)
            continue;
        second.Append(ends[i]);
        second.RestartStrip();
    }
}

[shader("geometry")]
[maxvertexcount(3)]
void nothing(point Corner from[1], inout TriangleStream<Mark> to) {}
"#;

#[test]
fn a_geometry_shader_gives_its_vertices_in_order() {
    let corner = |x: f32, id| {
        values(&[
            ("SV_Position0", &[x, -x, 0.0, 1.0]),
            ("ID0", &[f32::from_bits(id)]),
        ])
    };
    let ends = [corner(1.0, 7), corner(2.0, 8)];
    let mut buffers = Buffers::new();
    buffers.insert((CONSTANT, 0, 0), words(&[f32::from_bits(1)]));
    let mut e = Exchange {
        inputs: ends.into(),
        primitive: 40,
        number: 1,
        ..Exchange::default()
    };
    let shader = compile(STREAMS, "marks", Stage::Geometry, 0);
    run(&shader, false, &mut e, &mut buffers);
    let id = f32::from_bits(41);
    let mark = |x: f32| {
        (
            0,
            Some(values(&[("AT0", &[x, -x]), ("SV_PrimitiveID0", &[id])])),
        )
    };
    let copy = (1, Some(corner(2.0, 8)));
    assert_eq!(e.vertices, [mark(2.0), copy, (1, None), mark(1.0)]);

    let empty = compile(STREAMS, "nothing", Stage::Geometry, 0);
    let mut e = Exchange::default();
    run(&empty, false, &mut e, &mut buffers);
    assert!(e.vertices.is_empty());
    // The validator refuses a shader that writes an output nowhere.
    assert_eq!(e.outputs.len(), 3);
}
