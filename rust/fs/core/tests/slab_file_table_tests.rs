// SPDX-License-Identifier: GPL-2.0-only
//! SlabFileTable pins: records live in SLUB backing, handles map
//! to object addresses, fget/fput reference counts, -ENOMEM on
//! exhaustion, and object recycling after the last fput.

use buddy::{
    zone_spans, BuddyObjModel, MemmapSpan, PageArena, SectionTable, MIGRATE_UNMOVABLE,
    NR_SECTION_ROOTS, PAGES_PER_SECTION, SECTION_MAP_SIZE, ZONE_DMA,
};
use fs_core::dentry::DentryTable;
use fs_core::inode::InodeTable;
use fs_core::mount::Path;
use fs_core::open::O_RDWR;
use fs_core::open::{dentry_open, do_open, vfs_open, FileStore, OpenOps, O_RDONLY, O_TRUNC};
use fs_core::path_openat::{do_o_path, path_openat, OpenFlags};
use fs_core::slab_file_table::{deserialize, serialize, SlabFileTable, FILE_RECORD_LEN};
use fs_core::MAX_FILES;
use fs_core::{FMODE_NONOTIFY, FMODE_OPENED, FMODE_PATH, NIL, S_IFDIR, S_IFREG};
use memblock::RegionList;
use slub::cache::KmemCache;
use slub::geometry::KmemCacheOrderObjects;
use slub::gfp;
use slub::slab::{SlabError, NUMA_NO_NODE, SLAB_ALLOC_DEFAULT};

type Model = BuddyObjModel<'static>;
const ZONE_BASE: u64 = 0x3000_0000_0000;
const PMD_ALIGN: u64 = 2 << 20;

/// The page byte window (M-B.22): the slab bytes ARE the buddy page
/// blocks, keyed by address (docs/design/backing-owned-pages.md). The
/// window is leaked zeroed host RAM over the fixture span (the
/// `sparse_backing` caller-pinned pattern) — every pfn this fixture
/// can seed or allocate lands inside it; a miss fail-louds as
/// `SlabError::BackingOutOfRange`.
fn page_window() -> buddy::PageData<'static> {
    buddy::PageData::new(0, Box::leak(vec![0u8; 8 << 20].into_boxed_slice()))
}

fn sparse_backing(memory: &RegionList) -> SectionTable<'static> {
    let max_pfn = memory
        .iter()
        .map(|r| (r.base + r.size) >> 12)
        .max()
        .unwrap_or(0);
    let nsec = max_pfn.div_ceil(PAGES_PER_SECTION).max(1);
    let need = NR_SECTION_ROOTS * 8
        + (nsec as usize + 4) * SECTION_MAP_SIZE as usize
        + (nsec as usize) * 64
        + 65536;
    let mut backing = vec![0u64; need.div_ceil(8) + PMD_ALIGN as usize / 8];
    let raw = backing.as_mut_ptr() as u64;
    let base = (raw + PMD_ALIGN - 1) & !(PMD_ALIGN - 1);
    std::mem::forget(backing);
    let roots = unsafe { core::slice::from_raw_parts_mut(base as *mut u64, NR_SECTION_ROOTS) };
    let memmaps = Box::leak(vec![MemmapSpan::ZERO; 64].into_boxed_slice());
    let mut cursor = base + (NR_SECTION_ROOTS * 8) as u64;
    let mut alloc = move |size: u64, align: u64, _min: u64| -> u64 {
        cursor = (cursor + align - 1) & !(align - 1);
        let a = cursor;
        cursor += size;
        a
    };
    let mut table = SectionTable::new(roots, memmaps);
    table
        .memblocks_present(memory, &mut alloc)
        .expect("memblocks_present");
    table.sparse_init(memory, &mut alloc).expect("sparse_init");
    table
}

fn seeded_model() -> Model {
    let mut memory = RegionList::new();
    memory.add(0, 256 << 20).unwrap();
    let spans = zone_spans(&memory, 0x10000);
    let arena = PageArena::new(sparse_backing(&memory));
    let mut m = BuddyObjModel::new(ZONE_BASE, arena, page_window(), &spans, false);
    m.memmap_init(&memory, 0x10000).unwrap();
    m.memmap_init_reserved_pages(&RegionList::new(), 0x10000)
        .unwrap();
    m
}

