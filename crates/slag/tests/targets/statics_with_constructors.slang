// The constructor of a type runs before the entry point, as the initial value of any other variable does.
struct Counter { int next; int step; __init() { next = 7; step = 2; } }
struct Range : IDefaultInitializable { float low; float high = 1; }

static Counter counter;
static Range range;

int next()
{
    counter.next += counter.step;
    return counter.next;
}

RWStructuredBuffer<float> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id : SV_DispatchThreadID)
{
    if (id.x > 3)
        range.low = float(next());
    result[id.x] = range.low + range.high + float(next());
}
