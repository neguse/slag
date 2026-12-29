struct Pixel { Texture2D image; }

[shader("fragment")]
Pixel resources() { return {}; }

[shader("fragment")]
float4[2] colors() : SV_Target { float4 both[2]; both[0] = 0; both[1] = 1; return both; }

[shader("compute")] [numthreads(1, 1, 1)]
void any<T>() { }

[shader("compute")] [numthreads(N, 1, 1)]
void many<let N : int, T>() { }

[shader("compute")] [numthreads(1, 1, 1)]
void failing() throws int { throw 1; }

[shader("fragment")]
float4 referring(__ref float4 color) : SV_Target { return color; }
