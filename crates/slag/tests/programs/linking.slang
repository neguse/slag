// Modules that leave types, constants and functions to each other.
import shapes;
import parts;

int check<T : INamed>(T t) { return t.name() * 1000 + T.parts; }
int viaValue(IShape s) { return s.id(); }

void main()
{
    Shape s = makeShape();
    printf("%f\n", total(s));
    s.width = 10;
    printf("%f %f %f\n", s.width, s[2], s.area(3));
    printf("%d\n", check(s));
    int counts[Shape.parts];
    counts[3] = 4;
    printf("%d %d\n", counts[3], Shape.id());
    printf("%d %d\n", Pair<float, 4>.parts, Pair<int, 2>.id());
    Pair<int, 2> p = {};
    printf("%d %d\n", viaValue(s), viaValue(p));
    printf("%d %f\n", pick(1, 2), pick(0.25, 0.5));
    printf("%d %d %u\n", half(), settings.mode == settings.Mode.Slow ? 100 : 200, settings.mask);

    // What a user leaves out comes from the declaration that the user sees.
    Config c = {4};
    printf("%d %d %d\n", c.sum(), Config.size, c.twice);
    Config d = {};
    printf("%d %f %d\n", d.a, d.b, d.sum());
    Config e = makeConfig();
    printf("%d %f\n", e.a, e.b);
    Counter f = Counter(4);
    printf("%d %f %d\n", f.start, f.step, f.get());
    Holder h = {};
    h.cells[settings.count - 1] = 8;
    printf("%d %f %d\n", h.inner.a, h.inner.b, h.cells[2]);
    printf("%d %d\n", add(2), seven());
}
