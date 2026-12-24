struct GlobalParams_0
{
    uint2 numbers_0;
};

cbuffer globalParams_0 : register(b0)
{
    GlobalParams_0 globalParams_0;
}

struct BindlessAddressx3Cfloatx3E_0
{
    uint2 handle_1;
    uint baseIndex_0;
};

struct InlineVectorx3Cfloatx2Cx202x3E_0
{
    float data_0[2L];
};

struct InlineVectorx3Cfloatx2Cx201x3E_0
{
    float data_1[1L];
};

BindlessAddressx3Cfloatx3E_0 x24init_0(uint2 handle_0)
{
    BindlessAddressx3Cfloatx3E_0 _S1 = { handle_0, 0U };
    return _S1;
}

InlineVectorx3Cfloatx2Cx202x3E_0 x24init_1(float value_0)
{
    InlineVectorx3Cfloatx2Cx202x3E_0 _S2 = { { value_0, value_0 } };
    return _S2;
}

BindlessAddressx3Cfloatx3E_0 getOffset_0(BindlessAddressx3Cfloatx3E_0 this_0, int elements_0)
{
    BindlessAddressx3Cfloatx3E_0 _S3 = { x24init_0(this_0.handle_1).handle_1, this_0.baseIndex_0 + uint(elements_0) };
    return _S3;
}

InlineVectorx3Cfloatx2Cx201x3E_0 x24init_2()
{
    float _S4[1L];
    int _S5 = int(0);
    for(;;)
    {
        if(!(_S5 < 1L))
        {
            break;
        }
        _S4[_S5] = 0.0f;
        _S5 = _S5 + 1L;
    }
    InlineVectorx3Cfloatx2Cx201x3E_0 _S6 = { _S4 };
    return _S6;
}

float get_0(BindlessAddressx3Cfloatx3E_0 this_1, uint index_0)
{
    RWStructuredBuffer<float> _S7 = RWStructuredBuffer<float>(ResourceDescriptorHeap[this_1.handle_1.x]);
    return _S7[this_1.baseIndex_0 + index_0];
}

InlineVectorx3Cfloatx2Cx201x3E_0 linearTransform_0(InlineVectorx3Cfloatx2Cx202x3E_0 this_2, BindlessAddressx3Cfloatx3E_0 weightAddress_0)
{
    InlineVectorx3Cfloatx2Cx201x3E_0 output_0 = x24init_2();
    int row_0 = int(0);
    for(;;)
    {
        if(!(row_0 < 1L))
        {
            break;
        }
        BindlessAddressx3Cfloatx3E_0 weights_0 = getOffset_0(weightAddress_0, row_0 * 2L);
        output_0.data_1[row_0] = 0.0f + this_2.data_0[int(0)] * get_0(weights_0, 0U) + this_2.data_0[1L] * get_0(weights_0, 1U);
        row_0 = row_0 + 1L;
    }
    return output_0;
}

InlineVectorx3Cfloatx2Cx201x3E_0 linearTransform_1(InlineVectorx3Cfloatx2Cx202x3E_0 this_3, BindlessAddressx3Cfloatx3E_0 weightAddress_1, BindlessAddressx3Cfloatx3E_0 biasAddress_0)
{
    InlineVectorx3Cfloatx2Cx201x3E_0 _S8 = { { linearTransform_0(this_3, weightAddress_1).data_1[int(0)] + get_0(biasAddress_0, 0U) } };
    return _S8;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void computeMain(uint3 id_0 : SV_DispatchThreadID)
{
    uint id_1 = id_0.x;
    BindlessAddressx3Cfloatx3E_0 address_0 = x24init_0(globalParams_0.numbers_0);
    float value_1 = linearTransform_1(x24init_1(float(id_1)), address_0, getOffset_0(address_0, 2L)).data_1[int(0)];
    RWStructuredBuffer<float> _S9 = RWStructuredBuffer<float>(ResourceDescriptorHeap[address_0.handle_1.x]);
    float found_0 = _S9[address_0.baseIndex_0 + id_1];
    for(;;)
    {
        RWStructuredBuffer<float> _S10 = RWStructuredBuffer<float>(ResourceDescriptorHeap[address_0.handle_1.x]);
        float found_1;
        InterlockedCompareExchangeFloatBitwise(_S10[address_0.baseIndex_0 + id_1], found_0, found_0 + value_1, found_1);
        if(!(asuint(found_1) != asuint(found_0)))
        {
            break;
        }
        found_0 = found_1;
    }
}
