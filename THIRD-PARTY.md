# Third-party notices

zenix itself is licensed **GPL-3.0-or-later** — the full text is in [LICENSE](LICENSE).

This file lists the third-party components that are redistributed with, or
statically linked into, the zenix binary, together with their licenses. The
packaged `.deb` ships this file, the project `LICENSE` and the license texts
named below under `/usr/share/doc/zenix/`.

## Redistributed as separate files

| Component | Version | License | Shipped as |
|---|---|---|---|
| [herdr](https://github.com/herdrdev/herdr) | 0.9.5 (pinned release binary, `vendor/herdr-pins.tsv`) | Apache-2.0 | `/usr/share/zenix/herdr` — the seed the client copies to `~/.local/bin/herdr` on first run; fetched by `scripts/fetch-herdr.sh`, license text at `licenses/herdr/LICENSE` |

## Statically linked (vendored)

| Component | License | Notices |
|---|---|---|
| herdr-protocol (`vendor/herdr-protocol/`) | Apache-2.0 | `LICENSE-APACHE`, `NOTICE.md` |
| herdr-client (`vendor/herdr-client/`) | Apache-2.0 | `LICENSE-APACHE`, `NOTICE.md` |

Both are copies of the corresponding herdr-gpui crates, kept as **local source**
(they may be edited when a daemon change needs it); `vendor/HERDR_UPSTREAM.md`
records the upstream commit and the resync command, and the `NOTICE.md` files
name what was adapted upstream and at which revision.

## Statically linked DTK shell

The shell, the conversation panel, the settings surface and the terminal's
chrome are built on the **DTK shell** — `dtk-gpui` v0.1.1
(<https://github.com/re2zero/dtk-gpui>, consumed from a local checkout at
`file:///home/zero/deeprs/dtk-gpui`, pinned at `aa7b939`) — and on **gpui-kit
0.11.0**, the behavior layer it draws on.

| Crates | Version | License | Notices |
|---|---|---|---|
| `dtk-gpui` and its workspace crates `theme`, `icons`, `widgets` | 0.1.1 (`aa7b939`) | MIT (the workspace manifest's declared license) | compiled into the binary; listed here and in the manifest |
| `gpui-kit`, `gpui-kit-assets`, `gpui-component`, `gpui-component-macros` | 0.11.0 | Apache-2.0 | compiled into the binary; listed here and in the manifest |
| Lucide icons (embedded by `gpui-kit-assets`) | — | ISC | bundled SVGs; `LICENSE-LUCIDE` travels in the `gpui-kit-assets` crate |

The stack builds on **GPUI** — the crates.io `gpui-pre*` 0.3.14 snapshot —
which is Apache-2.0 and is statically linked as well.

zenix embeds no typeface and ships no asset file: the shell's icons are Rust
assets inside `gpui-kit-assets` (see above), and every text face (UI and
terminal mono alike) is read from the system through `font-kit` at startup.
No font license travels with the package because no font is redistributed.

## Cargo dependencies

The build resolves **580 normal dependencies** — 574 from crates.io, the four
`dtk-gpui` workspace crates from the pinned checkout above, and the two
vendored herdr crates. The Linux dependency graph resolves the same crate set
(581 entries once zenix itself is counted). All are under permissive licenses —
MIT, Apache-2.0, BSD-2/3-Clause, ISC, Zlib, Unicode-3.0, Unlicense, CC0-1.0,
0BSD, MPL-2.0, CDLA-Permissive-2.0 — which are compatible with
GPL-3.0-or-later.

Two dependencies need an explicit election:

- `self_cell` — `Apache-2.0 OR GPL-2.0-only`. zenix takes **Apache-2.0**; the
  `GPL-2.0-only` branch is not used, as it is incompatible with GPL-3.0.
- `ryu` — `Apache-2.0 OR BSL-1.0`. zenix takes **Apache-2.0**.

Reproduce the inventory with (the `sed` collapses `cargo tree`'s repeated
`(*)` markers so each package is counted once):

```bash
cargo tree --target x86_64-unknown-linux-gnu -e normal --prefix none -f "{p}|{l}" \
  | sed 's/ (\*)$//' | sort -u
```
