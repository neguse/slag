// A call can give only the fields that are as visible as their struct, so the others do not have to be given.
public struct Number
{
    public int value;
    public __init(int value) { this.value = value; }
}
public struct Held
{
    public int first = 3;
    Number second;
}
public struct Listed
{
    public int first = 4;
    Number second[2];
}
public struct One { public Held held; }
public struct Two
{
    public int number;
    public Held held;
}
public struct Three { public Listed listed; }

void main()
{
    One a = One();
    One b = {};
    Two c = { 5 };
    Two d = Two(6);
    Three e = Three();
    printf("%d %d\n", a.held.first, b.held.first);
    printf("%d %d %d %d\n", c.number, c.held.first, d.number, d.held.first);
    printf("%d\n", e.listed.first);
}
