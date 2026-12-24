struct Grid_0
{
    cells_0 : array<i32, i32(4)>,
    color_0 : vec4<f32>,
};

var<private> own_0 : Grid_0;

var<workgroup> shared_0 : Grid_0;

struct Grid_std430_0
{
    @align(16) cells_1 : array<i32, i32(4)>,
    color_1 : vec4<f32>,
};

@binding(0) @group(0) var<storage, read_write> grids_0 : array<Grid_std430_0>;

fn add_0(n_0 : ptr<function, i32>)
{
    *n_0 = *n_0 + i32(10);
}

@compute
@workgroup_size(4, 1, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S2 : u32 = id_0.x;
    var g_0 : vec4<f32> = grids_0[_S2].color_1;
    var g_1 : i32 = grids_0[_S2].cells_1[u32(2)];
    var g_2 : i32 = grids_0[_S2].cells_1[u32(3)];
    var _S3 : i32 = grids_0[_S2].cells_1[u32(0)];
    add_0(&_S3);
    var g_3 : i32 = _S3;
    var g_4 : vec4<f32> = g_0;
    g_4.y = g_0.y * 2.0f;
    own_0 = Grid_0(array<i32, i32(4)>(g_3, i32(5), g_1, g_2), g_4);
    own_0.cells_0[i32(2)] = own_0.cells_0[i32(2)] + g_3;
    shared_0.cells_0[i32(2) + i32((id_0.x & u32(1)))] = own_0.cells_0[i32(2) + i32(id_0.y)];
    var _S4 : u32 = id_0.x + u32(1);
    grids_0[_S4].cells_1[i32(0)] = grids_0[_S4].cells_1[i32(0)] + shared_0.cells_0[i32(3)];
    var _S5 : u32 = id_0.x;
    var _S6 : Grid_0 = own_0;
    grids_0[_S5].cells_1[u32(0)] = _S6.cells_0[u32(0)];
    grids_0[_S5].cells_1[u32(1)] = _S6.cells_0[u32(1)];
    grids_0[_S5].cells_1[u32(2)] = _S6.cells_0[u32(2)];
    grids_0[_S5].cells_1[u32(3)] = _S6.cells_0[u32(3)];
    grids_0[_S5].color_1 = _S6.color_0;
}
