// A function gives the address of its argument away as an error, and no other line of the program takes an address.

void f(inout int v) throws int*
{
    v += 1;
    throw &v;
}
void main()
{
    int own[2] = { 4, 6 };
    do { try f(own[1]); } catch (e : int*) { *e = 9; }
    printf("%d %d\n", own[0], own[1]);
}
