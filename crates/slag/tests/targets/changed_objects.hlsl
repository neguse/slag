RWStructuredBuffer<int> result_0 : register(u0);

struct Down_0
{
    int n_0;
    int steps_0;
};

struct ICounter_bits_0
{
    uint word0_0;
    uint word1_0;
    uint word2_0;
    uint word3_0;
};

struct ICounter_0
{
    uint2 rtti_0;
    uint2 type_0;
    ICounter_bits_0 bits_0;
};

struct Up_0
{
    int n_1;
};

static const Up_0 _S5 = { 1L };

static const Down_0 _S6 = { 2L, int(0) };

ICounter_0 make_ICounter_0(Down_0 _S1)
{
    ICounter_0 _S2 = { (uint2)0U, (uint2)0U, { uint(_S1.n_0), uint(_S1.steps_0), 0U, 0U } };
    return _S2;
}

ICounter_0 make_ICounter_1(Up_0 _S3)
{
    ICounter_0 _S4 = { (uint2)0U, uint2(1U, 0U), { uint(_S3.n_1), 0U, 0U, 0U } };
    return _S4;
}

ICounter_0 counter_0(uint i_0)
{
    if(i_0 == 0U)
    {
        return make_ICounter_1(_S5);
    }
    return make_ICounter_0(_S6);
}

void Up_add_0(inout Up_0 this_0, int k_0)
{
    this_0.n_1 = int(uint(this_0.n_1) + uint(k_0));
}

void Down_add_0(inout Down_0 this_1, int k_1)
{
    this_1.n_0 = int(uint(this_1.n_0) - uint(k_1));
    this_1.steps_0 = int(uint(this_1.steps_0) + 1U);
}

void ICounter_addx24defaultImpl_0(uint _S7, inout ICounter_0 _S8, int _S9)
{
    switch(_S7)
    {
    case 0U:
        {
            ICounter_0 _S10 = _S8;
            Down_0 _S11 = { int(_S10.bits_0.word0_0), int(_S10.bits_0.word1_0) };
            Down_add_0(_S11, _S9);
            Down_0 _S12 = _S11;
            ICounter_bits_0 _S13 = { uint(_S12.n_0), uint(_S12.steps_0), 0U, 0U };
            _S8.bits_0 = _S13;
            break;
        }
    case 1U:
        {
            Up_0 _S14 = { int(_S8.bits_0.word0_0) };
            Up_add_0(_S14, _S9);
            ICounter_bits_0 _S15 = { uint(_S14.n_1), 0U, 0U, 0U };
            _S8.bits_0 = _S15;
            break;
        }
    default:
        {
            break;
        }
    }
}

int Up_get_0(Up_0 this_2)
{
    return this_2.n_1;
}

int Down_get_0(Down_0 this_3)
{
    return int(uint(this_3.n_0) * uint(this_3.steps_0));
}

int ICounter_getx24defaultImpl_0(uint _S16, ICounter_0 _S17)
{
    int _S18;
    switch(_S16)
    {
    case 0U:
        {
            Down_0 _S19 = { int(_S17.bits_0.word0_0), int(_S17.bits_0.word1_0) };
            _S18 = Down_get_0(_S19);
            break;
        }
    case 1U:
        {
            Up_0 _S20 = { int(_S17.bits_0.word0_0) };
            _S18 = Up_get_0(_S20);
            break;
        }
    default:
        {
            _S18 = int(0);
            break;
        }
    }
    return _S18;
}

[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint i_1 : SV_GroupIndex)
{
    ICounter_0 c_0 = counter_0(i_1);
    ICounter_0 _S21 = c_0;
    ICounter_addx24defaultImpl_0(c_0.type_0.x, _S21, int(i_1));
    ICounter_0 c_1 = _S21;
    result_0[i_1] = ICounter_getx24defaultImpl_0(c_1.type_0.x, c_1);
}
