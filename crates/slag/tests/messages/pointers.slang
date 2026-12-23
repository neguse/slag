struct S
{
    int x;
    int3 v;
    property int p { get { return 1; } set {} }
    void read() { int* a = &x; }
    [mutating] void change() { S* a = __getAddress(this); }
}
cbuffer Settings { int setting; }
uniform int plain;
uniform Ptr<S, Access.Read> fixed;
StructuredBuffer<int> source;
RWStructuredBuffer<int> target;
int call() { return 1; }

[numthreads(1, 1, 1)]
void computeMain()
{
    S s = {};
    const int c = 1;
    int* a0 = &c;
    int* a1 = &plain;
    int* a2 = &source[0];
    int* a3 = &setting;
    int* a4 = &fixed.x;
    int* a5 = &call();
    int* a6 = &5;
    int2* b0 = __getAddress(s.v.xy);
    int* b1 = __getAddress(s.p);
    int* b2 = __getAddress(source[0]);
    int* b3 = __getAddress(setting);
    int* b4 = __getAddress(call());
    int* b5 = __getAddress(5);
    int2* s0 = &s.v.xy;
    fixed[0].x = 1;
    *fixed = s;
    fixed[0].v.x++;
    int d0 = a0;
    int64_t d1 = a0;
    float* d2 = a0;
    int* d3 = 5;
    int d4 = *c;
}

struct Marked
{
    globallycoherent int* p;
}

interface ICounter
{
    int count();
}

struct Holder
{
    ICounter counter;
}

int count(ICounter* c)
{
    return c->count();
}

void interfaces(ICounter c, Holder h)
{
    count(&c);
    count(&h.counter);
    count(__getAddress(c));
}

void untyped(void* p)
{
    int* a = p;
    void* b = a;
    int c = *p;
}

void modifiers(const int* p, Ptr<const int> q)
{
    globallycoherent int x = 0;
}
