// `void` as the argument of a generic type is a struct without fields, so nothing of it is in the output, and what lies behind it stays in its place.
struct Box<T> { T held; float after; }
struct Pair<T, U> { T first; U second; float last; }
cbuffer Given { Box<void> given; float factor; }
RWStructuredBuffer<float> result;
RWStructuredBuffer<Box<void> > boxes;
groupshared Box<void> shared[3];

T same<T>(T x) { return x; }
void take<T>(T x, inout float y) { y += 1; }
T make<T>() { T x; return x; }
void change<T>(inout T x, float y) { result[1] = y; }

[shader("compute")]
[numthreads(1, 1, 1)]
void compute(uint3 id : SV_DispatchThreadID)
{
    float sum = given.after * factor;
    same<void>((void)1);
    take<void>((void)1, sum);
    Pair<void, float> pair;
    pair.second = sum;
    pair.last = 2;
    change(pair.first, pair.second);
    shared[id.x % 3].after = pair.last;
    boxes[id.x] = shared[0];
    make<void>();
    Optional<void> maybe = none;
    result[0] = boxes[1].after + (maybe.hasValue ? 1 : 0);
}
