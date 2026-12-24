struct Clipped_0
{
    float4 position_0 : SV_Position;
    float last_0 : SV_ClipDistance3;
    float middle_0[2L] : SV_ClipDistance1;
    float first_0 : SV_ClipDistance;
    float hidden_0[2L] : SV_CullDistance;
};

struct Clipped_1
{
    float4 position_1 : SV_Position;
    float last_1 : SV_ClipDistance3;
    float middle_1[2L] : SV_ClipDistance1;
    float first_1 : SV_ClipDistance;
    float hidden_1[2L] : SV_CullDistance;
};

struct Clipped_2
{
    float4 position_2 : SV_Position;
    float last_2 : SV_ClipDistance3;
    float middle_2[2L] : SV_ClipDistance1;
    float first_2 : SV_ClipDistance;
    float hidden_2[2L] : SV_CullDistance;
};

struct Clipped_3
{
    float4 position_3 : SV_Position;
    float last_3 : SV_ClipDistance3;
    float middle_3[2L] : SV_ClipDistance1;
    float first_3 : SV_ClipDistance;
    float hidden_3[2L] : SV_CullDistance;
};

struct Clipped_4
{
    float4 position_4 : SV_Position;
    float last_4 : SV_ClipDistance3;
    float middle_4[2L] : SV_ClipDistance1;
    float first_4 : SV_ClipDistance;
    float hidden_4[2L] : SV_CullDistance;
};

Clipped_0 clip_0(float4 at_0)
{
    Clipped_0 _S1 = { at_0, at_0.w, { at_0.y, at_0.z }, at_0.x, { at_0.x + 1.0f, at_0.y + 1.0f } };
    return _S1;
}

Clipped_1 clip(float4 at_1 : POSITION)
{
    Clipped_1 _S2 = { at_1, at_1.w, { at_1.y, at_1.z }, at_1.x, { at_1.x + 1.0f, at_1.y + 1.0f } };
    return _S2;
}

[shader("geometry")]
[maxvertexcount(3)]
void widen(triangle Clipped_2 v_0[3L], inout TriangleStream<Clipped_2> output_0)
{
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < 3L))
        {
            break;
        }
        Clipped_2 _S3 = v_0[i_0];
        Clipped_2 _S4 = { _S3.position_2, _S3.last_2, _S3.middle_2, v_0[2L - i_0].middle_2[i_0 & 1L], _S3.hidden_2 };
        output_0.Append(_S4);
        i_0 = i_0 + 1L;
    }
}

[shader("mesh")]
[numthreads(3, 1, 1)]
[outputtopology("triangle")]
void build(uint3 i_1 : SV_GroupThreadID, out vertices Clipped_3 vertices_0[3L], out indices uint3 indices_0[1L])
{
    uint i_2 = i_1.x;
    SetMeshOutputCounts(3U, 1U);
    Clipped_0 _S5 = clip_0((float4)float(i_2));
    Clipped_3 _S6 = { _S5.position_0, _S5.last_0, _S5.middle_0, _S5.first_0, _S5.hidden_0 };
    vertices_0[i_2] = _S6;
    vertices_0[i_2].middle_3[1L] = 2.0f;
    vertices_0[i_2].first_3 = 3.0f;
    indices_0[0U] = uint3(0U, 1U, 2U);
}

float4 fade(Clipped_4 v_1) : SV_Target
{
    return float4(v_1.first_4, v_1.middle_4[int(0)], v_1.middle_4[1L], v_1.last_4) * v_1.hidden_4[1L];
}
