@binding(0) @group(0) var named_0 : texture_storage_2d<rgba16float, write>;

@binding(1) @group(0) var many_0 : binding_array<texture_storage_2d<rgba8unorm, write>, i32(2)>;

@binding(3) @group(0) var plain_0 : texture_storage_2d<rgba32float, write>;

@binding(4) @group(0) var positive_0 : texture_storage_2d<rgba8unorm, write>;

@binding(5) @group(0) var signed_0 : texture_storage_2d<rgba8snorm, write>;

@binding(6) @group(0) var<storage, read> ids_0 : array<u32>;

@compute
@workgroup_size(1, 1, 1)
fn main_cs()
{
    var _S2 : vec2<u32> = vec3<u32>(ids_0[u32(0)], ids_0[u32(1)], ids_0[u32(2)]).xy;
    textureStore(named_0, _S2, vec4<f32>(0.0f));
    textureStore(many_0[i32(1)], _S2, vec4<f32>(0.0f));
    textureStore(plain_0, _S2, vec4<f32>(0.0f));
    textureStore(positive_0, _S2, vec4<f32>(0.0f));
    textureStore(signed_0, _S2, vec4<f32>(0.0f));
}
