// targets: spirv metal hlsl dxil
struct Seen
{
    float4 position : SV_Position;
    nointerpolation uint view : VIEW;
};

[shader("vertex")]
Seen place(float4 at : AT, uint view : SV_ViewID)
{
    return { at + float(view), view };
}

// Integers need `Flat` here in SPIR-V, and must not have it above.
[shader("fragment")]
float4 shade(Seen seen, uint view : SV_ViewID) : SV_Target
{
    return float4(seen.view, view, 0, 1);
}
