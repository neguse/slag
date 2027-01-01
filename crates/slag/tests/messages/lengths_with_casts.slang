// A length that the pipeline sets is another one when the program converts it on the way.
[vk::constant_id(0)] const int count = 2;
void take(float values[32 / count]) { }

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    float flag[32 / (bool)count];
    take(flag);
    float negated[32 / !count];
    take(negated);
}
