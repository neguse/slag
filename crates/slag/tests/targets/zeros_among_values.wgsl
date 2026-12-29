struct List_0
{
    numbers_0 : array<i32, i32(5000)>,
    count_0 : i32,
};

var<private> changed_0 : List_0 = List_0(array<i32, i32(5000)>(), i32(7));

const lists_0 : array<List_0, i32(2)> = array<List_0, i32(2)>(List_0(array<i32, i32(5000)>(), i32(8)), List_0(array<i32, i32(5000)>(), i32(9)));

@binding(0) @group(0) var<storage, read_write> result_0 : array<i32>;

struct List_1
{
    data_0 : array<i32, i32(5000)>,
};

@compute
@workgroup_size(1, 1, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    changed_0.numbers_0[id_0.x] = i32(1);
    result_0[i32(0)] = changed_0.numbers_0[id_0.y] + changed_0.count_0;
    var _S2 : u32 = id_0.x;
    var list_0 : List_1 = List_1(lists_0[_S2].numbers_0);
    var list_1 : i32 = lists_0[_S2].count_0;
    list_0.data_0[id_0.x] = i32(1);
    result_0[i32(1)] = list_0.data_0[id_0.y] + list_1;
    var list_2 : List_1 = List_1(array<i32, i32(5000)>());
    list_2.data_0[id_0.x] = i32(1);
    result_0[i32(2)] = list_2.data_0[id_0.y] + i32(10);
}
