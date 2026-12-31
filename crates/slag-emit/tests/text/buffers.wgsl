requires immediate_address_space;

struct Inner_std140_0
{
    a_0 : vec3<f32>,
};

struct Cb_std140_0
{
    weights_0 : array<vec4<f32>, i32(4)>,
    inner_0 : Inner_std140_0,
    tint_0 : vec3<f32>,
    flag_0 : u32,
    last_0 : vec2<f32>,
};

@binding(0) @group(0) var<uniform> cb_0 : Cb_std140_0;

struct Item_std430_0
{
    pos_0 : vec3<f32>,
    id_0 : u32,
    uv_0 : vec2<f32>,
};

@binding(1) @group(0) var<storage, read_write> items_0 : array<Item_std430_0>;

@binding(2) @group(0) var<storage, read> reads_0 : array<u32>;

@binding(3) @group(0) var<storage, read_write> raw_0 : array<u32>;

struct Push_std430_0
{
    offset_0 : vec4<f32>,
};

var<immediate> push_0 : Push_std430_0;

@binding(4) @group(0) var<storage, read> ids_0 : array<u32>;

fn weight_0(i_0 : i32) -> f32
{
    return cb_0.weights_0[i_0].x;
}

@compute
@workgroup_size(8, 1, 1)
fn main_cs()
{
    var _S2 : u32 = vec3<u32>(ids_0[u32(0)], ids_0[u32(1)], ids_0[u32(2)]).x;
    items_0[_S2].pos_0 = items_0[_S2].pos_0 + (cb_0.inner_0.a_0 + cb_0.tint_0);
    items_0[_S2].pos_0.y = weight_0(i32(_S2));
    var _S3 : u32 = reads_0[_S2];
    items_0[_S2].id_0 = _S3;
    var _S4 : u32 = _S2 + u32(1);
    items_0[_S4].pos_0 = items_0[_S2].pos_0;
    items_0[_S4].id_0 = items_0[_S2].id_0;
    items_0[_S4].uv_0 = items_0[_S2].uv_0;
    var _S5 : Item_std430_0 = Item_std430_0(vec3<f32>(1.0f, 2.0f, 3.0f), _S3, vec2<f32>(0.0f));
    var _S6 : u32 = _S2 + u32(2);
    items_0[_S6].pos_0 = _S5.pos_0;
    items_0[_S6].id_0 = _S5.id_0;
    items_0[_S6].uv_0 = _S5.uv_0;
    var _S7 : u32 = raw_0[u32(4)];
    var _S8 : vec3<f32> = vec3<f32>(bitcast<f32>(raw_0[u32(8)]), bitcast<f32>(raw_0[u32(9)]), bitcast<f32>(raw_0[u32(10)])) + vec3<f32>(bitcast<f32>(raw_0[_S7 / u32(4)]));
    raw_0[u32(12)] = bitcast<u32>(_S8.x);
    raw_0[u32(13)] = bitcast<u32>(_S8.y);
    raw_0[u32(14)] = bitcast<u32>(_S8.z);
    raw_0[u32(16)] = _S7;
    var _S9 : vec4<f32> = push_0.offset_0;
    raw_0[u32(20)] = bitcast<u32>(_S9.x);
    raw_0[u32(21)] = bitcast<u32>(_S9.y);
    raw_0[u32(22)] = bitcast<u32>(_S9.z);
    raw_0[u32(23)] = bitcast<u32>(_S9.w);
}
