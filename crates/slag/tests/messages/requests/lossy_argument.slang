// The host writes an argument that has another type than the parameter.
struct Payload { float3 color; }

[shader("miss")]
void sky<let brightness : int>(inout Payload p) { p.color = brightness; }
