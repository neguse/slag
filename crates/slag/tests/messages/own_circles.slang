// Declarations that can only be understood when they are understood already. Each circle is reported once, and nothing that follows from it.
enum Turn { Left = Right, Right = Left }
static const int FIRST = SECOND + 1;
static const int SECOND = THIRD;
static const int THIRD = FIRST;
static const int SELF = SELF;
static const let UNTYPED = OTHER;
static const let OTHER = UNTYPED;
typedef Later Sooner;
typedef Sooner Later;
struct Up : Down { int x; }
struct Down : Up { int y; }

interface INear : IFar { int near(); }
interface IFar : INear { int far(); }

// A constant has one value, and no steps that lead to it.
struct Factorial<let N : int> { static const int value = N <= 1 ? 1 : N * Factorial<N - 1>::value; }

// The bases are read from the left to the right.
interface ISum { int sum(); }
interface IPair<T> where T : ISum { }
struct Early : IPair<Early>, ISum { int sum() { return 1; } }
struct Late : ISum, IPair<Late> { int sum() { return 1; } }

int lengths()
{
    int a[FIRST];
    int b[SELF + 1];
    int c[Factorial<4>::value];
    return a[0] + b[0] + c[0];
}
