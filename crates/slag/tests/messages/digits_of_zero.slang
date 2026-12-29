struct Size { int width = 7; int height; }
int bits() { return (int)~0; }
uint letter() { return (uint)'a'; }
Size size() { return (Size)~0; }
// Here both compilers agree.
int zero() { return (int)-0; }
uint others() { return (uint)(~0) + uint(~0) + (uint)~1 + (uint)('a'); }
