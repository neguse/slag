//! Vertex and fragment shaders for inputs that the host has computed.

mod common;
use common::*;
use slag_base::{List, Meter, Names};
use slag_interp::*;
use slag_ir::{Expanded, Mono, Scalar, System, Target, parse_ok};

struct Drawn {
    /// The name, the scalar and the number of components of each input and output.
    inputs: Vec<(String, Scalar, usize)>,
    outputs: Vec<(String, Scalar, usize)>,
    shaded: Shaded,
    host: Host,
    handles: Vec<(String, Handle)>,
}

fn bits(values: &[f32]) -> List<u64> {
    values.iter().map(|v| v.to_bits() as u64).collect()
}

fn try_draw<P: Expanded>(ir: &str, batch: Batch, binds: &[(&str, Bind)]) -> Result<Drawn, Fault> {
    let mut names = Names::new();
    let module = parse_ok::<P>(ir, &mut names);
    let program = Program::new(&module, &names)?;
    let entry = program.entry("main").unwrap();
    let show = |v: List<Varying>| -> Vec<(String, Scalar, usize)> {
        let name = |v: &Varying| match v.io.semantic.is_none() {
            true => names.get(v.name).to_string(),
            false => names.get(v.io.semantic).to_string(),
        };
        v.iter().map(|v| (name(v), v.scalar, v.count)).collect()
    };
    let (inputs, outputs) = (show(program.inputs(entry)?), show(program.outputs(entry)?));
    let (mut host, handles) = set_up(&program, binds);
    let mut meter = Meter::unlimited();
    let shaded = draw(
        &program,
        entry,
        batch,
        &mut host,
        &Options::default(),
        &mut meter,
    )?;
    Ok(Drawn {
        inputs,
        outputs,
        shaded,
        host,
        handles,
    })
}

const VERTEX: &str = "struct Out { pos: float4 sys(SV_Position 0), color: float3 io(COLOR 0) }
fn main(%0/p: float2 io(POSITION 0), %1/id: uint sys(SV_VertexID 0)) -> $Out {
  %2 = make %0, float(0.0), float(1.0) : float4
  %3 = cast %1 : float
  %4 = splat %3 : float3
  %5 = make %2, %4 : $Out
  return %5
}
entry vertex \"main\" main";

#[test]
fn a_vertex_shader_gives_its_outputs() {
    let inputs = [
        bits(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]),
        List::from([7u64, 8, 9]),
    ];
    let batch = Batch {
        threads: 3,
        inputs: &inputs,
        ..Batch::default()
    };
    let d = try_draw::<Mono>(VERTEX, batch, &[]).unwrap();
    let f32 = Scalar::F32;
    assert_eq!(
        d.inputs,
        [
            ("POSITION".into(), f32, 2),
            ("SV_VertexID".into(), Scalar::U32, 1)
        ]
    );
    assert_eq!(
        d.outputs,
        [("SV_Position".into(), f32, 4), ("COLOR".into(), f32, 3)]
    );
    let position = [1.0, 2.0, 0.0, 1.0, 3.0, 4.0, 0.0, 1.0, 5.0, 6.0, 0.0, 1.0];
    assert_eq!(d.shaded.outputs[0], bits(&position));
    assert_eq!(
        d.shaded.outputs[1],
        bits(&[7.0, 7.0, 7.0, 8.0, 8.0, 8.0, 9.0, 9.0, 9.0])
    );
}

#[test]
fn varyings_of_a_target_module_are_globals() {
    let ir = "input @in_p: float2 in input io(POSITION 0 loc 0)
output @out_p: float4 in output sys(SV_Position 0)
output @out_c: float in output io(COLOR 0 loc 0)
fn main() -> void {
  %0 = load @in_p : float2
  %1 = make %0, %0 : float4
  store @out_p, %1
  %2 = elem_ptr @in_p, uint(1) : ptr<input, float>
  %3 = load %2 : float
  store @out_c, %3
  return
}
entry vertex \"main\" main";
    let inputs = [bits(&[1.0, 2.0, 3.0, 4.0])];
    let batch = Batch {
        threads: 2,
        inputs: &inputs,
        ..Batch::default()
    };
    let d = try_draw::<Target>(ir, batch, &[]).unwrap();
    assert_eq!(
        d.shaded.outputs[0],
        bits(&[1.0, 2.0, 1.0, 2.0, 3.0, 4.0, 3.0, 4.0])
    );
    assert_eq!(d.shaded.outputs[1], bits(&[2.0, 4.0]));
    assert!(d.shaded.report.events.is_empty());
}