fn file_cache() -> KmemCache {
    let mut c = KmemCache::new_zero();
    c.name = "file";
    c.object_size = 64;
    c.size = 64;
    c.offset = 32;
    c.allocflags = gfp::GFP_COMP;
    c.oo = KmemCacheOrderObjects { x: 64 };
    c.min = c.oo;
    c
}

fn new_table<'w>(model: &'w mut Model) -> SlabFileTable<'w, 'static> {
    SlabFileTable::new(
        model,
        &[ZONE_DMA],
        0,
        &file_cache(),
        0,
        gfp::GFP_ALLOWED_MASK_BOOT,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .expect("table")
}

/// A backed store that makes the newly allocated record's refcount zero.
/// This is a safe failure injection through the public record update API;
/// the subsequent fput must reject the invalid state rather than hide it.
struct ZeroCountStore<'w, 'a: 'w> {
    inner: SlabFileTable<'w, 'a>,
    allocated: Option<usize>,
}

impl FileStore for ZeroCountStore<'_, '_> {
    fn alloc_empty_file(&mut self, flags: u32) -> Result<usize, i32> {
        let handle = self.inner.alloc_empty_file(flags)?;
        assert!(self.inner.update(handle, |file| file.count = 0));
        self.allocated = Some(handle);
        Ok(handle)
    }

    fn get(&self, handle: usize) -> Option<fs_core::open::File> {
        self.inner.get(handle)
    }

    fn update(&mut self, handle: usize, f: impl FnMut(&mut fs_core::open::File)) -> bool {
        self.inner.update(handle, f)
    }

    fn fget(&mut self, handle: usize) -> bool {
        self.inner.fget(handle)
    }

    fn fput(&mut self, handle: usize) -> bool {
        self.inner.fput(handle)
    }
}

#[test]
fn record_roundtrip() {
    use fs_core::open::File;
    let f = File {
        f_path: Path { mnt: 7, dentry: 42 },
        f_pos: -12345,
        f_inode: 9,
        f_mode: 3,
        f_flags: O_RDWR,
        f_op: 5,
        ra_pages: 32,
        count: 3,
        can_poll: true,
        allocated: true,
    };
    let buf = serialize(&f);
    assert_eq!(buf.len(), FILE_RECORD_LEN);
    assert_eq!(deserialize(&buf), f);
}

#[test]
fn alloc_get_fget_fput_recycle() {
    // The table holds a 530 KiB SlabTable: 8 MiB worker thread.
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut model = seeded_model();
            model
                .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 600)
                .unwrap();
            let mut table = new_table(&mut model);
            assert_eq!(table.inuse(), 0);

            let h0 = table.alloc_empty_file(O_RDWR).unwrap();
            let h1 = table.alloc_empty_file(0).unwrap();
            assert_eq!((h0, h1), (0, 1));
            let f = table.get(h0).unwrap();
            assert_eq!(f.f_mode, 3, "O_RDWR -> READ|WRITE");
            assert_eq!(f.f_flags, O_RDWR);
            assert_eq!(f.count, 1);
            assert!(f.allocated);
            assert_eq!(table.get(h1).unwrap().f_mode, 1, "O_RDONLY -> READ");

            // Mutate through the backing record.
            table.update(h0, |f| {
                f.f_pos = 99;
                f.f_inode = 12;
            });
            assert_eq!(table.get(h0).unwrap().f_pos, 99);

            // fget/fput reference counting.
            assert!(table.fget(h0));
            assert_eq!(table.get(h0).unwrap().count, 2);
            assert!(table.fput(h0));
            assert_eq!(table.get(h0).unwrap().count, 1);
            assert!(table.fput(h0), "last fput frees the object");
            assert!(table.get(h0).is_none());
            assert_eq!(table.inuse(), 1, "only h1 remains backed");

            // The handle and the object are recycled.
            let h2 = table.alloc_empty_file(0).unwrap();
            assert_eq!(h2, 0, "the freed handle slot is reused");
            assert_eq!(table.inuse(), 2);
            assert!(!table.fget(99));
            assert!(!table.fput(99));

            // Release the slab: the buddy page returns (the two-step
            // parts release — the parts carry the model borrow).
            let parts = table.into_parts();
            let parts = parts.free_table().unwrap();
            assert_eq!(parts.inuse(), 0);
            assert!(parts.slots.iter().all(|slot| slot.is_none()));
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn release_map_change_failure_preserves_slots_and_clean_release_clears_them() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            fn run(corrupt: bool) {
                let mut model = seeded_model();
                model
                    .oracle_seed_buddy_block(ZONE_DMA, 9, buddy::MIGRATE_MOVABLE as usize, 0)
                    .unwrap();
                model
                    .oracle_seed_buddy_block(ZONE_DMA, 9, MIGRATE_UNMOVABLE as usize, 512)
                    .unwrap();
                if corrupt {
                    model.zones[ZONE_DMA].free_area[buddy::free::MAX_PAGE_ORDER as usize]
                        .free_list[MIGRATE_UNMOVABLE as usize]
                        .next = buddy::LIST_POISON1;
                }
                let mut cache = file_cache();
                cache.object_size = 4096;
                cache.size = 4096;
                cache.oo = KmemCacheOrderObjects::oo_make(9, 4096);
                cache.min = cache.oo;
                let mut table = SlabFileTable::new(
                    &mut model,
                    &[ZONE_DMA],
                    0,
                    &cache,
                    0,
                    gfp::GFP_ALLOWED_MASK_BOOT,
                    SLAB_ALLOC_DEFAULT,
                    NUMA_NO_NODE,
                )
                .expect("order-9 file table");
                let h0 = table.alloc_empty_file(O_RDWR).unwrap();
                let h1 = table.alloc_empty_file(0).unwrap();
                let mut parts = table.into_parts();
                let slots = parts.slots;
                let inuse = parts.inuse();
                let result = parts.free_table_mut();

                if corrupt {
                    assert!(matches!(
                        result,
                        Err(SlabError::Buddy(buddy::BuddyObjError::CorruptList { .. }))
                    ));
                    assert_eq!(parts.inuse(), inuse);
                    assert_eq!(parts.slots, slots);
                    assert!(parts.slots[h0].is_some());
                    assert!(parts.slots[h1].is_some());
                } else {
                    result.unwrap();
                    assert_eq!(parts.inuse(), 0);
                    assert!(parts.slots.iter().all(|slot| slot.is_none()));
                }
            }

            run(false);
            run(true);
        })
        .unwrap()
        .join()
        .unwrap();
}

