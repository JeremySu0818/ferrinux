# Rust dump matches, followed by a separate topology gate

Job `3b69a0e525a4` exited 0 as a probe harness, but this is not a passing
end-to-end differential. Image `f64f3108bffc93d0beb58661587a24f07142895627ac3ca7646e58a2a29145ea`
emitted the error, `type ff`, and all 13 hex rows with the same text and
`(____ptrval____)` prefixes as the valid pinned reference. The dump sequence
therefore matches through the final row. The candidate then stopped at
`FERRINUX-PANIC-MODEL: f16 f16d3-endstate out of model 0x4` and did not reach
orderly shutdown (`completion_seen: false`, `panic_model: true`).

Raw job output, candidate log, probe/injection results, table images, and QEMU
stderr are preserved here. The remaining topology endstate mismatch is a
separate open gate; it must not be hidden by the successful dump comparison.
