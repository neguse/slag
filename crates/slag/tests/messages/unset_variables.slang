// Variables that code reads before it has set them.
struct Light { float3 color; float power; }
RWStructuredBuffer<float> output;

float never()
{
    float sum;
    return sum * 2;
}
float on_one_way(float x)
{
    float sum;
    if (x > 0)
        sum = x;
    return sum;
}
float through_a_copy()
{
    float sum;
    float copy = sum;
    return copy + 1;
}
float in_a_loop(int count)
{
    float last;
    for (int i = 0; i < count; i++)
        last = output[i];
    return last;
}
float of_a_struct()
{
    Light l;
    return l.power;
}
// One field is enough. The rest is up to whoever writes the code.
float of_a_filled_struct()
{
    Light l;
    l.power = 1;
    return l.power + l.color.x;
}
float element(int i)
{
    float parts[4];
    return parts[i];
}
float in_a_case(int c)
{
    switch (c)
    {
    case 0:
        float x = 1;
        return x;
    default:
        return x;
    }
}
// These are set wherever they are read.
float on_all_ways(bool c)
{
    float sum;
    if (c)
        sum = 1;
    else
        sum = 2;
    return sum;
}
void set(out float x) { x = 1; }
float by_a_function()
{
    float sum;
    set(sum);
    return sum;
}
[numthreads(1, 1, 1)]
[shader("compute")]
void main() { output[0] = never() + on_one_way(1) + through_a_copy(); }
