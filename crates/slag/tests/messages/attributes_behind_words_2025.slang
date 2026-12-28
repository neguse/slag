#lang slang 2025

struct [raypayload] Hit
{
    float distance : read(caller) : write(closesthit);
}
