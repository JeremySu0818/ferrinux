// SPDX-License-Identifier: GPL-2.0-only
#ifndef BOOT_H
#define BOOT_H
#include <stddef.h>
#define fallthrough __attribute__((__fallthrough__))
typedef unsigned char u8;
typedef unsigned long addr_t;
static unsigned long fs;
static inline void set_fs(unsigned long seg) { fs = seg << 4; }
static inline u8 rdfs8(addr_t addr) { return *(volatile u8 *)(fs + addr); }
#endif
