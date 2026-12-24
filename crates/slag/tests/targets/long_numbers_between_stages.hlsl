struct Vertex_0
{
    float4 position_0 : SV_Position;
    nointerpolation uint2 id_1 : ID;
    nointerpolation uint4 place_0 : PLACE;
    nointerpolation uint2 marks_0[2L] : MARKS;
};

struct Vertex_1
{
    float4 position_1 : SV_Position;
    nointerpolation uint2 id_2 : ID;
    nointerpolation uint4 place_1 : PLACE;
    nointerpolation uint2 marks_1[2L] : MARKS;
};

Vertex_0 place(uint id_0 : SV_VertexID, uint2 mark_0 : MARK)
{
    uint64_t v_0 = (uint64_t(mark_0.x) | (uint64_t(mark_0.y) << 32U)) + uint64_t(id_0);
    int64_t2 v_1 = int64_t2(int64_t(id_0), -1LL);
    Vertex_0 _S1 = { (float4)0.0f, uint2(uint(v_0), uint(v_0 >> 32U)), uint4(uint(uint64_t(v_1.x)), uint(uint64_t(v_1.x) >> 32U), uint(uint64_t(v_1.y)), uint(uint64_t(v_1.y) >> 32U)), { (uint2)0U, mark_0 } };
    return _S1;
}

float4 shade(Vertex_1 v_2) : SV_Target
{
    int64_t2 _S2 = int64_t2(int64_t(uint64_t(v_2.place_1.x) | (uint64_t(v_2.place_1.y) << 32U)), int64_t(uint64_t(v_2.place_1.z) | (uint64_t(v_2.place_1.w) << 32U)));
    uint2 _S3 = v_2.marks_1[0U];
    uint2 _S4 = v_2.marks_1[1U];
    return float4(float(uint64_t(v_2.id_2.x) | (uint64_t(v_2.id_2.y) << 32U)), float(_S2.x), float(_S2.y), float((uint64_t(_S3.x) | (uint64_t(_S3.y) << 32U)) + (uint64_t(_S4.x) | (uint64_t(_S4.y) << 32U))));
}
