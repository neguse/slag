// Variables outside of functions that nothing sets.
RWStructuredBuffer<int> output;
static int total;
static int counted;
static int started = 1;
static Texture2D picture;
groupshared int shared_sum;
groupshared Atomic<int> hits;
extern static const int elsewhere;
struct Settings { static float scale; }

int read_total() { return total + total; }
int count() { return ++counted; }
void add(int x) { InterlockedAdd(shared_sum, x); }
void hit() { hits.add(1); }
float scaled(float x) { return x * Settings::scale; }
float4 load() { return picture.Load(int3(0, 0, 0)); }

[numthreads(4, 1, 1)]
[shader("compute")]
void main() { output[0] = read_total() + started + elsewhere; }
