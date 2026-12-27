#version 450

layout(vertices = 3) out;

layout(location = 0)
in vec2 from_uv_0[];

layout(location = 0)
out vec4 entryPointParam_points_place_0[3];

layout(location = 1)
out vec2 entryPointParam_points_uv_0[3];

patch layout(location = 2)
out vec3 entryPointParam_divide_lift_0;

struct SLANG_ParameterGroup_Settings_0
{
    vec4 view_0[4];
    float detail_0;
};

layout(binding = 0)
layout(std140) uniform block_SLANG_ParameterGroup_Settings_0
{
    vec4 view_0[4];
    float detail_0;
} Settings_0;

struct List_0
{
    float data_0[3];
};

void main()
{
    entryPointParam_points_place_0[gl_InvocationID] = gl_in[gl_InvocationID].gl_Position + gl_in[(uint(gl_InvocationID) + 1U) % 3U].gl_Position;
    entryPointParam_points_uv_0[gl_InvocationID] = from_uv_0[gl_InvocationID];
    barrier();
    if(uint(gl_InvocationID) == 0U)
    {
        List_0 f_0;
        int i_0 = 0;
        for(;;)
        {
            if(!(i_0 < 3))
            {
                break;
            }
            f_0.data_0[i_0] = Settings_0.detail_0;
            i_0 = i_0 + 1;
        }
        float f_1 = Settings_0.detail_0 * float(uint(gl_PrimitiveID));
        vec3 f_2 = entryPointParam_points_place_0[1].xyz + from_uv_0[2].xyx;
        float _S1[3] = f_0.data_0;
        float _S2 = _S1[1U];
        float _S3 = _S1[2U];
        gl_TessLevelOuter[0] = _S1[0U];
        gl_TessLevelOuter[1] = _S2;
        gl_TessLevelOuter[2] = _S3;
        gl_TessLevelOuter[3] = 0.0;
        gl_TessLevelInner[0] = f_1;
        gl_TessLevelInner[1] = 0.0;
        entryPointParam_divide_lift_0 = f_2;
    }
}

#version 450

layout(triangles, fractional_odd_spacing, cw) in;

patch layout(location = 2)
in vec3 f_lift_0;

layout(location = 0)
in vec4 given_place_0[];

layout(location = 1)
in vec2 given_uv_0[];

layout(location = 0)
out vec2 entryPointParam_surface_uv_0;

struct SLANG_ParameterGroup_Settings_0
{
    vec4 view_0[4];
    float detail_0;
};

layout(binding = 0)
layout(std140) uniform block_SLANG_ParameterGroup_Settings_0
{
    vec4 view_0[4];
    float detail_0;
} Settings_0;

void main()
{
    vec2 r_0 = given_uv_0[0] * gl_TessLevelOuter[1U];
    gl_Position = (given_place_0[0] * gl_TessCoord.x + given_place_0[1] * gl_TessCoord.y + given_place_0[2] * gl_TessCoord.z + vec4(f_lift_0, 0.0)) * mat4x4(Settings_0.view_0[0U], Settings_0.view_0[1U], Settings_0.view_0[2U], Settings_0.view_0[3U]);
    entryPointParam_surface_uv_0 = r_0;
}

#version 450

layout(vertices = 2) out;

layout(location = 0)
in vec4 from_place_0[];

layout(location = 1)
in vec2 from_uv_0[];

layout(location = 0)
out vec4 entryPointParam_line_points_place_0[2];

layout(location = 1)
out vec2 entryPointParam_line_points_uv_0[2];

void main()
{
    uint _S1 = 1U - uint(gl_InvocationID);
    entryPointParam_line_points_place_0[gl_InvocationID] = from_place_0[_S1];
    entryPointParam_line_points_uv_0[gl_InvocationID] = from_uv_0[_S1];
    barrier();
    if(uint(gl_InvocationID) == 0U)
    {
        float e_0 = from_uv_0[1].x;
        gl_TessLevelOuter[0] = 1.0;
        gl_TessLevelOuter[1] = e_0;
        gl_TessLevelOuter[2] = 0.0;
        gl_TessLevelOuter[3] = 0.0;
    }
}
