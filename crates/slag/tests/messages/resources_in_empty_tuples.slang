// An empty list makes a tuple only when each part has a value that nobody has to give.

Texture2D<float4> grass;

void numbers()
{
    Tuple<int, float3> a = {};
    Tuple<int, Tuple<bool, float>> b[2] = {};
}
void with_an_image()
{
    Tuple<int, Texture2D<float4>> a = {};
    Tuple<int, Texture2D<float4>> b = { 1, grass };
}
void inside_of_another()
{
    Tuple<int, Tuple<SamplerState, int>> a = {};
}
