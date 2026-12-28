StructuredBuffer<int64_t> wide_0 : register(t0);

StructuredBuffer<uint16_t> narrow_0 : register(t1);

StructuredBuffer<uint64_t> kinds_0 : register(t2);

RWStructuredBuffer<int> result_0 : register(u0);

[shader("compute")]
[numthreads(1, 1, 1)]
void choose(uint3 id_0 : SV_DispatchThreadID)
{
    uint i_0 = id_0.x;
    switch(wide_0[i_0])
    {
    case 1LL:
    case -7LL:
        {
            result_0[int(0)] = 1L;
            break;
        }
    case 4294967296LL:
        {
            result_0[int(0)] = 2L;
            break;
        }
    default:
        {
            result_0[int(0)] = 3L;
            break;
        }
    }
    switch(narrow_0[i_0])
    {
    case uint16_t(65535):
        {
            result_0[1L] = 1L;
            break;
        }
    case uint16_t(2):
        {
            result_0[1L] = 2L;
            break;
        }
    default:
        {
            break;
        }
    }
    switch(kinds_0[i_0])
    {
    case 1ULL:
        {
            result_0[2L] = 1L;
            break;
        }
    case 21474836480ULL:
        {
            result_0[2L] = 2L;
            break;
        }
    default:
        {
            break;
        }
    }
}
