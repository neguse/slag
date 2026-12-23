// Which stages see the fields of a payload.

[raypayload] struct Partial { float4 color; float reach : read(caller) : write(miss); };
[raypayload] struct Unknown { float reach : read(anyht, caller) : write(vertex); };
struct Plain { float4 color; };

[shader("miss")] void none(inout Partial p) { p.reach = 1; }
[shader("closesthit")] void other(inout Unknown p, float2 at) { p.reach = at.x; }
[shader("miss")] void plain(inout Plain p) { p.color = 1; }
