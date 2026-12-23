#version 450
#extension GL_EXT_scalar_block_layout : require

layout(constant_id = 3) const uint WIDTH_0 = 8U;

uvec3 x_gl_GlobalInvocationID_0;

struct SLANG_ParameterGroup_Settings_0
{
    vec4 view_0[4];
    vec3 axis_0;
    float weights_0[3];
};

layout(std140, binding = 0) uniform block_SLANG_ParameterGroup_Settings_0
{
    vec4 view_0[4];
    vec3 axis_0;
    float weights_0[3];
} Settings_0;

struct SLANG_ParameterGroup_Packed_0
{
    float weights_1[3];
};

layout(std430, binding = 0, set = 1) uniform block_SLANG_ParameterGroup_Packed_0
{
    float weights_1[3];
} dense_0;

struct SLANG_ParameterGroup_Tight_0
{
    vec3 a_0;
    vec3 b_0;
};

layout(scalar, binding = 1, set = 1) uniform block_SLANG_ParameterGroup_Tight_0
{
    vec3 a_0;
    vec3 b_0;
} tight_0;

struct SLANG_ParameterGroup_Pushed_0
{
    vec2 shift_0;
    int first_0;
};

layout(std140, push_constant) uniform block_SLANG_ParameterGroup_Pushed_0
{
    vec2 shift_0;
    int first_0;
} pushed_0;

struct Particle_0
{
    vec3 place_0;
    float mass_0;
};

layout(std430, binding = 1) buffer block_SLANG_ParameterGroup_Particles_0
{
    uint count_0;
    Particle_0 all_0[];
} particles_0;

layout(std140, binding = 2) readonly buffer block_SLANG_ParameterGroup_Factors_0
{
    float factors_0[];
} Factors_0;

struct SLANG_ParameterGroup_Slots_0
{
    ivec3 a_1;
    int b_1;
    float c_0[2];
};

layout(std430, binding = 3) coherent buffer block_SLANG_ParameterGroup_Slots_0
{
    ivec3 a_1;
    int b_1;
    float c_0[2];
} slots_0[2];

int _openLength_0()
{
    return int(uint(particles_0.all_0.length()));
}

int _openLength_1()
{
    return int(uint(Factors_0.factors_0.length()));
}

layout(local_size_x_id = 3, local_size_y = 4, local_size_z = 2) in;
layout(local_size_x = 8) in;
void main()
{
    x_gl_GlobalInvocationID_0 = gl_GlobalInvocationID;
    uint i_0 = x_gl_GlobalInvocationID_0.x + WIDTH_0 * x_gl_GlobalInvocationID_0.y;
    float p_0 = particles_0.all_0[i_0].mass_0 * (Settings_0.weights_0[1] + dense_0.weights_1[2] + tight_0.a_0.x * tight_0.b_0.y);
    particles_0.all_0[i_0].place_0 = (mat4x4(Settings_0.view_0[0U], Settings_0.view_0[1U], Settings_0.view_0[2U], Settings_0.view_0[3U]) * vec4(particles_0.all_0[i_0].place_0, 1.0)).xyz + Settings_0.axis_0 * Factors_0.factors_0[i_0];
    particles_0.all_0[i_0].mass_0 = p_0;
    uint _S1 = i_0 + 1U;
    particles_0.all_0[_S1].place_0.xy = particles_0.all_0[_S1].place_0.xy + pushed_0.shift_0;
    slots_0[1U].a_1.y = pushed_0.first_0;
    slots_0[0U].c_0[i_0 % 2U] = slots_0[1U].c_0[1];
    atomicAdd(particles_0.count_0, 1U);
    slots_0[1U].b_1 = _openLength_0() + _openLength_1();
}
