// A library function promises more types than there are instructions for.
RWStructuredBuffer<float> result;
Texture2D image;
cbuffer Given { float number; half small; }

[shader("compute")]
[numthreads(1, 1, 1)]
void compute()
{
    result[0] = bitfieldInsert(small, small, 1, 2);
    result[1] = bitfieldExtract(number, 1, 2);
    let both = __makeCombinedTextureSampler(image, 1);
    vector<float, 0> none = {};
    result[2] = dot(none, none);
    result[3] = WaveActiveAllEqual(none) ? 1 : 0;
}
