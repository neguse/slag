// The host says that nobody has to check what the target can do. A fragment shader still has no number of a vertex, whatever its type is.
struct Turned { float4 at : SV_Position; float2x2 number : SV_VertexID; }
struct Nested { float4 at : SV_Position; float number[2][2] : SV_VertexID; }

[shader("fragment")]
float4 turned(Turned v) : SV_Target { return v.number[0][1]; }

[shader("fragment")]
float4 nested(Nested v) : SV_Target { return v.number[0][1]; }
