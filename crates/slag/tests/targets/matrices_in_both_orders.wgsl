struct Held_std430_0
{
    rows_0 : array<vec3<f32>, i32(2)>,
    columns_0 : array<vec2<f32>, i32(3)>,
    counts_0 : array<vec3<i32>, i32(2)>,
    more_0 : array<vec2<i32>, i32(3)>,
};

@binding(0) @group(0) var<storage, read_write> held_0 : array<Held_std430_0>;

struct List_0
{
    data_0 : array<mat2x3<f32>, i32(2)>,
};

fn add_to_0(sum_0 : ptr<function, mat2x3<f32>>, more_1 : mat2x3<f32>)
{
    var _S1 : mat2x3<f32> = *sum_0;
    *sum_0 = mat2x3<f32>(_S1[u32(0)] + more_1[u32(0)], _S1[u32(1)] + more_1[u32(1)]);
}

@compute
@workgroup_size(1, 1, 1)
fn calculate(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S3 : u32 = id_0.x;
    var _S4 : vec3<f32> = held_0[_S3].rows_0[u32(0)];
    var _S5 : vec3<f32> = held_0[_S3].rows_0[u32(1)];
    var h_0 : mat2x3<f32> = mat2x3<f32>(_S4, _S5);
    var h_1 : mat2x3<f32> = transpose(mat3x2<f32>(held_0[_S3].columns_0[u32(0)], held_0[_S3].columns_0[u32(1)], held_0[_S3].columns_0[u32(2)]));
    var _S6 : vec3<i32> = held_0[_S3].counts_0[u32(0)];
    var _S7 : vec3<i32> = held_0[_S3].counts_0[u32(1)];
    var _S8 : vec2<i32> = held_0[_S3].more_0[u32(0)];
    var _S9 : vec2<i32> = held_0[_S3].more_0[u32(1)];
    var _S10 : vec2<i32> = held_0[_S3].more_0[u32(2)];
    var _S11 : vec3<i32> = vec3<i32>(_S8.x, _S9.x, _S10.x);
    var _S12 : vec3<i32> = vec3<i32>(_S8.y, _S9.y, _S10.y);
    var _S13 : vec3<f32> = h_1[u32(0)];
    var _S14 : vec3<f32> = h_1[u32(1)];
    var sum_1 : mat2x3<f32> = mat2x3<f32>(_S4 + _S13, _S5 + _S14);
    var _S15 : mat2x3<f32> = sum_1;
    sum_1 = mat2x3<f32>(_S15[u32(0)] - _S13 * _S4, _S15[u32(1)] - _S14 * _S5);
    add_to_0(&sum_1, h_1);
    var h_2 : mat2x3<f32>;
    if(id_0.y == u32(0))
    {
        h_2 = h_1;
    }
    else
    {
        h_2 = sum_1;
    }
    var _S16 : vec3<i32> = _S6 + _S11;
    var _S17 : vec3<i32> = _S7 + _S12;
    var _S18 : vec3<i32> = select(_S16, _S11, (_S11 < _S16));
    var _S19 : vec3<i32> = select(_S17, _S12, (_S12 < _S17));
    var list_0 : List_0 = List_0(array<mat2x3<f32>, i32(2)>(h_2, h_0));
    var _S20 : u32 = id_0.z % u32(2);
    var _S21 : mat2x3<f32> = list_0.data_0[_S20];
    var _S22 : mat2x3<f32> = sum_1;
    list_0.data_0[_S20] = mat2x3<f32>(_S21[u32(0)] - _S22[u32(0)], _S21[u32(1)] - _S22[u32(1)]);
    var _S23 : mat2x3<f32> = list_0.data_0[i32(0)];
    var _S24 : vec3<f32> = _S23[u32(1)] + vec3<f32>(_S17);
    var _S25 : u32 = id_0.x;
    held_0[_S25].rows_0[u32(0)] = _S23[u32(0)] + vec3<f32>(_S16);
    held_0[_S25].rows_0[u32(1)] = _S24;
    var _S26 : mat3x2<f32> = transpose(h_2);
    held_0[_S25].columns_0[u32(0)] = _S26[u32(0)];
    held_0[_S25].columns_0[u32(1)] = _S26[u32(1)];
    held_0[_S25].columns_0[u32(2)] = _S26[u32(2)];
    held_0[_S25].counts_0[u32(0)] = _S16;
    held_0[_S25].counts_0[u32(1)] = _S17;
    var _S27 : vec2<i32> = vec2<i32>(_S18.y, _S19.y);
    var _S28 : vec2<i32> = vec2<i32>(_S18.z, _S19.z);
    held_0[_S25].more_0[u32(0)] = vec2<i32>(_S18.x, _S19.x);
    held_0[_S25].more_0[u32(1)] = _S27;
    held_0[_S25].more_0[u32(2)] = _S28;
}
