// targets: hlsl metal
// Libraries say with a text of their own that a target cannot do something.

float refused(float x)
{
    __target_switch
    {
    case hlsl:
        __intrinsic_asm "refused($0)";
    default:
        __intrinsic_asm "<invalid intrinsic for this target>";
    }
}

[shader("fragment")]
float4 pixel(float x : X) : SV_Target
{
    return refused(x);
}
