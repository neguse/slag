groupshared float shared_list_0[64L];

ByteAddressBuffer weights_0 : register(t0);

RWByteAddressBuffer bytes_0 : register(u0);

globallycoherent RWByteAddressBuffer seen_0 : register(u1);

RWStructuredBuffer<float> list_0 : register(u2);

struct Tuplex3Chalfx2Cx20halfx2Cx20halfx2Cx20halfx2Cx20halfx2Cx20halfx3E_0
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

struct Tuplex3Cfloatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx3E_0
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

static const Tuplex3Cfloatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx3E_0 _S3 = { 1.0f, 2.0f, 4.0f, 8.0f, 16.0f, 32.0f, 64.0f, 128.0f };

vector<float, 8> load_0(int byteOffset16ByteAligned_0)
{
    return weights_0.Load<vector<float, 8> >(uint(byteOffset16ByteAligned_0));
}

vector<float, 8> x2A_0(vector<float, 8> lhs_0, float rhs_0)
{
    return lhs_0 * rhs_0;
}

vector<float, 8> activate_0(vector<float, 8> x_0)
{
    return clamp(max(x_0, x2A_0(x_0, 0.25f)), (vector<float, 8>)-1.0f, (vector<float, 8>)6.0f);
}

vector<float, 8> x2F_0(vector<float, 8> v0_0, vector<float, 8> v1_0)
{
    return v0_0 / v1_0;
}

vector<float, 8> x2D_0(vector<float, 8> v0_1, vector<float, 8> v1_1)
{
    return v0_1 - v1_1;
}

vector<half, 6> x24init_0(Tuplex3Chalfx2Cx20halfx2Cx20halfx2Cx20halfx2Cx20halfx2Cx20halfx3E_0 args_0)
{
    return vector<half, 6>(args_0.value0_0, args_0.value1_0, args_0.value2_0, args_0.value3_0, args_0.value4_0, args_0.value5_0);
}

vector<half, 6> x2B_0(vector<half, 6> v0_2, vector<half, 6> v1_2)
{
    return v0_2 + v1_2;
}

[noinline]
void change_0(inout Layer_0 layer_0, uint at_0)
{
    layer_0.scale_0[at_0] = layer_0.scale_0[at_0] + 1.0f;
    layer_0.small_0 = x2B_0(layer_0.small_0, (vector<half, 6>)0.5h);
}

void store_0(vector<float, 8> this_0, int byteOffset16ByteAligned_1)
{
    bytes_0.Store<vector<float, 8> >(uint(byteOffset16ByteAligned_1), this_0);
}

void store_1(vector<half, 6> this_1, int byteOffset16ByteAligned_2)
{
    bytes_0.Store<vector<half, 6> >(uint(byteOffset16ByteAligned_2), this_1);
}

vector<float, 8> x2D_1(vector<float, 8> v0_3)
{
    return -v0_3;
}

void store_2(vector<float, 8> this_2, int byteOffset16ByteAligned_3)
{
    seen_0.Store<vector<float, 8> >(uint(byteOffset16ByteAligned_3), this_2);
}

void store_3(vector<float, 8> this_3, int byteOffset16ByteAligned_4)
{
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < 8L))
        {
            break;
        }
        list_0[uint(byteOffset16ByteAligned_4) / 4U + uint(i_0)] = this_3[i_0];
        i_0 = i_0 + 1L;
    }
}

vector<int, 8> x25_0(vector<int, 8> v0_4, vector<int, 8> v1_3)
{
    return v0_4 % v1_3;
}

void store_4(vector<int, 8> this_4, int byteOffset16ByteAligned_5)
{
    bytes_0.Store<vector<int, 8> >(uint(byteOffset16ByteAligned_5), this_4);
}

bool _before_0(vector<int, 8> this_5, vector<int, 8> other_0, bool same_0)
{
    int i_1 = int(0);
    for(;;)
    {
        if(!(i_1 < 8L))
        {
            break;
        }
        if(this_5[i_1] < other_0[i_1])
        {
            return true;
        }
        if(this_5[i_1] > other_0[i_1])
        {
            return false;
        }
        i_1 = i_1 + 1L;
    }
    return same_0;
}

bool lessThan_0(vector<int, 8> this_6, vector<int, 8> other_1)
{
    return _before_0(this_6, other_1, false);
}

vector<float, 8> x24init_1(Tuplex3Cfloatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx3E_0 args_1)
{
    return vector<float, 8>(args_1.value0_1, args_1.value1_1, args_1.value2_1, args_1.value3_1, args_1.value4_1, args_1.value5_1, args_1.value6_0, args_1.value7_0);
}

[shader("compute")]
[numthreads(8, 1, 1)]
void run(uint3 id_0 : SV_DispatchThreadID)
{
    vector<float, 8> x_1 = load_0(32L);
    Layer_0 layer_1;
    layer_1.scale_0 = x2D_0(x2F_0(activate_0(x_1), (vector<float, 8>)2.0f), x_1);
    Tuplex3Chalfx2Cx20halfx2Cx20halfx2Cx20halfx2Cx20halfx2Cx20halfx3E_0 _S1 = { 1.0h, 2.0h, 3.0h, 4.0h, 5.0h, half(id_0.x) };
    layer_1.small_0 = x24init_0(_S1);
    change_0(layer_1, id_0.x & 7U);
    store_0(layer_1.scale_0, 64L);
    store_1(layer_1.small_0, 128L);
    store_2(x2D_1(x_1), int(0));
    store_3(exp(x_1), 16L);
    vector<int, 8> whole_0 = vector<int, 8>(x_1);
    store_4(x25_0(whole_0, (vector<int, 8>)3L), 256L);
    float _S2;
    if(lessThan_0(whole_0, (vector<int, 8>)3L))
    {
        _S2 = layer_1.scale_0[id_0.x & 7U];
    }
    else
    {
        _S2 = float(layer_1.small_0[2L]);
    }
    list_0[int(0)] = _S2;
    if(id_0.x == 0U)
    {
        vector<float, 8> this_7 = tanh(x_1);
        shared_list_0[16U] = this_7[0U];
        shared_list_0[17U] = this_7[1U];
        shared_list_0[18U] = this_7[2U];
        shared_list_0[19U] = this_7[3U];
        shared_list_0[20U] = this_7[4U];
        shared_list_0[21U] = this_7[5U];
        shared_list_0[22U] = this_7[6U];
        shared_list_0[23U] = this_7[7U];
    }
    GroupMemoryBarrierWithGroupSync();
    list_0[1L] = shared_list_0[19U];
    vector<float, 8> table_0 = x24init_1(_S3);
    list_0[2L] = table_0[id_0.x & 7U];
}
