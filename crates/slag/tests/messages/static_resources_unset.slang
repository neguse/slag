// targets: hlsl
// Each run of an entry point starts with static variables of its own, so a write in another one does not help.
Texture2D<float4> pages[2];
RWStructuredBuffer<float4> output;
uniform bool choose;

static Texture2D<float4> current;
static Texture2D<float4> given;
static Texture2D<float4> always = pages[1];

[noinline] void start() { current = pages[0]; }
[noinline] float4 shown() { return current.Load(int3(0)); }
[noinline] float4 through() { return shown() + always.Load(int3(0)); }
[noinline] void maybe(inout Texture2D<float4> t) { if (choose) t = pages[1]; }

[shader("compute")] [numthreads(1, 1, 1)]
void starts() { start(); output[0] = through(); }

[shader("compute")] [numthreads(1, 1, 1)]
void forgets() { output[0] = through(); }

[shader("compute")] [numthreads(1, 1, 1)]
void perhaps()
{
    maybe(given);
    output[0] = given.Load(int3(0));
}

[shader("compute")] [numthreads(1, 1, 1)]
void in_a_loop()
{
    for (int i = 0; i < 3; i++)
    {
        if (i > 0)
            output[i] = through();
        start();
    }
}
