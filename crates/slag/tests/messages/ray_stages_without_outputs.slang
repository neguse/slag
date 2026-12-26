[shader("intersection")]
void writes(out float3 place : PLACE) { place = 1; }

[shader("raygeneration")]
float4 look() : COLOR { return 1; }
