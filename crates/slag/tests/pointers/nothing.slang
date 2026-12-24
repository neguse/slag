// targets: spirv metal glsl
// A program can say what would happen behind a pointer that leads nowhere, or at an address that is only a number.
struct Node
{
    uint value;
    float3 at;
    int list[2];
    Node* next;
    float3x3 turn;
    uint get() { return value; }
};

struct Holder
{
    Node* first;
    int count;
};

RWStructuredBuffer<float> numbers;
uniform int kind;

static const Ptr<Node> nowhere = nullptr;

Node* find(int k)
{
    if (k == 0)
        return nullptr;
    return (Node*)0x1000ull;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void compute_main()
{
    Node* p = nullptr;
    switch (kind)
    {
    case 0:
        numbers[0] = p->at.y + p->get() + p[kind].list[kind];
        break;
    case 1:
        p->turn[1][2] = 3;
        p->at.zy = float2(1, 2);
        p->value += 4;
        break;
    case 2:
        numbers[1] = p->next->next->value + nowhere->value + find(0)->value;
        break;
    case 3:
        numbers[2] = find(1)->at.x + ((uint*)nullptr)[2] + *(int*)0x2000ull;
        break;
    case 4:
        Holder h = { nullptr, 3 };
        numbers[3] = h.first->value + h.count;
        break;
    case 5:
        bool* flag = nullptr;
        *flag = true;
        float3* place = nullptr;
        place->y = *flag ? 1 : 2;
        numbers[4] = place[1].x;
        break;
    default:
        Node all = *p;
        *p = all;
        break;
    }
}
