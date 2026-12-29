struct Light_0
{
    float3 color_0;
    float2x2 turn_0;
    float steps_0[4L];
    int count_0;
};

static Light_0 light_0 = { float3(1.0f, 2.0f, 3.0f), float2x2(float2(1.0f, 0.0f), float2(0.0f, 1.0f)), { 1.0f, 2.0f, 3.0f, 4.0f }, 4L };

groupshared float4 found_0[2L];

typedef float Elements_floatx5B3Lx5D_0[3L];

StructuredBuffer<Elements_floatx5B3Lx5D_0> triples_0 : register(t0);

RWStructuredBuffer<float4> result_0 : register(u0);

struct Stack_0
{
    uint all_0[4L];
    int top_0;
};

struct Many_0
{
    int n_1;
    float all_1[4L];
};

struct ICounter_bits_0
{
    uint word0_0;
    uint word1_0;
    uint word2_0;
    uint word3_0;
    uint word4_0;
};

struct ICounter_0
{
    uint2 rtti_0;
    uint2 type_0;
    ICounter_bits_0 bits_0;
};

struct Few_0
{
    int n_2;
    float all_2[2L];
};

static const Few_0 _S6 = { 1L, { 1.0f, 2.0f } };

static const Many_0 _S7 = { 2L, { 3.0f, 4.0f, 5.0f, 6.0f } };

struct Vertex_0
{
    float4 place_0 : SV_Position;
    float planes_0[2L] : SV_ClipDistance;
    float2 corners_0[3L] : CORNER;
    row_major float2x3 turn_1 : TURN;
};

static const float2 _S56[3L] = { (float2)0.0f, (float2)0.0f, (float2)0.0f };

static const float _S57[2L] = { 0.0f, 0.0f };

struct Vertex_1
{
    float4 place_1 : SV_Position;
    float planes_1[2L] : SV_ClipDistance;
    float2 corners_1[3L] : CORNER;
    row_major float2x3 turn_2 : TURN;
};

struct points_Input_0
{
    float4 from_0 : FROM;
};

struct points_Result_0
{
    float3 entryPointParam_points_0 : MADE;
};

struct Factors_0
{
    float edges_0[3L] : SV_TessFactor;
    float inside_0 : SV_InsideTessFactor;
};

bool search_0(uint wanted_0, uint most_0, out Stack_0 way_0)
{
    way_0 = (Stack_0)0;
    way_0.top_0 = int(0);
    uint i_0 = 0U;
    for(;;)
    {
        if(!(i_0 < most_0))
        {
            break;
        }
        bool _S1;
        switch(uint(result_0[i_0].x))
        {
        case 0U:
            {
                _S1 = true;
                break;
            }
        case 1U:
            {
                way_0.all_0[int(0)] = i_0;
                _S1 = false;
                break;
            }
        default:
            {
                way_0.top_0 = int(uint(way_0.top_0) + 1U);
                _S1 = false;
                break;
            }
        }
        if(_S1)
        {
            i_0 = i_0 + 1U;
            continue;
        }
        if(result_0[i_0].y == float(wanted_0))
        {
            return true;
        }
        i_0 = i_0 + 1U;
    }
    return false;
}

uint pop_0(inout Stack_0 s_0)
{
    s_0.top_0 = int(uint(s_0.top_0) - 1U);
    return s_0.all_0[s_0.top_0];
}

uint always_0(uint n_0)
{
    return n_0 != 3U ? n_0 : 7U;
}

ICounter_0 make_ICounter_0(Many_0 _S2)
{
    ICounter_0 _S3 = { (uint2)0U, uint2(1U, 0U), { uint(_S2.n_1), asuint(_S2.all_1[0U]), asuint(_S2.all_1[1U]), asuint(_S2.all_1[2U]), asuint(_S2.all_1[3U]) } };
    return _S3;
}

ICounter_0 make_ICounter_1(Few_0 _S4)
{
    ICounter_0 _S5 = { (uint2)0U, (uint2)0U, { uint(_S4.n_2), asuint(_S4.all_2[0U]), asuint(_S4.all_2[1U]), 0U, 0U } };
    return _S5;
}

ICounter_0 counter_0(uint i_1)
{
    if(i_1 == 0U)
    {
        return make_ICounter_1(_S6);
    }
    return make_ICounter_0(_S7);
}

void Many_add_0(inout Many_0 this_0, int k_0)
{
    this_0.n_1 = int(uint(this_0.n_1) - uint(k_0));
}

void Few_add_0(inout Few_0 this_1, int k_1)
{
    this_1.n_2 = int(uint(this_1.n_2) + uint(k_1));
}

