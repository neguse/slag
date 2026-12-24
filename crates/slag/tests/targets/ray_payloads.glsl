#version 460
#extension GL_EXT_ray_tracing : require

layout(location = 0) callableDataEXT
float data_0;

struct DummyCallablePayload_0
{
    uint _slang_dummy_0;
};

layout(location = 1) callableDataEXT
DummyCallablePayload_0 data_1;

layout(location = 1) rayPayloadEXT
vec4 payload_0;

layout(location = 2) rayPayloadEXT
float payload_1[3];

struct DummyRayPayload_0
{
    uint _slang_dummy_1;
};

layout(location = 3) rayPayloadEXT
DummyRayPayload_0 payload_2;

struct Part_0
{
    bool hit_0;
    mat2x3 turn_0;
};

layout(location = 4) rayPayloadEXT
Part_0 payload_3;

struct Said_0
{
    float seen_0;
    float left_0;
};

layout(location = 5) rayPayloadEXT
Said_0 payload_4;

layout(binding = 0)
uniform accelerationStructureEXT scene_0;

layout(std430, binding = 1) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} results_0;

const float _S1[3] = float[3](1.0, 2.0, 3.0);

void trace_0(inout vec4 payload_5, uint miss_0)
{
    payload_0 = payload_5;
    traceRayEXT(scene_0, 0U, 255U, 0U, 1U, miss_0, vec3(0.0), 0.0, vec3(1.0), 1.0, 1);
    payload_5 = payload_0;
}

void trace_1(inout float payload_6[3], uint miss_1)
{
    payload_1 = payload_6;
    traceRayEXT(scene_0, 0U, 255U, 0U, 1U, miss_1, vec3(0.0), 0.0, vec3(1.0), 1.0, 2);
    payload_6 = payload_1;
}

void trace_2(uint miss_2)
{
    traceRayEXT(scene_0, 0U, 255U, 0U, 1U, miss_2, vec3(0.0), 0.0, vec3(1.0), 1.0, 3);
}

void trace_3(inout Part_0 payload_7, uint miss_3)
{
    payload_3 = payload_7;
    traceRayEXT(scene_0, 0U, 255U, 0U, 1U, miss_3, vec3(0.0), 0.0, vec3(1.0), 1.0, 4);
    payload_7 = payload_3;
}

void trace_4(inout Said_0 payload_8, uint miss_4)
{
    payload_4 = payload_8;
    traceRayEXT(scene_0, 0U, 255U, 0U, 1U, miss_4, vec3(0.0), 0.0, vec3(1.0), 1.0, 5);
    payload_8 = payload_4;
}

void main()
{
    vec4 color_0 = vec4(1.0);
    trace_0(color_0, 0U);
    float list_0[3] = _S1;
    trace_1(list_0, 1U);
    trace_2(2U);
    Part_0 _S2 = Part_0(false, mat2x3(0.0));
    trace_3(_S2, 3U);
    Part_0 _S3 = _S2;
    Said_0 said_0 = Said_0(0.0, 0.0);
    trace_4(said_0, 4U);
    data_0 = color_0.y;
    executeCallableEXT(0U, 0);
    color_0.y = data_0;
    executeCallableEXT(1U, 1);
    results_0._data[0] = color_0 * list_0[2] + _S3.turn_0[1].xyzz * said_0.seen_0;
}

#version 460
#extension GL_EXT_ray_tracing : require

rayPayloadInEXT
vec4 color_0;

void main()
{
    color_0.w = 2.0;
}

#version 460
#extension GL_EXT_ray_tracing : require

rayPayloadInEXT
float list_0[3];

void main()
{
    list_0[1] = list_0[1] + list_0[0];
}

#version 460
#extension GL_EXT_ray_tracing : require

struct DummyRayPayload_0
{
    uint _slang_dummy_0;
};

rayPayloadInEXT
DummyRayPayload_0 nothing_0;

layout(std430, binding = 1) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} results_0;

void main()
{
    results_0._data[1] = vec4(3.0);
}

#version 460
#extension GL_EXT_ray_tracing : require

layout(std430, binding = 1) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} results_0;

void main()
{
    results_0._data[1] = vec4(4.0);
}

#version 460
#extension GL_EXT_ray_tracing : require

struct Part_0
{
    bool hit_0;
    mat2x3 turn_0;
};

rayPayloadInEXT
Part_0 p_0;

void main()
{
    p_0.hit_0 = !p_0.hit_0;
    p_0.turn_0[1] = gl_WorldRayOriginEXT;
}

#version 460
#extension GL_EXT_ray_tracing : require

hitAttributeEXT
vec2 at_0;

layout(std430, binding = 1) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} results_0;

void main()
{
    results_0._data[1] = at_0.xyxy;
}

#version 460
#extension GL_EXT_ray_tracing : require

struct Said_0
{
    float seen_0;
    float left_0;
};

struct RayPayload_t_0
{
    Said_0 said_0;
    uint count_0;
};

layout(location = 0) rayPayloadInEXT
RayPayload_t_0 payload_0;

hitAttributeEXT
float at_0[2];

void main()
{
    float _S1 = at_0[1];
    payload_0.count_0 = 3U;
    payload_0.said_0.seen_0 = payload_0.said_0.left_0 * _S1;
}

#version 460
#extension GL_EXT_ray_tracing : require

callableDataInEXT
float x_0;

void main()
{
    x_0 = x_0 * 2.0;
}

#version 460
#extension GL_EXT_ray_tracing : require

void main()
{
    reportIntersectionEXT(1.0, 0U);
    reportIntersectionEXT(2.0, 0U);
}
