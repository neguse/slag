// targets: spirv metal
// The format of `printf` says how each value is read, so it has to fit.
struct Point
{
    float2 at;
    int n;
}

enum Color { Red, Green }

RWStructuredBuffer<float> numbers;
uniform int kind;
uniform float4x4 turn;

void show<T>(T x)
{
    printf("%d", x);
}

/// Only the caller knows the format.
void log(String format, float x)
{
    printf(format, x);
}

[shader("compute")]
[numthreads(1, 1, 1)]
void compute_main(uint3 id : SV_DispatchThreadID)
{
    Point p = { 1, kind };
    int list[2] = { 1, kind };
    // These fit.
    printf("%d %u %x %c, 100%%", kind, kind == 1, Color::Green, kind);
    printf("%5.2f %e %g %a", p.at.x, half(1), 1.5, numbers[0]);
    printf("%v3u %v2f %1.3v2f %v2x", id, p.at, p.at, int2(kind));
    printf("%lld %llu %*d", int64_t(kind), uint64_t(kind), 5, kind);
    // Nothing prints all of these at once.
    printf("%d", p);
    printf("%d", list);
    printf("%f", turn);
    printf("%d", numbers);
    // Another kind of number, or another count.
    printf("%d", 1.5);
    printf("%f", kind);
    printf("%s", kind);
    printf("%f", p.at);
    printf("%v3f", p.at);
    printf("%v2d", kind);
    show(1);
    show(1.5);
    log("%f", 1);
    log("%d", 2);
    log("%d", 3);
    printf("%v2d %.*f", kind * id.xy, 2, 1.5);
    printf("%*d", 1.5, kind);
    printf("%d %d", kind);
    printf("%d", kind, kind);
    printf("done", kind);
    printf("100%");
    printf("%y", kind);
}
