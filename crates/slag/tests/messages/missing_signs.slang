// Something is missing at the end of a line, or stands where nothing expects it.
typealias Number = float
[numthreads(1, 1, 1)]
void after() { }
int total(
{
    return 1;
}
case Lost = 1;
Texture2D picture <string name = "wood"; int order = 3;>;
struct Vec { float2 v; Vec operator +(Vec other) { return this; } }
int main()
{
    int count = 1
    count += 2;
    if (struct Point { int x; }) { }
    float2 v = float2(1
        2);
    outer: for (int i = 0; i < 3; i++)
        for (int j = 0; j < 3; j++)
        {
            if (j == 1) continue outer;
            count += j;
        }
    block: { count = 2; break block; }
    int empty = ();
    return count;
