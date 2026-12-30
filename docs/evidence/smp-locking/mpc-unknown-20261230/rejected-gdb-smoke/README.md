# Rejected GDB smoke test: target syntax

Job `9ada0f1601a7` exited 0, but its GDB client rejected `target remote
unix:/tmp/opencode/gdb-smoke/gdb.sock` with a name-resolution error. The memory
reads and register query therefore did not execute. This is not a guest or MPC
result. Raw output is preserved here; the retry uses the native socket-path
form `target remote /tmp/.../gdb.sock`.
