groupshared float2 pair;
groupshared float numbers[4];

[Differentiable]
float store(float x)
{
    pair.x = x;
    numbers[1] = x;
    return x * x;
}
