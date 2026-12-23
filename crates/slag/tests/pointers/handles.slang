// The address of a parameter that names a buffer. `validate.py` does not find this file, because not every target can compile it.

struct Light
{
    float3 color;
    float power;
}

ConstantBuffer<Light> sun;
ConstantBuffer<Light> moon;
RWStructuredBuffer<float> result;

float power(ConstantBuffer<Light> light)
{
    ConstantBuffer<Light>* same = __getAddress(light);
    return (*same).power;
}

[numthreads(1, 1, 1)]
void compute_main()
{
    result[0] = power(sun) + power(moon);
}
