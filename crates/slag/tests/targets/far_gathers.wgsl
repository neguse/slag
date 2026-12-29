@binding(0) @group(0) var image_0 : texture_2d<f32>;

@binding(1) @group(0) var layers_0 : texture_2d_array<f32>;

@binding(2) @group(0) var depth_0 : texture_depth_2d;

@binding(3) @group(0) var near_0 : sampler;

@binding(4) @group(0) var compares_0 : sampler_comparison;

@binding(5) @group(0) var<storage, read> offsets_0 : array<vec2<i32>>;

@binding(6) @group(0) var<storage, read_write> result_0 : array<vec4<f32>>;

@compute
@workgroup_size(1, 1, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var at_0 : vec2<f32> = vec2<f32>(id_0.xy) / vec2<f32>(64.0f);
    var _S2 : vec2<f32> = vec2<f32>(textureDimensions(image_0));
    result_0[i32(0)] = textureGather(i32(1), image_0, near_0, at_0 + vec2<f32>(offsets_0[id_0.x]) / _S2);
    var _S3 : vec3<f32> = vec3<f32>(at_0 + vec2<f32>(offsets_0[id_0.y]) / vec2<f32>(vec3<u32>(textureDimensions(layers_0), textureNumLayers(layers_0)).xy), 2.0f);
    result_0[i32(1)] = textureGather(i32(0), layers_0, near_0, _S3.xy, i32(round(_S3.z)));
    result_0[i32(2)] = textureGatherCompare(depth_0, compares_0, at_0 + vec2<f32>(offsets_0[id_0.z]) / vec2<f32>(textureDimensions(depth_0)), 0.5f);
    result_0[i32(3)] = textureGather(i32(0), image_0, near_0, at_0 + vec2<f32>(12.0f, -20.0f) / _S2);
    result_0[i32(4)] = vec4<f32>(textureGather(i32(0), image_0, near_0, at_0 + vec2<f32>(0.0f, 1.0f) / _S2).w, textureGather(i32(0), image_0, near_0, at_0 + vec2<f32>(7.0f, -8.0f) / _S2).w, textureGather(i32(0), image_0, near_0, at_0 + vec2<f32>(8.0f, 0.0f) / _S2).w, textureGather(i32(0), image_0, near_0, at_0 + vec2<f32>(-3.0f, 2.0f) / _S2).w);
    result_0[i32(5)] = textureGather(i32(0), image_0, near_0, at_0 + vec2<f32>(vec2<i32>((id_0.xy & vec2<u32>(u32(7))))) / _S2);
    var k_0 : i32 = i32(0);
    for(;;)
    {
        if(!(k_0 < i32(4)))
        {
            break;
        }
        result_0[i32(6)] = result_0[i32(6)] + textureGather(i32(0), image_0, near_0, at_0 + vec2<f32>(vec2<i32>(k_0, k_0 - i32(2))) / _S2);
        k_0 = k_0 + i32(1);
    }
}
