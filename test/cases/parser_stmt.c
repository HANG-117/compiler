int main() {
    int sum = 0;
    for (int i = 0; i < 10; i++) {
        if (i % 2 == 0) {
            sum += i;
        } else {
            continue;
        }
    }
    while (sum > 100) {
        sum = sum / 2;
    }
    return sum;
}
