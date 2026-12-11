# Hardware Validation Guide

> **Per-validation steps live in
> [HARDWARE_VALIDATION_LOG.md](HARDWARE_VALIDATION_LOG.md)** — the runbooks
> (commands, expected results, record tables) and the status board. This
> guide covers everything around them: physical setup, adapter detection,
> the emulator rehearsal, troubleshooting, and safety rules. Read it once
> before your first garage session; consult it when something misbehaves.

## Prerequisites

### Hardware Requirements

- **OBD-II adapter**: Vgate vLinker FS (USB) or a compatible ELM327-based
  adapter — see [Adapters.md](Adapters.md) for the compatibility matrix
- **Vehicle**: Ford Fusion 2017 SEL (primary target)
- **Computer**: Linux system with a USB port
- **USB cable** for the adapter

### Software Prerequisites

- Release binaries built and verified: `make release/verify`
- Serial device permissions for your user (see [Device Path Detection](#device-path-detection))
- Vehicle in a safe diagnostic state (checklist below)

### Safety Checklist

**⚠️ CRITICAL SAFETY REQUIREMENTS**

Before connecting to your vehicle:

- [ ] Engine OFF, ignition in KOEO (Key On, Engine Off) position
- [ ] Battery voltage ≥ 12.4 V (check with a multimeter if uncertain)
- [ ] No active communication DTCs in the vehicle
- [ ] Parking brake engaged
- [ ] Vehicle in a safe, well-ventilated area

## Hardware Setup

### Adapter Connection

```bash
# Connect the vLinker FS via USB, then check detection
lsusb | grep -i "cp210x\|ftdi\|prolific"

# Check the serial device was created
ls -la /dev/ttyUSB* /dev/ttyACM*
```

Bluetooth adapters are **not supported** — use a USB adapter.

### Device Path Detection

1. **Baseline**: list existing serial devices *before* connecting:
   ```bash
   ls /dev/tty*
   ```
2. **Connect** the adapter to the vehicle's OBD-II port and the laptop; wait
   2–3 seconds for enumeration.
3. **Find the new device**: list again — the new entry is the adapter.
   Common paths:
   - `/dev/ttyUSB0` — FTDI-based adapters (most common)
   - `/dev/ttyACM0` — CDC ACM adapters
4. **Verify with kernel messages**:
   ```bash
   dmesg | tail -10
   # expect: ftdi_sio ... converter now attached to ttyUSB0
   ```
5. **Non-default paths**: pass the path explicitly or via the environment:
   ```bash
   faraday --adapter /dev/ttyACM0 vin
   export FARADAY_ADAPTER=/dev/ttyACM0
   ```
6. **Multiple USB serial devices**: unplug what you don't need, or create a
   udev rule for a stable name:
   ```bash
   lsusb
   udevadm info --name=/dev/ttyUSB0
   ```

The adapter must be configured for **HS-CAN at 500 kbps, 11-bit CAN IDs,
ISO 15765-4 (CAN 11/500)** — the default behavior of the vLinker FS and
quality ELM327 clones.

### Vehicle Connection

1. **Locate the OBD-II port**: usually under the dashboard, left of the
   steering column
2. **Connect the adapter**: firmly seated, LED indicators active
3. **Key to ON**, engine OFF (KOEO) — unless the runbook says otherwise

## Emulator Rehearsal

Run every planned validation against the emulator **first**. This proves the
command lines, output formats, and your own familiarity before the car is
involved, and it is required by the log's session rules.

```bash
make emu                       # starts faraday-emu, symlink at /tmp/faraday-dev
faraday --adapter /tmp/faraday-dev vin
faraday --adapter /tmp/faraday-dev asbuilt show --module bcm --feature unlock_beeps
```

The emulator boots with VIN `1FA6P8TH5H5123456`, ~800 rpm (engine running —
use `--engine-off` to rehearse write preconditions), and ~14.1 V. Its fault
knobs (`--fail-write-after N`, refusal modes) let you rehearse failure paths
too. Full details: `faraday-emu --help`.

## Troubleshooting

### No device found

```bash
ls -la /dev/ttyUSB* /dev/ttyACM*   # physical connection
dmesg | tail -20                   # enumeration errors
ls -la /dev/ttyUSB0                # permission bits
```

Checklist: different USB port, different cable (data vs power-only), adapter
LED on, ELM327-compatible firmware.

### Permission denied

```bash
sudo usermod -a -G dialout $USER   # then log out and back in
```

### Communication timeouts

- Verify the vehicle is in KOEO
- Try a different USB port
- Check adapter LED indicators

### Protocol errors

```bash
faraday -vvv vin 2> faraday-debug.log
```

Read the log for the exact AT command or UDS exchange that failed — the
trace lines are also the evidence format the validation runbooks use.

### Vehicle-specific notes (Ford Fusion 2017 SEL)

- Some as-built data may require security access (expected — see the M4
  runbooks in the log)
- Module CAN addresses for this vehicle are documented in
  [../reference/HS-CAN.md](../reference/HS-CAN.md) and
  [../reference/MS-CAN.md](../reference/MS-CAN.md)
- Other Ford vehicles differ in module layout and supported services; do not
  extrapolate results

## Safety Warnings and Best Practices

### Critical safety rules

1. **Never run diagnostics while driving**
2. **Always engage the parking brake during testing**
3. **Don't leave the ignition on for extended periods** (battery drain)
4. **Monitor battery voltage during long sessions**
5. **Never clear DTCs without understanding their meaning**
6. **Create a snapshot before any write operation**
   (`faraday asbuilt snapshot --module <module>`)

### Best practices

1. **Rehearse on the emulator first** — every time
2. **Capture everything with `-vvv`** — the frame logs are the validation
   evidence
3. **Change one thing at a time** and verify physically where possible
4. **Restore after every write experiment** and confirm the baseline
