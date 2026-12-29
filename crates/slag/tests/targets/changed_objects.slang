// targets: metal hlsl
// A call that changes an object of a type that only the shader knows. The object keeps its type, so only its value is written back.

interface ICounter
{
    [mutating] void add(int n);
    int get();
};

struct Up : ICounter
{
    int n;
    [mutating] void add(int k) { n += k; }
    int get() { return n; }
};

struct Down : ICounter
{
    int n, steps;
    [mutating] void add(int k) { n -= k; steps++; }
    int get() { return n * steps; }
};

ICounter counter(uint i)
{
    if (i == 0)
        return Up(1);
    return Down(2, 0);
}

RWStructuredBuffer<int> result;

[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint i : SV_GroupIndex)
{
    ICounter c = counter(i);
    c.add(int(i));
    result[i] = c.get();
}
