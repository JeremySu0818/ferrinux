// SPDX-License-Identifier: GPL-2.0-or-later
static int probe(int n, unsigned int fail)
{
	struct mm_struct mm = {};
	struct vm_area_struct *vma;
	VMA_ITERATOR(vmi, &mm, 0x3000);
	int ret, count = 0;
	unsigned long pages = 0;
	vma_flags_t flags = mk_vma_flags(VMA_READ_BIT);

	current->mm = &mm;
	for (int i = 0; i < n; i++) {
		unsigned long start = 0x1000 + i * 0x4000;

		if (!alloc_and_link_vma(&mm, start, start + 0x4000, 0, flags))
			return 1;
	}
	mm.total_vm = n * 4;
	calls = 0;
	fail_at = fail;
	ret = do_vmi_munmap(&vmi, &mm, 0x3000, n == 1 ? 0x1000 : 0x4000, NULL, false);
	printf("%s/%u ret=%d count=%d total=%lu locked=%lu", n == 1 ? "A" : "AB",
	       n + (fail ? fail - 1 : 2), ret, mm.map_count, mm.total_vm, mm.locked_vm);
	vma_iter_set(&vmi, 0);
	for_each_vma(vmi, vma)
	{
		vma_assert_attached(vma);
		printf(" %lu,%lu,%lu", vma->vm_start, vma->vm_end, vma_start_pgoff(vma));
		count++;
		pages += vma_pages(vma);
	}
	puts("");
	if (calls != (fail ? fail : 2) || count != mm.map_count || pages != mm.total_vm ||
	    mm.locked_vm || cleanup_mm(&mm, &vmi) != count)
		return 1;
	current->mm = NULL;
	return 0;
}

static void check_limits(void)
{
	struct mm_struct mm = {};
	struct vm_area_struct vma = {};
	int saved = sysctl_max_map_count;

	current->mm = &mm;
	sysctl_max_map_count = 64;
	vma.flags = mk_vma_flags(VMA_LOCKED_BIT);
	for (int keep = 0; keep <= 1; keep++) {
		struct vma_remap_struct vrm = {
		    .flags =
			MREMAP_FIXED | MREMAP_MAYMOVE | (keep ? MREMAP_DONTUNMAP : 0),
		    .vma = &vma,
		};

		for (mm.map_count = 59; mm.map_count <= 64; mm.map_count++)
			printf("limit keep=%d count=%d early=%d move=%d\n", keep,
			       mm.map_count, check_map_count_against_split_early(&vrm),
			       check_map_count_against_split(&vrm));
	}
	sysctl_max_map_count = saved;
	current->mm = NULL;
}

/* Enter the actual cleanup helper after a successful copy, without
 * pretending to execute a page-table move or the syscall wrapper. */
static int source_cleanup(unsigned int fail)
{
	struct mm_struct mm = {};
	struct vma_remap_struct vrm = {
	    .addr = 0x3000,
	    .old_len = 0x1000,
	    .new_len = 0x1000,
	    .flags = MREMAP_FIXED | MREMAP_MAYMOVE,
	    .new_addr = 0x9000,
	};
	struct vm_area_struct *vma;
	bool rmap_locks = false;
	VMA_ITERATOR(vmi, &mm, 0);

	current->mm = &mm;
	vrm.vma = alloc_and_link_vma(&mm, 0x1000, 0x5000, 0, mk_vma_flags(VMA_READ_BIT));
	if (!vrm.vma)
		return 1;
	fail_at = 0;
	calls = 0;
	vma_start_write(vrm.vma);
	if (!copy_vma(&vrm.vma, vrm.new_addr, vrm.new_len, 2, 3, &rmap_locks, false))
		return 1;
	mm.total_vm = 5;
	fail_at = fail;
	calls = 0;
	unmap_source_vma(&vrm);
	printf("cleanup fail=%u count=%d total=%lu invalidated=%d", fail, mm.map_count,
	       mm.total_vm, vrm.vmi_needs_invalidate);
	for_each_vma(vmi, vma)
	    printf(" %lu,%lu,%lu", vma->vm_start, vma->vm_end, vma_start_pgoff(vma));
	puts("");
	if (vrm.vma || !vrm.vmi_needs_invalidate || calls != (fail ? fail : 2))
		return 1;
	cleanup_mm(&mm, &vmi);
	current->mm = NULL;
	return 0;
}

static int anonymous_copy(int keep, unsigned long target)
{
	struct mm_struct mm = {};
	VMA_ITERATOR(vmi, &mm, 0);
	struct vm_area_struct *source, *copy;
	bool rmap_locks = false;

	current->mm = &mm;
	source = alloc_and_link_vma(&mm, 0x3000, 0x4000, 3, mk_vma_flags(VMA_READ_BIT));
	if (!source)
		return 1;
	vma_set_anonymous(source);
	vma_start_write(source);
	calls = fail_at = 0;
	copy = copy_vma(&source, target, 0x1000, 3, 3, &rmap_locks, keep);
	if (!copy)
		return 1;
	printf("anonymous keep=%d target=%lu same=%d start=%lu end=%lu offset=%lu\n",
	       keep, target, copy == source, copy->vm_start, copy->vm_end,
	       vma_start_pgoff(copy));
	cleanup_mm(&mm, &vmi);
	current->mm = NULL;
	return 0;
}

