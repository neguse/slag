// What a parameter gets without an argument can come from the object that the method belongs to.

struct Counter
{
    int count;
    int current() { return count; }
    [mutating] int next() { count++; return count; }

    int byName(int value = current()) { return value; }
    int byThis(int value = this.count * 10) { return value; }
    int byBoth(int first, int second = count + 1) { return first * 100 + second; }
}

struct Boxed<T : IInteger>
{
    T value;
    T orElse(bool wanted, T other = value) { return wanted ? value : other; }
}

interface INamed { int id(int offset = 5); }
struct Named : INamed
{
    int own;
    int id(int offset = 5) { return own + offset; }
}

void main()
{
    Counter a = { 3 };
    printf("%d %d %d\n", a.byName(), a.byThis(), a.byBoth(2));
    a.next();
    printf("%d %d %d\n", a.byName(), a.byThis(), a.byName(9));
    Boxed<int> b = { 7 };
    printf("%d %d\n", b.orElse(false), b.orElse(false, 8));
    Named n = { 1 };
    printf("%d\n", n.id());
}
