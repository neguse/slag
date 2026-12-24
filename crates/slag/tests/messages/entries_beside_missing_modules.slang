// What a missing module declares is not known, but the types of the program and those of the language are.
import nowhere;

struct Vertex { float4 place : SV_Position; Atomic<int> count : COUNT; }

[shader("vertex")]
Vertex a() { return {}; }

[shader("vertex")]
float4 b(FromNowhere x : POSITION) : SV_Position { return from_nowhere(x); }

[shader("vertex")]
float4 c(Texture2D x : POSITION) : SV_Position { return from_nowhere(); }
