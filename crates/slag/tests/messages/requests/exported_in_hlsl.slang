// DXC takes these only when it makes SPIR-V.

SubpassInput<float4> before;
export float4 seen() { return before.SubpassLoad(); }
export float4 seen_in(SubpassInput<float4> from) { return from.SubpassLoad(); }
export float told(float x)
{
    printf("%f", x);
    return x;
}