void ICounter_addx24defaultImpl_0(uint _S8, inout ICounter_0 _S9)
{
    switch(_S8)
    {
    case 0U:
        {
            ICounter_0 _S10 = _S9;
            Few_0 _S11 = { int(_S10.bits_0.word0_0), { asfloat(_S10.bits_0.word1_0), asfloat(_S10.bits_0.word2_0) } };
            Few_add_0(_S11, 3L);
            Few_0 _S12 = _S11;
            ICounter_bits_0 _S13 = { uint(_S12.n_2), asuint(_S12.all_2[0U]), asuint(_S12.all_2[1U]), 0U, 0U };
            _S9.bits_0 = _S13;
            break;
        }
    case 1U:
        {
            ICounter_0 _S14 = _S9;
            Many_0 _S15 = { int(_S14.bits_0.word0_0), { asfloat(_S14.bits_0.word1_0), asfloat(_S14.bits_0.word2_0), asfloat(_S14.bits_0.word3_0), asfloat(_S14.bits_0.word4_0) } };
            Many_add_0(_S15, 3L);
            Many_0 _S16 = _S15;
            ICounter_bits_0 _S17 = { uint(_S16.n_1), asuint(_S16.all_1[0U]), asuint(_S16.all_1[1U]), asuint(_S16.all_1[2U]), asuint(_S16.all_1[3U]) };
            _S9.bits_0 = _S17;
            break;
        }
    default:
        {
            break;
        }
    }
}

void ICounter_addx24defaultImpl_1(uint _S18, inout ICounter_0 _S19)
{
    switch(_S18)
    {
    case 0U:
        {
            ICounter_0 _S20 = _S19;
            Few_0 _S21 = { int(_S20.bits_0.word0_0), { asfloat(_S20.bits_0.word1_0), asfloat(_S20.bits_0.word2_0) } };
            Few_add_0(_S21, 4L);
            Few_0 _S22 = _S21;
            ICounter_bits_0 _S23 = { uint(_S22.n_2), asuint(_S22.all_2[0U]), asuint(_S22.all_2[1U]), 0U, 0U };
            _S19.bits_0 = _S23;
            break;
        }
    case 1U:
        {
            ICounter_0 _S24 = _S19;
            Many_0 _S25 = { int(_S24.bits_0.word0_0), { asfloat(_S24.bits_0.word1_0), asfloat(_S24.bits_0.word2_0), asfloat(_S24.bits_0.word3_0), asfloat(_S24.bits_0.word4_0) } };
            Many_add_0(_S25, 4L);
            Many_0 _S26 = _S25;
            ICounter_bits_0 _S27 = { uint(_S26.n_1), asuint(_S26.all_1[0U]), asuint(_S26.all_1[1U]), asuint(_S26.all_1[2U]), asuint(_S26.all_1[3U]) };
            _S19.bits_0 = _S27;
            break;
        }
    default:
        {
            break;
        }
    }
}

float Many_corner_0(Many_0 this_2, int i_2)
{
    return this_2.all_1[i_2] - float(this_2.n_1);
}

float ICounter_cornerx24defaultImpl_0(uint _S28, ICounter_0 _S29)
{
    float _S30;
    switch(_S28)
    {
    case 0U:
        {
            _S30 = asfloat(_S29.bits_0.word2_0) + float(int(_S29.bits_0.word0_0));
            break;
        }
    case 1U:
        {
            Many_0 _S31 = { int(_S29.bits_0.word0_0), { asfloat(_S29.bits_0.word1_0), asfloat(_S29.bits_0.word2_0), asfloat(_S29.bits_0.word3_0), asfloat(_S29.bits_0.word4_0) } };
            _S30 = Many_corner_0(_S31, 1L);
            break;
        }
    default:
        {
            _S30 = 0.0f;
            break;
        }
    }
    return _S30;
}

float ICounter_cornerx24defaultImpl_1(uint _S32, ICounter_0 _S33)
{
    float _S34;
    switch(_S32)
    {
    case 0U:
        {
            _S34 = 0.0f + float(int(_S33.bits_0.word0_0));
            break;
        }
    case 1U:
        {
            Many_0 _S35 = { int(_S33.bits_0.word0_0), { asfloat(_S33.bits_0.word1_0), asfloat(_S33.bits_0.word2_0), asfloat(_S33.bits_0.word3_0), asfloat(_S33.bits_0.word4_0) } };
            _S34 = Many_corner_0(_S35, 3L);
            break;
        }
    default:
        {
            _S34 = 0.0f;
            break;
        }
    }
    return _S34;
}

