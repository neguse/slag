// targets: hlsl
// Nothing outside of bodies can wait for a lambda. What a lambda declares there is checked like the code of a function.

[shader("compute")]
[numthreads((() => 1)(), 1, 1)]
void sized()
{
    int c = 1;
    let f = (int x, int y) => x + y + c;
    f(3, 4);
}

static int first = ((int x, int x) => 1)(1, 2);

int second(int y = (() => { struct Size { int width; float width; }; return 1; })())
{
    let f = (int x) => x + y;
    return f(1);
}

struct Point
{
    int x = (() => { struct Size { int width; int operator-(int by) { return width; } }; return 1; })();
}

// The name of a function can be a whole expression, which is read by itself.
struct Corner
{
    float4 place : SV_Position;
}

static Point origin;

[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(3)]
[patchconstantfunc("(() => 3)")]
Corner third(InputPatch<Corner, 3> from, uint i : SV_OutputControlPointID)
{
    return from[i];
}

[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(3)]
[patchconstantfunc("(() => (() => (() => 3)())())")]
Corner fourth(InputPatch<Corner, 3> from, uint i : SV_OutputControlPointID)
{
    struct Inner
    {
        int y;

        // Whether this compares shows only when the type is known, and then the text is read again.
        [domain("tri")]
        [patchconstantfunc("origin.x<3>(1)")]
        int more() { return y; }
    };
    return from[i];
}
