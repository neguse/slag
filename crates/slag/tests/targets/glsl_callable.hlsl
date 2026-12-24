struct ForceVarIntoStructTemporarily_t_0
{
    float3 data_1;
};

[shader("callable")]
void main(inout ForceVarIntoStructTemporarily_t_0 data_0)
{
    data_0.data_1 = data_0.data_1 * 2.0f + float3(DispatchRaysIndex());
}
