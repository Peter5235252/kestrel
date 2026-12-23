# Packaging templates

`install.sh` is the rootless, per-user installer and writes the appropriate
service definition for the detected manager. These templates are for distro
packagers who install the binary at `/usr/bin/kestrel` and want native
system service files.

| Manager | Template | Typical install path |
| --- | --- | --- |
| systemd | `kestrel.service` | `/usr/lib/systemd/user/kestrel.service` or system unit |
| runit | `runit/kestrel/run`, `runit/kestrel/log/run` | `/etc/sv/kestrel/` |
| OpenRC | `openrc/kestrel` | `/etc/init.d/kestrel` (or user `~/.config/rc/init.d/`) |
| dinit | `dinit/kestrel` | `/etc/dinit.d/kestrel` (or user `~/.config/dinit.d/`) |
| s6 | `s6/kestrel/run` | `/etc/s6/service/kestrel/` |
| SysVinit | `sysvinit/kestrel` | `/etc/init.d/kestrel` |
| XDG autostart | `autostart/kestrel.desktop` | `/etc/xdg/autostart/kestrel.desktop` |

Adjust `--asr-model-dir` or put the streaming model in the default XDG data path
(or set `asr_model_dir` in the user's config file). The 2026 streaming ASR model
and the `sherpa-onnx`/`onnxruntime` libraries are not bundled by these templates.