[shader("compute")]
[numthreads(4, 1, 1)]
void places(uint3 id_0 : SV_DispatchThreadID, uint thread_0 : SV_GroupIndex)
{
    light_0.color_0 = (id_0.x % 3U) == uint3(0U, 1U, 2U) ? (float3)2.0f : light_0.color_0;
    uint _S36 = id_0.y & 1U;
    light_0.turn_0[0U] = _S36 == 0U ? float2(3.0f, 4.0f) : light_0.turn_0[0U];
    light_0.turn_0[1U] = _S36 == 1U ? float2(3.0f, 4.0f) : light_0.turn_0[1U];
    uint _S37 = id_0.z & 1U;
    float _S38 = light_0.turn_0[_S36][_S37] + 1.0f;
    float2 _S39 = light_0.turn_0[0U];
    light_0.turn_0[0U] = _S36 == 0U ? (_S37 == uint2(0U, 1U) ? (float2)_S38 : _S39) : _S39;
    float2 _S40 = light_0.turn_0[1U];
    light_0.turn_0[1U] = _S36 == 1U ? (_S37 == uint2(0U, 1U) ? (float2)_S38 : _S40) : _S40;
    uint _S41 = id_0.z & 3U;
    float _S42 = triples_0[id_0.x][id_0.y % 3U];
    float _S43[4L] = light_0.steps_0;
    _S43[_S41] = _S42;
    light_0.steps_0 = _S43;
    uint i_3 = 0U;
    for(;;)
    {
        if(!(i_3 < id_0.y))
        {
            break;
        }
        uint _S44 = i_3 & 3U;
        float _S45 = light_0.steps_0[_S44] + 1.0f;
        float _S46[4L] = light_0.steps_0;
        _S46[_S44] = _S45;
        light_0.steps_0 = _S46;
        i_3 = i_3 + 1U;
    }
    found_0[_S36][thread_0] = (light_0.color_0 > 2.0f ? light_0.color_0 : (float3)1.0f).x + light_0.turn_0[1L].x + light_0.steps_0[id_0.x & 3U];
    GroupMemoryBarrierWithGroupSync();
    result_0[id_0.x][thread_0] = found_0[_S36][thread_0];
}

[shader("compute")]
[numthreads(1, 1, 1)]
void rounds(uint3 id_1 : SV_DispatchThreadID)
{
    int i_4 = int(0);
    for(;;)
    {
        if(!(i_4 < 4L))
        {
            break;
        }
        light_0.steps_0[i_4] = float(id_1[i_4 % 3L]);
        i_4 = i_4 + 1L;
    }
    result_0[id_1.x] = (float4)light_0.steps_0[id_1.y & 3U];
}

[shader("compute")]
[numthreads(1, 1, 1)]
void ways(uint3 id_2 : SV_DispatchThreadID)
{
    Stack_0 way_1;
    Stack_0 few_0 = (Stack_0)0;
    few_0.top_0 = 1L;
    bool is_found_0 = search_0(id_2.x, id_2.y, way_1);
    uint n_3 = id_2.z + 10U;
    uint _S47 = id_2.x;
    float _S48 = float(any(((id_2 == way_1.all_0[int(0)]) && !(id_2 > 2U)) || (bool3)is_found_0));
    float _S49 = float(way_1.top_0);
    uint _S50 = pop_0(few_0);
    result_0[_S47] = float4(_S48, _S49, float(_S50), float(n_3 + always_0(id_2.y)));
}

[shader("compute")]
[numthreads(1, 1, 1)]
void types(uint3 id_3 : SV_DispatchThreadID)
{
    ICounter_0 c_0 = counter_0(id_3.x);
    ICounter_0 _S51 = c_0;
    ICounter_addx24defaultImpl_0(c_0.type_0.x, _S51);
    ICounter_0 c_1 = _S51;
    ICounter_0 _S52 = c_1;
    ICounter_addx24defaultImpl_1(c_1.type_0.x, _S52);
    ICounter_0 c_2 = _S52;
    uint _S53 = id_3.x;
    float _S54 = ICounter_cornerx24defaultImpl_0(c_2.type_0.x, c_2);
    float _S55;
    if(id_3.x > 0U)
    {
        _S55 = ICounter_cornerx24defaultImpl_1(c_2.type_0.x, c_2);
    }
    else
    {
        _S55 = 0.0f;
    }
    result_0[_S53] = (float4)(_S54 + _S55);
}

Vertex_0 vertices(uint i_5 : SV_VertexID, uint k_2 : KEY)
{
    float2 v_0[3L] = _S56;
    float4 v_1 = (k_2 & 3U) == uint4(0U, 1U, 2U, 3U) ? (float4)1.0f : (float4)0.0f;
    v_0[i_5 % 3U].y = 2.0f;
    Vertex_0 _S58 = { v_1, _S57, v_0, (float2x3)0.0f };
    return _S58;
}

float4 colors(Vertex_1 v_2) : SV_Target
{
    float2 v_3[3L] = v_2.corners_1;
    float2x3 _S59 = float2x3(EvaluateAttributeCentroid(v_2.turn_2._m00), EvaluateAttributeCentroid(v_2.turn_2._m01), EvaluateAttributeCentroid(v_2.turn_2._m02), EvaluateAttributeCentroid(v_2.turn_2._m10), EvaluateAttributeCentroid(v_2.turn_2._m11), EvaluateAttributeCentroid(v_2.turn_2._m12));
    return float4(_S59[1L], v_3[int(v_3[int(0)].x > 0.0f)].y);
}

Factors_0 divide_0(InputPatch<points_Input_0, 3> all_3, OutputPatch<points_Result_0, 3> made_0)
{
    Factors_0 _S60 = { { all_3[int(0)].from_0.w, all_3[1L].from_0.w, made_0[2L].entryPointParam_points_0.x }, 1.0f };
    return _S60;
}

[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputcontrolpoints(3)]
[patchconstantfunc("divide_0")]
[outputtopology("triangle_cw")]
points_Result_0 points(InputPatch<points_Input_0, 3> from_1, uint i_6 : SV_OutputControlPointID)
{
    points_Result_0 _S61 = { from_1[i_6].from_0.xyz };
    return _S61;
}
