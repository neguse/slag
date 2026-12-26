#ifndef __HLSL_ENABLE_16_BIT
#error "compile this with the option -enable-16bit-types"
#endif

groupshared float shared_list_0[64L];

ByteAddressBuffer weights_0 : register(t0);

RWByteAddressBuffer bytes_0 : register(u0);

globallycoherent RWByteAddressBuffer seen_0 : register(u1);

RWStructuredBuffer<float> list_0 : register(u2);

struct Tuple_0
{
    half value0_0;
    half value1_0;
    half value2_0;
    half value3_0;
    half value4_0;
    half value5_0;
};

struct Layer_0
{
    vector<float, 8> scale_0;
    vector<half, 6> small_0;
};

struct Tuple_1
{
    float value0_1;
    float value1_1;
    float value2_1;
    float value3_1;
    float value4_1;
    float value5_1;
    float value6_0;
    float value7_0;
};

static const Tuple_1 _S6 = { 1.0f, 2.0f, 4.0f, 8.0f, 16.0f, 32.0f, 64.0f, 128.0f };

vector<float, 8> activate_0(vector<float, 8> x_0)
{
    return clamp(max(x_0, x_0 * 0.25f), (vector<float, 8>)-1.0f, (vector<float, 8>)6.0f);
}

vector<half, 6> CoopVec_x24init_0(Tuple_0 args_0)
{
    return vector<half, 6>(args_0.value0_0, args_0.value1_0, args_0.value2_0, args_0.value3_0, args_0.value4_0, args_0.value5_0);
}

void change_0(inout Layer_0 layer_0, uint at_0)
{
    layer_0.scale_0[at_0] = layer_0.scale_0[at_0] + 1.0f;
    layer_0.small_0 = layer_0.small_0 + 0.5h;
}

void CoopVec_store_0(vector<float, 8> this_0, int byteOffset16ByteAligned_0)
{
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < 8L))
        {
            break;
        }
        list_0[uint(byteOffset16ByteAligned_0) / 4U + uint(i_0)] = this_0[i_0];
        i_0 = i_0 + 1L;
    }
}

bool CoopVec_before_0(vector<int, 8> this_1, vector<int, 8> other_0, bool same_0)
{
    int i_1 = int(0);
    for(;;)
    {
        if(!(i_1 < 8L))
        {
            break;
        }
        int _S1 = this_1[i_1];
        int _S2 = other_0[i_1];
        if(_S1 < _S2)
        {
            return true;
        }
        if(_S1 > _S2)
        {
            return false;
        }
        i_1 = i_1 + 1L;
    }
    return same_0;
}

vector<float, 8> CoopVec_x24init_1(Tuple_1 args_1)
{
    return vector<float, 8>(args_1.value0_1, args_1.value1_1, args_1.value2_1, args_1.value3_1, args_1.value4_1, args_1.value5_1, args_1.value6_0, args_1.value7_0);
}

[shader("compute")]
[numthreads(8, 1, 1)]
void run(uint3 id_0 : SV_DispatchThreadID)
{
    vector<float, 8> x_1 = weights_0.Load<vector<float, 8> >(32U);
    Layer_0 layer_1;
    layer_1.scale_0 = activate_0(x_1) / 2.0f - x_1;
    Tuple_0 _S3 = { 1.0h, 2.0h, 3.0h, 4.0h, 5.0h, half(id_0.x) };
    layer_1.small_0 = CoopVec_x24init_0(_S3);
    uint _S4 = id_0.x & 7U;
    change_0(layer_1, _S4);
    bytes_0.Store<vector<float, 8> >(64U, layer_1.scale_0);
    bytes_0.Store<vector<half, 6> >(128U, layer_1.small_0);
    seen_0.Store<vector<float, 8> >(0U, -x_1);
    CoopVec_store_0(exp(x_1), 16L);
    vector<int, 8> whole_0 = vector<int, 8>(x_1);
    bytes_0.Store<vector<int, 8> >(256U, whole_0 % 3L);
    float _S5;
    if(CoopVec_before_0(whole_0, (vector<int, 8>)3L, false))
    {
        _S5 = layer_1.scale_0[_S4];
    }
    else
    {
        _S5 = float(layer_1.small_0[2L]);
    }
    list_0[int(0)] = _S5;
    if(id_0.x == 0U)
    {
        vector<float, 8> this_2 = tanh(x_1);
        shared_list_0[16U] = this_2[0U];
        shared_list_0[17U] = this_2[1U];
        shared_list_0[18U] = this_2[2U];
        shared_list_0[19U] = this_2[3U];
        shared_list_0[20U] = this_2[4U];
        shared_list_0[21U] = this_2[5U];
        shared_list_0[22U] = this_2[6U];
        shared_list_0[23U] = this_2[7U];
    }
    GroupMemoryBarrierWithGroupSync();
    list_0[1L] = shared_list_0[19U];
    vector<float, 8> table_0 = CoopVec_x24init_1(_S6);
    list_0[2L] = table_0[_S4];
}
