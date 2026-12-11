# Medium-Speed CAN Bus (MS-CAN)

The Medium-Speed CAN bus in the Ford Fusion 2017 SEL operates at 125 kbps and connects body control, comfort, and infotainment modules. MS-CAN is where most user-facing features are controlled, including lighting, climate, instrument displays, and convenience functions. This bus requires specialized adapters with automatic switching capabilities.

## Technical Specifications

### Physical Layer
- **Speed**: 125 kbps (125,000 bits per second)
- **Topology**: Linear bus with 120Ω termination resistors
- **Voltage**: Differential signaling (CAN-H and CAN-L)
- **OBD-II Pins**: Pin 3 (CAN-H), Pin 11 (CAN-L)
- **Wire Gauge**: Typically 22 AWG twisted pair
- **Maximum Length**: ~500 meters (longer distances possible at lower speeds)

### Protocol Details
- **Frame Format**: CAN 2.0A (11-bit identifiers) primarily
- **Arbitration**: CSMA/CD with priority-based access
- **Error Detection**: CRC, frame check, acknowledgment, bit monitoring
- **Ford Extensions**: Proprietary message formats and timing requirements

## Connected Modules

### Primary MS-CAN Modules in 2017 Fusion

| Module | Full Name | CAN ID (Req/Resp) | Primary Function |
|--------|-----------|-------------------|------------------|
| **BCM** | Body Control Module | 726/72E | Body electrical, lighting, security |
| **IPC** | Instrument Panel Cluster | 720/728 | Gauges, displays, warnings |
| **APIM** | Accessory Protocol Interface Module | 7D0/7D8 | SYNC infotainment system |
| **HVAC** | Heating, Ventilation, Air Conditioning | 733/73B | Climate control |
| **DSM** | Driver Seat Module | 727/72F | Power seat controls |
| **PAM** | Parking Aid Module | 731/739 | Parking sensors, cameras |

### Module Characteristics

#### BCM (Body Control Module) - 726/72E
**Primary target for as-built configuration in Faraday**

**Responsibilities:**
- Exterior lighting control (headlights, taillights, turn signals)
- Interior lighting and welcome/goodbye sequences
- Power window and door lock control
- Security system and remote keyless entry
- Wiper and washer control
- Horn and chime control

**As-Built Configuration Examples:**
- Daytime Running Lights (DRL) enable/disable
- Auto-lock when shifting to Drive
- Number of unlock beeps
- Welcome lighting duration and pattern
- Auto-down window behavior

**TPMS Data (DID `0x0201`):**
The BCM aggregates tire pressure sensor readings received from the RTM (Remote Transceiver Module) via LIN and exposes front/rear axle pressures via DID `0x0201` (FORScan: `726-02-01`). Format: 2 bytes where each byte = tire pressure in PSI (e.g., `[0x23, 0x23]` = 35 PSI front, 35 PSI rear). Note: individual per-tire (FL/FR/RL/RR) readings are not exposed on CAN via confirmed UDS DIDs; the BCM processes them internally before presenting the axle-level summary.

**Faraday Access:**
```bash
# Read BCM as-built configuration
faraday asbuilt dump --module bcm

# Modify DRL setting
faraday asbuilt write --module bcm --feature drl_enabled --value true

# Read specific as-built block
faraday read-did --module bcm 0x726A
```

#### IPC (Instrument Panel Cluster) - 720/728
**Dashboard display and gauge control**

**Responsibilities:**
- Speedometer, tachometer, fuel gauge display
- Warning lamp control (MIL, ABS, airbag, etc.)
- Digital display content (odometer, trip, DTE)
- Audio chimes and warning sounds
- Language and units selection

**Configurable Features:**
- Digital speedometer display enable
- Welcome animation on startup
- Gauge sweep behavior
- Warning chime volume levels
- Display brightness and contrast
- TPMS display units (`tpms_display_units`: psi / kpa / bar via DID `0x0401`, FORScan: `720-04-01`)

**Common DIDs:**
- `0x720A-720F`: Display configuration blocks
- `0x7211`: Language settings
- `0x7212`: Units (metric/imperial)

#### APIM (Accessory Protocol Interface Module) - 7D0/7D8
**SYNC infotainment system controller**

**Responsibilities:**
- SYNC 3 infotainment system operation
- Bluetooth connectivity and phone integration
- Navigation system control
- Audio system management
- Wi-Fi hotspot functionality (if equipped)

**Configuration Areas:**
- Region and language settings
- Feature enable/disable flags
- Hardware configuration parameters
- Software version management