const FRAGMENT: &str = "param @seen: structured<uint, rw, c> in handle
param @t: tex<2d, float> in handle
param @s: sampler in handle
fn main(%0/uv: float2 io(TEXCOORD 0), %1/depth: out ptr<local, float> sys(SV_Depth 0), %2/shift: inout ptr<local, float> io(SHIFT 0)) -> float4 sys(SV_Target 0) {
  %3 = load @t : tex<2d, float>
  %4 = load @s : sampler
  %5 = tex_sample %3, %4, %0 : float
  %6 = swizzle.x %0 : float
  %7 = ddx %6 : float
  %8 = load @seen : structured<uint, rw, c>
  %9 = buf_ptr %8, uint(0) : ptr<storage, uint>
  %10 = atomic.add.device %9, uint(1) : uint
  %11 = gt %6, float(0.75) : bool
  if^9 %11 {
    discard
    break^9
  } else {
    break^9
  }
  %12 = buf_ptr %8, uint(1) : ptr<storage, uint>
  %13 = atomic.add.device %12, uint(1) : uint
  %14 = wave.sum uint(1) : uint
  %15 = cast %14 : float
  store %1, %15
  %16 = load %2 : float
  %17 = add %16, float(1.0) : float
  store %2, %17
  %18 = make %5, %7, float(0.0), float(1.0) : float4
  return %18
}
entry fragment \"main\" main";

fn levels() -> Image {
    let mut i = Image::new(
        slag_ir::TexShape::D2,
        slag_ir::Format::from_name("r32f").unwrap(),
        [2, 2, 1],
        1,
        2,
        1,
    )
    .unwrap();
    i.texels = List::from(&floats(&[1.0, 2.0, 3.0, 4.0, 50.0])[..]);
    i
}

#[test]
fn fragments_run_in_squares() {
    // Two squares. In the first the texture coordinate moves by half a texel, in the second by two.
    let uv = [
        0.25, 0.25, 0.5, 0.25, 0.25, 0.5, 0.5, 0.5, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0,
    ];
    let inputs = [bits(&uv), bits(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0])];
    let helpers = [false, true, false, false, false, false, false, false];
    let batch = Batch {
        threads: 8,
        inputs: &inputs,
        helpers: &helpers,
        ..Batch::default()
    };
    let binds = [
        ("seen", room(2)),
        ("t", Bind::Image(levels())),
        ("s", Bind::Sampler(Sampler::default())),
    ];
    let d = try_draw::<Mono>(FRAGMENT, batch, &binds).unwrap();
    let names: Vec<&str> = d.outputs.iter().map(|o| o.0.as_str()).collect();
    assert_eq!(names, ["SV_Depth", "SHIFT", "SV_Target"]);
    let target: Vec<f32> = d.shaded.outputs[2]
        .iter()
        .map(|b| f32::from_bits(*b as u32))
        .collect();
    let red: Vec<f32> = target.chunks(4).map(|c| c[0]).collect();
    let ddx: Vec<f32> = target.chunks(4).map(|c| c[1]).collect();
    assert_eq!(red, [1.0, 2.0, 3.0, 4.0, 50.0, 50.0, 50.0, 50.0]);
    assert_eq!(ddx, [0.25, 0.25, 0.25, 0.25, 1.0, 1.0, 1.0, 1.0]);
    assert_eq!(
        d.shaded.outputs[1],
        bits(&[2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0])
    );
    // The helper does not count, and neither do the two that were discarded by then.
    assert_eq!(d.shaded.outputs[0][0], (5.0f32.to_bits()) as u64);
    assert_eq!(
        d.shaded.discarded[..],
        [false, false, false, false, false, true, false, true]
    );
    let seen = &d.host.buffer(d.handles[0].1).unwrap().bytes;
    assert_eq!(seen[..], bytes(&[7, 5]));
}

/// A thread that is discarded goes on as a helper, and knows it.
#[test]
fn threads_know_that_they_only_help() {
    let ir = "fn main(%0/cut: float io(CUT 0)) -> uint io(OUT 0) {
  %1 = lt %0, float(0.5) : bool
  if^1 %1 {
    discard
    break^1
  } else {
    break^1
  }
  %2 = is_helper : bool
  %3 = select %2, uint(7), uint(3) : uint
  return %3
}
entry fragment \"main\" main";
    let inputs = [bits(&[1.0, 0.0, 1.0, 1.0])];
    let batch = Batch {
        threads: 4,
        inputs: &inputs,
        helpers: &[false, false, true, false],
        ..Batch::default()
    };
    let d = try_draw::<Mono>(ir, batch, &[]).unwrap();
    assert_eq!(d.shaded.outputs[0][..], [3, 7, 7, 3]);
}

