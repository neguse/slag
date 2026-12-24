// Types of which a list and a call make no value.
interface IShape { }
struct Disc : IShape { int radius; }
struct Hidden { private int secret; }
struct Partly { private int secret; int shown; }
struct Asks { int sum; __init(int a, int b) { sum = a + b; } }
struct Twice { int a; __init() { a = 1; } __init(int b = 2) { a = b; } }
struct Wide { float4 v; int x; }
struct Shared { Atomic<int> hits; int n; }
struct Later { int a; }
extension Later { __init(int x) { a = x; } }
void main()
{
    Texture2D texture = {};
    Hidden hidden = {};
    Hidden made = Hidden(1);
    Partly partly = { 1, 2 };
    Asks asks = {};
    Asks many = { 1, 2, 3 };
    Twice twice = {};
    Twice again;
    IShape shape = {};
    IShape number = { 1 };
    DifferentialPair<float> pair = {};
    int text = { Disc(1) };

    // A vector fills a vector, but no part of one.
    float2 half = 1;
    Wide wide = { half, half, 1 };
    float4 rows[2] = { half, half, 1, 2, 3, 4 };
    float4 row = { half, 1, 2 };

    // A number starts an atomic one, and constructors from extensions leave the empty list as it is.
    Shared shared = { 1, 2 };
    Later later = {};
    Later sooner = { 1 };
}
