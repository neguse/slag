#lang 2026
void two(int a, int b) { }
void both<each T, each U>(Tuple<expand each T> a, Tuple<expand each U> b) where T == int where U == int
{
    expand two(each a, each b);
}
int one<each T>(expand each T a) where T == int { return a; }
[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    both((1, 2), (3, 4));
    both((1, 2, 3), (4, 5));
    one(1);
    one(1, 2);
}
