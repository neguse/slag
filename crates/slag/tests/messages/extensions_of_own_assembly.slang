// targets: spirv-1.2
// An extension that the program names itself asks for a version as well.
RWStructuredBuffer<float> found;

[shader("compute")]
[numthreads(1, 1, 1)]
void run()
{
    spirv_asm { OpExtension "SPV_KHR_vulkan_memory_model"; };
    found[0] = 1;
}
