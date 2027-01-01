# Invalid flag256 focused capture

Job `49275098a9a2` returned runner success, but the serial log has only 124
lines and ends after the APIC timer before `Memory:` and calibration records.
`check_meminfo` and `check_rcu_window` fail for the missing `Memory:` line;
`check_zonemap` and `check_cmdline_logbuf` pass. This is not accepted as a
verification pass. The raw log, metadata, job receipt, and comparisons are
preserved here; a fresh isolated reproduction is required.
