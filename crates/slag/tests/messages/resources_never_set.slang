// targets: spirv hlsl
// Resources that nothing sets, where they cannot simply go away.

Texture2D<float4> grass;
RWStructuredBuffer<float4> colors;
uniform int kind;

[shader("compute")]
[numthreads(1, 1, 1)]
void in_an_array()
{
    Texture2D<float4> image;
    Texture2D<float4> pages[2] = { grass, image };
    colors[0] = pages[kind].Load(int3(0));
}

[shader("compute")]
[numthreads(1, 1, 1)]
void with_a_counter()
{
    AppendStructuredBuffer<float4> list;
    list.Append(float4(1));
}

struct Holder<T>
{
    T value;
    Optional<T> find() { return none; }
}
Holder<Texture2D<float4>> holder;

[shader("compute")]
[numthreads(1, 1, 1)]
void of_none()
{
    colors[0] = holder.find().value.Load(int3(0));
}
