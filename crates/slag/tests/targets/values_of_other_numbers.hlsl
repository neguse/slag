struct Clipped_0
{
    float4 place_0 : SV_Position;
    float near_0 : SV_ClipDistance;
    float far_0[2L] : SV_ClipDistance1;
};

struct Counted_0
{
    float4 place_1 : SV_Position;
    float3 planes_0 : SV_ClipDistance;
};

struct Clipped_1
{
    float4 place_2 : SV_Position;
    float near_1 : SV_ClipDistance;
    float far_1[2L] : SV_ClipDistance1;
};

struct Factors_0
{
    float edges_0[4L] : SV_TessFactor;
    float inside_0[2L] : SV_InsideTessFactor;
};

struct Clipped_2
{
    float4 place_3 : SV_Position;
    float near_2 : SV_ClipDistance;
    float far_2[2L] : SV_ClipDistance1;
};

Clipped_0 clip(float4 at_0 : AT)
{
    Clipped_0 _S1 = { at_0, float(double(at_0.x)), { float(half(at_0.y)), float(half(at_0.z)) } };
    return _S1;
}

[shader("geometry")]
[maxvertexcount(1)]
void count(triangle Counted_0 from_0[3L], inout PointStream<Clipped_1> to_0)
{
    int3 _S2 = int3(from_0[2L].planes_0);
    Clipped_1 _S3 = { float4(int4(from_0[int(0)].place_1)), float(double(int3(from_0[1L].planes_0).x)), { float(half(_S2.y)), float(half(_S2.z)) } };
    to_0.Append(_S3);
}

[shader("domain")]
[domain("quad")]
Clipped_2 divide(Factors_0 factors_0, OutputPatch<Clipped_2, 4> from_1, float2 at_1 : SV_DomainLocation)
{
    double2 at_2 = double2(at_1);
    Clipped_2 _S4 = from_1[int(0)];
    Clipped_2 _S5 = { _S4.place_3, float(at_2.x + at_2.y * double(from_1[1L].near_2)), { float(half(_S4.far_2[0U])), float(half(_S4.far_2[1U])) } };
    return _S5;
}
