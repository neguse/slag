// targets: spirv
// Functions whose code is SPIR-V, as a string for a declaration, and as blocks that pass resources on.

Sampler2D<float4> pair;

__target_intrinsic(spirv, "OpExtInst resultType resultId glsl450 fus(FMax, UMax, SMax) _0 _1")
T larger<T : __BuiltinArithmeticType>(T a, T b);

__target_intrinsic(spirv, "%a = OpFAdd resultType resultId _0 _1; OpFMul resultType resultId %a const(float2, 0.5, 2)")
float2 middle(float2 a, float2 b);

// The target keeps no resource in a variable, so the function that gives one becomes a part of its caller.
[noinline]
Texture2D<float4> image_of(Sampler2D<float4> t)
{
    return spirv_asm { result: $$Texture2D<float4> = OpImage $t };
}

__spirv_version(1.4)
float4 first_texel(Texture2D<float4> t)
{
    return t.Load(int3(0));
}

[shader("fragment")]
float4 pixel(float2 at : AT, nointerpolation int2 k : K) : SV_Target
{
    return first_texel(image_of(pair)) + larger(k.x, k.y) + float4(middle(at, at.yx), larger(at.x, 0.25), larger(uint(k.x), 3u));
}
