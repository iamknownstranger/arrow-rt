# arrow-rt

arrow-rt contains a descriptor validator, a reader for uncompressed Arrow IPC
streams with one Float64 field, and masked Float64 kernels. The Rust bridge
uses sealed Linux memfds to send streams over Unix datagrams or as child-process
stdin. The Rattle sources currently expose a byte-slice airlock.

## Threat model

Treat IPC headers, buffer offsets, sizes, and contents as untrusted. The
transport assumes a stable stream for the lifetime of each read. In-process
descriptors also require live input memory with the declared extents and
exclusive output ownership. The descriptor used by the airlock is an internal
representation of two primitive buffers. Apache Arrow C Data Interface
producers must be adapted at the boundary using their own ABI and ownership
rules.

Validity bits are LSB-first and indexed at the physical row, including the
array offset. The filter output starts at logical row zero. A 64-byte
alignment tag refers to the effective data address after applying the offset.
SIMD additionally needs the corresponding CPU and OS feature support.

## Requirements and checks

The native target is little-endian x86-64 Linux. The Rust bridge uses Linux
for memfd transport. Run the Rust checks with
`cargo test --locked --manifest-path rust-bridge/Cargo.toml`. Run
`scripts/fetch_arrow_testing.sh` before checking the pinned Apache Arrow IPC
fixture. `ARROW_TESTING_DIR` overrides the default `.arrow-testing` directory.

Set `ANTT_LIB_DIR` to the upstream `antt/lib` directory, make `antt` available
on PATH, and run `scripts/check_antt.sh` for a cold AnTT check. The checker
stages the required SPDX headers using AnTT comment syntax in a temporary
directory. This check covers standalone specifications and lemmas. A native
Rattle verdict also requires compiling the `.rattle` sources as `.rt` modules
and discharging the compiler-generated obligations.

See [How Rattle verifies a program](docs/rattle.md) for the language and
toolchain analysis.
