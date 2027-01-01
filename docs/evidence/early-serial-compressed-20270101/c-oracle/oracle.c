// SPDX-License-Identifier: GPL-2.0-only
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "boot.h"
#include "cmdline.c"
int main(void) {
    const size_t allocation = 0x11010;
    char *aligned = aligned_alloc(16, allocation);
    if (!aligned) return 2;
    memset(aligned, 0, allocation);
    char *base = aligned + 3;
    memset(base, 'A', 0x10001);
    memcpy(base, "earlyprintk=", 12);
    base[0x10000] = 0;
    char output[8];
    memset(output, 0xa5, sizeof(output));
    int len = __cmdline_find_option((unsigned long)base, "earlyprintk", output, sizeof(output));
    printf("len=%d output=%.*s\n", len, 7, output);
    free(aligned);
    return len == 65521 ? 0 : 1;
}
