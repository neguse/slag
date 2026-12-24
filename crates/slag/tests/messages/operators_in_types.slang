struct Money
{
    int cents;
    Money operator+(Money other)
    {
        return { cents + other.cents };
    }
}
