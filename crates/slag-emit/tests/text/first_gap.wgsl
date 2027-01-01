struct Inner_std140_0
{
    @size(16) @align(16) pad_1 : u32,
    in_0 : vec2<f32>,
};

struct Block_std140_0
{
    @size(16) @align(16) pad_0 : u32,
    first_0 : vec2<f32>,
    @size(40) @align(16) inner_0 : Inner_std140_0,
    last_0 : vec2<f32>,
};

@binding(0) @group(0) var<uniform> block_0 : Block_std140_0;

struct Item_std430_0
{
    @align(8) pad_2 : u32,
    @size(12) one_0 : f32,
    two_0 : vec2<f32>,
};

@binding(1) @group(0) var<storage, read_write> items_0 : array<Item_std430_0>;

@compute
@workgroup_size(1, 1, 1)
fn main_cs()
{
    items_0[u32(3)].one_0 = block_0.first_0.x;
    items_0[u32(3)].two_0 = block_0.inner_0.in_0 + block_0.last_0;
}
