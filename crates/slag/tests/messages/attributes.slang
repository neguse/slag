// Attributes that nobody knows, that stand at the wrong place, or that have the wrong arguments.

[__AttributeUsage(_AttributeTargets.Struct)] [__AttributeUsage(_AttributeTargets.Var)]
struct ColorAttribute { int index; float weight = 1; }
[__AttributeUsage(_AttributeTargets.Param)] struct HintAttribute { String text; }
[__AttributeUsage(3)] struct LoopAttribute { }
[__AttributeUsage(1, 2)] struct BothAttribute { }
[__AttributeUsage(changing)] struct UnclearAttribute { }

static int changing = 1;
[__AttributeUsage(_AttributeTargets.Var)] struct BoxAttribute<T> { T value; }
[Color(1)] struct Paint { [Color(2, 0.5)] float a; [Color("red")] float b; [Color] float c; [Color(1, 2, 3)] float d; }
[Color(changing)] cbuffer Mixer { [Color(1.5)] float gain; [Box(1)] float width; [Paint] float height; }
struct Sized<let N : int> { [Color(N)] float a; }
namespace tools
{
    [__AttributeUsage(_AttributeTargets.Var)] struct HereAttribute { }
    [Here] float known;
}
[Here] float unknown;
[Color(3)] void paint([Hint("x")] float x, [Hint(1)] float y, [Hint] float z) { }

[Kolor(1)] struct Other { [[vk::colour(1)]] float a; }

[numthreads(1, 1, 1)] struct Group { int x; }
[numthreads(0, 1, -1)] void none() { }
[numthreads] void few() { }
[NumThreads(1, 1, 1, 1)] void many() { }
[WaveSize(5)] void five() { }
[numthreads(N, 1, 1)] void some<let N : int>() { }

[shader(3)] void stage() { }
[domain(3)] [outputcontrolpoints("3")] [maxtessfactor("8")] void patch() { }
[[vk::spirv_instruction("sin")]] float a(float x);
[[vk::spirv_instruction(13, 1)]] float b(float x);

interface IShape { [unroll] float area(); [NoDiscard] property float size { get; } }

[noinline] [ForceInline] int loops([noinline] int n)
{
    int sum = 0;
    [unroll(4)] [loop] for (int i = 0; i < n; i++) sum += i;
    [flatten] while (sum > 100) sum -= n;
    [branch] if (sum > 10) sum = 10;
    [unroll] if (sum > 5) sum = 5;
    [branch] outer: switch (sum) { case 5: return 5; default: break; }
    [[vk::binding(0)]] sum++;
    [twice] do { sum++; } while (sum < 3);
    return sum;
}

struct Placed { [[vk::offset(16)]] float a; }
[[vk::offset(8)]] float4 moved([[vk::offset(8)]] float x) { [[vk::offset(8)]] Placed p; return x; }

[Differentiable(1, 2)] float smooth(float x) { return x; }
[Differentiable] struct Smooth { float x; }
