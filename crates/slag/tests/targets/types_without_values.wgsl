struct Box_0
{
    after_0 : f32,
};

var<workgroup> shared_0 : array<Box_0, i32(3)>;

struct Box_std140_0
{
    @align(16) after_1 : f32,
};

struct SLANG_ParameterGroup_Given_std140_0
{
    @align(16) given_0 : Box_std140_0,
    factor_0 : f32,
};

@binding(0) @group(0) var<uniform> Given_0 : SLANG_ParameterGroup_Given_std140_0;

@binding(1) @group(0) var<storage, read_write> result_0 : array<f32>;

struct Box_std430_0
{
    after_2 : f32,
};

@binding(2) @group(0) var<storage, read_write> boxes_0 : array<Box_std430_0>;

fn take_0(y_0 : ptr<function, f32>)
{
    *y_0 = *y_0 + 1.0f;
}

fn change_0(y_1 : f32)
{
    result_0[i32(1)] = y_1;
}

@compute
@workgroup_size(1, 1, 1)
fn compute(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var sum_0 : f32 = Given_0.given_0.after_1 * Given_0.factor_0;
    take_0(&sum_0);
    change_0(sum_0);
    shared_0[id_0.x % u32(3)].after_0 = 2.0f;
    boxes_0[id_0.x].after_2 = shared_0[i32(0)].after_0;
    result_0[i32(0)] = boxes_0[i32(1)].after_2 + 0.0f;
}
