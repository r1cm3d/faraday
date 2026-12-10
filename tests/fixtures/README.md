# Protocol fixtures

Line-oriented transcripts replayed by `replay_fixtures` in
`crates/faraday-emu/src/ecu.rs`.

Each `REQ` line is a full ISO-TP request payload sent to the emulator as
`REQ <can-id-hex> <payload-hex>`. Each following `RESP` line is the reassembled
response payload the emulator must produce: `RESP <payload-hex>`. Lines
starting with `#`, and blank lines, are ignored.

These files currently record deterministic exchanges produced by the PTY
emulator and serve as the regression baseline for the read paths. When real
vehicle captures become available under hardware validation, they can be added
here (or under sibling files) and the same replay test will pin them.
