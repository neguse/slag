// A pointer that nothing has set is used where the program goes on from it, to read or to write.
struct Node
{
    uint value;
    float3 at;
    int list[2];
    Node* next;
    uint get() { return value; }
}

RWStructuredBuffer<float> numbers;
uniform int kind;
uniform Node* nodes;

void change(inout uint x) { x += 1; }

void reads()
{
    Node* p;
    numbers[0] = p->at.y;
    Node* q;
    numbers[1] = q[2].list[kind];
    Node* r;
    numbers[2] = r->next->next->value;
    Node* s;
    Node* t = s;
    numbers[3] = t->get();
}

void writes()
{
    Node* p;
    p->at = float3(1);
    Node* q;
    q->value += 4;
    Node* r;
    change(r->value);
    Node* s;
    *s = {};
}

void on_some_ways()
{
    Node* p;
    if (kind == 1)
        p = nodes + 1;
    numbers[4] = p->value;
    // A pointer that leads nowhere has a value.
    Node* q = nullptr;
    numbers[5] = q->value;
    // Only the pointer is asked for.
    Node* r;
    numbers[6] = r == nullptr ? 1 : 0;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void compute_main()
{
    reads();
    writes();
    on_some_ways();
}