static int fixed_replace(int interior, int fail)
{
	struct mm_struct mm = {};
	struct vm_area_struct *vma, *old;
	unsigned long old_addr;
	VMA_ITERATOR(vmi, &mm, 0);
	unsigned long start = interior ? 0x2000 : 0x1000;
	unsigned long size = interior ? 0x1000 : 0x3000;
	long ret;

	current->mm = &mm;
	/* kernel/fork.c mm_init uses MM_MT_FLAGS. The serialized driver
	 * supplies exclusive access for both mutations and teardown. */
	mt_init_flags(&mm.mm_mt, MT_FLAGS_ALLOC_RANGE | MT_FLAGS_LOCK_EXTERN |
		      MT_FLAGS_USE_RCU);
	fail_at = calls = 0;
	/* The upstream userspace vma_supports_mlock() always returns false.
	 * Supply an already locked source and its matching charges. */
	old = alloc_and_link_vma(&mm, 0x1000, 0x4000, 1,
				 mk_vma_flags(VMA_READ_BIT, VMA_LOCKED_BIT));
	if (!old)
		return 1;
	vma_set_anonymous(old);
	old_addr = (unsigned long)old;
	mm.total_vm = mm.locked_vm = 3;
	fail_new = fail;
	ret = __mmap_region(NULL, start, size, mk_vma_flags(VMA_WRITE_BIT),
			    start >> PAGE_SHIFT, NULL);
	if (fail_new || calls != 2 * interior)
		return 1;
	printf("fixed interior=%d fail=%d ret=%ld count=%d locked=%lu", interior, fail,
	       ret, mm.map_count, mm.locked_vm);
	for_each_vma(vmi, vma) {
		vma_assert_attached(vma);
		printf(" %lu,%lu,%lu,%d,%d", vma->vm_start, vma->vm_end,
		       vma_start_pgoff(vma), (unsigned long)vma == old_addr, !!(vma->vm_flags & VM_LOCKED));
	}
	puts("");
	vma_iter_set(&vmi, 0);
	for_each_vma(vmi, vma)
		detach_free_vma(vma);
	__mt_destroy(&mm.mm_mt);
	current->mm = NULL;
	return 0;
}

static int growth(unsigned long delta, int writable)
{
	struct mm_struct mm = {};
	struct vma_remap_struct vrm = {
		.addr = 0x2000, .old_len = 0x1000, .new_len = 0x1000 + delta,
		.delta = delta,
	};
	struct vm_area_struct *left, *right;
	vma_flags_t flags = mk_vma_flags(VMA_READ_BIT, VMA_LOCKED_BIT);
	VMA_ITERATOR(vmi, &mm, 0);

	current->mm = &mm;
	left = alloc_and_link_vma(&mm, 0x1000, 0x3000, 1, flags);
	if (writable)
		vma_flags_set(&flags, VMA_WRITE_BIT);
	right = alloc_and_link_vma(&mm, 0x5000, 0x6000, 5, flags);
	if (!left || !right)
		return 1;
	vma_set_anonymous(left);
	vma_set_anonymous(right);
	mm.total_vm = mm.locked_vm = 3;
	vrm.vma = left;
	if (expand_vma_in_place(&vrm))
		return 1;
	printf("growth delta=%lu writable=%d count=%d locked=%lu same=%d end=%lu offset=%lu\n",
	       delta, writable, mm.map_count, mm.locked_vm, vrm.vma == left,
	       vrm.vma->vm_end, vma_start_pgoff(vrm.vma));
	cleanup_mm(&mm, &vmi);
	current->mm = NULL;
	return 0;
}

int main(void)
{
	maple_tree_init();
	vma_state_init();
	check_limits();
	for (int w = 0; w <= 1; w++)
		if (growth(0x1000, w))
			return 1;
	for (int w = 0; w <= 1; w++)
		if (growth(0x2000, w))
			return 1;
	for (int interior = 0; interior <= 1; interior++)
		for (int fail = 0; fail <= 1; fail++)
			if (fixed_replace(interior, fail))
				return 1;
	for (int keep = 0; keep <= 1; keep++)
		if (anonymous_copy(keep, 0x2000) || anonymous_copy(keep, 0x4000) ||
		    anonymous_copy(keep, 0x9000))
			return 1;
	for (unsigned int i = 0; i < 3; i++)
		if (source_cleanup(i))
			return 1;
	for (int n = 1; n <= 2; n++)
		for (unsigned int i = 1; i <= 3; i++)
			if (probe(n, i % 3))
				return 1;
	return 0;
}