**Note**: APIM modifications are complex and can affect warranty; proceed with extreme caution.

#### HVAC (Climate Control) - 733/73B
**Automatic climate control system**

**Responsibilities:**
- Temperature control and regulation
- Fan speed and distribution control
- A/C compressor control
- Rear window defrost
- Auto-climate logic

**Configurable Parameters:**
- Default temperature settings
- Auto-climate behavior
- Fan curve adjustments
- Defrost logic timing

#### DSM (Driver Seat Module) - 727/72F
**Power seat positioning and memory**

**Responsibilities:**
- Power seat position control
- Seat memory storage and recall
- Lumbar and side bolster adjustment
- Heated/cooled seat control (if equipped)

#### PAM (Parking Aid Module) - 731/739
**Parking assistance systems**

**Responsibilities:**
- Ultrasonic parking sensor monitoring
- Reverse camera interface
- Active park assist (if equipped)
- Cross-traffic alert

## Bus Loading and Performance

### Typical MS-CAN Utilization
- **Key off**: ~5-10% (modules in sleep/wake cycles)
- **Ignition on**: ~20-35% utilization
- **Active features**: +10-20% (climate, audio, navigation)
- **Diagnostic active**: +3-8% additional load

### Performance Characteristics
- **Lower priority**: MS-CAN has lower urgency than HS-CAN
- **Comfort features**: Most functions are convenience rather than safety
- **Sleep modes**: Modules enter low-power states to preserve battery
- **Wake-up events**: CAN traffic can wake sleeping modules

## Diagnostic Access Challenges

### Access Complexity
Unlike HS-CAN's standardized OBD-II access, MS-CAN requires:
- **Specialized adapters**: Standard ELM327 cannot access MS-CAN
- **Bus switching**: Adapters must switch from HS-CAN (pins 6/14) to MS-CAN (pins 3/11)
- **Ford-specific protocols**: Proprietary extensions beyond standard UDS
- **Module-specific timing**: Different response time requirements

### Adapter Requirements
MS-CAN access requires an STN-based adapter (vLinker FS, OBDLink) with
automatic `STCP 25` bus switching — exactly what the faraday STN driver
does on every MS-CAN command. Generic ELM327 adapters refuse MS-CAN with
an actionable error.

```bash
# Verify MS-CAN access with a read-only BCM heartbeat read
faraday read-did --module bcm F101
# Expected: DID F101: 01

# Verify the cluster answers too
faraday read-did --module ipc F101
```

### Module Wake-Up
MS-CAN modules may be in sleep mode. Normal diagnostic traffic (any UDS
request) wakes them; there is no separate wake command:
```bash
# Poll a module until it answers
faraday read-did --module bcm F101
```

## As-Built Configuration Access

### Reading Configuration
```bash
# Read all as-built blocks from BCM
faraday asbuilt dump --module bcm --output bcm_config.yml

# Read specific feature status
faraday asbuilt show --module bcm --feature auto_lock_on_drive
faraday asbuilt show --module ipc --feature digital_speedometer
```

### Writing Configuration
**⚠️ Requires Security Access and Extreme Caution**

```bash
# Enable DRL (with all safety checks)
faraday asbuilt write --module bcm --block 726-01 --byte 3 --bit 2 --value 1 --commit

# Apply configuration profile
faraday profile apply my-fusion-config.yml  # Dry-run preview first; add --commit to write
faraday profile apply my-fusion-config.yml --commit   # Apply changes
```

### Example Configuration Profile
```yaml
# my-fusion-config.yml
vehicle:
  vin: "3FA6P0H7XHR123456"
  model: "Fusion 2017 SEL"

modules:
  bcm:
    drl_enabled: true
    auto_lock_on_drive: true
    unlock_beeps: 2
    welcome_lighting: true
    welcome_duration: 30  # seconds

  ipc:
    show_digital_speedometer: true
    welcome_animation: true
    gauge_sweep_on_startup: true
    metric_units: false
```

## Network Topology

### Physical Bus Layout
```
    BCM ────┬──── IPC ────┬──── APIM ───┬──── HVAC ───┬──── DSM ────┬──── PAM
    726     │     720     │     7D0     │     733     │     727     │     731
            │             │             │             │             │
      ┌─────┴─────────────┴─────────────┴─────────────┴─────────────┴─────┐
      │                     MS-CAN Bus                                     │
      │                125 kbps, Pins 3/11                                │
      └───────────────────────┬────────────────────────────────────────────┘
                              │
                        OBD-II Connector
                      Faraday Access Point
```

