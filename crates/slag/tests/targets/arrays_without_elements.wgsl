@binding(0) @group(0) var first_0 : texture_2d<f32>;

@binding(2) @group(0) var second_0 : texture_2d<f32>;

struct Material_std140_0
{
    color_0 : vec4<f32>,
};

@binding(6) @group(0) var<uniform> material_0 : Material_std140_0;

@binding(8) @group(0) var material_base_0 : binding_array<texture_2d<f32>, i32(1)>;

@binding(9) @group(0) var<storage, read_write> result_0 : array<vec4<f32>>;

@compute
@workgroup_size(1, 1, 1)
fn run(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var sum_0 : vec4<f32> = textureLoad(first_0, vec2<i32>(i32(0)), i32(0)) + textureLoad(second_0, vec2<i32>(i32(0)), i32(0));
    var i_0 : i32 = i32(0);
    for(;;)
    {
        if(!(i_0 < i32(0)))
        {
            break;
        }
        var _S2 : vec4<f32> = vec4<f32>(0.0f);
        var _S3 : vec4<f32> = vec4<f32>(0.0f);
        sum_0 = sum_0 + (vec4<f32>(0.0f) + _S2) + (vec4<f32>(0.0f) + _S3);
        i_0 = i_0 + i32(1);
    }
    result_0[i32(0)] = sum_0 + material_0.color_0 + textureLoad(material_base_0[u32(0)], vec2<i32>(i32(0)), i32(0));
}
