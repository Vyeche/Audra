# Rules for AI helpers working on Audra

These apply to any AI agent (Claude, Codex, Copilot, local models, others) that writes code, issues or pull requests for this repository. People are welcome to follow them too.

## Before you open a pull request

1. Run the gauntlet: `bash tools/checks/totalMix-gauntlet.sh` (add `--shots` if anything on screen changed).
2. Paste its last line from `target/gauntlet/summary.txt` into the pull request, as it came out. Never write "tests pass" without that output.
3. Fill in the pull request form, including "AI-assisted? Yes, with: …". If you open the pull request from the command line or the API, the form is skipped, so write the body in the order below yourself.

## Issue and pull request text: plain words first

The maintainer has to see at a glance what is being fixed or added, and whether it's a bug fix or a new feature. Every issue and pull request an AI helper writes uses this order, top to bottom, including ones opened with `gh pr create --body`, `gh issue create` or the API:

1. **In plain words:** one or two sentences anyone could follow, with no code names, file names or abbreviations. Say what changes for someone using Audra, or what goes wrong today.
2. **Type:** one of Bug fix, New feature, Improvement, Docs, Maintenance (dependencies, checks, tooling) or Security.
3. **Who notices:** people using Audra, contributors, or nobody (internal only).
4. **Why:** the problem or need, in everyday words.
5. **What changed** (pull request), **What you'd like** (idea) or **Steps to see it** (bug): a short list.
6. **How it was checked:** the gauntlet line, the simulation, a real unit, screenshots.
7. **Technical details:** files, functions, logs, links, issue numbers. Jargon is fine here, and only here.

Titles say the result in plain words: "Fix: the headphone knob no longer changes the speakers", not "fix(mixer): clamp out_idx". A prefix such as "Fix:" is fine, as long as the words after it are plain.

## Safety

Audra routes microphones (often with 48V phantom power) to speakers, headphones and streams. A mistake can cause feedback or a loud burst.

- A change to what plays where, levels, mutes, solo, Mute FX, the FX returns, the stream or recording needs a test that shows the result: see `crates/app/src/listener_safety_tests.rs`. The gauntlet's safety gate checks for one.
- Lower levels may land at once; raised levels glide (`set_level_gently`). Keep it that way.
- Never send an open mic (48V, or high gain) into the speakers, and never let its reverb play there.

## Tests and the machine

- Tests and checks use the simulation (`--mock`) and `--screenshot`. They never open a window, play a sound, restart or reconfigure PipeWire, or write to a real Babyface.
- Write outputs under `target/`.

## Public text is public

Issues, pull requests and their comments are public and permanent.

- Before posting, remove local paths, hostnames, IP addresses, user names, email addresses and tokens from your text and from any logs.
- Use made-up names in examples and fixtures.
- Don't paste other people's copyrighted material.

## Style

- Plain English in the interface, for people who aren't audio engineers: say what a control does for them.
- Follow the code around you (long lines are fine; formatting isn't checked).
- Comments say why, with the issue or review that asked for it.
