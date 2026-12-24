// Declarations for targets that cannot be read.

__target_intrinsic()
float a(float x);

__glsl_version(high)
float b(float x) { return x; }

__spirv_version(16)
float c(float x) { return x; }

__target_intrinsic(hlsl, "e($0)")
float e(float x);
__target_intrinsic(hlsl, "f($0)")
float e(float x);

__specialized_for_target
float f(float x) { return x; }

float g(float x)
{
    __intrinsic_asm;
}

float h(float x)
{
    __requirePrelude(x);
    return x;
}
