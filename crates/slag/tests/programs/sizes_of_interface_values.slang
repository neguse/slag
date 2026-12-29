// A value of an interface has a header of 16 bytes and room for what is inside, and the interface says how much, whatever the program puts there.
interface IShape { int area(); }
struct Square : IShape { int side; int area() { return side * side; } }
[anyValueSize(24)]
interface ISolid { int volume(); }
struct Cube : ISolid { int sides[6]; int volume() { return sides[0] * sides[1] * sides[2]; } }
struct Held { int16_t tag; IShape shape; bool last; }
// A search for hits takes no memory.
struct Search { RayQuery<RAY_FLAG_NONE> rays; bool found; }

int size<T>() { return sizeof(T); }
int align<T>() { return alignof(T); }

void main()
{
    IShape shape = Square(3);
    ISolid solid = Cube({ 2, 3, 4, 5, 6, 7 });
    printf("%d %d %d %d\n", sizeof(IShape), alignof(IShape), sizeof(shape), sizeof(IShape[3]));
    printf("%d %d %d %d\n", sizeof(ISolid), alignof(ISolid), sizeof(solid), sizeof(Optional<ISolid>));
    printf("%d %d %d %d\n", sizeof(Held), alignof(Held), size<Held>(), align<Held>());
    printf("%d %d\n", sizeof(Held, Std430DataLayout), alignof(Held, Std430DataLayout));
    printf("%d %d\n", sizeof(Held, Std140DataLayout), alignof(Held, Std140DataLayout));
    printf("%d %d %d\n", sizeof(Search), alignof(Search), sizeof(RayQuery<RAY_FLAG_NONE>[4]));
    printf("%d %d\n", shape.area(), solid.volume());
}
