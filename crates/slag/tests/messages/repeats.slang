// Names that are declared more than once.
int plain(int a);
int plain(int a) { return a; }
int plain(int b) { return b + 1; }
int changed(int a);
float changed(int a) { return a; }
void both(out int a) { a = 1; }
void both(inout int a) { a = 2; }
struct Pair { int x; float x; }
struct Pair { int y; }
typedef int Word;
typedef uint Word;
enum Color { Red, Green, Red }
static int count;
static float count;
int same;
void same() {}
void twice(int a, float a) {}
T most<T, let T : int>(T a) { return a; }
// The name of a buffer may be that of anything else, but not that of another buffer.
cbuffer Pair { float left; }
tbuffer Pair { float right; } both_;

// These have been accepted for a long time.
static const int size = 1;
cbuffer Settings { int size; }
static const int first = 1;
let first = 2;
[UnscopedEnum] enum Mode { Mode, Other }

void main()
{
    int a = 1;
    int a = 2;
    let b = 1;
    let b = 2;
    { int a = 3; }
}
