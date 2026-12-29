// The source gives numbers to values, and the request does not say to which types they belong.
interface IShape { int get(); }
struct Square : IShape { int a; int get() { return a * a; } }
struct Circle : IShape { int r; int get() { return 3 * r * r; } }
interface ISound { int get(); }
struct Bell : ISound { int a; int get() { return a; } }
RWStructuredBuffer<int> output;

[shader("compute")] [numthreads(1, 1, 1)]
void main()
{
    IShape one = createDynamicObject<IShape, int>(1, 5);
    IShape other = createDynamicObject<IShape, int>(7, 5);
    output[0] = one is Square ? one.get() : 0;
    output[1] = other is Circle ? other.get() : 0;
    // There is only one type, so its number is 0 for everybody.
    ISound bell = createDynamicObject<ISound, int>(0, 5);
    output[2] = bell is Bell ? 1 : 0;
}
