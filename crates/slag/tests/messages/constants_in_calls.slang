struct Order { int first; const int limit = 5; int last; }
Order called() { return Order(1, 2, 3); }

class Account { int balance; }
struct Owner { int number; const Account account; }
Owner made() { return Owner(1); }
