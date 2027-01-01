from pathlib import Path
import json
import re

candidate_path = Path('/tmp/opencode/nproc-current-rust-full-gdb.log')
reference_path = Path('/tmp/opencode/nproc-current-reference-gdb.log')
initial_path = Path('/tmp/opencode/nproc-current-rust-gdb.log')
region_re = re.compile(r'^(MEMREG|RSVREG) (\d+) base=(0x[0-9a-f]+|[0-9]+) size=(0x[0-9a-f]+|[0-9]+) flags=(0x[0-9a-f]+|[0-9]+) nid=(0x[0-9a-f]+|[0-9]+)$')

def regions(path, kind):
    result = []
    for line in path.read_text().splitlines():
        m = region_re.match(line)
        if m and m.group(1) == kind:
            result.append({
                'index': int(m.group(2)),
                'base': int(m.group(3), 0),
                'size': int(m.group(4), 0),
                'flags': int(m.group(5), 0),
                'nid': int(m.group(6), 0),
            })
    return result

def pages(path, prefix):
    for line in path.read_text().splitlines():
        if line.startswith(prefix):
            return int(line.split('=', 1)[1].split()[0], 16)
    raise ValueError(prefix)

def total_field(path, address):
    for line in path.read_text().splitlines():
        if line.startswith(address + ':'):
            return int(line.split()[2], 16)
    raise ValueError(address)

candidate_mem = regions(candidate_path, 'MEMREG')
candidate_rsv = regions(candidate_path, 'RSVREG')
reference_mem = regions(reference_path, 'MEMREG')
reference_rsv = regions(reference_path, 'RSVREG')
report = {
    'candidate': {
        'snapshot_pages': pages(candidate_path, 'RUST_NR_PAGES='),
        'memory_regions': candidate_mem,
        'reserved_regions': candidate_rsv,
        'memory_total_field': total_field(initial_path, '0x1333ac8'),
        'reserved_total_field': total_field(initial_path, '0x133b348'),
        'memory_region_sum': sum(x['size'] for x in candidate_mem),
        'reserved_region_sum': sum(x['size'] for x in candidate_rsv),
        'reserved_kernel_sum': sum(x['size'] for x in candidate_rsv if x['flags'] & 0x20),
    },
    'reference': {
        'snapshot_pages': pages(reference_path, 'REF_NR_PAGES='),
        'memory_regions': reference_mem,
        'reserved_regions': reference_rsv,
        'memory_total_field': 0x7ff7dc00,
        'reserved_total_field': 0x4e387a6,
        'memory_region_sum': sum(x['size'] for x in reference_mem),
        'reserved_region_sum': sum(x['size'] for x in reference_rsv),
        'reserved_kernel_sum': sum(x['size'] for x in reference_rsv if x['flags'] & 0x20),
    },
}
report['comparison'] = {
    'memory_regions_equal': candidate_mem == reference_mem,
    'candidate_reserved_count': len(candidate_rsv),
    'reference_reserved_count': len(reference_rsv),
    'candidate_kernel_image': [x for x in candidate_rsv if x['base'] == 0x1000000],
    'reference_kernel_image': [x for x in reference_rsv if x['base'] == 0x1000000],
    'candidate_percpu_extents': [x for x in candidate_rsv if x['base'] in (0x7dc80000, 0x7dd00000, 0x7dd80000)],
    'reference_percpu_extents': [x for x in reference_rsv if x['base'] in (0x7dc80000, 0x7dd00000, 0x7dd80000)],
    'reserved_base_differences': [
        {'base': hex(base), 'candidate': [x for x in candidate_rsv if x['base'] == base], 'reference': [x for x in reference_rsv if x['base'] == base]}
        for base in sorted({x['base'] for x in candidate_rsv} | {x['base'] for x in reference_rsv})
        if [x for x in candidate_rsv if x['base'] == base] != [x for x in reference_rsv if x['base'] == base]
    ],
}
Path('/tmp/opencode/nproc-geometry-differential.json').write_text(json.dumps(report, indent=2) + '\n')
for side in ('candidate', 'reference'):
    r = report[side]
    print(side, 'pages', hex(r['snapshot_pages']), 'memory_count', len(r['memory_regions']), 'reserved_count', len(r['reserved_regions']))
    print('  memory_total_field', hex(r['memory_total_field']), 'reserved_total_field', hex(r['reserved_total_field']))
    print('  memory_region_sum', hex(r['memory_region_sum']), 'reserved_region_sum', hex(r['reserved_region_sum']), 'reserved_kernel_sum', hex(r['reserved_kernel_sum']))
print('memory_regions_equal', report['comparison']['memory_regions_equal'])
print('candidate_kernel_image', report['comparison']['candidate_kernel_image'])
print('reference_kernel_image', report['comparison']['reference_kernel_image'])
print('candidate_percpu_extents', report['comparison']['candidate_percpu_extents'])
print('reference_percpu_extents', report['comparison']['reference_percpu_extents'])
print('reserved_base_difference_count', len(report['comparison']['reserved_base_differences']))
print('wrote /tmp/opencode/nproc-geometry-differential.json')
