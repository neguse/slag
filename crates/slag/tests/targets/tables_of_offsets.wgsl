@binding(0) @group(0) var image_0 : texture_2d<f32>;

@binding(1) @group(0) var images_0 : texture_2d_array<f32>;

@binding(2) @group(0) var smooth_0 : sampler;

struct pixelInput_0
{
    @location(0) uv_0 : vec2<f32>,
};

struct pixelOutput_0
{
    @location(0) output_0 : vec4<f32>,
};

@fragment
fn blur(_S1 : pixelInput_0, @builtin(position) at_0 : vec4<f32>) -> pixelOutput_0
{
    var sum_0 : vec4<f32> = vec4<f32>(0.0f) + textureSampleLevel(image_0, smooth_0, _S1.uv_0, 0.0f, vec2<i32>(i32(-1), i32(0))) + textureSampleLevel(image_0, smooth_0, _S1.uv_0, 0.0f, vec2<i32>(i32(1), i32(0))) + textureSampleLevel(image_0, smooth_0, _S1.uv_0, 0.0f, vec2<i32>(i32(0), i32(-1)));
    var _S2 : vec3<f32> = vec3<f32>(_S1.uv_0, 0.0f);
    var _S3 : vec3<f32> = vec3<f32>(_S1.uv_0, 1.0f);
    var sum_1 : vec4<f32> = sum_0 + textureSampleLevel(image_0, smooth_0, _S1.uv_0, 0.0f, vec2<i32>(i32(0), i32(1))) + vec4<f32>(textureSampleLevel(images_0, smooth_0, _S2.xy, i32(round(_S2.z)), 0.0f, vec2<i32>(i32(-1))).x * 0.25f) + vec4<f32>(textureSampleLevel(images_0, smooth_0, _S3.xy, i32(round(_S3.z)), 0.0f, vec2<i32>(i32(0))).x * 0.5f);
    var _S4 : vec3<f32> = vec3<f32>(_S1.uv_0, 2.0f);
    var _S5 : vec2<i32> = vec2<i32>(at_0.xy);
    return pixelOutput_0(sum_1 + vec4<f32>(textureSampleLevel(images_0, smooth_0, _S4.xy, i32(round(_S4.z)), 0.0f, vec2<i32>(i32(1))).x * 0.25f) + textureLoad(image_0, _S5 + vec2<i32>(i32(2), i32(3)), i32(0)) + textureLoad(image_0, _S5 + vec2<i32>(i32(-2), i32(-3)), i32(0)));
}
