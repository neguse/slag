// targets: spirv metal glsl
// Pointers that refer to nothing, wherever a value can come from.
struct Node
{
    int* next;
    float2 at;
};

struct Pair
{
    Node nodes[2];
    int count;
};

struct Push
{
    int* data;
    Node* nodes;
    int count;
};

[[vk::push_constant]] Push push;
RWStructuredBuffer<int> numbers;

static Pair pair = {};
static int* last = nullptr;
static const Ptr<int> never = nullptr;
static const Node chain[3] = { { nullptr, 1 }, { nullptr, 2 }, { (int*)16LLU, 3 } };

[noinline]
int* pick(int n)
{
    if (n > 3)
        return nullptr;
    return push.data + n;
}

[noinline]
Node lonely()
{
    return { nullptr, 1 };
}

int read(int* p)
{
    return p == nullptr ? -1 : *p;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void compute_main(uint3 id : SV_DispatchThreadID)
{
    int* p = nullptr;
    Node n = {};
    Node list[3] = {};
    if (id.x > 2)
    {
        p = push.data;
        n = push.nodes[1];
        list[id.y] = n;
        pair.nodes[1] = n;
        last = p;
    }
    numbers[0] = read(p) + read(n.next) + read(list[id.z].next);
    numbers[1] = read(pick(push.count)) + read(lonely().next) + read(never);
    numbers[2] = read(pair.nodes[id.x].next) + read(last);
    numbers[3] = read(chain[id.x].next) + (int)chain[id.y].at.y;
    push.nodes[0] = {};
    push.nodes[2].next = nullptr;
}
