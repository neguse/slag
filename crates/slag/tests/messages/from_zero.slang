// '(T)0' gives every field its default, so a type that says itself how to make it cannot be made like this.

struct Made { int x; __init() { x = 5; } __init(int k) { x = k; } }
struct Empty { }

void main()
{
    Made a = (Made)0;
    Empty b = Empty(0);
}
