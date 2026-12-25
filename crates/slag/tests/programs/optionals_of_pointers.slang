// An optional of a pointer is as large as the pointer. Around another optional there is a flag.
int number = 5;
void say(Optional<Optional<int*>> v)
{
    if (v.hasValue)
        printf("outer %d\n", v.value.hasValue ? *v.value.value : -1);
    else
        printf("nothing\n");
}
struct Holder { int a; Optional<int*> p; int b; };
void change(inout Optional<int*> p, int* to) { p = to; }
Optional<T*> pass<T>(Optional<T*> p) { return p; }
void main()
{
    int x = 7;
    Optional<int*> none1 = none;
    Optional<int*> some = &x;
    Optional<Optional<int*>> a = none;
    say(a);
    a = none1;
    say(a);
    a = some;
    say(a);
    Holder h = { 1, none, 2 };
    printf("%d %d\n", int(h.p.hasValue), h.b);
    change(h.p, &x);
    printf("%d %d %d\n", int(h.p.hasValue), *h.p.value, h.b);
    Holder hs[3] = { h, { 3, &x, 4 }, {} };
    printf("%d %d %d\n", int(hs[0].p != none), int(hs[1].p != none), int(hs[2].p == none));
    let back = pass<int>(hs[1].p);
    if (let q = back) { *q += 1; }
    printf("%d\n", x);
    Tuple<Optional<int*>, int> t = makeTuple(some, 3);
    printf("%d %d\n", *t._0.value, t._1);
    printf("%d %d\n", sizeof(Optional<int*>), sizeof(Holder));
}
