# SPDX-License-Identifier: GPL-2.0-only
lines = ['S rc-shrink-overflow shrink-overflow']
for pfn in range(1000, 1009):
    lines.append(f'B {pfn} 0 0')
for pfn in range(2000, 2011, 2):
    lines.append(f'B {pfn} 1 0')
lines.append('I')
for pfn in range(3200, 3301):
    lines.append(f'B {pfn} 0 0')
lines.extend([
    'C backlog1024 1024 200 0 0 0 0',
    'C target512 512 200 0 0 0 0',
    'T 0',
    'A backlog1024 160',
    'P backlog1024 sheaf',
    'H backlog1024 160',
    'U backlog1024 sheaf',
    'A target512 1',
    'P target512 sheaf',
    'F target512',
    'U target512 sheaf',
    's target512',
])
print("\n".join(lines))
