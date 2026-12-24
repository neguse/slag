// targets: spirv hlsl
// Nobody knows the derivative of code for a target.

[Differentiable]
float text(float x)
{
    __target_switch
    {
    case hlsl:
        __intrinsic_asm "exp($0)";
    case spirv:
        return spirv_asm { OpExtInst $$float result glsl450 Exp $x };
    }
}

[Differentiable]
float writes(float x)
{
    float y;
    __target_switch
    {
    case spirv:
        spirv_asm { OpStore &y $x };
        break;
    default:
        y = x;
    }
    return y * x;
}

[shader("fragment")]
float4 pixel(float x : X) : SV_Target
{
    return fwd_diff(text)(diffPair(x, 1)).d + fwd_diff(writes)(diffPair(x, 1)).d;
}
