set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote /tmp/tmpudb3nipa/guest.sock
set $payload_count = 0
set $chunk_count = 0
break *0x0000000001043d60
commands
  silent
  set $payload_count = $payload_count + 1
  if $payload_count == 1
    printf "PAYLOAD_ALLOC size=%#lx align=%#lx reserved=%#x gfp=%#x context=%#lx caller=%#lx\n", $rdx, $rcx, $r8, $r9, $rsi, *(unsigned long*)$rsp
    bt 3
    disable 1
  end
  continue
end
break *0x0000000001147960
commands
  silent
  set $chunk_count = $chunk_count + 1
  set $chunk = $rdx
  set $alloc_map = *(unsigned long*)($chunk + 72)
  if $chunk_count == 1
    printf "CHUNK_CALL_1 chunk=%#lx size=%#lx align=%#lx bits=%#x pop=%u free=%#x pages=%#x base=%#lx start=%#x end=%#x alloc_map=%#lx caller=%#lx\n", $chunk, $rcx, $r8, $r9d, *(unsigned char*)($rsp+8), *(int*)($chunk+16), *(int*)($chunk+108), *(unsigned long*)($chunk+64), *(int*)($chunk+100), *(int*)($chunk+104), $alloc_map, *(unsigned long*)$rsp
    dump binary memory /home/jeremy/ferrinux/docs/evidence/smp-locking/percpu-attachment-review-20270101/chunk-before.bin $chunk $chunk+128
    dump binary memory /home/jeremy/ferrinux/docs/evidence/smp-locking/percpu-attachment-review-20270101/alloc-before.bin $alloc_map $alloc_map+128
  end
  if $chunk_count == 2
    printf "CHUNK_CALL_2 chunk=%#lx size=%#lx align=%#lx bits=%#x pop=%u free=%#x pages=%#x base=%#lx start=%#x end=%#x alloc_map=%#lx caller=%#lx\n", $chunk, $rcx, $r8, $r9d, *(unsigned char*)($rsp+8), *(int*)($chunk+16), *(int*)($chunk+108), *(unsigned long*)($chunk+64), *(int*)($chunk+100), *(int*)($chunk+104), $alloc_map, *(unsigned long*)$rsp
    dump binary memory /home/jeremy/ferrinux/docs/evidence/smp-locking/percpu-attachment-review-20270101/chunk-after-first.bin $chunk $chunk+128
    dump binary memory /home/jeremy/ferrinux/docs/evidence/smp-locking/percpu-attachment-review-20270101/alloc-after-first.bin $alloc_map $alloc_map+128
    set $base = *(unsigned long*)($chunk + 64)
    set $start = *(int*)($chunk + 100)
    set $cpu = 0
    while $cpu < 4
      x/4gx $base+$start+$cpu*524288
      set $cpu = $cpu + 1
    end
    disable 2
    detach
    quit
  end
  continue
end
continue
