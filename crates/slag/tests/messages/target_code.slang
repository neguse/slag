// targets: spirv dxil
// Text for a target that has no text, and functions that say nothing about the target.

float twice(float x)
{
    __intrinsic_asm "(2 * $0)";
}

float half_of(float x)
{
    __requirePrelude("#define HALF 0.5");
    return x * 0.5;
}

__target_intrinsic(hlsl, "ddx_fine($0)")
__target_intrinsic(metal, "dfdx($0)")
float slope(float x);

__specialized_for_target(hlsl)
float third(float x)
{
    return x / 3;
}

__target_intrinsic(hlsl, "MyType")
struct Known
{
    float x;
}

// A case for another target is none of its business.
float chosen(float x)
{
    __target_switch
    {
    case hlsl:
        __intrinsic_asm "abs($0)";
    default:
        return abs(x);
    }
}

[shader("fragment")]
float4 uses_text(float x : X) : SV_Target
{
    return twice(x) + half_of(x) + chosen(x);
}

[shader("fragment")]
float4 uses_others(float x : X) : SV_Target
{
    return slope(x) + third(x);
}

[shader("fragment")]
float4 uses_names(float x : X) : SV_Target
{
    Known k = { x };
    return k.x;
}
