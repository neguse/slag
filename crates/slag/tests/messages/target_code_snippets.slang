// Functions whose code is SPIR-V in a string.

__target_intrinsic(spirv, "OpFAdd resultType resultId _0")
float too_few(float a, float b);

__target_intrinsic(spirv, "OpFrobnicate resultType resultId _0")
float unknown(float a);

__target_intrinsic(spirv, "OpFMul resultType resultId _0 %b")
float undefined(float a);

__target_intrinsic(spirv, "OpFMul resultType resultId _0 _4")
float too_far(float a);

__target_intrinsic(spirv, "OpFMul resultType resultId _0 const(float2, 1, 2, 3)")
float2 too_many(float2 a);

[shader("fragment")]
float4 snippets(float x : X) : SV_Target
{
    return too_few(x, x) + unknown(x) + undefined(x) + too_far(x) + too_many(x).x;
}
