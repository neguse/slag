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

Passed_0 vertices(uint4 turn_0_0_0 : _SLANG_ATTR, uint2 turn_0_1_0 : _SLANG_ATTR1, uint4 turn_1_0_0 : _SLANG_ATTR2, uint2 turn_1_1_0 : _SLANG_ATTR3, uint4 turn_2_0_0 : _SLANG_ATTR4, uint2 turn_2_1_0 : _SLANG_ATTR5, uint4 pair_0 : _SLANG_ATTR6, uint4 many_0_0 : _SLANG_ATTR7, uint2 many_1_0 : _SLANG_ATTR8, float4 at_0 : _SLANG_ATTR9)
{
    double3x3 turn_0 = double3x3(double3(double2(asdouble(turn_0_0_0.x, turn_0_0_0.y), asdouble(turn_0_0_0.z, turn_0_0_0.w)), asdouble(turn_0_1_0.x, turn_0_1_0.y)), double3(double2(asdouble(turn_1_0_0.x, turn_1_0_0.y), asdouble(turn_1_0_0.z, turn_1_0_0.w)), asdouble(turn_1_1_0.x, turn_1_1_0.y)), double3(double2(asdouble(turn_2_0_0.x, turn_2_0_0.y), asdouble(turn_2_0_0.z, turn_2_0_0.w)), asdouble(turn_2_1_0.x, turn_2_1_0.y)));
    uint64_t4 p_0 = uint64_t4(uint64_t3(uint64_t2(uint64_t(many_0_0.x) | (uint64_t(many_0_0.y) << 32U), uint64_t(many_0_0.z) | (uint64_t(many_0_0.w) << 32U)), uint64_t(many_1_0.x) | (uint64_t(many_1_0.y) << 32U)), uint64_t2(uint64_t(pair_0.x) | (uint64_t(pair_0.y) << 32U), uint64_t(pair_0.z) | (uint64_t(pair_0.w) << 32U)).x);
    uint64_t2 _S1 = p_0.zw;
    Passed_0 _S2 = { float4(float3(mul(turn_0, double3(at_0.xyz))), at_0.w), many_0_0, uint4(uint(_S1.x), uint(_S1.x >> 32U), uint(_S1.y), uint(_S1.y >> 32U)), turn_0_0_0, turn_0_1_0, turn_1_0_0, turn_1_1_0, at_0.xy };
    return _S2;
}

float4 pixels(Passed_1 p_1) : SV_Target
{
    uint64_t _S3 = uint64_t2(uint64_t(p_1.many_1_2.x) | (uint64_t(p_1.many_1_2.y) << 32U), uint64_t(p_1.many_1_2.z) | (uint64_t(p_1.many_1_2.w) << 32U)).y + uint64_t2(uint64_t(p_1.many_0_2.x) | (uint64_t(p_1.many_0_2.y) << 32U), uint64_t(p_1.many_0_2.z) | (uint64_t(p_1.many_0_2.w) << 32U)).x;
    return float4(p_1.after_1, float(_S3), float(asdouble(p_1.lines_1_1_1.x, p_1.lines_1_1_1.y)));
}
