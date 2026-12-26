struct Row_std140_0
{
    head_0 : vec4<f32>,
    last_0 : f32,
};

struct SLANG_ParameterGroup_Given_std140_0
{
    @align(16) factor_0 : f32,
    row_0 : Row_std140_0,
};

@binding(0) @group(0) var<uniform> Given_0 : SLANG_ParameterGroup_Given_std140_0;

struct Row_std430_0
{
    head_1 : vec4<f32>,
    last_1 : f32,
};

@binding(1) @group(0) var<storage, read_write> rows_0 : array<Row_std430_0>;

@binding(2) @group(0) var<storage, read_write> result_0 : array<f32>;

@compute
@workgroup_size(1, 1, 1)
fn compute(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S2 : f32 = 0.0f;
    var sum_0 : f32 = Given_0.factor_0 + Given_0.row_0.last_0 + (0.0f + _S2);
    var _S3 : f32 = 0.0f;
    rows_0[id_0.x].last_1 = 0.0f + _S3;
    result_0[i32(0)] = sum_0 + rows_0[id_0.y].last_1;
}
