// targets: hlsl
// The body of a function says what it needs, but nobody tells that to the code that replaces it.

Texture2D<float4> first;
Texture2D<float4> second;

static Texture2D<float4> current = first;

float inner(int2 at)
{
    return current.Load(int3(at, 0)).x;
}

__target_intrinsic(hlsl, "Sample($0)")
float replaced(int2 at)
{
    return inner(at);
}

[shader("fragment")]
float4 pixel(int2 at : AT) : SV_Target
{
    current = second;
    return replaced(at);
}
