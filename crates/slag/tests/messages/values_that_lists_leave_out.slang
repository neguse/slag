struct Plain { int a = 5; int b; }
struct Made { int a = 5; int b; __init() { b = 7; } }
struct Box<T> { T value; }
struct Promising<T> : IDefaultInitializable { T value; }

groupshared Made of_group;
// One thread sets all of these.
groupshared Made as_a_whole;
groupshared Made field_by_field;

RWStructuredBuffer<int> result;

[shader("compute")]
[numthreads(4, 1, 1)]
void run(uint i : SV_GroupIndex)
{
    Made list[4] = { {}, Made() };
    // Every element has braces of its own.
    Made complete[2] = { {}, {} };
    Box<Plain> box = {};
    Box<Made> boxes[2] = {};
    Promising<Plain> promise;
    if (i == 0)
    {
        of_group.a = 1;
        as_a_whole = {};
        field_by_field.a = 1;
        field_by_field.b = 2;
    }
    GroupMemoryBarrierWithGroupSync();
    result[i] = list[i].b + complete[1].b + box.value.a + boxes[1].value.b + promise.value.a;
    result[i + 4] = of_group.b + as_a_whole.b + field_by_field.b;
}
