#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Corner_0
{
    float4 position_0 [[position]];
};

[[mesh]] void build(metal::mesh<Corner_0, void, 3U, 1U, metal::topology::triangle> _slang_mesh)
{
    _slang_mesh.set_primitive_count(1U);
    _slang_mesh.set_index(0U*3+0,uint3(0U, 1U, 2U)[0]);
    _slang_mesh.set_index(0U*3+1,uint3(0U, 1U, 2U)[1]);
    _slang_mesh.set_index(0U*3+2,uint3(0U, 1U, 2U)[2]);
    int k_0 = int(0);
    for(;;)
    {
        if(!(k_0 < int(3)))
        {
            break;
        }
        float _S2 = float(k_0);
        _slang_mesh.set_vertex(uint(k_0), Corner_0{ float4(_S2, _S2, 0.0f, 1.0f) });
        k_0 = k_0 + int(1);
    }
}
