// Types and variables inside of a function have code of their own, which is checked although nobody uses it.
void main()
{
    struct Pair { int first() { return nothing; } int second = other; }
    static const int WIDTH = missing;
    static int kept = lost;
    // Only the function itself is wrong here.
    static int inner() { return gone; }
}
