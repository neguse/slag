// targets: hlsl spirv
// A ray carries numbers from one shader to another, and no resources.
struct Seen { float4 color; Texture2D image; }
struct Asked { float4 color; Light light; }
struct Light { SamplerState smooth; float power; }
struct Place { float2 at; RWBuffer<uint> counts; }
struct Plain { float4 color; }

[shader("miss")] void sky(inout Seen seen) { seen.color = 1; }
[shader("callable")] void shine(inout Asked asked) { asked.color = asked.light.power; }
[shader("closesthit")] void hit(inout Plain seen, in Place place) { seen.color = place.at.xyxy; }
