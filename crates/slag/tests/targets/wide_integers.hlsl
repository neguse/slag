struct Passed_0
{
    float4 position_0 : SV_Position;
    nointerpolation uint4 many_0_1 : MANY;
    nointerpolation uint4 many_1_1 : MANY1;
    nointerpolation uint4 lines_0_0_0 : LINES;
    nointerpolation uint2 lines_0_1_0 : LINES1;
    nointerpolation uint4 lines_1_0_0 : LINES2;
    nointerpolation uint2 lines_1_1_0 : LINES3;
    float2 after_0 : AFTER;
};

struct Passed_1
{
    float4 position_1 : SV_Position;
    nointerpolation uint4 many_0_2 : MANY;
    nointerpolation uint4 many_1_2 : MANY1;
    nointerpolation uint4 lines_0_0_1 : LINES;
    nointerpolation uint2 lines_0_1_1 : LINES1;
    nointerpolation uint4 lines_1_0_1 : LINES2;
    nointerpolation uint2 lines_1_1_1 : LINES3;
    float2 after_1 : AFTER;
};

Passed_0 vertices(uint4 pair_0 : _SLANG_ATTR, uint4 many_0_0 : _SLANG_ATTR1, uint2 many_1_0 : _SLANG_ATTR2, float4 at_0 : _SLANG_ATTR3)
{
    uint64_t2 _S1 = uint64_t2(uint64_t(many_0_0.x) | (uint64_t(many_0_0.y) << 32U), uint64_t(many_0_0.z) | (uint64_t(many_0_0.w) << 32U));
    uint64_t3 many_0 = uint64_t3(_S1, uint64_t(many_1_0.x) | (uint64_t(many_1_0.y) << 32U));
    int64_t4 p_0 = int64_t4(uint64_t4(many_0, uint64_t2(uint64_t(pair_0.x) | (uint64_t(pair_0.y) << 32U), uint64_t(pair_0.z) | (uint64_t(pair_0.w) << 32U)).x));
    int64_t2 _S2 = p_0.xy;
    int64_t2 _S3 = p_0.zw;
    uint64_t2 _S4 = many_0.zxy.xy;
    uint64_t _S5 = _S1.y;
    Passed_0 _S6 = { at_0, uint4(uint(uint64_t(_S2.x)), uint(uint64_t(_S2.x) >> 32U), uint(uint64_t(_S2.y)), uint(uint64_t(_S2.y) >> 32U)), uint4(uint(uint64_t(_S3.x)), uint(uint64_t(_S3.x) >> 32U), uint(uint64_t(_S3.y)), uint(uint64_t(_S3.y) >> 32U)), many_0_0, many_1_0, uint4(uint(_S4.x), uint(_S4.x >> 32U), uint(_S4.y), uint(_S4.y >> 32U)), uint2(uint(_S5), uint(_S5 >> 32U)), at_0.xy };
    return _S6;
}

float4 pixels(Passed_1 p_1) : SV_Target
{
    uint64_t _S7 = uint64_t(int64_t2(int64_t(uint64_t(p_1.many_1_2.x) | (uint64_t(p_1.many_1_2.y) << 32U)), int64_t(uint64_t(p_1.many_1_2.z) | (uint64_t(p_1.many_1_2.w) << 32U))).y) + uint64_t(int64_t2(int64_t(uint64_t(p_1.many_0_2.x) | (uint64_t(p_1.many_0_2.y) << 32U)), int64_t(uint64_t(p_1.many_0_2.z) | (uint64_t(p_1.many_0_2.w) << 32U))).x);
    return float4(p_1.after_1, float(int64_t(_S7)), float(uint64_t(p_1.lines_1_1_1.x) | (uint64_t(p_1.lines_1_1_1.y) << 32U)));
}
