import definitions;

extern struct Endless {}
extern struct Bound {}
extern struct Small {}

uniform Endless endless_input;
uniform Bound bound_input;

static Endless endless;
static Bound bound;
static Small small;
namespace Inside { static Bound bounds[2]; }

RWStructuredBuffer<int> output;

[shader("compute")]
[numthreads(1, 1, 1)]
void run()
{
    endless = endless_input;
    bound = bound_input;
    Inside.bounds[0] = bound_input;
    Small copy = small;
    output[0] = 1;
}
