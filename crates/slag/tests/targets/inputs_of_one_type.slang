// Each value has a number of its own, also when two parameters have the same type.

struct Blob
{
    float4 at;
    float size;
};

[shader("vertex")]
float4 mixes(Blob a, Blob b) : SV_Position
{
    return a.at * a.size + b.at * b.size;
}
