struct Params { int count; float scale; }

[vk::push_constant] int first = 3;
[[vk::push_constant]] Params second = { 1, 2.0 };
// The host sets these without any value here.
[vk::push_constant] ConstantBuffer<Params> third;

RWStructuredBuffer<int> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void run()
{
    result[0] = first + second.count + third.count;
}
