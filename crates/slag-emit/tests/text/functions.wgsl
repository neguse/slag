@binding(0) @group(0) var<storage, read_write> out_0 : array<vec4<f32>>;

@binding(1) @group(0) var<storage, read> src_0 : array<vec4<f32>>;

@binding(2) @group(0) var<storage, read> ids_0 : array<u32>;

struct Ray_0
{
    origin_0 : vec3<f32>,
    direction_0 : vec3<f32>,
};

fn read_0(at_0 : u32) -> vec4<f32>
{
    return src_0[at_0];
}

fn half_0(float_0 : f32) -> f32
{
    return float_0 * 0.5f;
}

fn advance_0(ray_0 : ptr<function, Ray_0>, t_0 : f32, hit_0 : ptr<function, bool>) -> f32
{
    var _S1 : vec3<f32> = (*ray_0).origin_0 + (*ray_0).direction_0 * vec3<f32>(t_0);
    (*ray_0).origin_0 = _S1;
    var _S2 : f32 = length(_S1);
    *hit_0 = _S2 > 1.0f;
    return half_0(_S2);
}

fn sum_0(values_0 : array<f32, i32(3)>) -> f32
{
    return values_0[i32(0)] + values_0[i32(1)] + values_0[i32(2)];
}

@compute
@workgroup_size(1, 1, 1)
fn main()
{
    var _S4 : u32 = ids_0[u32(0)];
    var _S5 : vec4<f32> = read_0(_S4);
    var ray_1 : Ray_0 = Ray_0(_S5.xyz, vec3<f32>(0.0f, 0.0f, 1.0f));
    var vec_0 : bool;
    var _S6 : f32 = _S5.w;
    var _S7 : f32 = advance_0(&ray_1, _S6, &vec_0);
    out_0[_S4] = vec4<f32>(ray_1.origin_0, sum_0(array<f32, i32(3)>(select(-1.0f, _S7, vec_0), _S6, _S7)));
}
