from pathlib import Path

OUT = Path('/tmp/opencode')
init = (OUT / 'stat-full-init').read_bytes()
entries = [
    (b'.', 0o40755, 1, 0, 0, 1, 0, 0, 0, b''),
    (b'./a', 0o100644, 7, 123, 456, 1, 789, 0, 0, b'x' * 4097),
    (b'init', 0o100755, 100, 0, 0, 1, 0, 0, 0, init),
]

def header(magic, ino, mode, uid, gid, nlink, mtime, size, name_len, major=0, minor=0, check=0):
    fields = [ino, mode, uid, gid, nlink, mtime, size, major, minor, 0, 0, name_len, check]
    return magic + b''.join(f'{field:08x}'.encode() for field in fields)

archive = bytearray()
for name, mode, ino, uid, gid, nlink, mtime, major, minor, data in entries:
    archive += header(b'070701', ino, mode, uid, gid, nlink, mtime, len(data), len(name) + 1, major, minor)
    archive += name + b'\0'
    archive += b'\0' * ((-len(archive)) % 4)
    archive += data
    archive += b'\0' * ((-len(archive)) % 4)
archive += header(b'070701', 0, 0, 0, 0, 1, 0, 0, 11)
archive += b'TRAILER!!!\0'
archive += b'\0' * ((-len(archive)) % 4)
(OUT / 'stat-metadata.cpio').write_bytes(archive)
print('raw', len(archive))
