var<workgroup> ids_0 : array<i32, i32(64)>;

struct Row_0
{
    weight_0 : f32,
    cells_0 : array<f32, i32(64)>,
};

var<workgroup> row_0 : Row_0;

struct Row_std430_0
{
    weight_1 : f32,
    cells_1 : array<f32, i32(64)>,
};

@binding(0) @group(0) var<storage, read_write> rows_0 : array<Row_std430_0>;

@binding(1) @group(0) var<storage, read_write> points_0 : array<vec3<f32>>;

@binding(2) @group(0) var<storage, read_write> result_0 : array<f32>;

@compute
@workgroup_size(64, 1, 1)
fn spread(@builtin(local_invocation_index) i_0 : u32)
{
    var i_1 : i32 = i32(i_0);
    ids_0[i_1] = i_1;
    var _S2 : f32 = f32(i_1) * 0.5f;
    row_0.cells_0[i_1] = _S2;
    workgroupBarrier();
    rows_0[i32(0)].cells_1[i_1] = _S2;
    points_0[i_1] = points_0[i_1] * vec3<f32>(2.0f);
    var _S3 : i32 = i_1 + i32(1);
    var _S4 : i32 = ids_0[i_1];
    rows_0[_S3].weight_1 = rows_0[_S3].weight_1 * 2.0f;
    result_0[_S4] = rows_0[_S3].weight_1;
    result_0[i_1 + i32(64)] = row_0.cells_0[i32(63) - i_1];
}
