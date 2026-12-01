# Driver rebase plan: from our 0.2.2 copy to ismail's 0.2.6

Written 2026-11-30. A plan for the owner's yes; nothing changed yet.

## Why

Audra ships its own copy of ismail-bahloul's `snd-usb-babyface-pro` driver (`driver/`, a subtree of babyface-pro-linux at **v0.2.2**, plus Audra's changes). Upstream is now at **v0.2.6** (2026-11-30): 73 commits, about 2,800 changed lines in `babyfacepro-ctl.c`, 960 in `babyfacepro.c`. Carrying our own fork means every upstream fix has to be redone here, and users can't use upstream's packages (it has an **AUR package** for Arch). Basing on upstream means fewer changes of our own and a wider reach.

## What differs (control names the app sees)

Compared by the `.name = "…"` strings in both `babyfacepro-ctl.c` files:

| Only in our copy | Used by Audra for | Upstream 0.2.6's way |
|---|---|---|
| `Raw Crosspoint` (9 uses in the crates) | output phase and M/S (`tuxmix-core/src/babyface.rs`, `mixer.rs`) | `MS Processor Switch`, phase and Trim through its crosspoint cache (9dba270) |
| `DSP Block` (9 uses) | the unit's DSP settings sent as one block (issue #15, `device.rs`) | per-control EQ and its fixes (f04c28f, 2be6922); check what of the block is still needed |
| `FX Engine Switch` (1) | Reverb and Echo on the unit | `Host FX Switch`, 14-channel PCMs, `FX Send` / `FX Return` per source and output (24c2d12, a0a06fa) |
| `Cross Playback Volume` (2) | Mono (the crossed crosspoints) | `Main Mono Switch` (390a97d) |
| `FX Return Playback Volume` | the FX return levels, and whether Reverb and Echo are offered at all | `FX Return` (another name and shape; it counts 0x4000 as 0 dB where Audra uses 0x2000, so a naive mapping plays 6 dB louder) |

Upstream also adds what Audra doesn't use yet: `Cue` (Main plays another output's submix), `Dim Level`, `EQ for Record Switch` (a PLAN.md gap), `Width`, `Trim Volume`, one ref level per instrument input, each input's EQ on its own channel, and the unit's MIDI ports in proprietary mode.

## What the control map found (2026-11-30)

The full map with file:line for every claim: [driver-control-map.md](driver-control-map.md). In short:

| Our control | Upstream 0.2.6 | Verdict |
|---|---|---|
| `Raw Crosspoint` | `MS Processor Switch` only mutes AN2 in outputs 0 and 1; no output phase | **No equivalent**: output phase, output and source M/S, and the clear that keeps the FX return out of the FX send. Needs our driver or an upstream patch |
| `DSP Block` | input EQ through each strip's `ANx EQ` controls (now on the right channels) | **Partly**: input EQ yes; Main, Phones and AS EQ no |
| `FX Engine Switch` | `Host FX Switch`, the same USB request | **Same, one to one** |
| `Cross Playback Volume` | `<src> Width` (same formula); `Main Mono Switch` (PH3/4 only) | **Width the same; Mono partly** |

**Risks of running Audra on upstream 0.2.6 today:**
- **Stereo Split can play louder in the speakers:** upstream writes a split playback pair's left channel at a fixed 0 dB into AN1/2, even with its fader down, and Audra's undo for that needs `Raw Crosspoint`.
- Upstream settings Audra never reads (Cue, Main Mono, Trim up to +6 dB, MS Processor, Width) stay as another tool left them.
- Shared controls that differ: upstream's FX Send sends AN1 into both sides; phase covers AN1-4 and flips the left side only; the ref level has two values.

**And in our own copy:** its Dim writes an absolute -20 dB on the Phones, so it would raise a Phones level that's below -20 dB. Audra itself never switches it (it handles the DIM button itself in the regular mode, and its own Dim call needs the other mode), so only another mixer program could. Upstream's Dim is a relative cut. Fixed by the rebase.

## The plan

1. **Map every Audra-only control to upstream's equivalent**, control by control, from both sources and the protocol notes (`tools/usbdump/PROTOCOL.md`), with what Audra writes and what upstream writes for the same sound. Where upstream has no equivalent (likely parts of `DSP Block`), note it.
2. **Make Audra work with both drivers, safely.** On upstream's driver Audra turns off what it can't do safely (Stereo Split, output phase and M/S, Main/Phones/AS EQ) and says why, maps the FX return's scale exactly (never 6 dB louder), and reads upstream's own settings (Cue, Main Mono, Trim, MS Processor, Width) so nothing is left on unseen. `tuxmix-core`'s ALSA backend already finds controls by name. Use our control when it's there, upstream's when it's there, and say plainly in the app what an older driver can't do (as it does now: "update the driver for Mono"). Simulation tests for both sets.
3. **Offer upstream what it lacks**, one small pull request at a time, each with the owner's yes (as #63 was), only where Audra truly needs it.
4. **Switch the package** to upstream 0.2.6 (plus only the patches upstream hasn't taken), so `snd-usb-babyface-pro-dkms` is upstream's driver. Arch users can use upstream's AUR package with Audra right away.
5. **Safety:** this changes what plays where (phase, M/S, Mono, the FX bus). Opus and Fable review it side by side, the listener-safety tests are extended for both drivers, and it ships only after the owner's test card at the unit on each driver.

## Size and order

Steps 1 and 2 are the bulk (a few sessions). Step 3 depends on upstream. Steps 4 and 5 come last. It fits the December plan: map and dual support in the week of Dec 8, the package switch with 0.1.7 if the unit test passes.

## Open questions for the owner

- ~~OK to make Audra work with both drivers first?~~ Yes (the owner, 2026-11-30).
- After the switch, should Audra's own `.deb` still ship the driver? **Recommendation: yes, keep shipping it** until upstream has an equivalent of `Raw Crosspoint` (output phase, M/S, the FX return clear) and output EQ, offered to ismail as small pull requests (your yes each). Until then upstream's driver can't give Audra users everything safely; Audra will still work on it with those features turned off.
