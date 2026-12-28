#version 450
#extension GL_EXT_mesh_shader : require
#extension GL_KHR_memory_scope_semantics : require

struct Meshlet_0
{
    vec4 color_0;
    uint first_0;
};

shared Meshlet_0 meshlet_0;

taskPayloadSharedEXT Meshlet_0 meshlet_1;

void starts(uint n_0, vec4 color_1)
{
    meshlet_0.color_0 = color_1;
    meshlet_0.first_0 = n_0 * 3U;
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    meshlet_1 = meshlet_0;
    EmitMeshTasksEXT(n_0, 1U, 1U);
}

void starts_red(uint n_1)
{
    meshlet_0 = Meshlet_0(vec4(1.0, 0.0, 0.0, 1.0), n_1);
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    meshlet_1 = meshlet_0;
    EmitMeshTasksEXT(n_1, 2U, 1U);
}
