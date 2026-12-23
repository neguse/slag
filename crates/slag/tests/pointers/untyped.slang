// Pointers that do not say what they lead to. `validate.py` does not find this file, because not every target can compile it.

cbuffer Params
{
    void* first;
    uint* second;
    Ptr<void, Access.Read> last;
    uint choice;
}

RWStructuredBuffer<float> result;

void* pick(void* a, void* b, bool is_first)
{
    return is_first ? a : b;
}

[numthreads(1, 1, 1)]
void compute_main()
{
    void* all = (void*)second;
    result[0] = *(float*)pick(first, all, choice == 0);
    float4x4* matrix = (float4x4*)all;
    result[1] = (*matrix)[1].y;
    result[2] = ((float*)last)[choice];
}
