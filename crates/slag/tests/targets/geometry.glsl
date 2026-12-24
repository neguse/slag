#version 450

layout(triangles) in;
layout(invocations = 2) in;
layout(max_vertices = 6) out;
layout(triangle_strip) out;

layout(location = 0)
in vec2 corners_uv_0[3];

layout(location = 1)
in uint corners_id_0[3];

layout(location = 0)
out vec3 to_color_0;

struct GlobalParams_0
{
    vec4 view_0[4];
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    vec4 view_0[4];
} globalParams_0;

void main()
{
    int i_0 = 0;
    for(;;)
    {
        if(!(i_0 < 3))
        {
            break;
        }
        vec3 s_0 = vec3(corners_uv_0[i_0], float(corners_id_0[i_0]));
        gl_Position = gl_in[i_0].gl_Position * mat4x4(globalParams_0.view_0[0U], globalParams_0.view_0[1U], globalParams_0.view_0[2U], globalParams_0.view_0[3U]);
        to_color_0 = s_0;
        gl_Layer = int(uint(gl_InvocationID));
        EmitVertex();
        i_0 = i_0 + 1;
    }
    EndPrimitive();
    if(uint(gl_PrimitiveIDIn) == 0U)
    {
        int i_1 = 2;
        for(;;)
        {
            if(!(i_1 >= 0))
            {
                break;
            }
            vec3 s_1 = vec3(corners_uv_0[i_1], float(corners_id_0[i_1]));
            gl_Position = gl_in[i_1].gl_Position * mat4x4(globalParams_0.view_0[0U], globalParams_0.view_0[1U], globalParams_0.view_0[2U], globalParams_0.view_0[3U]);
            to_color_0 = s_1;
            gl_Layer = int(uint(gl_InvocationID));
            EmitVertex();
            i_1 = i_1 - 1;
        }
    }
}

#version 450

layout(lines_adjacency) in;
layout(max_vertices = 1) out;
layout(points) out;

layout(location = 0)
out vec3 to_color_0;

void main()
{
    gl_Position = (gl_in[1].gl_Position + gl_in[2].gl_Position) / 2.0;
    to_color_0 = vec3(0.0);
    gl_Layer = int(0U);
    EmitVertex();
}
