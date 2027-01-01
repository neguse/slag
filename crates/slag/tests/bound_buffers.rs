//! What programs read from buffers and textures of the host, and write there.

use crate::common::*;
use slag::base::Meter;
use slag::interp::{Image, Options};
use slag::ir::{Format, Lang, Platform, TexShape};
use slag::{CodeTarget, ConformanceRequest, Inputs, Request, Status, Target};

/// Runs the first entry point with buffers for some parameters, and returns the words that `result` has afterwards.
///
/// `target` is the one in whose place the program runs, if it is not the interpreter itself.
fn result_of(source: &str, target: Option<Lang>, buffers: &[(&str, Vec<u8>)]) -> Vec<u32> {
    let mut request = request_to_run("m.slang");
    if let Some(lang) = target {
        request.targets = [Target::Interpreter(CodeTarget::new(Platform::new(lang)))].into();
    }
    result_for(source, &request, buffers)
}
fn result_for(source: &str, request: &Request, buffers: &[(&str, Vec<u8>)]) -> Vec<u32> {
    let answer = session(&[("m.slang", source)]).compile(request);
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    let mut inputs = Inputs::new(&answer.outputs[0], 0).unwrap();
    let mut result = None;
    for (name, bytes) in buffers {
        let buffer = inputs.buffer(name, bytes, 0, None).unwrap().handle;
        if *name == "result" {
            result = Some(buffer);
        }
    }
    let ran = inputs.run([1; 3], &Options::default(), &mut Meter::unlimited());
    assert_eq!(ran.unwrap().events.len(), 0);
    let written = &inputs.host.buffer(result.unwrap()).unwrap().bytes;
    let words = written.chunks(4);
    words
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
        .collect()
}

fn floats(all: &[f32]) -> Vec<u8> {
    all.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// Code outside of a buffer can call its functions, but one beside the buffer with the same parameters comes first.
#[test]
fn functions_of_a_buffer_are_no_others_of_those_beside_it() {
    let source = "cbuffer Before
{
    int a;
    int first() { return a; }
    int only(int x) { return a + x; }
    int own() { return first(); }
}
int first() { return 1; }
int second() { return 2; }
cbuffer Behind
{
    int b;
    int second() { return b; }
    int other() { return first(); }
}
RWStructuredBuffer<int> result;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{
    result[0] = first();
    result[1] = second();
    result[2] = only(3);
    result[3] = own();
    result[4] = other();
}";
    let number = |n: u32| n.to_le_bytes().to_vec();
    let buffers = [
        ("Before", number(10)),
        ("Behind", number(20)),
        ("result", vec![0; 20]),
    ];
    assert_eq!(result_of(source, None, &buffers), [1, 2, 13, 10, 1]);
}

/// The request names the type with the number 0. Those that the program asks for follow, in the order of their names.
#[test]
fn values_from_the_host_can_have_the_types_that_the_program_asks_for() {
    let source = "interface IShape { int size(); }
struct Square : IShape { int a; int size() { return a * a; } }
struct Line : IShape { int a; int size() { return a; } }
struct Box : IShape { int a; int b; int size() { return a * b; } }
struct Other : IShape { int a; int size() { return -a; } }
StructuredBuffer<IShape> shapes;
RWStructuredBuffer<int> result;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{
    for (int i = 0; i < 3; i++)
    {
        IShape s = shapes[i];
        result[i * 2] = s is Line ? 1 : s is Box ? 2 : 0;
        result[i * 2 + 1] = s.size();
    }
}";
    let mut request = request_to_run("m.slang");
    request.conformances.push(ConformanceRequest {
        module: 0,
        ty: text("Square"),
        interface: text("IShape"),
        number: Some(0),
    });
    let shape = |number: u32| [0, 0, number, 0, 3, 5, 0, 0].map(|w: u32| w.to_le_bytes());
    let shapes: Vec<u8> = (0..3).flat_map(|n| shape(n).concat()).collect();
    let buffers = [("shapes", shapes), ("result", vec![0; 24])];
    let result = result_for(source, &request, &buffers);
    assert_eq!(result, [0, 9, 2, 15, 1, 3]);
}

/// A texture can have more components than its type in the source. Each target does something else with them.
#[test]
fn texels_get_what_the_target_writes() {
    let source = "RWTexture2D<float2> image;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{
    image[uint2(0, 0)] = float2(2, 3);
    image[uint2(1, 0)].y = 3;
}";
    for (target, whole, part) in [
        (None, [0.0, 0.0], [7.0, 8.0]),
        (Some(Lang::Spirv), [0.0, 0.0], [7.0, 8.0]),
        (Some(Lang::Metal), [0.0, 0.0], [7.0, 8.0]),
        (Some(Lang::Wgsl), [0.0, 1.0], [7.0, 8.0]),
        (Some(Lang::Hlsl), [2.0, 2.0], [5.0, 5.0]),
    ] {
        let mut request = request_to_run("m.slang");
        if let Some(lang) = target {
            request.targets = [Target::Interpreter(CodeTarget::new(Platform::new(lang)))].into();
        }
        let answer = session(&[("m.slang", source)]).compile(&request);
        let mut inputs = Inputs::new(&answer.outputs[0], 0).unwrap();
        let format = Format::from_name("rgba32f").unwrap();
        let mut image = Image::new(TexShape::D2, format, [2, 1, 1], 1, 1, 1).unwrap();
        image.texels = floats(&[1.0, 1.0, 1.0, 1.0, 5.0, 6.0, 7.0, 8.0])[..].into();
        let image = inputs.texture("image", image).unwrap();
        let report = inputs.run([1; 3], &Options::default(), &mut Meter::unlimited());
        assert_eq!(report.unwrap().events.len(), 0);
        let expected = [[2.0, 3.0], whole, [5.0, 3.0], part].concat();
        let texels = &inputs.host.image(image).unwrap().texels;
        assert_eq!(texels[..], floats(&expected)[..], "{target:?}");
    }
}

