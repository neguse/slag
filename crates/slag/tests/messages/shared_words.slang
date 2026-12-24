// Memory of a group cannot start with a value, and references say how they are used.

groupshared int counter = 0;
groupshared float table[4] = { 1, 2, 3, 4 };

void fill() {
    groupshared int local = 1;
}
