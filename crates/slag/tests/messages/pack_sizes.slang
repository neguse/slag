struct Outer<each T>
{
    int first<U>() where nonempty(T) { return 1; }
    int second<U>() where countof(T) == 2 { return 1; }
}
int maybe<each T>() where optional nonempty(T) { return 1; }
int maybe_two<each T>() where optional countof(T) == 2 { return 1; }
int no_pack<T>() where countof(T) == 2 { return 1; }
int no_number<each T>() where countof(T) == 2.5 { return 1; }
int not_empty<each T>(expand each T values) where nonempty(T) { return 1; }
int none() { return not_empty(); }
struct Full<each T> where nonempty(T) { int x; }
Full<> nothing;
