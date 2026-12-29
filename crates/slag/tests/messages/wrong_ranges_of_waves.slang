// targets: hlsl
// The numbers are the fewest lanes, the most lanes, and the best number for the shader.

[shader("compute")]
[numthreads(64, 1, 1)]
[WaveSize(64, 8)]
void turned() {}

[shader("compute")]
[numthreads(64, 1, 1)]
[WaveSize(8, 24)]
void crooked() {}

[shader("compute")]
[numthreads(64, 1, 1)]
[WaveSize(8, 16, 32)]
void outside() {}

[shader("compute")]
[numthreads(64, 1, 1)]
[WaveSize(8, 16, 16, 16)]
void longer() {}
