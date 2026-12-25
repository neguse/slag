// targets: spirv metal-3.2 glsl hlsl
// Each target has its own words for the sizes of printed values.
RWStructuredBuffer<int64_t> large;
RWStructuredBuffer<uint64_t2> pairs;
uniform int kind;
uniform float2 at;

enum Color { Red, Green }

/// The caller knows the text.
void show(String name, int value)
{
    printf("%s is %d\n", name, value);
}

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id : SV_DispatchThreadID)
{
    printf("start\n");
    printf("%d %u %x %c, 100%%", kind, kind == 1, Color::Green, kind);
    printf("%5.2f %e|%-8d|%hd", at.x, half(at.y), kind, int16_t(kind));
    // The value decides the size.
    printf("%lld %d %ld %llx", large[0], large[1], large[2], large[3]);
    printf("%v2llu %v2u", pairs[0], pairs[1]);
    // The letter decides whether there is a sign.
    printf("%v3u %v3d %v2f %1.3v2f", id, id, at, half2(at));
    printf("%v2d %v2x", at > 1, int2(kind));
    printf("%v2d %v2hx", int16_t2(kind), int16_t2(kind));
    printf("%d %f", vector<int, 1>(kind), vector<float, 1>(at.x));
    // Few of those who print know texts, so these become a part of the format.
    show("kind", kind);
    show("100%", kind + 1);
    printf("%s", sizeof(int) == 4 ? "same" : "other");
}
