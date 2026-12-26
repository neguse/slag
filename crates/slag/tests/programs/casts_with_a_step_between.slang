// A cast may leave out one conversion of its value, and where nothing takes the value it is the start of a list.
struct Own { float v; }
struct Made { float v; __init(float x) { v = x + 0.5; } }
struct FromOwn { float v; __init(Own a) { v = a.v + 10; } }
struct FromMade { float v; __init(Made a, int b = 2) { v = a.v + b + 50; } }
struct FromMany { float v; __init(FromOwn a) { v = a.v + 60; } }
struct HoldsOwn { Own a; }
struct HoldsMade { Made a; float b = 7; }
struct Outer { FromOwn a; }
enum Kind { First, Second, Third }
struct HoldsKind { Kind k; }
struct MadeOfKind { int v; __init(Kind k) { v = int(k) + 40; } }
struct Named { HoldsKind k; int b; }
struct Ping { float v; __init(Pong x) { v = 1; } __init(float x) { v = x + 1; } }
struct Pong { float v; __init(Ping x) { v = 2; } __init(float x) { v = x + 2; } }

struct Pair { float a; float b; }
struct Three { Pair p; float c; }
struct Four { Three t; float d; }
struct Wide { float3 v; }
struct Wider { Wide v; float w; }
struct Listed { float o[2]; }
struct ListedOwn { Own o[2]; float z; }
struct Grid { float2x2 m; }

void main()
{
    float x = 1.25;
    int i = 2;
    Own own = { 2.5 };
    printf("%f %f %f\n", FromOwn(x).v, ((FromOwn)x).v, FromOwn(1.0).v);
    printf("%f %f %f\n", FromMade(x).v, FromMany(own).v, Outer(own).a.v);
    printf("%f %f %f\n", HoldsOwn(x).a.v, HoldsMade(x).a.v, HoldsMade(x).b);
    printf("%d %d %d\n", int(HoldsKind(Kind.Third).k), int(Named(Kind.Third).k.k), Named(Kind.Third).b);
    printf("%d %d %d\n", int(HoldsKind(i).k), int(HoldsKind(1).k), MadeOfKind(i).v);
    printf("%f %f\n", Ping(x).v, Pong(i).v);

    Wide wide = Wide(x);
    printf("%f %f %f\n", wide.v.x, wide.v.y, wide.v.z);
    Wider wider = Wider(x);
    printf("%f %f %f %f\n", wider.v.v.x, wider.v.v.y, wider.v.v.z, wider.w);
    wider = Wider(float3(1, 2, 3));
    printf("%f %f %f %f\n", wider.v.v.x, wider.v.v.y, wider.v.v.z, wider.w);
    Three three = Three(x);
    printf("%f %f %f\n", three.p.a, three.p.b, three.c);
    Four four = Four(x);
    printf("%f %f %f %f\n", four.t.p.a, four.t.p.b, four.t.c, four.d);
    Listed listed = Listed(x);
    ListedOwn several = ListedOwn(own);
    printf("%f %f %f %f %f\n", listed.o[0], listed.o[1], several.o[0].v, several.o[1].v, several.z);
    Grid grid = Grid(x);
    printf("%f %f %f %f\n", grid.m[0][0], grid.m[0][1], grid.m[1][0], grid.m[1][1]);
    grid = Grid(float2(4, 5));
    printf("%f %f %f %f\n", grid.m[0][0], grid.m[0][1], grid.m[1][0], grid.m[1][1]);
}
