struct vertexInput_0
{
    @location(0) rows_0_0 : vec2<f32>,
    @location(1) rows_1_0 : vec2<f32>,
    @location(2) rows_2_0 : vec2<f32>,
    @location(3) columns_0_0 : vec3<f32>,
    @location(4) columns_1_0 : vec3<f32>,
};

struct Shown_0
{
    @builtin(position) position_0 : vec4<f32>,
    @location(0) rows_0_1 : vec3<f32>,
    @location(1) rows_1_1 : vec3<f32>,
    @location(2) columns_0_1 : vec2<f32>,
    @location(3) columns_1_1 : vec2<f32>,
    @location(4) columns_2_0 : vec2<f32>,
    @location(5) several_0_0_0 : vec3<f32>,
    @location(6) several_0_1_0 : vec3<f32>,
    @location(7) several_1_0_0 : vec3<f32>,
    @location(8) several_1_1_0 : vec3<f32>,
    @location(9) @interpolate(flat) counts_0_0 : vec2<i32>,
    @location(10) @interpolate(flat) counts_1_0 : vec2<i32>,
    @location(11) @interpolate(flat) counts_2_0 : vec2<i32>,
};

struct pixelInput_0
{
    @location(0) rows_0_2 : vec3<f32>,
    @location(1) rows_1_2 : vec3<f32>,
    @location(2) columns_0_2 : vec2<f32>,
    @location(3) columns_1_2 : vec2<f32>,
    @location(4) columns_2_1 : vec2<f32>,
    @location(5) several_0_0_1 : vec3<f32>,
    @location(6) several_0_1_1 : vec3<f32>,
    @location(7) several_1_0_1 : vec3<f32>,
    @location(8) several_1_1_1 : vec3<f32>,
    @location(9) @interpolate(flat) counts_0_1 : vec2<i32>,
    @location(10) @interpolate(flat) counts_1_1 : vec2<i32>,
    @location(11) @interpolate(flat) counts_2_1 : vec2<i32>,
};

struct pixelOutput_0
{
    @location(0) output_0 : vec4<f32>,
};

fn x24init_0(m00_0 : i32, m01_0 : i32, m10_0 : i32, m11_0 : i32, m20_0 : i32, m21_0 : i32) -> array<vec2<i32>, i32(3)>
{
    return array<vec2<i32>, i32(3)>(vec2<i32>(m00_0, m01_0), vec2<i32>(m10_0, m11_0), vec2<i32>(m20_0, m21_0));
}

@vertex
fn turn(_S1 : vertexInput_0, @builtin(vertex_index) id_0 : u32) -> Shown_0
{
    var rows_0 : mat3x2<f32> = mat3x2<f32>(_S1.rows_0_0, _S1.rows_1_0, _S1.rows_2_0);
    var _S2 : mat3x2<f32> = rows_0;
    var v_0 : mat2x3<f32> = mat2x3<f32>(_S1.columns_0_0, _S1.columns_1_0);
    var columns_0 : mat3x2<f32> = transpose(v_0);
    var v_1 : mat2x3<f32> = transpose(rows_0);
    var v_2 : array<vec2<i32>, i32(3)> = x24init_0(i32(1), i32(2), i32(3), i32(4), i32(5), i32(6));
    var _S3 : mat3x2<f32> = transpose(v_0);
    var _S4 : mat2x3<f32> = transpose(rows_0);
    return Shown_0(vec4<f32>(_S2[id_0 % u32(3)], columns_0[i32(1)]), v_1[u32(0)], v_1[u32(1)], _S3[u32(0)], _S3[u32(1)], _S3[u32(2)], _S1.columns_0_0, _S1.columns_1_0, _S4[u32(0)], _S4[u32(1)], v_2[u32(0)], v_2[u32(1)], v_2[u32(2)]);
}

@fragment
fn show(_S5 : pixelInput_0, @builtin(position) v_position_0 : vec4<f32>) -> pixelOutput_0
{
    var _S6 : mat2x3<f32> = transpose(mat3x2<f32>(_S5.columns_0_2, _S5.columns_1_2, _S5.columns_2_1));
    var _S7 : mat3x2<f32> = transpose(mat2x3<f32>(_S5.several_1_0_1, _S5.several_1_1_1));
    return pixelOutput_0(vec4<f32>(_S5.rows_1_2 * _S6 + _S7[i32(2)], _S6[i32(1)].z, f32(_S5.counts_2_1.y)));
}
