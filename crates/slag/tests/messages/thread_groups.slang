// Groups of threads that cannot be divided as the attribute says.

[DerivativeGroupQuad]
[numthreads(3, 2, 1)]
void odd() { }

[DerivativeGroupLinear]
[numthreads(3, 1, 1)]
void three() { }

[DerivativeGroupQuad]
[DerivativeGroupLinear]
[numthreads(4, 4, 1)]
void both() { }

[DerivativeGroupLinear]
[numthreads(2, 2, 1)]
void fine() { }