#[test]
fn helpers_write_to_their_own_objects() {
    let ir = "struct Box { v: float }
fn main(%0/uv: float2 io(TEXCOORD 0)) -> float io(OUT 0) {
  %1 = swizzle.x %0 : float
  %2 = alloc : ptr<device, $Box>
  %3 = field_ptr.0 %2 : ptr<device, float>
  store %3, %1
  %4 = load %3 : float
  %5 = ddx %4 : float
  return %5
}
entry fragment \"main\" main";
    let batch = Batch {
        threads: 4,
        inputs: &[bits(&[0.25, 0.25, 0.75, 0.25, 0.25, 0.5, 0.75, 0.5])],
        helpers: &[false, true, false, true],
        ..Batch::default()
    };
    let d = try_draw::<Mono>(ir, batch, &[]).unwrap();
    assert_eq!(d.shaded.outputs[0], bits(&[0.5; 4]));
}

#[test]
fn the_host_gives_other_system_values() {
    let ir = "fn main() -> uint io(OUT 0) {
  %0 = system_value.SV_InstanceID : uint
  %1 = wave.lane_index : uint
  %2 = add %0, %1 : uint
  return %2
}
entry vertex \"main\" main";
    let systems = [(System::InstanceId, List::from([10u64, 20]))];
    let batch = Batch {
        threads: 2,
        systems: &systems,
        ..Batch::default()
    };
    let d = try_draw::<Mono>(ir, batch, &[]).unwrap();
    assert_eq!(d.shaded.outputs[0][..], [10, 21]);
    let missing = try_draw::<Mono>(
        ir,
        Batch {
            threads: 2,
            ..Batch::default()
        },
        &[],
    );
    match missing.err() {
        Some(Fault::Diag(d)) => assert_eq!(d[0].code, slag_base::Code::UNSUPPORTED),
        other => panic!("{other:?}"),
    }
}

#[test]
fn inputs_that_do_not_fit_are_refused() {
    let inputs = [bits(&[1.0, 2.0, 3.0]), List::from([7u64, 8])];
    let batch = Batch {
        threads: 2,
        inputs: &inputs,
        ..Batch::default()
    };
    match try_draw::<Mono>(VERTEX, batch, &[]).err() {
        Some(Fault::Diag(d)) => assert_eq!(
            d[0].message.as_str(),
            "the inputs do not fit 2 threads of this shader"
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_output_that_nothing_writes_is_reported() {
    let ir = "fn main(%0/c: out ptr<local, float> sys(SV_Target 0)) -> void {
  return
}
entry fragment \"main\" main";
    let d = try_draw::<Mono>(
        ir,
        Batch {
            threads: 4,
            ..Batch::default()
        },
        &[],
    )
    .unwrap();
    assert_eq!(d.shaded.report.times(Event::Undefined), 4);
    assert_eq!(d.shaded.outputs[0][..], [0xcdcd_cdcd; 4]);
}

#[test]
fn compute_shaders_know_only_their_own_system_values() {
    let ir = "fn main(%0/p: float4 sys(SV_Position 0)) -> void {
  return
}
entry compute \"main\" main threads 1 1 1";
    match run_as::<Mono>(ir, [1; 3], &[], &Options::default()).err() {
        Some(Fault::Diag(d)) => assert_eq!(
            d[0].message.as_str(),
            "slag does not support the input 'SV_Position' of a compute shader yet"
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn threads_know_where_they_are() {
    let ir = "param @out: structured<uint3, rw, c> in handle
fn main(%0/d: int3 sys(SV_DispatchThreadID 0), %1/i: uint sys(SV_GroupIndex 0)) -> void {
  %2 = system_value.SV_GroupID : uint3
  %3 = system_value.SV_GroupThreadID : uint3
  %4 = cast %0 : uint3
  %5 = load @out : structured<uint3, rw, c>
  %6 = swizzle.y %2 : uint
  %7 = mul %6, uint(36) : uint
  %8 = mul %1, uint(3) : uint
  %9 = add %7, %8 : uint
  %10 = buf_ptr %5, %9 : ptr<storage, uint3>
  store %10, %4
  %11 = add %9, uint(1) : uint
  %12 = buf_ptr %5, %11 : ptr<storage, uint3>
  store %12, %2
  %13 = add %9, uint(2) : uint
  %14 = buf_ptr %5, %13 : ptr<storage, uint3>
  store %14, %3
  return
}
entry compute \"main\" main threads 3 2 2";
    let out = run(ir, [1, 2, 1], &[("out", room(2 * 12 * 9))]);
    let mut expected = Vec::new();
    for group in 0..2 {
        for (z, y, x) in (0..12).map(|i| (i / 6, i / 3 % 2, i % 3)) {
            expected.extend([x, y + group * 2, z, 0, group, 0, x, y, z]);
        }
    }
    assert_eq!(out.words("out"), expected);
}
