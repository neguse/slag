struct Blob_0
{
    float4 at_0 : _SLANG_ATTR;
    float size_0 : _SLANG_ATTR1;
};

struct Blob_1
{
    float4 at_1 : _SLANG_ATTR2;
    float size_1 : _SLANG_ATTR3;
};

float4 mixes(Blob_0 a_0, Blob_1 b_0) : SV_Position
{
    return a_0.at_0 * a_0.size_0 + b_0.at_1 * b_0.size_1;
}
