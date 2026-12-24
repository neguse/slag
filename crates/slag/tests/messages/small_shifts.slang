uint joined(uint8_t high, uint low)
{
    return (high << low) | low;
}
