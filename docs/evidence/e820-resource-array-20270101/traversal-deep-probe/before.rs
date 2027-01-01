use resource::{ResourceTree, IORESOURCE_BUSY, IORESOURCE_MEM, IORES_DESC_NONE};

fn walk_count(t: &ResourceTree) -> usize {
    let mut n = 0usize;
    t.walk_mem_res(0, u64::MAX, |_| {
        n += 1;
        0
    });
    n
}

fn count_corrected(t: &ResourceTree, parent: resource::Rid) -> Option<usize> {
    let mut count = 0usize;
    let mut current = t.child(parent);
    while current != resource::NIL {
        let rec = t.slot(current)?;
        let matches = (rec.flags & (IORESOURCE_MEM | IORESOURCE_BUSY))
            == (IORESOURCE_MEM | IORESOURCE_BUSY);
        count += usize::from(matches);
        current = t.next_resource(current, matches, parent).unwrap_or(resource::NIL);
    }
    Some(count)
}

fn main() {
    for seed in 0..100u64 {
        let mut t = ResourceTree::NEW;
        let root = t.new_resource(0, 0xffff_ffff, b"root", IORESOURCE_MEM, IORES_DESC_NONE);
        t.iomem_root = root;
        let mut state = seed + 1;
        for i in 0..20u64 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let busy = state & 1 != 0;
            let start = 0x1000 + i * 0x1000;
            let flags = IORESOURCE_MEM
                | if busy { IORESOURCE_BUSY } else { resource::IORESOURCE_WINDOW };
            let parent = t.new_resource(start, start + 0xfff, b"parent", flags, IORES_DESC_NONE);
            assert_eq!(t.insert_resource(root, parent), 0);
            let child_flags = IORESOURCE_MEM
                | if busy { IORESOURCE_BUSY } else { resource::IORESOURCE_WINDOW };
            let child = t.new_resource(
                start + 0x100,
                start + 0x7ff,
                b"child",
                child_flags,
                IORES_DESC_NONE,
            );
            assert_eq!(t.insert_resource(parent, child), 0);
            let grandchild = t.new_resource(
                start + 0x200,
                start + 0x2ff,
                b"grandchild",
                IORESOURCE_MEM | IORESOURCE_BUSY,
                IORES_DESC_NONE,
            );
            assert_eq!(t.insert_resource(child, grandchild), 0);
        }
        let expected = t.count_matching_preorder(
            root,
            IORESOURCE_MEM | IORESOURCE_BUSY,
            IORES_DESC_NONE,
        );
        let actual = walk_count(&t);
        assert_eq!(expected, Some(actual), "seed {seed}: expected {expected:?} actual {actual}");
    }
    println!("100 deterministic multi-level trees matched");
}
