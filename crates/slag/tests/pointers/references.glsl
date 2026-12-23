#version 450
#extension GL_EXT_buffer_reference : require
#extension GL_EXT_buffer_reference2 : require
#extension GL_EXT_scalar_block_layout : require
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require
#extension GL_KHR_memory_scope_semantics : require

layout(buffer_reference, std430, buffer_reference_align = 4) buffer BufferPointer_int_0
{
    int _data;
};

shared BufferPointer_int_0 shared_pointer_0;

layout(buffer_reference) buffer BufferPointer_Node_0;

struct Node_0
{
    float value_0;
    BufferPointer_Node_0 next_0;
    vec3 position_0;
    uint is_leaf_0;
    int many_0[4];
};

layout(buffer_reference, std430, buffer_reference_align = 8) buffer BufferPointer_Node_0
{
    Node_0 _data;
};

layout(buffer_reference, std430, buffer_reference_align = 4) buffer BufferPointer_vec3_0
{
    vec3 _data;
};

layout(buffer_reference, std430, buffer_reference_align = 8) buffer BufferPointer_BufferPointer_int_0_0
{
    BufferPointer_int_0 _data;
};

layout(buffer_reference, scalar, buffer_reference_align = 4) buffer BufferPointer_Mesh_0
{
    int count_0;
    vec3 points_1[];
};

layout(buffer_reference, scalar, buffer_reference_align = 4) buffer BufferPointer_vec3x5Bx5Dx5B2x5D_0
{
    vec3 _data[][2];
};

struct Roots_0
{
    BufferPointer_Node_0 first_0;
    BufferPointer_vec3_0 points_0;
    BufferPointer_BufferPointer_int_0_0 deep_0;
    BufferPointer_Mesh_0 mesh_0;
    BufferPointer_vec3x5Bx5Dx5B2x5D_0 pairs_0;
};

layout(std140, binding = 1) uniform block_Roots_0
{
    BufferPointer_Node_0 first_0;
    BufferPointer_vec3_0 points_0;
    BufferPointer_BufferPointer_int_0_0 deep_0;
    BufferPointer_Mesh_0 mesh_0;
    BufferPointer_vec3x5Bx5Dx5B2x5D_0 pairs_0;
} roots_0;

layout(std430, binding = 2) buffer StructuredBuffer_BufferPointer_int_0_0
{
    BufferPointer_int_0 _data[];
} list_0;

layout(std430, binding = 3) buffer ByteAddressBuffer_0
{
    uint _data[];
} raw_0;

layout(std430, binding = 4) buffer StructuredBuffer_float_0
{
    float _data[];
} result_0;

struct GlobalParams_0
{
    BufferPointer_Node_0 extra_0;
};

layout(std140, binding = 0) uniform block_GlobalParams_0
{
    BufferPointer_Node_0 extra_0;
} globalParams_0;

layout(buffer_reference, std430, buffer_reference_align = 4) buffer BufferPointer_float_0
{
    float _data;
};

bool x21x3D_0(BufferPointer_Node_0 p1_0, BufferPointer_Node_0 p2_0)
{
    return uint64_t(p1_0) != uint64_t(p2_0);
}

float sum_0(BufferPointer_Node_0 from_0)
{
    float s_0 = 0.0;
    BufferPointer_Node_0 n_0 = from_0;
    for(;;)
    {
        if(!x21x3D_0(n_0, BufferPointer_Node_0(uint64_t(0))))
        {
            break;
        }
        float _S1;
        if(bool(n_0._data.is_leaf_0))
        {
            _S1 = n_0._data.value_0;
        }
        else
        {
            _S1 = 0.0;
        }
        float s_1 = s_0 + _S1;
        s_0 = s_1;
        n_0 = n_0._data.next_0;
    }
    return s_0;
}

BufferPointer_float_0 x24init_0(BufferPointer_int_0 ptr_0)
{
    return BufferPointer_float_0(ptr_0);
}

uint64_t x24init_1(BufferPointer_int_0 ptr_1)
{
    return uint64_t(ptr_1);
}

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    BufferPointer_int_0 numbers_0 = roots_0.deep_0._data;
    if(gl_LocalInvocationIndex == 0U)
    {
        shared_pointer_0 = (numbers_0 + 1);
    }
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    atomicAdd((shared_pointer_0 + 2)._data, 1);
    list_0._data[gl_GlobalInvocationID.x] = shared_pointer_0;
    uint64_t _S2 = uint64_t((BufferPointer_int_0(packUint2x32(uvec2(raw_0._data[0U], raw_0._data[1U]))) + 1));
    raw_0._data[2U] = unpackUint2x32(_S2).x;
    raw_0._data[3U] = unpackUint2x32(_S2).y;
    (roots_0.points_0 + gl_GlobalInvocationID.x)._data.y = 2.0;
    BufferPointer_Node_0 _S3 = globalParams_0.extra_0;
    vec3 copy_0 = _S3._data.position_0;
    bool copy_1 = bool(_S3._data.is_leaf_0);
    int _S4 = _S3._data.many_0[0U];
    int _S5 = _S3._data.many_0[1U];
    int _S6 = _S3._data.many_0[2U];
    int _S7 = _S3._data.many_0[3U];
    BufferPointer_Node_0 _S8 = (globalParams_0.extra_0 + 1);
    _S8._data.value_0 = _S3._data.value_0;
    _S8._data.next_0 = BufferPointer_Node_0(uint64_t(0));
    _S8._data.position_0 = copy_0;
    _S8._data.is_leaf_0 = uint(copy_1);
    _S8._data.many_0[0U] = _S4;
    _S8._data.many_0[1U] = _S5;
    _S8._data.many_0[2U] = _S6;
    _S8._data.many_0[3U] = _S7;
    result_0._data[0] = sum_0(roots_0.first_0) + float(globalParams_0.extra_0._data.many_0[gl_GlobalInvocationID.y]);
    result_0._data[1] = roots_0.mesh_0.points_1[gl_GlobalInvocationID.y].z + float(BufferPointer_Mesh_0(uint64_t(roots_0.mesh_0) + uint64_t(int64_t(1)) * uint64_t(4)).count_0);
    result_0._data[2] = roots_0.pairs_0._data[gl_GlobalInvocationID.z][1].x;
    result_0._data[3] = x24init_0(numbers_0)._data;
    result_0._data[4] = float(x24init_1(numbers_0) < x24init_1(shared_pointer_0) ? 1 : 0);
}
