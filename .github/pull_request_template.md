<!-- Title: say the result in plain words, such as "Fix: the headphone knob no
     longer changes the speakers", not "fix(mixer): clamp out_idx". -->

## In plain words

<!-- One or two sentences anyone could follow, with no code names, file names
     or abbreviations. What changes for someone using Audra? -->

## Type

<!-- Keep one line and delete the rest. -->
- Bug fix
- New feature
- Improvement
- Docs
- Maintenance (updates, checks and tools behind the scenes)
- Security

## Who notices

<!-- Keep one line and delete the rest. -->
- People using Audra
- Contributors
- Nobody (internal only)

## Why

<!-- The problem or need, in everyday words. -->

## What changed

<!-- A short list. -->
-

## How it was checked

- [ ] `bash tools/checks/totalMix-gauntlet.sh` passed (paste its line below)
- [ ] Tried in the simulation (`cargo run --release -p audra -- --mock`)
- [ ] Tried on a real Babyface Pro FS (driver version: )
- [ ] N/A (docs, templates or pictures only)

<!-- The gauntlet's last line (target/gauntlet/summary.txt), as it came out, for example:
     GAUNTLET: PASS (build ok, tests ok, lints ok, safety ok, hygiene ok; 861 tests passed) at abc1234 against origin/main -->

```
GAUNTLET: ...
```

## Technical details

<!-- Files, functions, logs, links. Jargon is fine here, and only here.
     Link the issue it closes: "Closes #12". -->

**Safety** (fill this in if the safety gate says "touched"):
<!-- What can now play where: which inputs reach the speakers, the headphones
     or the stream, and at what level. Name the test that shows it
     (crates/app/src/listener_safety_tests.rs). -->

**Screenshots:**
<!-- If something on screen changed, add before and after pictures, from
     `bash tools/checks/totalMix-gauntlet.sh --shots` (target/gauntlet/shots)
     or the pull request's "screenshots" download. -->

**AI-assisted?**

- [ ] No
- [ ] Yes, with: <!-- which tool or model -->

- [ ] I removed local paths, hostnames, user names and tokens from this text and from any logs.
