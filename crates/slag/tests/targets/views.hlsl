struct Seen_0
{
    float4 position_0 : SV_Position;
    nointerpolation uint view_1 : VIEW;
};

struct Seen_1
{
    float4 position_1 : SV_Position;
    nointerpolation uint view_2 : VIEW;
};

Seen_0 place(float4 at_0 : AT, uint view_0 : SV_ViewID)
{
    Seen_0 _S1 = { at_0 + float(view_0), view_0 };
    return _S1;
}

float4 shade(Seen_1 seen_0, uint view_3 : SV_ViewID) : SV_Target
{
    return float4(float(seen_0.view_2), float(view_3), 0.0f, 1.0f);
}
