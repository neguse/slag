// Targets without a stack cannot run functions that call each other.
RWStructuredBuffer<int> result;
int even(int n) { return n == 0 ? 1 : odd(n - 1); }
int odd(int n) { return n == 0 ? 0 : even(n - 1); }
int down(int n) { return n < 1 ? 0 : down(n - 1) + 1; }

[shader("compute")] [numthreads(1, 1, 1)]
void a() { result[0] = even(4); }

[shader("compute")] [numthreads(1, 1, 1)]
void b() { result[0] = down(4) + odd(3); }
