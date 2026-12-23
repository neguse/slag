#lang 2026

import slang.functional;

float halved(int x) { return x / 2.0; }
int sum<let N : int>(int a[N]) { int s = 0; for (int i = 0; i < N; i++) s += a[i]; return s; }
struct Scale : IFunc<int, int> { int by; int operator()(int x) { return x * by; } }

// Nothing says here how long the array is.
T first<T, let N : int>(Array<T, N> a) { return a.map((T x) => x)[0]; }

void main()
{
    int k = 10;
    int a[4] = { 1, 2, 3, 4 };
    let b = a.map((int x) => x * k);
    let c = a.map(halved);
    Scale s = { 3 };
    printf("%d %d %f %d\n", sum(b), b[3], c[2], sum(a.map(s)));

    let d = Array<int, 3>.generate((int i) => i * i + k);
    Array<int, 5> e = Array<int, 5>((int i) => i);
    printf("%d %d %d %d\n", d[0], d[2], sum(e), first(a));

    // The order of the calls is that of the elements.
    let v = int3(1, 2, 3).map((int x) => x + 0.5);
    let w = float2.generate((int i) => float(i + k));
    let u = int4((int i) => 3 - i);
    printf("%f %f %f %f %d %d\n", v.x, v.z, w.x, w.y, u.x, u.w);

    let m = int2x3.generate((int row, int column) => row * 10 + column);
    let n = m.map((int x) => x * 2.0);
    let o = m.map(halved);
    printf("%d %d %f %f\n", m[1][2], m[0].z, n[1][1], o[1][0]);
    let p = int2x2((int row, int column) => row - column);
    printf("%d %d\n", p[1][0], p[0][1]);
}
