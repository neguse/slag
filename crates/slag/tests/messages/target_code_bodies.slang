// Declarations of one function for several targets that do not go together.

__target_intrinsic(hlsl, "e($0)")
float twice(float x);
__target_intrinsic(hlsl, "f($0)")
float twice(float x);

__specialized_for_target(hlsl)
float same(float x) { return x; }
__specialized_for_target(hlsl)
float same(float x) { return x * 2; }

__specialized_for_target(glsl)
float different(float x) { return x; }
__specialized_for_target(hlsl)
float different(float x) { return x * 2; }

[RequirePrelude(nowhere, "#define A")]
struct A
{
    float x;
}

__target_intrinsic(nowhere, "g($0)")
float g(float x);

float h(float x)
{
    __target_switch
    {
    case nowhere:
        __intrinsic_asm "h($0)";
    default:
        return x;
    }
}
