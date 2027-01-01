// The number of threads has 32 bits without a sign, whatever the type of the expression.
[numthreads(3000000000, 1u - 4, 0x80000000)] void large() { }
[numthreads(4294967295, ~0u, 1)] void largest() { }
[numthreads(4294967297, 1, 1)] void beyond() { }
[numthreads(1, 4294967296, 1)] void nobody() { }
[numthreads(1, 1, -3000000000)] void negative() { }
[numthreads(1, ~0, 1)] void signed() { }
