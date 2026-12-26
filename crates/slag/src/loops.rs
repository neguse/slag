//! Where a target has no instructions for cooperative vectors, the core library calculates with loops.
//! No output of these targets can be run here, but the program from which it is written can: the interpreter gets it before the passes for the target.

extern crate std;
use super::*;
use slag_base::text;
use std::vec::Vec;

const SOURCE: &str = "
RWByteAddressBuffer out;
RWByteAddressBuffer matrix;
ByteAddressBuffer fixed;

typedef CoopVecComponentType Kind;
typedef CoopVecMatrixLayout Order;
static int next = 0;

void show<T : __BuiltinArithmeticType, let N : int>(CoopVec<T, N> v)
{
    let numbers = CoopVec<float, N>(v);
    for (int i = 0; i < N; i++)
        out.Store(4 * next++, numbers[i]);
}

[numthreads(3, 1, 1)]
void main(uint thread : SV_GroupIndex)
{
    // Every thread adds to the same places.
    let a = CoopVec<float, 3>(1.0, -2.0, 3.0);
    let b = CoopVec<float, 2>(0.5, 4.0);
    // Nothing says which whole number without a sign a negative one becomes.
    let positive = CoopVec<float, 3>(1.0, 2.0, 3.0);
    coopVecOuterProductAccumulate(a, b, matrix, 64, 8, Order::RowMajor, Kind::Float32);
    coopVecOuterProductAccumulate(a, b, matrix, 100, 6, Order::ColumnMajor, Kind::Float16);
    coopVecOuterProductAccumulate(a, b, matrix, 113, 3, Order::RowMajor, Kind::SignedInt8);
    coopVecOuterProductAccumulate(positive, b, matrix, 124, 4, Order::RowMajor, Kind::UnsignedInt16);
    coopVecOuterProductAccumulate(a, b, matrix, 152, 0, Order::TrainingOptimal, Kind::Float16);
    coopVecReduceSumAccumulate(CoopVec<half, 3>(0.5h, 1.5h, 2.5h), matrix, 138);
    coopVecReduceSumAccumulate(CoopVec<int, 2>(7, -9), matrix, 144);
    GroupMemoryBarrierWithGroupSync();
    if (thread != 0)
        return;

    let four = coopVecLoad<4, float>(fixed, 0);
    let packed = coopVecLoad<1, uint>(fixed, 16);
    show(coopVecMatMul<float, 3>(four, Kind::Float32, fixed, 32, Kind::Float32, Order::RowMajor, false, 16));
    show(coopVecMatMul<float, 3>(four, Kind::Float32, fixed, 32, Kind::Float32, Order::RowMajor, true, 16));
    show(coopVecMatMul<half, 3>(four, Kind::Float32, fixed, 32, Kind::Float16, Order::ColumnMajor, false, 6));
    show(coopVecMatMul<float, 3>(four, Kind::Float32, fixed, 32, Kind::Float16, Order::InferencingOptimal, false, 0));
    show(coopVecMatMul<float, 3>(four, Kind::Float32, fixed, 32, Kind::Float16, Order::InferencingOptimal, true, 0));
    show(coopVecMatMul<float, 2>(four, Kind::Float32, matrix, 32, Kind::Float32, Order::ColumnMajor, true, 16));
    show(coopVecMatMulPacked<int, 3>(packed, Kind::SignedInt8Packed, 3, fixed, 21, Kind::SignedInt8, Order::RowMajor, false, 3));
    show(coopVecMatMulPacked<int, 3>(packed, Kind::UnsignedInt8Packed, 4, fixed, 21, Kind::UnsignedInt8, Order::RowMajor, false, 5));
    show(coopVecMatMulAdd<float, 2>(four, Kind::Float32, fixed, 32, Kind::Float32, fixed, 17, Kind::SignedInt8, Order::RowMajor, false, 16));
    show(coopVecMatMulAdd<int, 2>(CoopVec<int, 2>(3, 4), Kind::SignedInt32, fixed, 16, Kind::SignedInt16, fixed, 20, Kind::UnsignedInt16, Order::RowMajor, false, 4));
    var sum = CoopVec<float, 2>(100.0, 200.0);
    sum.matMulAccum(four, Kind::Float32, matrix, 0, Kind::SignedInt32, Order::RowMajor, false, 16);
    show(sum);
}
";

fn entry() -> EntryRequest {
    EntryRequest {
        module: 0,
        name: text!("main"),
        stage: Some(slag_ir::Stage::Compute),
        arguments: List::new(),
    }
}

/// What the program leaves in its buffers when it was made for a target.
fn run(target: Target) -> Vec<Vec<u8>> {
    let mut s = Session::new();
    s.provide("test.slang", "", SOURCE);
    let mut request = Request::default();
    request.modules.push(ModuleRequest {
        files: List::from([text!("test.slang")]),
        ..ModuleRequest::default()
    });
    request.entries.push(entry());
    request.targets = List::from([target.clone()]);
    let answer = s.compile(&request);
    let pages: List<Text> = answer.messages.iter().map(|m| m.page.clone()).collect();
    assert_eq!(answer.status, Status::Ok, "{pages:?}");

    let mut front = s.front.take().unwrap();
    let mut job = Job::new(&request);
    job.entries = Some(front.entries(&request, &mut List::new()).unwrap());
    let made = front.expand(&mut job, &target).unwrap();
    let mut module = job.programs[made].module.take().unwrap();
    let platform = slag_ir::Platform::new(Lang::Interp);
    output::describe(&mut module, &platform, &job.names, &mut Diags::new());
    let program = interp::Program::new(&module, &job.names).unwrap();
    let mut host = interp::Host::new();
    // Small numbers, so that every sum of products is exact whatever it is calculated in.
    let floats = |n: usize| (0..n).flat_map(|k| ((k * 7 % 5) as f32 - 1.5).to_le_bytes());
    let mut fixed: Vec<u8> = floats(4).collect();
    fixed.extend((0..16).map(|k| (k * 53 % 251) as u8));
    fixed.extend(floats(24));
    let binds = [
        ("out", std::vec![0; 256]),
        ("matrix", std::vec![0; 256]),
        ("fixed", fixed),
    ];
    let mut handles = Vec::new();
    for (name, bytes) in &binds {
        let h = host.add_buffer(bytes);
        host.bind(program.param(name).unwrap(), 0, h);
        handles.push(h);
    }
    let options = interp::Options::default();
    let mut meter = slag_base::Meter::unlimited();
    let report = interp::dispatch(
        &program,
        slag_ir::EntryId(0),
        [1; 3],
        &mut host,
        &options,
        &mut meter,
    )
    .unwrap();
    assert!(report.events.is_empty(), "{:?}", report.events);
    let bytes = |h: &interp::Handle| host.buffer(*h).unwrap().bytes.to_vec();
    handles.iter().map(bytes).collect()
}

#[test]
fn loops_give_what_the_instructions_give() {
    let code = |lang| Target::Code(CodeTarget::new(slag_ir::Platform::new(lang)));
    let by_instructions = run(Target::Interpreter(CodeTarget::interpreter(
        slag_ir::Rules::Scalar,
    )));
    assert!(by_instructions[0].iter().any(|b| *b != 0));
    assert!(by_instructions[1][64..164].iter().any(|b| *b != 0));
    for lang in [Lang::Glsl, Lang::Dxil] {
        assert_eq!(run(code(lang)), by_instructions, "{lang:?}");
    }
}
