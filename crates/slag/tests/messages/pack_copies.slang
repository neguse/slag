#lang 2026

// The copies that nested 'expand' make multiply.

int sum<each T>(int x, expand each T rest) where T == int
{
    int s = x;
    expand s += (int)each rest;
    return s;
}

int many<each A>(Tuple<expand each A> a) where A == int
{
    return sum(0, expand sum((int)each a, expand sum((int)each a, expand sum((int)each a, expand sum((int)each a, expand (int)each a)))));
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    printf("%d\n", many((1, 2, 3)));
    printf("%d\n", many((1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12)));
}
