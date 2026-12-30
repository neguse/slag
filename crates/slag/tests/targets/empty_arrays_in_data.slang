// Arrays without elements next to numbers. They take no place between two stages and none in a buffer, and reading one gives nothing that counts.

static const int COUNT = 0;

struct Light
{
    float near[COUNT];
    float far;
};

struct Settings
{
    float4 many[8];
    float some[COUNT];
    Light lights[2];

    float strength(uint i) { return many[i].x + (i < COUNT ? some[i] + lights[i].near[i] : 0); }
};

struct Corner
{
    float4 place : SV_Position;
    float3 normals[2][COUNT];
    Light lights[2];
    float2 at[COUNT];
    float share;
};

ConstantBuffer<Settings> settings;

[shader("vertex")]
Corner corner(uint id : SV_VertexID)
{
    Corner c = {};
    c.place = settings.many[id];
    c.share = settings.strength(id);
    return c;
}

[shader("fragment")]
float4 colour(Corner c) : SV_Target
{
    return c.share + c.lights[1].far;
}
