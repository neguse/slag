// What stands in the parentheses of a loop.
void main()
{
    int i;
    for (i = 0, i < 3; i++) { }
    for (int j = 0; j < 3) { }
    for ({ int k = 1; }; ; ) { break; }
    for (int l = 0; l < 3; l++; l++) { }
    while () { }
    do { i++; } while (i < 3)
    i = 1;
}
