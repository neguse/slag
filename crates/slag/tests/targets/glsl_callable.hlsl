struct ForceVarIntoStructTemporarily_t_0
{
    float3 data_1;
};

uint3 get_0()
{
    return DispatchRaysIndex();
}

[shader("callable")]
void main(inout ForceVarIntoStructTemporarily_t_0 data_0)
{
    data_0.data_1 = data_0.data_1 * 2.0f + float3(get_0());
}
