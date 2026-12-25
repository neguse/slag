// targets: spirv metal glsl
// A variable that starts with a pointer has a type that depends on how the memory behind the pointer is laid out.
struct Node
{
    uint value;
    // It lies in memory as an array of vectors.
    float3x3 turn;
    Node* next;
}

struct Holder
{
    Node* first;
    int count;
}

static Holder held = { nullptr, 3 };
static Node* nodes[2] = { nullptr, nullptr };
static const Holder table[2] = { { nullptr, 4 }, { nullptr, 5 } };

RWStructuredBuffer<uint> result;
uniform Node* start;
uniform int k;

void step()
{
    if (held.first == nullptr)
    {
        held.first = start;
        held.count += 1;
    }
    else
    {
        nodes[k] = held.first.next;
    }
}

[shader("compute")]
[numthreads(1, 1, 1)]
void compute_main()
{
    step();
    step();
    result[0] = held.count;
    result[1] = nodes[k ^ 1] == nullptr ? 7 : nodes[k ^ 1].value;
    result[2] = table[k].count;
    result[3] = table[k].first == nullptr ? 1 : 2;
}