/// Hosts write the address of such a buffer into their own structs, so the struct has to lie as they expect.
#[test]
fn a_buffer_without_a_length_is_an_address() {
    let source = "RWStructuredBuffer<uint> result;
StructuredBuffer<uint> numbers;
RWByteAddressBuffer bytes;
struct Row { float3 a; float b; }
StructuredBuffer<Row> rows;
struct Buffers
{
    __UnsizedStructuredBuffer<uint> numbers;
    uint marker;
    __UnsizedRWByteAddressBuffer bytes;
}
struct Pair { uint8_t a; uint2 b; }
void raise(inout uint n) { n += 1000; }
uint second(__UnsizedStructuredBuffer<Row> rows) { return uint(rows[1].b); }
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{
    Buffers all = { numbers, 7, bytes };
    result[0] = __sizeOf<Buffers>();
    result[1] = __sizeOf<StructuredBuffer<uint>>();
    result[2] = all.numbers[2] + all.numbers.Load(1L) + all.marker;
    all.bytes.Store(8, Pair(uint8_t(5), uint2(6, 7)));
    all.bytes.Store(16, all.bytes.Load(16) + 30);
    result[3] = bytes.Load(8) * 100 + bytes.Load<uint2>(12).y;
    result[4] = all.bytes.Load<Pair>(8).b.x;
    __UnsizedRWStructuredBuffer<uint> own = result;
    own[5] = 1;
    raise(own[5]);
    result[6] = second(rows);
}
";
    let numbers = [10u32, 20, 30].iter().flat_map(|n| n.to_le_bytes());
    let buffers = [
        ("result", vec![0; 28]),
        ("numbers", numbers.collect()),
        ("bytes", vec![0; 32]),
        ("rows", floats(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0])),
    ];
    assert_eq!(
        result_of(source, None, &buffers),
        [24, 16, 57, 537, 6, 1001, 8]
    );
}

/// A handle becomes a number through all of its 64 bits, of which the lower half may be zero.
#[test]
fn handles_become_numbers() {
    let source = "RWStructuredBuffer<uint> result;
enum Small : uint8_t { Low, High = 200 }
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{
    DescriptorHandle<Texture2D> far = DescriptorHandle<Texture2D>(uint2(result[0], 1));
    DescriptorHandle<Texture2D> near = (DescriptorHandle<Texture2D>)Small.High;
    uint2 bits = uint2(near);
    result[0] = (bool)far ? 1 : 2;
    result[1] = uint(far);
    result[2] = uint((uint64_t)far >> 32);
    result[3] = bits.x + bits.y;
    result[4] = uint((float)near * 2);
    result[5] = uint((Small)near);
    result[6] = uint((uint64_t)(int*)far >> 32);
}
";
    for lang in [None, Some(Lang::Spirv)] {
        let words = result_of(source, lang, &[("result", vec![0; 28])]);
        assert_eq!(words, [1, 0, 1, 200, 400, 200, 1]);
    }
}

/// Those targets have atomic operations on such buffers, for which they have to be resources.
#[test]
fn a_buffer_without_a_length_is_a_resource_on_a_gpu() {
    let source = "RWStructuredBuffer<uint> result;
__UnsizedRWByteAddressBuffer bytes;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{
    bytes.InterlockedAdd(4, 30, result[0]);
    result[1] = bytes.Load(4);
}
";
    let numbers = [1u32, 2].iter().flat_map(|n| n.to_le_bytes());
    let buffers = [("result", vec![0; 8]), ("bytes", numbers.collect())];
    assert_eq!(result_of(source, Some(Lang::Metal), &buffers), [2, 32]);
}

/// Nobody can read a function or a null pointer from memory, but the fields behind them have to lie where `sizeof` says.
#[test]
fn a_function_in_a_struct_has_the_room_of_an_address() {
    let source = "RWStructuredBuffer<uint> result;
struct Item { uint first; functype(int) -> int f; uint second; NullPtr nothing; uint third; }
RWByteAddressBuffer bytes;
RWStructuredBuffer<Item> items;
ConstantBuffer<Item> block;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{
    Item one = bytes.Load<Item>(8);
    bytes.Store(104, one);
    result[0] = sizeof(Item) * 100 + alignof(Item);
    result[1] = one.third * 10000 + one.second * 100 + one.first;
    result[2] = bytes.Load(120);
    result[3] = items[1].third * 100 + items[1].second;
    result[4] = block.third * 100 + block.second;
}
";
    let numbers = |count: u32| (0..count).flat_map(u32::to_le_bytes).collect();
    let buffers = [
        ("result", vec![0; 20]),
        ("bytes", numbers(40)),
        ("items", numbers(20)),
        ("block", numbers(10)),
    ];
    for lang in [None, Some(Lang::Hlsl), Some(Lang::Spirv), Some(Lang::Metal)] {
        assert_eq!(
            result_of(source, lang, &buffers),
            [3608, 100602, 6, 1814, 804],
            "{lang:?}"
        );
    }
}
