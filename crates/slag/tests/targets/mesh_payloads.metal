#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Visible_0
{
    uint count_0;
    array<uint, int(32)> ids_0;
    bool full_0;
};

template<typename T>
T copy_0(T from)
{
    return from;
}

struct Corner_0
{
    float4 place_0 [[position]];
};

void add_0(uint id_0, Visible_0 threadgroup* visible_0)
{
    uint at_0 = atomic_fetch_add_explicit((atomic_uint threadgroup*)&visible_0->count_0, 1U, memory_order_relaxed);
    visible_0->ids_0[at_0] = id_0;
}

[[object]] void sends(uint3 id_1 [[thread_position_in_grid]], Visible_0 object_data* _slang_mesh_payload [[payload]], mesh_grid_properties  _slang_mgp)
{
    threadgroup Visible_0 visible_0;
    uint id_2 = id_1.x;
    if((id_2 & 1U) != 0U)
    {
        add_0(id_2, &visible_0);
    }
    visible_0.full_0 = false;
    threadgroup_barrier(mem_flags::mem_threadgroup);
    *_slang_mesh_payload = copy_0(visible_0);
    _slang_mgp.set_threadgroups_per_grid(uint3(1U, 1U, 1U));
}

[[kernel]] void counts(uint3 id_3 [[thread_position_in_grid]])
{
    threadgroup Visible_0 visible_0;
    add_0(id_3.x, &visible_0);
}

[[object]] void turning(uint i_0 [[thread_index_in_threadgroup]], array<matrix<float,int(2),int(3)>, int(2)> object_data* _slang_mesh_payload [[payload]], mesh_grid_properties  _slang_mgp)
{
    threadgroup array<matrix<float,int(2),int(3)>, int(2)> turns_0;
    float _S4 = float(i_0);
    turns_0[i_0] = matrix<float,int(2),int(3)>(float3(1.0f, 2.0f, 3.0f) * float3(_S4), float3(4.0f, 5.0f, 6.0f) * float3(_S4));
    threadgroup_barrier(mem_flags::mem_threadgroup);
    *_slang_mesh_payload = copy_0(turns_0);
    _slang_mgp.set_threadgroups_per_grid(uint3(1U, 1U, 1U));
}

[[mesh]] void takes(const array<matrix<float,int(2),int(3)>, int(2)> object_data* from_0 [[payload]], metal::mesh<Corner_0, void, 3U, 1U, metal::topology::triangle> _slang_mesh)
{
    array<matrix<float,int(2),int(3)>, int(2)> from_1 = copy_0(*from_0);
    _slang_mesh.set_primitive_count(1U);
    uint k_0 = 0U;
    for(;;)
    {
        if(!(k_0 < 3U))
        {
            break;
        }
        matrix<float,int(2),int(3)> _S6 = from_1[int(1)];
        matrix<float,int(2),int(3)> _S7 = from_1[int(0)];
        _slang_mesh.set_vertex(k_0, Corner_0{ float4(_S6[int(0)][k_0], _S7[int(1)]) });
        k_0 = k_0 + 1U;
    }
    _slang_mesh.set_index(0U*3+0,uint3(0U, 1U, 2U)[0]);
    _slang_mesh.set_index(0U*3+1,uint3(0U, 1U, 2U)[1]);
    _slang_mesh.set_index(0U*3+2,uint3(0U, 1U, 2U)[2]);
}
