#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct vertexOutput_0
{
    float4 place_0 [[position]];
    float size_0 [[point_size]];
    float near_0 [[clip_distance]][3];
    float3 color_0 [[user(COLOR)]];
};

struct Corner_0
{
    float4 place_1;
    float size_1;
    array<float, int(3)> near_1;
    float3 color_1;
};

struct vertexOutput_1
{
    float4 place_2 [[position]];
    float size_2 [[user(SV_POINTSIZE)]];
    float near_2 [[clip_distance]][3];
    float3 color_2 [[user(COLOR)]];
};

struct Corner_1
{
    float4 place_3;
    float size_3;
    array<float, int(3)> near_3;
    float3 color_3;
};

struct pixelInput_0
{
    float3 color_4 [[user(COLOR)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

[[mesh]] void points(metal::mesh<vertexOutput_0, void, 1U, 1U, metal::topology::point> _slang_mesh)
{
    _slang_mesh.set_primitive_count(1U);
    Corner_0 _S2 = Corner_0{ float4(1.0f), 2.0f, array<float, int(3)>{ 3.0f, 4.0f, 5.0f }, float3(6.0f) };
    _slang_mesh.set_vertex(0U, vertexOutput_0{ _S2.place_1, _S2.size_1, { _S2.near_1[0], _S2.near_1[1], _S2.near_1[2] }, _S2.color_1 });
    _slang_mesh.set_index(0U*1+0,0U);
}

[[mesh]] void triangles(uint3 i_0 [[thread_position_in_threadgroup]], metal::mesh<vertexOutput_1, void, 3U, 1U, metal::topology::triangle> _slang_mesh)
{
    uint i_1 = i_0.x;
    _slang_mesh.set_primitive_count(1U);
    float _S4 = float(i_1);
    Corner_1 _S5 = Corner_1{ float4(_S4), 1.0f, array<float, int(3)>{ _S4, float(2U * i_1), float(3U * i_1) }, float3(_S4) };
    _slang_mesh.set_vertex(i_1, vertexOutput_1{ _S5.place_3, _S5.size_3, { _S5.near_3[0], _S5.near_3[1], _S5.near_3[2] }, _S5.color_3 });
    _slang_mesh.set_index(0U*3+0,uint3(0U, 1U, 2U)[0]);
    _slang_mesh.set_index(0U*3+1,uint3(0U, 1U, 2U)[1]);
    _slang_mesh.set_index(0U*3+2,uint3(0U, 1U, 2U)[2]);
}

[[fragment]] pixelOutput_0 shade(pixelInput_0 _S6 [[stage_in]])
{
    return pixelOutput_0{ float4(_S6.color_4, 1.0f) };
}
