"""Stopped-marker CPU-delete differential for the early ACPI admission unit.

The parent script supplies the QEMU, mask, and serial mechanics.  This wrapper
only makes the marker configurable and stops all vCPUs before reading state or
issuing device_del.  The stop is essential: HMP reads or host polling delay can
let a fast guest cross the namespace-publication boundary and change the test.
"""
import os
from pathlib import Path

path = Path(__file__).resolve().parent.parent / 'offline-log-20261230' / 'early_state_masks.py'
source = path.read_text()
source = source.replace(
    "marker = 'smp: Brought up 1 node, 3 CPUs'",
    "marker = os.environ.get('MARKER', 'smp: Brought up 1 node, 3 CPUs')",
)
source = source.replace('time.sleep(0.05)', 'time.sleep(0.001)')
# Read the pre-delete state only after stopping all vCPUs.  Otherwise the
# HMP reads themselves let a fast guest pass the scan publication boundary.
source = source.replace("    state('before')\n", '')
source = source.replace(
    "    print('device-del', send({'execute': 'device_del', 'arguments': {'id': '/machine/unattached/device[2]'}}), flush=True)\n    drain(2)",
    "    print('stop', send({'execute': 'stop'}), flush=True)\n"
    "    state('before')\n"
    "    print('device-del', send({'execute': 'device_del', 'arguments': {'id': '/machine/unattached/device[2]'}}), flush=True)\n"
    "    drain(0.1)\n"
    "    print('cont', send({'execute': 'cont'}), flush=True)\n"
    "    drain(float(os.environ.get('DRAIN', '2')))",
)
exec(compile(source, str(path), 'exec'))
