// targets: metal
struct Hit { float4 color; }
[shader("miss")]
void sky(inout Hit hit) { hit.color = 0; }
