from pathlib import Path

out = Path('/tmp/opencode/ferrinux-rcu-overflow/shared-diff-scenarios.txt')
lines = ['S shared-two-cpu shared']
for pfn in range(1000, 1009):
    lines.append(f'B {pfn} 0 0')
for pfn in range(2000, 2011, 2):
    lines.append(f'B {pfn} 1 0')
lines.append('I')
for pfn in range(3200, 3251):
    lines.append(f'B {pfn} 0 0')
lines.extend([
    'A kmalloc-256 4',
    'F kmalloc-256',
    'F kmalloc-256',
    'T 1',
    'A kmalloc-256 4',
    'F kmalloc-256',
    'F kmalloc-256',
    'T 0',
    'A kmalloc-256 1',
    'T 1',
    'A kmalloc-256 1',
])
out.write_text('\n'.join(lines) + '\n')
print(out)
