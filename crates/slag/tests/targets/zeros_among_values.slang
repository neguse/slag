// targets: glsl hlsl metal wgsl
// The short form of GLSL for zeros cannot stand among other values, and what gives them is no constant for it.
struct List { int numbers[5000]; int count; };

static List changed = { {}, 7 };
static const List lists[2] = { { {}, 8 }, { {}, 9 } };
RWStructuredBuffer<int> result;

[noinline] int change(List list, uint3 at)
{
    list.numbers[at.x] = 1;
    return list.numbers[at.y] + list.count;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    changed.numbers[id.x] = 1;
    result[0] = changed.numbers[id.y] + changed.count;
    result[1] = change(lists[id.x], id);
    result[2] = change({ {}, 10 }, id);
}
