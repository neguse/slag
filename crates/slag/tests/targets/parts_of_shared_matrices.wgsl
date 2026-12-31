var<workgroup> sums_0 : mat2x3<f32>;

struct Tuple_0
{
    value0_0 : u32,
    value1_0 : f32,
    value2_0 : vec2<i32>,
};

var<workgroup> found_0 : Tuple_0;

struct Held_std430_0
{
    columns_0 : array<vec3<f32>, i32(2)>,
    rows_0 : array<vec3<f32>, i32(2)>,
    pair_0 : vec2<i32>,
};

@binding(0) @group(0) var<storage, read_write> held_0 : array<Held_std430_0>;

@binding(1) @group(0) var<storage, read_write> given_0 : array<f32>;

fn count_0(n_0 : ptr<function, u32>)
{
    *n_0 = u32(3);
}

@compute
@workgroup_size(4, 1, 1)
fn main(@builtin(local_invocation_index) i_0 : u32)
{
    switch(i_0)
    {
    case u32(0) :
        {
            held_0[i32(0)].columns_0[i32(0)].y = given_0[i32(0)];
            var _S2 : f32 = given_0[i32(1)];
            held_0[i32(0)].rows_0[i32(0)].y = given_0[i32(0)];
            held_0[i32(0)].rows_0[i32(1)].z = _S2;
            sums_0[i32(0)].x = given_0[i32(0)];
            found_0.value0_0 = u32(1);
            var _S3 : u32;
            count_0(&_S3);
            held_0[i32(0)].pair_0.x = i32(_S3);
        }
    case u32(1) :
        {
            var _S4 : vec2<f32> = vec2<f32>(held_0[i32(0)].columns_0[u32(0)].x, held_0[i32(0)].columns_0[u32(1)].y) + vec2<f32>(given_0[i32(1)]);
            held_0[i32(0)].columns_0[i32(0)].x = _S4.x;
            held_0[i32(0)].columns_0[i32(1)].y = _S4.y;
            held_0[i32(0)].rows_0[i32(0)].z = given_0[i32(1)];
            var _S5 : f32 = given_0[i32(1)];
            sums_0[i32(0)].y = _S5;
            sums_0[i32(1)].z = _S5;
            var _S6 : f32 = given_0[i32(0)];
            found_0.value2_0 = vec2<i32>(i32(1), i32(2));
            found_0.value1_0 = _S6;
            var _S7 : u32;
            count_0(&_S7);
            held_0[i32(0)].pair_0.y = i32(_S7);
        }
    default :
        {
        }
    }
    workgroupBarrier();
    var _S8 : u32 = i_0 + u32(1);
    var _S9 : mat2x3<f32> = sums_0;
    held_0[_S8].rows_0[u32(0)] = _S9[u32(0)];
    held_0[_S8].rows_0[u32(1)] = _S9[u32(1)];
    held_0[_S8].pair_0 = found_0.value2_0 + vec2<i32>(i32(found_0.value0_0)) + vec2<i32>(i32(found_0.value1_0));
}
