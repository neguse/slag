requires immediate_address_space;

struct Elements_std430_0
{
    e0_0 : vec2<i32>,
    e1_0 : vec2<i32>,
};

struct Elements_std430_1
{
    e0_1 : f32,
    e1_1 : f32,
    e2_0 : f32,
};

struct Elements_std430_3
{
    e0_2 : f32,
    e1_2 : f32,
};

struct Light_std430_0
{
    color_0 : vec3<f32>,
    falloff_0 : Elements_std430_3,
};

struct Elements_std430_2
{
    e0_3 : Light_std430_0,
    e1_3 : Light_std430_0,
};

struct Push_std430_0
{
    view_0 : mat4x4<f32>,
    rows_0 : mat3x4<f32>,
    columns_0 : mat4x3<f32>,
    turn_0 : mat2x2<f32>,
    steps_0 : Elements_std430_0,
    weights_0 : Elements_std430_1,
    planes_0 : mat4x4<f32>,
    lights_0 : Elements_std430_2,
};

var<immediate> push_0 : Push_std430_0;

@binding(0) @group(0) var<storage, read_write> result_0 : array<vec4<f32>>;

struct List_0
{
    data_0 : array<f32, i32(3)>,
};

struct List_1
{
    data_1 : array<f32, i32(2)>,
};

@compute
@workgroup_size(1, 1, 1)
fn run(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    result_0[i32(0)] = vec4<f32>(1.0f, 2.0f, 3.0f, 4.0f) * mat4x4<f32>(push_0.view_0[u32(0)], push_0.view_0[u32(1)], push_0.view_0[u32(2)], push_0.view_0[u32(3)]) + push_0.view_0[id_0.x];
    result_0[i32(1)] = vec4<f32>(vec4<f32>(1.0f, 2.0f, 3.0f, 4.0f) * mat3x4<f32>(push_0.rows_0[u32(0)], push_0.rows_0[u32(1)], push_0.rows_0[u32(2)]), push_0.rows_0[i32(1)][id_0.y]);
    result_0[i32(2)] = vec4<f32>(vec4<f32>(1.0f, 2.0f, 3.0f, 4.0f) * transpose(mat4x3<f32>(push_0.columns_0[u32(0)], push_0.columns_0[u32(1)], push_0.columns_0[u32(2)], push_0.columns_0[u32(3)])), push_0.columns_0[id_0.y].y);
    result_0[i32(3)] = vec4<f32>(vec2<f32>(1.0f, 2.0f) * mat2x2<f32>(push_0.turn_0[u32(0)], push_0.turn_0[u32(1)]), vec2<f32>(push_0.steps_0.e1_0));
    var _S2 : u32 = id_0.x;
    var _S3 : List_0 = List_0(array<f32, i32(3)>(push_0.weights_0.e0_1, push_0.weights_0.e1_1, push_0.weights_0.e2_0));
    result_0[i32(4)] = vec4<f32>(push_0.weights_0.e1_1 + _S3.data_0[_S2]) + push_0.planes_0[id_0.y];
    var _S4 : u32 = id_0.x;
    var _S5 : u32 = id_0.y;
    var _S6 : List_1 = List_1(array<f32, i32(2)>(push_0.lights_0.e0_3.falloff_0.e0_2, push_0.lights_0.e0_3.falloff_0.e1_2));
    var _S7 : f32 = _S6.data_1[_S5];
    var _S8 : List_1 = List_1(array<f32, i32(2)>(push_0.lights_0.e1_3.falloff_0.e0_2, push_0.lights_0.e1_3.falloff_0.e1_2));
    var _S9 : List_1 = List_1(array<f32, i32(2)>(_S7, _S8.data_1[_S5]));
    result_0[i32(5)] = vec4<f32>(push_0.lights_0.e1_3.color_0, _S9.data_1[_S4]);
}
