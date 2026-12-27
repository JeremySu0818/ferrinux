# SPDX-License-Identifier: GPL-2.0-only
lines = ['S rc-overflow overflow']
for pfn in range(1000, 1009):
    lines.append(f'B {pfn} 0 0')
for pfn in range(2000, 2011, 2):
    lines.append(f'B {pfn} 1 0')
lines.append('I')
for pfn in range(3200, 3301):
    lines.append(f'B {pfn} 0 0')
lines.extend([
    'C rcu1024 1024 200 0 0 0 0',
    'T 0',
    'A rcu1024 160',
    'P rcu1024 sheaf',
    'H rcu1024 160',
    'U rcu1024 sheaf',
])
print("\n".join(lines))
