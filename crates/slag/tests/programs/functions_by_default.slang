// A lambda can be the function that a parameter takes by default. It belongs to the function that waits for it.

int plain(functype(int) -> int y = (int k) => k + 1) { return y(1); }
int beside(functype(int) -> int y = ((int k) => k + 2)) { let h = (int a) => a + 1; return y(h(1)); }
int both(functype(int) -> int y = (int k) => k + 1, functype(int) -> int z = (int k) => k * 10) { return z(y(1)); }
int generic<let N : int>(functype(int) -> int y = (int k) => k + N) { return y(1); }
int inner(functype(int) -> int y = (int k) => plain() + plain((int j) => j * 30) + k) { return y(1); }

struct Number
{
    int value;
    int changed(functype(int) -> int y = (int k) => k + 5) { return y(value); }
    static int all(int a, functype(int) -> int y = (int k) => k * 5) { return y(a); }
}
struct Times<let N : int> { int own(functype(int) -> int y = (int k) => k * N) { return y(N); } }

void main()
{
    printf("%d %d %d %d %d\n", plain(), beside(), both(), generic<4>(), inner());
    printf("%d %d %d\n", Number(3).changed(), Number.all(2), Times<3>().own());
    printf("%d %d %d\n", plain((int k) => k * 7), both((int k) => k), both((int k) => k, (int k) => k - 1));
}
