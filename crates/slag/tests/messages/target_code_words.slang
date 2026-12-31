// targets: hlsl metal
// Texts whose words mean nothing, or not for these arguments.

Texture2D<float4> image;
SamplerState smooth_sampler;

struct Nothing {}

float too_far(float x) { __intrinsic_asm "f($0, $1)"; }
float no_type(float x) { __intrinsic_asm "f($T3)"; }
float no_extra(float x) { __intrinsic_asm "f($[4])"; }
float last_number(float x) { __intrinsic_asm "f($[4294967295])"; }
float unknown(float x) { __intrinsic_asm "f($Q)"; }
float at_the_end(float x) { __intrinsic_asm "f($0) $"; }
float only_upstream(float x) { __intrinsic_asm "f($G0)"; }
float no_texture(float x) { __intrinsic_asm "f($p)"; }
float no_data(Nothing n) { __intrinsic_asm "f($0)"; }
float no_member() { __intrinsic_asm ".member"; }

[shader("fragment")]
float4 wrong_numbers(float x : X) : SV_Target
{
    return too_far(x) + no_type(x) + no_extra(x) + last_number(x);
}

[shader("fragment")]
float4 wrong_words(float x : X) : SV_Target
{
    return unknown(x) + at_the_end(x) + only_upstream(x);
}

[shader("fragment")]
float4 wrong_arguments(float x : X) : SV_Target
{
    Nothing n;
    return no_texture(x) + no_data(n) + no_member();
}
