#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Task_0
{
    array<uint, int(4)> ids_0;
    float size_0;
};

template<typename T>
T copy_0(T from)
{
    return from;
}

struct Corner_0
{
    float4 place_0 [[position]];
    float3 color_0 [[user(COLOR)]];
};

struct Side_0
{
    uint id_1 [[primitive_id]];
    bool hidden_0 [[primitive_culled]];
    float2 shade_0 [[user(SHADE)]];
};

struct GlobalParams_natural_0
{
    array<packed_float4, int(4)> view_0;
};

struct Corner_1
{
    float4 place_1 [[position]];
    float3 color_1 [[user(COLOR)]];
};

[[object]] void start(uint3 id_0 [[thread_position_in_grid]], Task_0 object_data* _slang_mesh_payload [[payload]], mesh_grid_properties  _slang_mgp)
{
    threadgroup Task_0 task_0;
    uint i_0 = 0U;
    for(;;)
    {
        if(!(i_0 < 4U))
        {
            break;
        }
        task_0.ids_0[i_0] = id_0.x + i_0;
        i_0 = i_0 + 1U;
    }
    task_0.size_0 = 1.0f;
    *_slang_mesh_payload = copy_0(task_0);
    _slang_mgp.set_threadgroups_per_grid(uint3(4U, 1U, 1U));
}

[[mesh]] void triangles(uint i_1 [[thread_index_in_threadgroup]], uint3 group_0 [[threadgroup_position_in_grid]], const Task_0 object_data* from_0 [[payload]], metal::mesh<Corner_0, Side_0, 12U, 4U, metal::topology::triangle> _slang_mesh, GlobalParams_natural_0 constant* globalParams_0 [[buffer(0)]])
{
    Task_0 from_1 = copy_0(*from_0);
    _slang_mesh.set_primitive_count(4U);
    uint k_0 = 0U;
    for(;;)
    {
        if(!(k_0 < 3U))
        {
            break;
        }
        Corner_0 _S3 = Corner_0{ float4(float(i_1), float(k_0), from_1.size_0, 1.0f) * matrix<float,int(4),int(4)>(float4(globalParams_0->view_0[0U]), float4(globalParams_0->view_0[1U]), float4(globalParams_0->view_0[2U]), float4(globalParams_0->view_0[3U])), float3(float(from_1.ids_0[i_1])) };
        _slang_mesh.set_vertex(i_1 * 3U + k_0, _S3);
        k_0 = k_0 + 1U;
    }
    uint3 _S4 = uint3(0U, 1U, 2U) + uint3(i_1 * 3U);
    _slang_mesh.set_index(i_1*3+0,_S4[0]);
    _slang_mesh.set_index(i_1*3+1,_S4[1]);
    _slang_mesh.set_index(i_1*3+2,_S4[2]);
    _slang_mesh.set_primitive(i_1, Side_0{ i_1, from_1.ids_0[i_1] == 0U, float2(float(group_0.x)) });
}

[[mesh]] void border(metal::mesh<Corner_1, void, 2U, 1U, metal::topology::line> _slang_mesh)
{
    _slang_mesh.set_primitive_count(1U);
    _slang_mesh.set_vertex(0U, Corner_1{ float4(0.0f, 0.0f, 0.0f, 1.0f), float3(1.0f) });
    _slang_mesh.set_vertex(1U, Corner_1{ float4(1.0f, 0.0f, 0.0f, 1.0f), float3(0.0f) });
    _slang_mesh.set_index(0U*2+0,uint2(0U, 1U)[0]);
    _slang_mesh.set_index(0U*2+1,uint2(0U, 1U)[1]);
}
