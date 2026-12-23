interface A { int a(); }
struct S : A { int a() { return 1; } }
typealias Both = A & int;
int f<T : int>(T t) { return 1; }
int g<T>(T t) where T : S { return 1; }
int h<T : A & S>(T t) { return t.a(); }
int combined<T : A & IDefaultInitializable>(T t) { return t.a(); }
typealias Named = A & IArray<int>;
int named<T : Named>(T t) { return t.a(); }
void main() { combined(S()); named(S()); named(2); }