fn setup_reg() -> (DentryTable, InodeTable, usize) {
    let mut dentries = DentryTable::default();
    let mut inodes = InodeTable::default();
    let root = dentries.d_alloc(NIL, b"/").unwrap();
    let dir = inodes.new_inode(0).unwrap();
    inodes.get_mut(dir).unwrap().i_mode = S_IFDIR | 0o755;
    dentries.d_instantiate(root, dir);
    let file = dentries.d_alloc(root, b"f").unwrap();
    let fi = inodes.new_inode(0).unwrap();
    inodes.get_mut(fi).unwrap().i_mode = S_IFREG | 0o644;
    dentries.d_add(file, fi);
    (dentries, inodes, file)
}

#[test]
fn do_open_through_backed_table() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut model = seeded_model();
            model
                .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 602)
                .unwrap();
            let (dentries, inodes, file) = setup_reg();
            let mut table = new_table(&mut model);
            let h = table.alloc_empty_file(O_RDWR | O_TRUNC).unwrap();
            let path = Path {
                mnt: 0,
                dentry: file,
            };
            let mut truncated = false;
            assert_eq!(
                do_open(
                    &mut table,
                    &dentries,
                    &inodes,
                    h,
                    path,
                    O_RDWR | O_TRUNC,
                    2,
                    &mut OpenOps {
                        complete_walk: &mut || 0,
                        may_open: &mut |_| 0,
                        open_file: &mut || 0,
                        truncate: &mut || {
                            truncated = true;
                            0
                        },
                        post_open: &mut |_| 0,
                    },
                ),
                0
            );
            assert!(truncated);
            let f = table.get(h).unwrap();
            assert!(f.f_mode & FMODE_OPENED != 0, "FMODE set via backing update");
            assert_eq!(f.f_path.dentry, file);
            // Re-opening an FMODE_OPENED file: -EINVAL, no callbacks.
            assert_eq!(
                do_open(
                    &mut table,
                    &dentries,
                    &inodes,
                    h,
                    path,
                    O_RDWR,
                    2,
                    &mut OpenOps {
                        complete_walk: &mut || panic!("no walk"),
                        may_open: &mut |_| panic!("no may_open"),
                        open_file: &mut || panic!("no open"),
                        truncate: &mut || panic!("no truncate"),
                        post_open: &mut |_| 0,
                    },
                ),
                -22
            );
            // Unknown handle: -ENOENT.
            assert_eq!(
                do_open(
                    &mut table,
                    &dentries,
                    &inodes,
                    99,
                    path,
                    O_RDWR,
                    2,
                    &mut OpenOps {
                        complete_walk: &mut || 0,
                        may_open: &mut |_| 0,
                        open_file: &mut || 0,
                        truncate: &mut || 0,
                        post_open: &mut |_| 0,
                    },
                ),
                -2
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn dentry_open_and_vfs_open_through_backed_table() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut model = seeded_model();
            model
                .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 603)
                .unwrap();
            let (_dentries, _inodes, file) = setup_reg();
            let mut table = new_table(&mut model);
            let path = Path {
                mnt: 0,
                dentry: file,
            };

            let h = dentry_open(&mut table, path, O_RDWR, || 0).unwrap();
            assert_eq!(table.inuse(), 1);
            let f = table.get(h).unwrap();
            assert!(f.f_mode & FMODE_OPENED != 0);
            assert_eq!(f.f_path.dentry, file);

            // Failed open: the allocated object is freed (inuse
            // back to 1, handle slot reusable).
            assert_eq!(dentry_open(&mut table, path, O_RDWR, || -22), Err(-22));
            assert_eq!(table.inuse(), 1);
            let h2 = dentry_open(&mut table, path, O_RDWR, || 0).unwrap();
            assert_eq!(h2, 1, "the freed handle slot is reused");
            assert_eq!(table.inuse(), 2);

            // vfs_open on an unknown handle: -ENOENT.
            assert_eq!(vfs_open(&mut table, 99, path, || 0), -2);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn failed_fput_is_fail_loud_and_retryable() {
    #[derive(Clone, Copy)]
    enum OpenKind {
        Dentry,
        PathError,
        TmpfileNotOpened,
    }

    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            for (index, kind) in [
                OpenKind::Dentry,
                OpenKind::PathError,
                OpenKind::TmpfileNotOpened,
            ]
            .into_iter()
            .enumerate()
            {
                let mut model = seeded_model();
                model
                    .oracle_seed_buddy_block(
                        ZONE_DMA,
                        0,
                        MIGRATE_UNMOVABLE as usize,
                        605 + index as u64,
                    )
                    .unwrap();
                let (dentries, inodes, file) = setup_reg();
                let mut store = ZeroCountStore {
                    inner: new_table(&mut model),
                    allocated: None,
                };
                let path = Path {
                    mnt: 0,
                    dentry: file,
                };

                let result =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match kind {
                        OpenKind::Dentry => {
                            dentry_open(&mut store, path, O_RDWR, || -22).map(|_| ())
                        }
                        OpenKind::PathError => {
                            let op = OpenFlags {
                                open_flag: O_RDONLY,
                                acc_mode: fs_core::MAY_READ,
                                ..Default::default()
                            };
                            let mut ops = OpenOps {
                                complete_walk: &mut || 0,
                                may_open: &mut |_| 0,
                                open_file: &mut || 0,
                                truncate: &mut || 0,
                                post_open: &mut |_| 0,
                            };
                            path_openat(
                                &mut store,
                                &dentries,
                                &inodes,
                                &op,
                                0,
                                &mut || Err(-2),
                                &mut |_, _| 0,
                                &mut ops,
                            )
                            .map(|_| ())
                        }
                        OpenKind::TmpfileNotOpened => {
                            let op = OpenFlags {
                                open_flag: fs_core::open::__O_TMPFILE,
                                acc_mode: 0,
                                ..Default::default()
                            };
                            let mut ops = OpenOps {
                                complete_walk: &mut || 0,
                                may_open: &mut |_| 0,
                                open_file: &mut || 0,
                                truncate: &mut || 0,
                                post_open: &mut |_| 0,
                            };
                            path_openat(
                                &mut store,
                                &dentries,
                                &inodes,
                                &op,
                                0,
                                &mut || panic!("walk must not run for tmpfile"),
                                &mut |_, _| 0,
                                &mut ops,
                            )
                            .map(|_| ())
                        }
                    }));
                assert!(
                    result.is_err(),
                    "failed fput was hidden instead of failing loud"
                );

                let handle = store.allocated.expect("allocation was not recorded");
                assert!(store.inner.get(handle).is_some());
                assert_eq!(store.inner.inuse(), 1);

                // Repair the corrupted record and retry the same ownership
                // transition. The handle and object must both be released.
                assert!(store.inner.update(handle, |file| file.count = 1));
                assert!(store.inner.fput(handle));
                assert!(store.inner.get(handle).is_none());
                assert_eq!(store.inner.inuse(), 0);
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn alloc_exhaustion_is_enomem() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut model = seeded_model();
            model
                .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 601)
                .unwrap();
            let mut table = new_table(&mut model);
            for _ in 0..MAX_FILES {
                table.alloc_empty_file(0).unwrap();
            }
            assert_eq!(table.alloc_empty_file(0), Err(-12), "-ENOMEM");
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn path_openat_and_do_o_path_through_backed_table() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut model = seeded_model();
            model
                .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 604)
                .unwrap();
            let (dentries, inodes, file) = setup_reg();
            let mut table = new_table(&mut model);
            let op = OpenFlags {
                open_flag: O_RDONLY,
                acc_mode: fs_core::MAY_READ,
                ..Default::default()
            };
            let mut ops = OpenOps {
                complete_walk: &mut || 0,
                may_open: &mut |_| 0,
                open_file: &mut || 0,
                truncate: &mut || 0,
                post_open: &mut |_| 0,
            };
            let h = path_openat(
                &mut table,
                &dentries,
                &inodes,
                &op,
                0,
                &mut || {
                    Ok(Path {
                        mnt: 0,
                        dentry: file,
                    })
                },
                &mut |_, _| panic!("no special"),
                &mut ops,
            )
            .unwrap();
            assert_eq!(table.get(h).unwrap().f_path.dentry, file);
            assert_eq!(table.inuse(), 1);

            // Walk error: the allocated object is fput'd (recycled).
            let mut ops = OpenOps {
                complete_walk: &mut || 0,
                may_open: &mut |_| 0,
                open_file: &mut || 0,
                truncate: &mut || 0,
                post_open: &mut |_| 0,
            };
            assert_eq!(
                path_openat(
                    &mut table,
                    &dentries,
                    &inodes,
                    &op,
                    0,
                    &mut || Err(-2),
                    &mut |_, _| panic!("no special"),
                    &mut ops,
                ),
                Err(-2)
            );
            assert_eq!(table.inuse(), 1, "the failed open recycled its object");

            // do_o_path binds f_path and the O_PATH mode through the backing record.
            let h2 = table.alloc_empty_file(fs_core::open::O_PATH).unwrap();
            assert_eq!(
                do_o_path(&mut table, h2, || Ok(Path { mnt: 3, dentry: 5 }), || 0),
                0
            );
            assert_eq!(table.get(h2).unwrap().f_path, Path { mnt: 3, dentry: 5 });
            assert_eq!(
                table.get(h2).unwrap().f_mode,
                FMODE_PATH | FMODE_OPENED | FMODE_NONOTIFY
            );
            assert_eq!(
                do_o_path(&mut table, h2, || Err(-2), || panic!("no open")),
                -2
            );

            // The path_openat O_PATH branch uses the same vfs_open transition
            // through the backed store and returns the opened handle.
            let op = OpenFlags {
                open_flag: fs_core::open::O_PATH,
                acc_mode: 0,
                ..Default::default()
            };
            let mut ops = OpenOps {
                complete_walk: &mut || 0,
                may_open: &mut |_| 0,
                open_file: &mut || 0,
                truncate: &mut || 0,
                post_open: &mut |_| 0,
            };
            let h3 = path_openat(
                &mut table,
                &dentries,
                &inodes,
                &op,
                0,
                &mut || Ok(Path { mnt: 3, dentry: 5 }),
                &mut |_, _| 0,
                &mut ops,
            )
            .unwrap();
            assert_eq!(
                table.get(h3).unwrap().f_mode,
                FMODE_PATH | FMODE_OPENED | FMODE_NONOTIFY
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn undersized_record_geometry_is_rejected() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut model = seeded_model();
            model
                .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 603)
                .unwrap();
            let mut cache = file_cache();
            cache.object_size = 32;
            cache.size = 32;
            cache.offset = 0;
            let result = SlabFileTable::new(
                &mut model,
                &[ZONE_DMA],
                0,
                &cache,
                0,
                gfp::GFP_ALLOWED_MASK_BOOT,
                SLAB_ALLOC_DEFAULT,
                NUMA_NO_NODE,
            );
            assert!(matches!(
                result,
                Err(SlabError::RecordGeometryTooSmall(32, 32, 64))
            ));
        })
        .unwrap()
        .join()
        .unwrap();
}