### Gateway Connections
MS-CAN modules may communicate with HS-CAN through:
- **BCM as gateway**: Some cross-bus message routing
- **Dedicated gateway modules**: In some configurations
- **Direct bridging**: For critical safety information

## Module Sleep and Wake Management

### Sleep Behavior
MS-CAN modules implement sophisticated power management:
- **Timed sleep**: Enter sleep mode after inactivity timeout
- **Deep sleep**: Minimal power consumption, slower wake-up
- **Network wake**: Can be awakened by CAN traffic

### Wake-Up Strategies
- Any UDS request wakes a sleeping module; retry a heartbeat DID read
  (`read-did --module bcm F101`) after ignition-on
- Session entry (`faraday session --module bcm extended`) also raises the
  module

### Power Management Impact
- **Battery drain**: Active diagnostics prevent sleep modes
- **Session management**: Limit diagnostic session duration
- **Graceful disconnect**: Allow modules to return to sleep

## Security and Access Control

### Security Levels
MS-CAN modules typically have:
- **Open access**: Basic information and status
- **Protected access**: Configuration and as-built data
- **Secure access**: Critical features and programming

### Authentication Requirements
```bash
# Extended session required for most configuration access
faraday session --module bcm extended

# Security access runs automatically inside every committed write
faraday asbuilt write --module bcm --feature drl_enabled --value true --commit
```

## Common MS-CAN Operations

### Feature Discovery
```bash
# List every catalogued feature with its current value
faraday asbuilt list --module bcm
faraday asbuilt list --module ipc
```

### Configuration Management
```bash
# Create a baseline snapshot
faraday asbuilt snapshot --module bcm --output ./bcm_baseline.json

# Show configuration differences against the snapshot
faraday asbuilt diff --module bcm --snapshot ./bcm_baseline.json

# Restore previous configuration (dry-run by default; --commit writes)
faraday asbuilt restore ./bcm_baseline.json --commit
```

### Bulk Operations
```bash
# Apply multiple features atomically (rolls back on any failure)
faraday profile apply fleet-standard.yml --commit
```

## Troubleshooting MS-CAN Issues

### Common Problems

#### No Module Response
- Measure the MS-CAN bus at pins 3/11 (idle ≈ 2.5 V, 60 Ω termination)
- MS-CAN switching requires an STN-based adapter (vLinker FS, OBDLink);
  ELM327 adapters refuse it with an actionable error
- Confirm the adapter switched: `faraday read-did --module bcm F101`
  (heartbeat DID answered only over MS-CAN)

#### Partial Module Access
- Poll each MS-CAN module directly: `faraday read-did --module ipc F101`,
  `faraday read-did --module apim F101`, ...
- The TUI Health tab shows per-module heartbeat, voltage, and software
  part number

#### Configuration Write Failures
- Preconditions are enforced automatically: KOEO, battery ≥ 12.4 V, and
  no communication DTCs; the refusal message names the failed check
- Review `~/.local/share/faraday/audit.jsonl` (one JSONL record per
  operation, schema 2)

### Signal Quality Issues
- **Lower frequency**: 125 kbps more susceptible to interference
- **Longer distances**: MS-CAN wiring spans more of the vehicle
- **Multiple modules**: More potential failure points

## Safety Considerations

### Feature Dependencies
Many MS-CAN features interact:
- **Lighting sequences**: BCM controls multiple lighting zones
- **Security system**: BCM coordinates locks, alarm, immobilizer
- **Display warnings**: IPC shows status from multiple modules

### Safe Modification Practices
1. **Always snapshot**: Create full backup before changes
2. **Test incrementally**: Change one feature at a time
3. **Verify functionality**: Test all affected systems
4. **Document changes**: Maintain change log
5. **Plan rollback**: Know how to restore original configuration

### Module Interdependencies
```
BCM ←→ IPC: Warning lamp control, chimes
BCM ←→ APIM: Button inputs, display requests
IPC ←→ APIM: Display coordination
HVAC ←→ BCM: Climate status indicators
```

## Related Documentation

- [HS-CAN.md](HS-CAN.md) - High-speed CAN bus (powertrain modules)
- [AsBuilt.md](AsBuilt.md) - As-built configuration concepts
- [Adapters.md](../hardware/Adapters.md) - Adapters supporting MS-CAN access
- [FORScan.md](FORScan.md) - FORScan MS-CAN compatibility

## References

- Ford Service Manual - 2017 Fusion Body Control System
- ISO 11898-1:2015 - Controller area network (CAN) specification
- Ford TSB 19-2109 - Body Control Module Configuration Procedures
- CyanLabs Forum - Ford MS-CAN Module Documentation