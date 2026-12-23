// Lists for structs that say more about themselves than what they consist of.

struct Made { int x; __init(int a) { x = a; } }
struct FromMade : Made { int y; }
struct Plain { float3 a; }
struct FromPlain : Plain { float b; }
struct Textured { Texture2D t; float3 c; float d; }
struct Holder { FromMade f; int e = 2; }
struct Hidden { float3 a; private static const int N = 3; float b; }

Texture2D tex;

void take(Textured t) { }

void main()
{
    // Nobody says what the constructor of the base gets.
    FromMade f1 = { 1, 2 };
    FromMade f2 = FromMade(1);
    FromMade f3 = {};
    Holder h = {};

    // These are only made as a call makes them.
    FromPlain p1 = { 1, 2 };
    FromPlain p2 = { 1, 2, 3, 4 };
    Hidden n1 = { 1, 2 };
    Hidden n2 = { 1, 2, 3, 4 };
    Textured t1 = { tex };
    Textured t2 = { tex, 1, 2, 3, 4 };

    // Nothing is an empty value of a texture.
    Textured t3 = {};
    Textured t4 = Textured();
    take({});
}
