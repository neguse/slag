struct SLANG_ParameterGroup_Choice_std140_0
{
    @align(16) chosen_0 : u32,
};

@binding(0) @group(0) var<uniform> Choice_0 : SLANG_ParameterGroup_Choice_std140_0;

@binding(1) @group(0) var colors_0 : texture_storage_2d<rgba32float, read_write>;

@binding(2) @group(0) var all_0 : texture_storage_2d<rgba32float, read_write>;

@binding(3) @group(0) var depths_0 : texture_storage_2d<r32float, write>;

fn lighten_0(x_0 : ptr<function, f32>)
{
    *x_0 = *x_0 + 1.0f;
}

@compute
@workgroup_size(8, 8, 1)
fn paint(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S2 : vec2<u32> = id_0.xy;
    var _S3 : vec4<f32> = textureLoad(colors_0, _S2);
    textureStore(colors_0, _S2, vec4<f32>(vec3<f32>(_S3.x, 0.5f, _S3.z), _S3.w));
    var _S4 : vec2<u32> = id_0.xy;
    var _S5 : vec4<f32> = textureLoad(colors_0, _S4);
    textureStore(colors_0, _S4, vec4<f32>(select(_S5.xyz, vec3<f32>(0.25f), (vec3<u32>(Choice_0.chosen_0) == vec3<u32>(u32(0), u32(1), u32(2)))), _S5.w));
    var _S6 : vec2<u32> = id_0.xy;
    var _S7 : vec4<f32> = textureLoad(all_0, _S6);
    var _S8 : vec2<f32> = select(_S7.zx, vec2<f32>(0.75f), (vec2<u32>(Choice_0.chosen_0) == vec2<u32>(u32(0), u32(1))));
    var _S9 : vec4<f32> = _S7;
    _S9.z = _S8.x;
    _S9.x = _S8.y;
    textureStore(all_0, _S6, _S9);
    var _S10 : vec2<u32> = id_0.xy;
    var _S11 : f32 = textureLoad(all_0, _S10).w;
    lighten_0(&_S11);
    var _S12 : vec4<f32> = textureLoad(all_0, _S10);
    _S12.w = _S11;
    textureStore(all_0, _S10, _S12);
    textureStore(colors_0, id_0.yx, vec4<f32>(vec3<f32>(id_0), 1.0f));
    textureStore(depths_0, id_0.xy, vec4<f32>(1.0f, 0.0f, 0.0f, 1.0f));
}
