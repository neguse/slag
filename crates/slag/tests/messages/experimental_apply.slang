// experimental: no
float square(float x) { return x * x; }

float main(float x)
{
    let f = __apply(square);
    return square(x);
}
