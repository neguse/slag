// These extensions ask for something about bigger and bigger types, so that the search comes to its limit.
// The answer for what is in a type must not depend on that. Otherwise the order of the declarations would say which extension counts.
interface IShape { int shape(); }
interface IArea { int area(); }
struct Inner<U> { U u; }
struct Outer<U> { U u; }
extension<U : IArea> Inner<U> : IShape { int shape() { return 1; } }
extension<U : IShape> Outer<U> : IShape { int shape() { return 2; } }
extension<U : IShape> Outer<U> : IArea { int area() { return 3; } }
extension<T : IArea> T : IArea where Outer<T> : IArea { int area() { return 4; } }
extension<T : IArea> T : IArea where Outer<T> : IShape { int area() { return 5; } }
extension<T : IShape> T : IArea { int area() { return 6; } }

struct Thing : IShape { int shape() { return 7; } }

int area<T : IArea>(T t) { return t.area(); }

void main()
{
    Outer<Outer<Inner<Thing>>> three = {};
    Outer<Inner<Outer<Inner<Thing>>>> four = {};
    printf("%d %d\n", area(three), area(four));
}
