// No kind of shader can do what this function does.

[noinline] float steep(float x) { return ddy_fine(x); }
export float slope(float x) { return steep(x); }
