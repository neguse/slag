// Loops that change or test something else than what they started with.
void main()
{
    int j = 0;
    for (int i = 0; i < 4; j++) printf("%d\n", i);
    for (int i = 0; j < 4; i++) printf("%d\n", i);
    for (int i = 0; i < 4; i--) printf("%d\n", i);
    for (int i = 0; i < 4; i += 0) printf("%d\n", i);
    for (int i = 4; i < 4; i++) printf("%d\n", i);
    for (int i = -1; i < 4u; i++) printf("%d\n", i);
    for (uint8_t i = 0; i < 300; i++) printf("%d\n", int(i));
    [MaxIters(9)]
    for (int i = 0; i < 4; i++) printf("%d\n", i);
}
