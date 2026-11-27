int main() {
    int a = 1 + 2 * 3;           // 优先级
    int b = (1 + 2) * 3;         // 括号
    int c = a > 0 ? a : -a;      // 三元运算
    int d = a && b || c;          // 逻辑运算
    return a + b + c + d;
}
