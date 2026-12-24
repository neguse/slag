// The quotes and the word around a raw text belong together.
void main()
{
    String a = R"(fine)";
    String b = R"word(fine)word";
    String c = R"" + 1;
    String d = R"word(never closed)other";
}
