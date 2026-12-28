[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    int two = 'ab';
    int none = '';
    printf("50\% done");
    printf("\x");
    printf("\x1ff");
    printf("\u12");
    printf("\u{41");
    printf("\u{d800}");
}
