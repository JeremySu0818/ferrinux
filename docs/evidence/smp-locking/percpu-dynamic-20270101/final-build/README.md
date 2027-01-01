# Reviewed candidate build — 2027-01-01

Job `035c71b5bfb4` exited `0` on live HEAD
`f2a9a103f22c113d19c2b61581534084f6472712`. Its raw build log and xtask
record are preserved here, and `verify.log` records a successful image-format
verification.

Tested image: `d6741dba7dcd6d2a2a16970f9790e80bfc719f644ebc54723527fb9eece8dfec`.
The staged Rust input patch is `tested-inputs.patch` (SHA256
`7573b773174813813a3cdb1bd8b764e64cd8159c9b46dee493a59672f0a46551`).

A later unstaged allocator-order edit (`fit_miss`) is not part of this image;
the candidate must be rebuilt before any live allocation claim. This build
record establishes only the build and image-format checks for the staged
snapshot.
