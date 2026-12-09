# Security Policy

Audra is a local mixer app with a kernel driver. It makes no internet connections and sends nothing anywhere. What it does have:

- **A kernel driver** (`driver/`, `snd-usb-babyface-pro`), which runs with full rights inside Linux. A bug there can crash the machine. Reports about it are the most important kind.
- **Optional local controls**, all off unless you switch them on: the automation socket (`--control`, a Unix socket only your own user can reach), the OSC control surface (it listens on this computer only, 127.0.0.1, but every user and program on this computer can reach it while it's on; it can move levels, which glide up rather than jump, however many messages arrive, and it can never switch 48V or LOOP on by itself: those wait for your own presses), and MIDI (any program on the ALSA sequencer can send to Audra's port while MIDI is on).
- **Files it reads**: its settings, snapshots, workspaces, presets and colour themes (JSON). A crafted file that crashes or freezes Audra is worth reporting.
- **Sound safety**: anything that can make Audra play a sudden loud sound, or send an open microphone to the speakers without saying so, is treated as a security issue too.

## How the code is checked

Every change to Audra's working repository is scanned on our own runner by three tools: gitleaks (secrets left in the code), semgrep (risky code patterns) and trivy (known holes in the libraries Audra uses). The scan reports problems for a person to read; it doesn't block anything by itself. Library updates come from Renovate (settings in [renovate.json](renovate.json)), and each update is built and tested before it's merged. Renovate and that scan run on our own systems.

On GitHub, these are on for this repository:

- **The gauntlet** (`.github/workflows/gauntlet.yml`): the lints, the hygiene and safety checks on every pull request, plus the build and the tests on every one that changes code; required before a merge. The Tripwire holds back a pull request from outside the project that changes the checks themselves until a maintainer has looked.
- **CodeQL** code scanning.
- **OpenSSF Scorecard** (`.github/workflows/scorecard.yml`), which scores the repository's security habits every week.
- **Dependabot security updates** for the Rust libraries and the GitHub Actions the checks use.
- **Secret scanning with push protection.**

## Supported versions

Only the latest preview release gets fixes. Please reproduce a problem on the latest release first.

## Reporting a vulnerability

Please don't open a public issue, discussion or pull request for a vulnerability.

- **Report it privately:** [github.com/Vyeche/Audra/security/advisories/new](https://github.com/Vyeche/Audra/security/advisories/new) (GitHub's private vulnerability reporting). Only you and the maintainers see it until it's fixed.
- **What to include:** the Audra version (top left of the window), your Babyface model (Audra is made for the Pro FS), the driver version (`dkms status`), your distribution and kernel, steps to reproduce, and any log (`RUST_LOG=debug audra`). Remove your user name, paths and hostnames from logs.

## How disclosure works

1. We acknowledge your report within 7 days.
2. Within 14 days we confirm whether it's a vulnerability and agree a plan with you.
3. We aim to release a fix within 90 days, sooner for anything that can harm hearing, speakers or the system.
4. Then we publish a GitHub Security Advisory, with a CVE when one applies, crediting you unless you'd rather not be named.

Until the advisory is out, we keep it between you and us (coordinated disclosure), and ask you to do the same.

Out of scope: RME's own software and firmware, PipeWire and ALSA themselves (report those to their projects), and anything that needs an attacker to already run code as your user.
