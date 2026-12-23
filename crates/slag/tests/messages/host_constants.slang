// Constants that the host sets when it makes a pipeline, and numbers by which it finds things.

struct Size { int x; }
static int slot = 1;
static const int WIDTH = 4;

// One constant is one number.
[[vk::constant_id(0)]] const float3 direction = float3(0, 1, 0);
[[vk::constant_id(1)]] const Size size = { 2 };

// The host cannot reach a variable that is static, and only one of the two attributes can hold.
[[vk::constant_id(2)]] static const int hidden = 1;
[[vk::constant_id(3)]] [[vk::push_constant]] const int both = 1;
[[vk::push_constant]] static ConstantBuffer<Size> pushed;

// The host needs these numbers before anything runs.
[[vk::binding(slot)]] RWStructuredBuffer<int> a;
[[vk::binding(WIDTH, slot + 1)]] RWStructuredBuffer<int> b;

[[vk::constant_id(4)]] const int count = 4;
[[vk::binding(count)]] RWStructuredBuffer<int> c;

// Only the constant itself can stand here, and the numbers have to be positive.
[numthreads(count * 2, 1, 1)] void doubled() {}
static const int twice = count * 2;
[numthreads(twice, 1, 1)] void named() {}
[numthreads(WIDTH, 0, 1)] void empty() {}

// The value is not known while compiling.
int element<let N : int>() { return N; }
int f(int x)
{
    count = 3;
    switch (x)
    {
    case count:
        return 1;
    }
    return element<count>();
}
