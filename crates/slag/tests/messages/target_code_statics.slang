// targets: hlsl
// Variables that hold resources, which no target can keep, together with code that the program itself has written.

Texture2D<float4> first;
Texture2D<float4> second;

Texture2D<float4> make(int k) { __intrinsic_asm "textures[$0]"; }

static Texture2D<float4> made = make(3);
static Texture2D<float4> current = first;
static const Texture2D<float4> fixed_one = first;

float by_itself(float2 at)
{
    __intrinsic_asm "Load($0, $1)", current, at;
}

void change(inout Texture2D<float4> t) { __intrinsic_asm "Change($0)"; }

// A constant always names the same texture.
float of_constant(float2 at)
{
    __intrinsic_asm "Load($0, $1)", fixed_one, at;
}

[shader("fragment")]
float4 pixel(float2 at : AT) : SV_Target
{
    current = second;
    change(current);
    return by_itself(at) + of_constant(at) + made.Load(int3(0));
}
