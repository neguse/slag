#version 450
layout(binding = 0) buffer Numbers { int count; int list[]; } numbers;

void main()
{
    numbers.list[1] = numbers.count;
}
