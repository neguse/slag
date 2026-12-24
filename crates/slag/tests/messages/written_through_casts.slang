void number(out float x) { x = 1.0; }
void raise(inout uint x) { x += 1; }
void place(__ref float x) { x = 1.0; }

void main()
{
    int i = 0;
    number(i);
    raise(i);
    place(i);
    raise(i + 1);
}
