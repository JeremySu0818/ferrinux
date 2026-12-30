#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#pragma pack(push, 1)
typedef struct {
    char signature[4];
    uint32_t physptr;
    uint8_t length;
    uint8_t specification;
    uint8_t checksum;
    uint8_t feature1;
    uint8_t feature2;
    uint8_t feature3;
    uint8_t feature4;
    uint8_t feature5;
} mpf_intel;

typedef struct {
    char signature[4];
    uint16_t length;
    uint8_t spec;
    uint8_t checksum;
    char oem[8];
    char productid[12];
    uint32_t oemptr;
    uint16_t oemsize;
    uint16_t oemcount;
    uint32_t lapic;
    uint32_t reserved;
} mpc_table;
#pragma pack(pop)

static uint8_t sum(const uint8_t *p, size_t n) {
    uint8_t s = 0;
    while (n--) s = (uint8_t)(s + *p++);
    return s;
}

static void text(char *dst, const char *src, size_t n) {
    memcpy(dst, src, n);
    dst[n] = 0;
}

int main(int argc, char **argv) {
    if (argc != 2) {
        fprintf(stderr, "usage: %s BIOS_DUMP\n", argv[0]);
        return 2;
    }
    FILE *f = fopen(argv[1], "rb");
    if (!f) return 2;
    uint8_t *bios = malloc(0x1000);
    if (!bios || fread(bios, 1, 0x1000, f) != 0x1000) return 2;
    fclose(f);
    const size_t base = 0xf6000;
    const mpf_intel *mpf = (const mpf_intel *)(bios + 0x6c0);
    char oem[9], product[13];
    text(oem, mpf->signature, 4);
    printf("MPF %s physptr=%#x length=%u spec=%u checksum=%#x features=%u,%u,%u,%u,%u sum=%#x\n",
           oem, mpf->physptr, mpf->length, mpf->specification, mpf->checksum,
           mpf->feature1, mpf->feature2, mpf->feature3, mpf->feature4,
           mpf->feature5, sum((const uint8_t *)mpf, 16));
    if (mpf->physptr < base || mpf->physptr + sizeof(mpc_table) > base + 0x1000) {
        fprintf(stderr, "MPC outside dump\n");
        return 3;
    }
    const mpc_table *mpc = (const mpc_table *)(bios + (mpf->physptr - base));
    text(oem, mpc->oem, 8);
    text(product, mpc->productid, 12);
    printf("MPC sig=%.4s length=%u spec=%u checksum=%#x oem=%s product=%s lapic=%#x sum=%#x\n",
           mpc->signature, mpc->length, mpc->spec, mpc->checksum, oem, product,
           mpc->lapic, sum((const uint8_t *)mpc, mpc->length));
    size_t off = sizeof(*mpc);
    while (off < mpc->length) {
        const uint8_t *p = (const uint8_t *)mpc + off;
        size_t n;
        switch (p[0]) {
        case 0: n = 20; break;
        case 1: n = 8; break;
        case 2: n = 8; break;
        case 3: n = 8; break;
        case 4: n = 8; break;
        default:
            printf("UNKNOWN type=%u offset=%zu\n", p[0], off);
            off = mpc->length;
            continue;
        }
        if (off + n > mpc->length) {
            printf("TRUNCATED type=%u offset=%zu need=%zu remain=%zu\n",
                   p[0], off, n, mpc->length - off);
            break;
        }
        switch (p[0]) {
        case 0:
            printf("PROCESSOR apicid=%u apicver=%u flags=%u feature=%#x featureflag=%#x\n",
                   p[1], p[2], p[3], *(const uint32_t *)(p + 4), *(const uint32_t *)(p + 8));
            break;
        case 1: {
            char bus[7]; text(bus, (const char *)p + 2, 6);
            printf("BUS id=%u type=%s\n", p[1], bus);
            break;
        }
        case 2:
            printf("IOAPIC id=%u ver=%u flags=%#x address=%#x\n",
                   p[1], p[2], p[3], *(const uint32_t *)(p + 4));
            break;
        case 3:
            printf("INTSRC irqtype=%u flags=%#x bus=%u irq=%u dstapic=%u dstirq=%u\n",
                   p[1], *(const uint16_t *)(p + 2), p[4], p[5], p[6], p[7]);
            break;
        case 4:
            printf("LINTSRC irqtype=%u flags=%#x bus=%u irq=%u dstapic=%u lint=%u\n",
                   p[1], *(const uint16_t *)(p + 2), p[4], p[5], p[6], p[7]);
            break;
        }
        off += n;
    }
    free(bios);
    return 0;
}
