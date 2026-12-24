diagnostic(off, derivative_uniformity);

struct Material_std140_0
{
    tint_0 : vec4<f32>,
};

@binding(0) @group(1) var<uniform> material_0 : Material_std140_0;

@binding(1) @group(1) var material_albedo_texture_0 : texture_2d<f32>;

@binding(2) @group(1) var material_albedo_sampler_0 : sampler;

@binding(3) @group(1) var material_layers_color_texture_0 : binding_array<texture_2d<f32>, i32(2)>;

@binding(4) @group(1) var material_layers_color_sampler_0 : binding_array<sampler, i32(2)>;

@binding(5) @group(1) var material_layers_mask_0 : binding_array<texture_2d<f32>, i32(2)>;

@binding(6) @group(1) var material_nearest_0 : sampler;

@binding(0) @group(0) var shadows_texture_0 : texture_depth_2d;

@binding(1) @group(0) var shadows_sampler_0 : sampler_comparison;

@binding(2) @group(0) var sky_texture_0 : texture_cube<f32>;

@binding(3) @group(0) var sky_sampler_0 : sampler;

struct pixelInput_0
{
    @location(0) uv_1 : vec2<f32>,
    @location(1) direction_1 : vec3<f32>,
    @location(2) light_0 : vec3<f32>,
    @interpolate(flat) @location(3) layer_0 : u32,
};

struct pixelOutput_0
{
    @location(0) output_0 : vec4<f32>,
};

fn Material_blend_0(uv_0 : vec2<f32>, i_0 : u32) -> vec4<f32>
{
    return mix(textureSample(material_albedo_texture_0, material_albedo_sampler_0, uv_0) * material_0.tint_0, textureSample(material_layers_color_texture_0[i_0], material_layers_color_sampler_0[i_0], uv_0), vec4<f32>(textureSample(material_layers_mask_0[i_0], material_nearest_0, uv_0).x));
}

fn _Texture_GetDimensions_0(mipLevel_0 : u32, width_0 : ptr<function, u32>, height_0 : ptr<function, u32>, numberOfLevels_0 : ptr<function, u32>)
{
    var size_0 : vec2<u32> = textureDimensions(sky_texture_0, mipLevel_0);
    *width_0 = size_0.x;
    *height_0 = size_0.y;
    *numberOfLevels_0 = textureNumLevels(sky_texture_0);
}

fn reflected_0(direction_0 : vec3<f32>, roughness_0 : f32) -> vec3<f32>
{
    var width_1 : u32;
    var height_1 : u32;
    var levels_0 : u32;
    _Texture_GetDimensions_0(u32(0), &width_1, &height_1, &levels_0);
    return textureSampleLevel(sky_texture_0, sky_sampler_0, direction_0, roughness_0 * f32(levels_0)).xyz;
}

@fragment
fn fragment_main(_S1 : pixelInput_0) -> pixelOutput_0
{
    var base_0 : vec4<f32> = Material_blend_0(_S1.uv_1, _S1.layer_0);
    var _S2 : vec3<f32> = base_0.xyz * vec3<f32>(textureSampleCompare(shadows_texture_0, shadows_sampler_0, _S1.light_0.xy, _S1.light_0.z));
    var _S3 : vec3<f32> = reflected_0(_S1.direction_1, 0.5f);
    return pixelOutput_0(vec4<f32>(_S2 + _S3, base_0.w));
}
