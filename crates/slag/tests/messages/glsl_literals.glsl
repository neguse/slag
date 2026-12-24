#version 450
// Numbers without a letter that say which bits an int has.
layout(std430, binding = 0) buffer Out { int words[4]; };
layout(local_size_x = 1) in;
void main()
{
    words[0] = 2147483648;
    words[1] = 3000000000 >> 1;
    words[2] = int(18446744073709551615);
}
