interface I0 { }
interface I1 { }
interface I2 { }
struct Plain { int x; }

T kept<T : I0>(T x) { return x; }
T kept<T : I1>(T x) { return x; }
void by_interface(Plain p) { kept(p); }

int only<T>(T x) where T == int { return 0; }
int only<T>(T x) where T == float { return 0; }
void by_type(Plain p) { only(p); }

int pick(int2 a, int b) { return 0; }
int pick(int3 a, int b) { return 0; }
int pick(int4 a, int b) { return 0; }
int pick(float2x2 a, int b) { return 0; }
int pick(float3x3 a, int b) { return 0; }
int pick(float4x4 a, int b) { return 0; }
int pick(Texture2D a, int b) { return 0; }
int pick(SamplerState a, int b) { return 0; }
int pick(Plain a, int b) { return 0; }
int pick(int a[2], int b) { return 0; }
int pick(int a[3], int b) { return 0; }
int pick(int a[4], int b) { return 0; }
void by_shape(String s) { pick(s, 1); }
