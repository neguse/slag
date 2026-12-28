// Two modules give one type members with the same names. Each of them means its own, whatever else the program imports.
import things;
import left;
import right;

void main()
{
    printf("%d %d\n", left_size(), right_size());
    printf("%d %d\n", left_name(), right_name());
    printf("%d %d\n", left_part(), right_part());
    printf("%d %d\n", left_half(), right_half());
    printf("%d %d\n", left_item(), right_item());
    printf("%d %d\n", left_made(), right_made());
    // This file sees both, and here nobody else has the name.
    Thing thing = { 10 };
    printf("%d %d\n", thing.only_left(), thing.only_right());
}
