// targets: hlsl dxil wgsl
struct Entry
{
    float weight;
    Entry *next;
}

uniform Entry *first;
RWStructuredBuffer<float> total;

[shader("compute")]
[numthreads(1, 1, 1)]
void sums()
{
    total[0] = first->next->weight;
}
