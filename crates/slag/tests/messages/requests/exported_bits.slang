// DXC loses numbers of such a matrix on the way to the function.

struct Look { float weight; bool2x2 flips; };
export int look(Look l) { return l.flips[1][0] ? 1 : 0; }
export int looks(bool2x2 flips) { return flips[1][0] ? 1 : 0; }
