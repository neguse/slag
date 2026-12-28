struct List_0
{
    data_0 : array<u32, i32(40000)>,
};

var<private> seen_0 : List_0 = List_0(array<u32, i32(40000)>());

struct Cell_0
{
    count_0 : u32,
    sum_0 : vec4<f32>,
};

struct List_1
{
    data_1 : array<array<Cell_0, i32(64)>, i32(32)>,
};

var<private> cells_0 : List_1 = List_1(array<array<Cell_0, i32(64)>, i32(32)>());

@binding(0) @group(0) var<storage, read_write> result_0 : array<f32>;

struct Table_0
{
    data_2 : array<f32, i32(5000)>,
};

fn empty_0() -> Table_0
{
    return Table_0();
}

@compute
@workgroup_size(1, 1, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S2 : u32 = id_0.x;
    seen_0.data_0[_S2] = seen_0.data_0[_S2] + u32(1);
    var _S3 : u32 = id_0.x;
    var _S4 : u32 = id_0.y;
    cells_0.data_1[_S3][_S4].count_0 = cells_0.data_1[_S3][_S4].count_0 + seen_0.data_0[id_0.z];
    var t_0 : Table_0 = empty_0();
    t_0.data_2[id_0.x] = 1.0f;
    result_0[i32(0)] = f32(cells_0.data_1[id_0.y][id_0.x].count_0) + cells_0.data_1[id_0.z][id_0.x].sum_0.y + t_0.data_2[id_0.y];
}
