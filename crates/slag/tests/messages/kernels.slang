// Functions that a host starts on CUDA.

[CudaKernel]
float sum(float* values) { return values[0]; }

[CudaKernel]
[Differentiable]
void scale(float factor, no_diff float offset, float2 size, int count) { }

[CudaKernel]
void fine(float* values, int count) { }
