int main() {
    int x = 42;
    float y = 3.14;
    float z = x + y;        // int + float -> float (隐式转换)
    int *p = &x;
    int v = *p;
    return 0;
}
