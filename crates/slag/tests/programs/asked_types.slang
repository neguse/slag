// The types that a program asks for with `is` and `as` can be in values that come from elsewhere, also when the request names none.
interface IShape { float size(); }
struct Square : IShape { float a; float size() { return a * a; } }
struct Circle : IShape { float r; float size() { return 3 * r * r; } }
// Nothing asks for this one.
struct Hidden : IShape { float a; float size() { return -a; } }

void show(uint number)
{
    IShape s = createDynamicObject<IShape, float>(number, 2);
    printf("%d %d %g", s is Circle ? 1 : 0, s is Square ? 1 : 0, s.size());
    if (let c = s as Circle) printf(" r=%g", c.r);
    printf("\n");
}

// What is inside of such a value comes from elsewhere as well.
interface IColor { float red(); }
struct Gray : IColor { float g; float red() { return g; } }
struct Red : IColor { float r; float red() { return r * 2; } }
interface IThing { float size(); }
struct Painted : IThing { float width; IColor color; float size() { return width * color.red(); } }

void paint(uint number)
{
    // The width, the header of the color with the number of its type, and its value.
    float words[6] = { 3, 0, 0, asfloat(number), 0, 7 };
    IThing t = createDynamicObject<IThing, float[6]>(0, words);
    if (let p = t as Painted) printf("%d %d %g\n", p.color is Gray ? 1 : 0, p.color is Red ? 1 : 0, t.size());
}

// All values of this interface come from the program, so only the types that it makes are possible.
interface ISound { float level(); }
struct Bell : ISound { float a; float level() { return a; } }
struct Horn : ISound { float a; float level() { return a * 10; } }
void hear(ISound s) { printf("%d %g\n", s is Horn ? 1 : 0, s.level()); }

// There is no value of this one, so what needs a type for it never runs.
interface INobody { float get(); }
struct Holder
{
    Optional<INobody> inside;
    float get(float other) { if (let x = inside) return x.get(); return other; }
}

void main()
{
    for (uint n = 0; n < 2; n++) show(n);
    for (uint n = 0; n < 2; n++) paint(n);
    hear(Bell(4));
    Holder h = { none };
    printf("%g\n", h.get(5));
}
