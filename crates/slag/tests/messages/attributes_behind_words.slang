#lang slang 2026

struct [raypayload] Hit
{
    float distance : read(caller) : write(closesthit);
}
