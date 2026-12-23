# Bundled Hex

Kestrel release tarballs include the official Linux x86_64 build of
[Hex](https://github.com/anomalyco/hex) 3.9.1 so `dictate` and `open hex` work
without a separate Hex installation.

- Binary location in a release tarball: `lib/hex`
- Installed location: `~/.local/lib/kestrel/hex`
- Override: `KESTREL_HEX=/path/to/hex`
- Fetch/verification script: `scripts/fetch-hex.sh` (verifies the Anomaly
  release-service SHA-256 and ed25519 signature before bundling)
- License: MIT (see `LICENSE`); third-party notices: `THIRD_PARTY_NOTICES.md`
