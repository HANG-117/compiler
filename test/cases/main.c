#include <stdio.h>
int main() {
    int s = 0;
    int e = 0;
    scanf("%d", &s);
    scanf("%d", &e);
    for(int i = s; i <= e; i++) {
        if(i % 2 == 0) {
            printf("%d\n", i);
        }
    }
    return 0;
}