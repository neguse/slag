struct Surface_0
{
    int count_0;
};

struct Group_0
{
    Surface_0 surfaces_0[2L];
    int padding_0;
};

struct Scene_0
{
    Group_0 groups_0[3L];
};

cbuffer scenes_0 : register(b0, space1)
{
    Scene_0 scenes_0[2L];
}

RWStructuredBuffer<float> scenes_groups_surfaces_list_0[12L] : register(u0, space1);

Texture2D<float4> scenes_groups_surfaces_image_0[12L] : register(t0, space1);

RWStructuredBuffer<float> scenes_all_0[2L] : register(u12, space1);

Texture2D<float4> images_0[10L] : register(t0, space2);

struct Surface_1
{
    int count_1;
};

cbuffer surfaces_1 : register(b0, space3)
{
    Surface_1 surfaces_1[4L];
}

RWStructuredBuffer<float> surfaces_list_0[4L] : register(u0, space3);

struct Tool_0
{
    float scale_0;
};

cbuffer tool_0 : register(b0, space4)
{
    Tool_0 tool_0;
}

struct Surface_2
{
    int count_2;
};

cbuffer tool_surfaces_0 : register(b0, space5)
{
    Surface_2 tool_surfaces_0[2L];
}

RWStructuredBuffer<float> tool_surfaces_list_0[2L] : register(u0, space5);

struct Content_float_0
{
    float _data;
};

ConstantBuffer<Content_float_0> tool_weights_0[3L] : register(b1, space4);

RWStructuredBuffer<float> result_0 : register(u0);

[shader("compute")]
[numthreads(1, 1, 1)]
void draw(uint3 id_0 : SV_DispatchThreadID)
{
    result_0[int(0)] = scenes_groups_surfaces_list_0[(id_0.x * 3U + id_0.y) * 2U + 1U][id_0.z] + scenes_all_0[1U][int(0)];
    result_0[1L] = float(int(uint(scenes_0[0U].groups_0[2U].padding_0) + uint(scenes_0[0U].groups_0[id_0.z].surfaces_0[0U].count_0)));
    result_0[2L] = scenes_groups_surfaces_image_0[11U].Load(int3((int2)int(0), int(0))).x + images_0[id_0.x * 5U + 3U].Load(int3((int2)int(0), int(0))).x;
    result_0[3L] = surfaces_list_0[id_0.x][1L] + float(surfaces_1[2U].count_1);
    result_0[4L] = tool_surfaces_list_0[1U][1L] + float(tool_surfaces_0[id_0.x].count_2) + tool_0.scale_0 * tool_weights_0[id_0.y]._data + tool_weights_0[2U]._data;
}
