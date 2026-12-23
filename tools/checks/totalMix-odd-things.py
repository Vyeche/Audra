#!/usr/bin/env python3
"""Odd things a pull request shouldn't slip in (adapted from Terminal
Launcher's check.sh, 2026-11-30). Run by totalMix-hygiene.sh in the public
copy; each failure names the files and the fix; the exit code is the number
of failures.

    python3 -I tools/checks/totalMix-odd-things.py [REPO]

Reads what git has staged (`git ls-files -s -z` and the staged blobs), so a
working copy that differs can't hide anything.

What it checks, and how it differs from Terminal Launcher's:
- no invisible or right-to-left control characters, no symlinks;
- binary files only as pictures, fonts or sounds in the asset folders, none
  over 5 MB (the hygiene limit; the README's tour gif is 2.1 MB);
- scripts stay per user (no sudo, no download piped into a shell, no
  writes into /etc /usr /opt /var /boot), except the few that install the
  driver and run as root by design (ROOT_OK);
- workflows pin every action to a full commit, and pull_request_target only
  in tripwire.yml and welcome.yml, without a checkout.
Not here: the run-permission rule (totalMix-hygiene.sh refuses a 755 file
going to 644, since Audra runs its scripts through bash and python3), and an
import allow-list (Audra is Rust: new crates show in Cargo.toml and
Cargo.lock, which review and Renovate already watch).
"""
import re
import subprocess
import sys
from pathlib import Path

repo = Path(sys.argv[1] if len(sys.argv) > 1 else ".")
files, blob = [], {}  # [(mode, path)], path -> staged sha
out = subprocess.run(["git", "-C", str(repo), "ls-files", "-s", "-z"], capture_output=True, check=True).stdout
for entry in out.split(b"\0"):
    if entry:
        meta, path = entry.decode("utf-8", "surrogateescape").split("\t", 1)
        mode, sha = meta.split()[:2]
        files.append((mode, path))
        blob[path] = sha

fails = 0


def report(name, hits, fix):
    global fails
    if not hits:
        print(f"  ok    {name}")
        return
    fails += 1
    print(f"  FAIL  {name} ({fix}):")
    for h in hits[:20]:
        print(f"          {h}")


_cache = {}


def data(path):
    if path not in _cache:
        r = subprocess.run(["git", "-C", str(repo), "cat-file", "blob", blob.get(path, "")], capture_output=True)
        _cache[path] = r.stdout if r.returncode == 0 else b""
    return _cache[path]


def is_binary(b):
    return b"\0" in b[:8192]


regular = [(m, f) for m, f in files if m != "120000"]

# Invisible and right-to-left control characters make code read differently
# than it runs. Written as escapes, so this file doesn't trip itself.
hidden = re.compile(r"[\u200b-\u200f\u202a-\u202e\u2060-\u2064\u2066-\u2069\ufeff]")
hits = []
for mode, f in regular:
    b = data(f)
    if is_binary(b):
        continue
    for n, line in enumerate(b.decode("utf-8", "replace").splitlines(), 1):
        m = hidden.search(line)
        if m:
            hits.append(f"{f}:{n}: U+{ord(m.group()):04X}")
report("no invisible or right-to-left control characters", hits, "delete them; type the text plainly")
report("no symlinks", [f for m, f in files if m == "120000"], "commit the real file instead")

# Binary files: pictures, fonts and sounds in the asset folders only. A
# community theme's screenshot sits beside its JSON (GitHub issue #29).
assets = re.compile(r"^(docs/images/|docs/figures/|target/wiki/images/|crates/app/assets/).+\.(png|gif|jpe?g|webp|svg|ttf|otf|wav|ogg)$|^docs/themes/[a-z0-9-]+\.png$")
report("binary files are only pictures, fonts or sounds in the asset folders",
       [f for m, f in regular if is_binary(data(f)) and not assets.match(f)],
       "keep other binaries out of the repository")
report("no file over 5 MB", [f"{f} ({len(data(f)) // 1024} KB)" for m, f in regular if len(data(f)) > 5 * 1024 * 1024],
       "shrink it or leave it out")

# Scripts stay per user. The driver's install path needs root by design;
# everything else (the checks, the captures, a contributor's new script)
# must not.
ROOT_OK = {
    "install.sh",
    "packaging/driver/postinst",
    "packaging/driver/prerm",
    "driver/tools/kernel/mix_display_probe.sh",
    "driver/tools/kernel/regress.sh",
    "driver/tools/kernel/selhold_probe.sh",
    "driver/tools/kernel/selhold_probe2.sh",
}
bad = [(re.compile(r"(^\s*|[;&|(`]\s*|\$\(\s*)sudo\s"), "sudo"),
       (re.compile(r"\b(curl|wget)\b[^#\n]*\|\s*(sudo\s+)?(ba|z|da)?sh\b"), "a download piped into a shell"),
       (re.compile(r"(>>?\s*|\b(cp|mv|install|tee|ln|rm|mkdir|touch|chmod|chown)\b[^#\n]*\s+)[\"']?/(etc|usr|opt|var|boot)/"), "a system folder")]
hits = []
for mode, f in regular:
    b = data(f)
    if f in ROOT_OK or is_binary(b):
        continue
    if not (f.endswith(".sh") or re.match(rb"#!\s*/(usr/)?bin/(env\s+)?(ba|da|z)?sh\b", b[:40])):
        continue
    for n, line in enumerate(b.decode("utf-8", "replace").splitlines(), 1):
        if line.lstrip().startswith("#"):
            continue
        hits += [f"{f}:{n}: {what}" for rx, what in bad if rx.search(line)]
report("scripts stay per user (no sudo, no download piped into a shell, no system folders)", hits,
       "only the driver's install scripts run as root; keep the rest under the user's own folders")

# Workflows: every action pinned to a full commit; pull_request_target only
# in the tripwire and the welcome note (it has to comment on forks' pull
# requests), neither of which ever checks out a pull request's code.
TARGET_OK = {".github/workflows/tripwire.yml", ".github/workflows/welcome.yml"}
hits = []
for mode, f in regular:
    if re.match(r"^\.github/workflows/.+\.ya?ml$", f):
        text = data(f).decode("utf-8", "replace")
        for n, line in enumerate(text.splitlines(), 1):
            m = re.match(r"^\s*(?:-\s+)?['\"]?uses['\"]?\s*:\s*['\"]?([^'\"\s#]+)", line)
            if m and not m.group(1).startswith("./") and not re.search(r"@[0-9a-f]{40}$", m.group(1)):
                hits.append(f"{f}:{n}: {m.group(1)} isn't pinned to a full commit SHA")
        code = "\n".join(line for line in text.splitlines() if not line.lstrip().startswith("#"))
        if "pull_request_target" in code and (f not in TARGET_OK or "actions/checkout" in code):
            hits.append(f"{f}: pull_request_target (only tripwire.yml and welcome.yml may use it, without a checkout)")
report("workflows pin every action and keep pull request code away from secrets", hits,
       "pin actions to a commit SHA; use pull_request")
sys.exit(fails)
