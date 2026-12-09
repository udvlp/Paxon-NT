# FlexNet helper

The helper is 32-bit and Windows-only: `cargo build -p flexnet-helper --target
i686-pc-windows-msvc --release`; `PAXON_FLEXNET_TEST_HELPER=<path to that exe>` runs
`cargo test -p flexnet-helper` against it. The host build of the helper serves an in-memory
kernel (`--fake`) for the tests.
