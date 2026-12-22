# GPUI 0.2.2

The Windows renderer uses a local Apache-2.0 copy of [GPUI 0.2.2](https://crates.io/crates/gpui/0.2.2). The published crate SHA-256 is `979b45cfa6ec723b6f42330915a1b3769b930d02b2d505f9697f8ca602bee707`. Its license is in [LICENSE-APACHE](gpui/LICENSE-APACHE). Keep the compiled library sources, resources, build script, README, license, manifest and source metadata when updating. Example and test targets are omitted.

The two Windows changes expose USE_WARP in src/gpui.rs and select DXGI EnumWarpAdapter in src/platform/windows/directx_devices.rs before device creation. The default path still uses the original adapter selection. The taffy conversion specifies f32 explicitly for current Rust, and the Metal source has indentation-only changes.

To upgrade, verify the published archive digest against Cargo's registry, compare the local edits with the new upstream renderer, and prefer an upstream rendering switch if one becomes available. Run the desktop suite with V2RAYN_TEST_WARP unset and then set to 1. The variable only affects --ui-smoke.
