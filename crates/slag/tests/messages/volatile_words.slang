// A word that later versions of the language do not have.
#language slang 2025

volatile RWTexture2D<float> image;
volatile float first;
typedef volatile float Shared;

struct Holder {
    volatile float inside;
}

void write(volatile RWTexture2D<float> t) {
    volatile float value = 1;
    t[int2(0)] = value;
}
