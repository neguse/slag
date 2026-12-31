// An extension can take the number of a type as another type. It is for the types whose number stays the same.
interface INamed { int name(); }
struct Level<let N : int> { int x; }

extension<let N : bool> Level<N> : INamed { int name() { return N ? 100 : 200; } }
extension<let N : bool> Level<N> { int size() { return N ? 10 : 20; } }
extension<let N : int> Level<N> { int size() { return N * 1000; } }
extension<let N : int8_t> Level<N> { int small() { return N * 2; } }

int read<T : INamed>(T t) { return t.name(); }

void main()
{
    Level<0> none = { 1 };
    Level<1> one = { 2 };
    Level<7> seven = { 3 };
    printf("%d %d\n", read(none), read(one));
    printf("%d %d\n", seven.size(), Level<300>().size());
    printf("%d %d\n", one.small(), seven.small());
}
