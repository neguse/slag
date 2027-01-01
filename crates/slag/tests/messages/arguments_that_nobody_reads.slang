// Upstream ignores some attributes as a whole when they have too many arguments. Of the others it reads the first ones.
static int changing = 1;
struct Lights
{
    float4 first;
    [[vk::offset(64, 1)]] float4 second;
}
[[vk::binding(6, 2, 1)]] ConstantBuffer<Lights> lights;
[[vk::binding(changing, "two", nobody)]] Texture2D image;
[[vk::constant_id(7, "text")]] const int count = 3;
[OverloadRank] float rank(int x) { return x; }
[OverloadRank(1, 2)] float rank(float x) { return x; }

[numthreads(4, 1, 1, 0)] void four() { }
[numthreads(4, 1, 1, "text")] [WaveSize(4, "text")] void named() { }
[WaveSize(4, 5)] void five() { }
[WaveSize(8, 4)] void turned() { }
[WaveSize(4, 8, 64)] void best() { }
[WaveSize(4, changing)] void late() { }
[WaveSize(5, 8)] void first() { }

// The number of a size names no function either, but upstream overlooks only that one.
[ForwardDerivative(sizeof(int))] float once(float x) { return x; }
[ForwardDerivative(4)] float twice(float x) { return x; }

// A sign belongs to a number, and everything else is a calculation.
[maxtessfactor(-~63)] [[vk::spirv_instruction(+13)]] float a(float x);
[maxtessfactor(63 + 1)] [[vk::spirv_instruction(12 + 1)]] float b(float x);
