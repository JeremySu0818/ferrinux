# Superseded first current-task draft

The first draft used a backend `set` callback from generic task metadata
transitions. Its workspace gate passed 2708 tests and Q35 job `e7ceba32cb70`
passed 20/20 on image `042567b33ae79f9c61ff3c0d80762952d00097ba8bd3322174518afeb45d7446`.
Those results are retained here, but they are not proof for the final revision.

Adversarial review found that generic `set_current` must not implicitly publish
architecture per-CPU state. The final revision makes the backend read-only and
publishes idle/init pointers explicitly from the x86 setup/init producers. The
final evidence is in the parent directory; this draft remains only as a
superseded attempt and ownership review record.
