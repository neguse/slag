// An enum takes one value from a list, and a number only in a cast.
enum Kind { First, Second = 5 }

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    Kind number = { 5 };
    Kind two = { Kind.First, Kind.Second };
    Kind cast = (Kind){ 1, 2 };
    Kind deep = { { 1 } };
    int several = { 1, 2 };
}
