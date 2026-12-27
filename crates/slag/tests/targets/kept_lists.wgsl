struct List_0
{
    data_0 : array<f32, i32(3)>,
};

var<private> offsets_0 : List_0 = List_0(array<f32, i32(3)>(0.5f, 1.0f, 2.0f));

@binding(0) @group(0) var<storage, read_write> result_0 : array<f32>;

struct List_1
{
    data_1 : array<f32, i32(4)>,
};

struct Light_0
{
    kind_0 : i32,
    at_2 : vec4<f32>,
};

struct Lights_0
{
    scale_0 : f32,
    all_0 : array<Light_0, i32(2)>,
};

struct List_2
{
    data_2 : array<Light_0, i32(2)>,
};

struct List_3
{
    data_3 : array<vec4<f32>, i32(3)>,
};

fn add_0(numbers_0 : ptr<function, List_1>, k_0 : u32, x_0 : f32)
{
    (*numbers_0).data_1[k_0] = (*numbers_0).data_1[k_0] + x_0;
    var _S1 : u32 = k_0 % u32(3);
    offsets_0.data_0[_S1] = offsets_0.data_0[_S1] + x_0;
}

fn at_0(numbers_1 : List_1, k_1 : u32) -> f32
{
    var _S2 : List_1 = numbers_1;
    return _S2.data_1[k_1] + offsets_0.data_0[k_1 % u32(3)];
}

fn near_0(at_1 : vec3<f32>) -> Lights_0
{
    var l_0 : List_2;
    var l_1 : f32 = at_1.x;
    var i_0 : i32 = i32(0);
    for(;;)
    {
        if(!(i_0 < i32(2)))
        {
            break;
        }
        l_0.data_2[i_0].kind_0 = i_0;
        l_0.data_2[i_0].at_2 = vec4<f32>(at_1 * vec3<f32>(f32(i_0)), 0.0f);
        i_0 = i_0 + i32(1);
    }
    return Lights_0(l_1, l_0.data_2);
}

@compute
@workgroup_size(1, 1, 1)
fn search(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var numbers_2 : List_1 = List_1(array<f32, i32(4)>(1.0f, 2.0f, 3.0f, 4.0f));
    if(id_0.y == u32(1))
    {
        numbers_2.data_1[i32(1)] = 9.0f;
    }
    add_0(&numbers_2, id_0.x, 0.25f);
    result_0[i32(0)] = at_0(numbers_2, id_0.z);
    var first_0 : List_2 = List_2(near_0(vec3<f32>(id_0)).all_0);
    var second_0 : List_2 = first_0;
    second_0.data_2[i32(1)].kind_0 = i32(7);
    result_0[i32(1)] = first_0.data_2[id_0.x].at_2.y + f32(second_0.data_2[id_0.x].kind_0);
    var corners_0 : List_3 = List_3(array<vec4<f32>, i32(3)>(vec4<f32>(f32(id_0.x)), vec4<f32>(f32(id_0.y)), vec4<f32>(f32(id_0.z))));
    result_0[i32(2)] = corners_0.data_3[id_0.x].w;
}
