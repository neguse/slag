#lang 2026

int next(int x) { return x + 1; }
int none() { return 1; }
float next2(float x) { return x; }
int over(int x) { return x; }
float over(float x) { return x; }
T same<T>(T x) { return x; }
struct S { int k; int method(int x) { return x + k; } }

int apply(functype(int) -> int f, int x) { return f(x); }

// A function type cannot say how an argument is passed.
void changes(functype(inout int) -> void f) {}

int wrongCalls(functype(int) -> int f) { return f(1, 2) + f() + f("a"); }

void test(S s)
{
    apply(none, 1);
    apply(next2, 1);
    apply(3, 1);
    apply(same, 1);
    apply(s.method, 1);
    let unclear = over;

    // Only the function that has the parameter can call it.
    let f = next;
    f(1);

    // Which function `g` is depends on how often the loop runs.
    functype(int) -> int g = next;
    for (int i = 0; i < 3; i++) { apply(g, i); g = same<int>; }

    // Nothing would tell a generic function which function it has.
    kept(next);
    makeTuple(next, 1);
}
int kept<T>(T x) { return 1; }
