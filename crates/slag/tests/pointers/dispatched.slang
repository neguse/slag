// targets: spirv metal glsl
// Only the running shader knows which method gets the pointer.

interface ICounter
{
    void count(int* to);
}
struct Up : ICounter
{
    int step;
    void count(int* to) { *to += step; }
}
struct Down : ICounter
{
    int step;
    void count(int* to) { *to -= step; }
}

ICounter counter(int kind)
{
    if (kind == 0)
        return Up(3);
    return Down(2);
}

uniform int* counts;
uniform int kind;

[shader("compute")]
[numthreads(8, 1, 1)]
void compute_main(uint index : SV_GroupIndex)
{
    counter(kind).count(counts + index);
}
