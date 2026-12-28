// SPDX-License-Identifier: GPL-2.0-or-later
static unsigned int fail_at, calls;
static bool fail_new;

static void *probe_alloc(struct kmem_cache *cache, int flags, const char *site)
{
	if (fail_new && !strcmp(site, "vm_area_alloc")) {
		fail_new = false;
		return NULL;
	}
	if (!strcmp(site, "vm_area_dup")) {
		calls++;
		printf("allocation %s %u fail=%d\n", site, calls, calls == fail_at);
		if (calls == fail_at)
			return NULL;
	}
	return kmem_cache_alloc(cache, flags);
}

#define kmem_cache_alloc(cache, flags) probe_alloc(cache, flags, __func__)
