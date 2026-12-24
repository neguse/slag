@binding(0) @group(0) var<storage, read_write> Numbers_0 : array<f32>;

struct Item_std430_0
{
    color_0 : vec4<f32>,
    next_0 : i32,
};

@binding(1) @group(0) var<storage, read> items_0 : array<Item_std430_0>;

@binding(3) @group(0) var<storage, read_write> Others_0 : array<f32>;

struct SLANG_ParameterGroup_Totals_std430_0
{
    sum_0 : vec4<f32>,
    counts_0 : array<i32, i32(4)>,
};

@binding(2) @group(0) var<storage, read_write> totals_0 : array<SLANG_ParameterGroup_Totals_std430_0>;

@compute
@workgroup_size(8, 1, 1)
fn main(@builtin(global_invocation_id) x_gl_GlobalInvocationID_0 : vec3<u32>)
{
    var i_0 : u32 = x_gl_GlobalInvocationID_0.x;
    var _S2 : u32 = i_0 + u32(1);
    Numbers_0[i_0] = items_0[i_0].color_0.x * f32(items_0[_S2].next_0);
    totals_0[u32(0)].sum_0 = items_0[i_0].color_0;
    var _S3 : u32 = i_0 % u32(4);
    totals_0[u32(0)].counts_0[_S3] = totals_0[u32(0)].counts_0[_S3] + i32(1);
    totals_0[u32(0)].sum_0.w = Numbers_0[_S2];
    Others_0[i_0] = Numbers_0[i_0 + u32(2)];
}
