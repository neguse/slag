// A file that is included more than once is one mistake, however much it declares.
#include "lights.h"
#include "macros.h"
#include "lights.h"
#include "macros.h"

// These two include the same lines on purpose, but their members are seen outside of them.
cbuffer First
{
#include "fields.h"
};
cbuffer Second
{
#include "fields.h"
};

// Members of structs have scopes of their own.
struct Third
{
#include "fields.h"
};
struct Fourth
{
#include "fields.h"
};

float locals()
{
#include "locals.h"
#include "locals.h"
    return a + b;
}

RWStructuredBuffer<float> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void run()
{
    result[0] = half_of(PI) + sun.area() + locals();
}
