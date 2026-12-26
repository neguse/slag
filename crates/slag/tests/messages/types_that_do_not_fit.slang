// targets: spirv hlsl
// A value that the hardware has once cannot fill several places.

struct Repeated
{
    float4 places[2] : SV_Position;
};
struct Pair
{
    float4 one;
    float4 other;
};
struct Doubled
{
    Pair places : SV_Position;
};
struct Turned
{
    float4x4 places : SV_Position;
};
struct Single
{
    float4 place;
};
struct Nested
{
    Single place : SV_Position;
};
struct Right
{
    float4 place : SV_Position;
};

[shader("geometry")]
[maxvertexcount(1)]
void repeat(triangle Repeated from[3], inout PointStream<Right> to)
{
    to.Append({ from[0].places[1] });
}

[shader("geometry")]
[maxvertexcount(1)]
void double_it(triangle Doubled from[3], inout PointStream<Right> to)
{
    to.Append({ from[0].places.other });
}

[shader("geometry")]
[maxvertexcount(1)]
void turn(triangle Turned from[3], inout PointStream<Right> to)
{
    to.Append({ from[0].places[1] });
}

[shader("geometry")]
[maxvertexcount(1)]
void keep(triangle Nested from[3], inout PointStream<Right> to)
{
    to.Append({ from[0].place.place });
}
