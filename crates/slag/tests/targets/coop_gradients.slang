// targets: spirv hlsl-6.10
// One step of training for a network with two layers, whose derivatives go into buffers.

ByteAddressBuffer network;
RWByteAddressBuffer gradients;
StructuredBuffer<float> examples;

typedef CoopVecComponentType Kind;
typedef CoopVecMatrixLayout Order;
typedef CoopVec<half, 4> V;

// Where the numbers of a layer are.
struct Layer { int weights; int bias; }

V layer(no_diff Layer l, V input)
{
    return coopVecMatMulAdd<half, 4, 4>(
        input, Kind::Float16, network, l.weights, Kind::Float16, network, l.bias, Kind::Float16, Order::RowMajor, false, 8);
}
[BackwardDerivativeOf(layer)]
void layer_back(Layer l, inout DifferentialPair<V> input, V.Differential d)
{
    coopVecOuterProductAccumulate(d, input.p, gradients, l.weights, 0, Order::TrainingOptimal, Kind::Float16);
    coopVecReduceSumAccumulate(d, gradients, l.bias);
    input = diffPair(input.p, coopVecMatMul<half, 4, 4>(d, Kind::Float16, network, l.weights, Kind::Float16, Order::RowMajor, true, 8));
}

[Differentiable]
half loss(V input, no_diff V wanted)
{
    Layer first = { 0, 64 };
    Layer second = { 128, 192 };
    let hidden = max(layer(first, input), V(half(0)));
    let error = layer(second, hidden) - wanted;
    let squares = error * error;
    return squares[0] + squares[1] + squares[2] + squares[3];
}

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id : SV_DispatchThreadID)
{
    let input = V.load(network, 256 + int(id.x) * 16);
    let wanted = V.load(network, 256 + int(id.x) * 16 + 8);
    var pair = diffPair(input);
    bwd_diff(loss)(pair, wanted, half(1));
}
