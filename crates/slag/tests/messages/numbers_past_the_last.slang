// targets: spirv hlsl
// Each value takes the number after the one before, and there is none after 4294967295.
struct Pair { float4 a; float4 b; }
struct Colors { Pair both : SV_Target4294967295; float4 first : SV_Target0; }
struct Rows { float2x2 rows : COLOR4294967295; float4 first : COLOR0; }

// The last number itself is one like any other.
struct Last { float4 last : COLOR4294967295; float4 first : COLOR0; }

[shader("pixel")]
Colors colors(float4 v : V)
{
    Colors c;
    c.both.a = v;
    c.both.b = v + 1;
    c.first = v + 2;
    return c;
}

[shader("pixel")]
float4 rows(Rows r) : SV_Target { return r.rows[0].xyxy + r.rows[1].xyxy + r.first; }

[shader("pixel")]
float4 last(Last l) : SV_Target { return l.last + l.first; }
