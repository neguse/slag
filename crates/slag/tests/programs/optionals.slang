// Values that may be missing, and tuples.
Optional<int> find(int values[3], int wanted)
{
    for (int i = 0; i < 3; i++)
        if (values[i] == wanted) return i;
    return none;
}
struct Slot { Optional<int> value; int weight; }
Tuple<int, float> halves(int n) { return makeTuple(n / 2, n / 2.0f); }
void main()
{
    int v[3] = { 4, 5, 6 };
    if (let at = find(v, 6)) printf("at %d\n", at);
    else printf("nowhere\n");
    Optional<int> no = find(v, 7);
    printf("%d %d\n", int(no.hasValue), int(no == none));
    Slot slots[2] = { 1, 2, none, 4 };
    printf("%d %d %d\n", slots[0].value.value, int(slots[1].value.hasValue), slots[1].weight);
    let t = halves(7);
    printf("%d %g\n", t._0, t._1);
    let r = t._1_0;
    printf("%g %d\n", r._0, r._1);
}
