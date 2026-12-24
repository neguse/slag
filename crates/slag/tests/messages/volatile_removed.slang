// The language does not have the word any more.
#language slang 2026

volatile RWTexture2D<float> image;
typedef volatile float Shared;

float read() {
    volatile float value = 1;
    return value + (volatile float)2;
}
