# Stalled matrix retry diagnostic

Job `4619293b389e` was left running while the final3 release compiled. Its
flag2048 QEMU produced only SeaBIOS output and accumulated zero CPU time; the
bounded timeout had not completed after several minutes. Host load was high.
The raw QEMU log, attempt records, and job receipt are preserved here.

The stalled disposable VM was terminated deliberately to avoid blocking the
final3 matrix. This is an interrupted diagnostic, not a passing or failing
kernel comparison and not a reason to weaken any gate. The final3 matrix will
be run separately without a concurrent workspace build.
