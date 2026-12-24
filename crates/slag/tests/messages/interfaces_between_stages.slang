// targets: spirv
interface IColor { float4 color(); }
struct Red : IColor { float4 color() { return float4(1, 0, 0, 1); } }

[shader("fragment")]
float4 array_in(IColor colors[2] : COLORS) : SV_Target { return colors[0].color(); }

[shader("fragment")]
float4 optional_in(Optional<IColor> color : COLOR) : SV_Target { return float4(0); }

[shader("vertex")]
Optional<IColor> optional_out() : COLOR { return none; }
