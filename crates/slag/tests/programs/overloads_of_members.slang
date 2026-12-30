// Which of several members with one name a call reaches when some of them are generic.

struct Shapes
{
    // The last one is what a call reaches when all fit equally well.
    int one<U, let M : int>(U[M] x) { return 1; }
    int one<U, let M : int, let L : int>(vector<U, L>[M] x) { return 2; }
    int other<U, let M : int, let L : int>(vector<U, L>[M] x) { return 2; }
    int other<U, let M : int>(U[M] x) { return 1; }

    // A rank says nothing here.
    [OverloadRank(5)] int ranked<U, let M : int>(U[M] x) { return 1; }
    int ranked<U, let M : int, let L : int>(vector<U, L>[M] x) { return 2; }

    // A better fit wins wherever it stands.
    int fits<U : __BuiltinFloatingPointType, let L : int>(vector<U, L> x) { return 2; }
    int fits<U>(U x) { return 1; }
    int plain(float3 x) { return 1; }
    int plain<U, let L : int>(vector<U, L> x) { return 2; }

    static int shared<U, let M : int>(U[M] x) { return 1; }
    static int shared<U, let M : int, let L : int>(vector<U, L>[M] x) { return 2; }
}
extension Shapes
{
    int added<U, let M : int>(U[M] x) { return 1; }
    int added<U, let M : int, let L : int>(vector<U, L>[M] x) { return 2; }
}

// The last one also wins when only one of the two is generic.
interface INamed { }
extension float : INamed { }
struct Mixed
{
    int first(float x) { return 1; }
    int first<T : INamed>(T x) { return 2; }
    int last<T : INamed>(T x) { return 2; }
    int last(float x) { return 1; }

    // The last one beats the generic one, and then a rank decides between the others.
    [OverloadRank(5)] int around(float x) { return 1; }
    int around<T : INamed>(T x) { return 2; }
    int around(float x, int more = 0) { return 3; }

    __subscript(float x) -> int { get { return 1; } }
    __subscript<T : INamed>(T x) -> int { get { return 2; } }
}

// Functions outside of types: the one with fewer generic parameters.
int free<U, let M : int, let L : int>(vector<U, L>[M] x) { return 2; }
int free<U, let M : int>(U[M] x) { return 1; }
int free2<U, let M : int>(U[M] x) { return 1; }
int free2<U, let M : int, let L : int>(vector<U, L>[M] x) { return 2; }
int free3(float x) { return 1; }
int free3<T : INamed>(T x) { return 2; }

void main()
{
    float3 rows[5];
    rows[0] = 1;
    Shapes s = {};
    printf("one %d, other %d, ranked %d\n", s.one(rows), s.other(rows), s.ranked(rows));
    printf("fits %d, plain %d\n", s.fits(rows[0]), s.plain(rows[0]));
    printf("static %d, added %d\n", Shapes.shared(rows), s.added(rows));
    printf("free %d %d %d\n", free(rows), free2(rows), free3(rows[0].x));
    Mixed m = {};
    float x = rows[0].x;
    printf("first %d, last %d, around %d, subscript %d\n", m.first(x), m.last(x), m.around(x), m[x]);
}
