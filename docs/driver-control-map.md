# Control map: our driver (0.2.2 + Audra) vs upstream 0.2.6

Read-only, 2026-11-30. Key to the citations:
- ours = `driver/tools/kernel/babyfacepro-ctl.c`
- up = `target/upstream-driver/tools/kernel/babyfacepro-ctl.c` (up.h, up.c for the other files)
- bf = `crates/tuxmix-core/src/babyface.rs`
- **[inf]** = inferred, not read.

## 1. Raw Crosspoint

- **(a) Ours:** INTEGER, count 2, -0x8000..0x7fff (ours:3493). A put of `[cell 0..0x3FF, value]` sends one 0x12 request carrying the signed value (ours:3512-3525). It reads back as cell -1, a no-op, and nothing is cached.
- **(b) Audra:** found by `has_ctl_elem` (bf:2053) and written by `write_ctl_integers` (mixer.rs:137). It has four uses:
  - **Output phase and M/S:** `reassert_output` rewrites each source's four signed cells (bf:772-857, write at bf:805). App: app.rs:15985, control_room.rs:1742.
  - **Source M/S:** `set_ms_proc` (bf:2818) and `set_source_ms` (bf:2986). App: app.rs:8922.
  - **Split undo:** `reassert_output(0,…,true)` (bf:2921).
  - **`clear_fx_feedback`:** zeroes 0x150/0x151/0x16A/0x16B, the FX return into the FX send (bf:906-913). It runs at open, when FX goes on and on resume (bf:2055, 3072, 3472).
- **(c) Upstream:**
  - No raw access and no output phase.
  - "MS Processor Switch" only **mutes AN2** in outputs 0 and 1 (up:537, 1943-2005).
  - Phase covers AN1-4 only and inverts the **L register only** (up:544-545). Ours negates both sides (`bf_phased`, ours .h:596-602).
  - Nothing writes the send block's FX-return cells: the restore and the cross clear cover outputs 0-5 only (up:2432, 233). **[inf]** The FX return therefore keeps feeding the FX send.
- **(d) Verdict:** **no equivalent: needs our driver or an upstream patch.**

## 2. DSP Block

- **(a) Ours:** BYTES, count 64 (ours:3539). A put sends the 64 bytes as they are on bulk OUT 0x0A (ours:3463, 3554). An all-zero block is skipped (ours:3560).
- **(b) Audra:** `upload_eq` (bf:870-884) sends Audra-computed blocks (`eq_block.rs`, byte 2 = 0x00+ for inputs, 0x10+ for outputs). It covers the inputs **and** Main, Phones and AS (bf:2978). The driver's own strips are switched off (bf:2057-2065), and `eq_selem` returns None (bf:183). App: app.rs:809.
- **(c) Upstream:**
  - **Inputs:** only the "ANx EQ …" strip controls, with the same names and shape as ours, the right channels (2be6922, up:4201) and the fixed high shelf (f04c28f).
  - **Outputs:** no EQ.
- **(d) Verdict:** **partly.**
  - **Inputs:** Audra already falls back to the strip controls. Whether they sound the same as `eq_block.rs` is **[inf] unverified**: compare known-answer coefficient words.
  - **Output EQ:** no equivalent.

## 3. FX Engine Switch

- **(a) Ours:** BOOLEAN. It sends 0x14 or 0x13 with wValue 0x0c00 and wIndex 0, only while streaming (ours:1045-1076). If on, it is re-sent at stream start (ours babyfacepro.c:955).
- **(b) Audra:** `set_fx_engine` (bf:3060-3076); `clear_fx_feedback` runs first. App: app.rs:7527, gated at fx.rs:1378.
- **(c) Upstream:** "Host FX Switch" sends the **same request** (up:1842-1880, up.h:114). It differs in two ways:
  - It is sent at every session start, on or off (up.c:857).
  - A put while stopped is sent later.
- **(d) Verdict:** **same sound via "Host FX Switch"** (1:1). The FX loop is still blocked by FX Return and the missing feedback clear.

## 4. Cross Playback Volume

- **(a) Ours:** "<src> Cross" and "FX Return Cross": INTEGER, count 2, 0..0x4000, index = pair (ours:860-880). They write the crossed cells (ours:608-640).
- **(b) Audra:** `cross_selem` (bf:680), written in `write_crosspoint` (bf:1006) and read back as fader = own + cross. It serves three features:
  - **Mono:** `can_mono` (bf:1858). App: control_room.rs:1159.
  - **Stereo Width:** bf:1887. App: app.rs:8927.
  - **FX-return cross:** bf:736.
- **(c) Upstream:**
  - **"Main Mono Switch"** (up:2141-2172) sets the width to 0 on **PH3/4 only** (`BF_OUT_MAIN`=1, up:590). That gives L/2 and R/2, like Audra's `mono_sides`. It folds stereo sources and the FX return (up:2164, 2361), not AN1-4; Audra folds those too (bf:248, 996).
  - **"<src> Width"** (-100..100, up:2182-2255) uses Audra's formula, own (1+w)/2 and cross (1-w)/2 (up:507, bf:257). It applies into every output and into the FX send.
- **(d) Verdict:**
  - **Width:** same sound via "<src> Width" (`round(w*100)`), if Audra writes the plain fader level rather than its pre-blended own cell (otherwise the width applies twice).
  - **Mono:** partly. It only works when Audra's Main is PH3/4 (Audra's default is AN1/2, control_room.rs:219), and panned AN1-4 are not folded.
  - **FX Return Cross:** none.

## Shared controls that differ

| Control | Ours | Up 0.2.6 | Effect on Audra |
|---|---|---|---|
| AN1-4 crosspoints | max 0x4000 (ours:550) | max 0x2d41, 0 dB=0x16a0 (up:499, up.h:330) | The wire scale is the same. Audra writes up to 0x4000 (bf:353); above 0x2d41 the write is dropped **[inf: alsa-lib range check]**: not louder, but the cell can go stale. |
| Phase (9dba270) | AN1-4 both sides; stereo sources count 2 (ours:703) | AN1-4, L only (up:544) | A centred mic flips on the left only. Stereo phase is hidden (bf:2871). |
| Ref Level (2f1aa55) | ENUM count 1 (ours:1651) | count 2: IN3, IN4 (up:1279) | Audra sets channel 0 but mirrors both inputs in its model (bf:2766-2775). **[inf]** IN4 is not changed. |
| FX Send Volume (24c2d12) | AN1→L, AN2→R (ours:1395) | AN1 into both sides (up:2295) | The AN1/2 send becomes AN1 only. "AN3/4 FX Send" is missing (upstream has AN3 and AN4). Stereo "<pair> FX Send" matches (up:2461). |
| FX Return (24c2d12) | index = pair, count 2; Audra unity = 0x2000 (bf:3084) | "<out> FX Return", count 1, **0 dB=0x4000** (up:2479, up.h:324) | `has_fx()` is false (bf:2971), so FX is hidden. A mapping must copy raw values: a dB mapping is 6 dB louder. |
| PBx Stereo Split | flag only (ours:769-779) | PB-left 0x2000 into AN1/2 behind the cache (up:903-933); replayed on restore (up.c:408-417) | **Unsafe** (risk 1). |
| Dim | absolute -20 dB on Phones (ours:1268) | relative cut + "Dim Level" | Upstream is never louder. Ours can raise a Phones level below -20 dB **[inf]**. |

## Audra on upstream 0.2.6 today

**What works:**
- It opens as Proprietary (bf:1966).
- Masters, crosspoints, input EQ, stereo FX sends and AN width.

**What is refused or hidden:**
- Output phase, output and source M/S (bf:2821, 2992, 3020, 3031).
- Output EQ.
- Mono (bf:1868).
- Stereo width and stereo phase.
- Reverb/Echo.
- The AN3/4 send.

**Risks:**
1. **Louder or wrong output: Split.** The split comes through `apply_scene` (bf:3244). Upstream then plays PB-left at 0 dB on AN1/2, Audra's default Main, even if the fader is down or muted. Audra's undo is a no-op (bf:2921), and same-value rewrites are skipped (up:681-682), so it lasts until that fader moves. The same happens with an alsactl-restored split at probe.
2. **Hidden state Audra never reads or resets:** Cue, Main Mono, Trim (up to +6 dB, up:1065-1140), MS Processor and Width.
   - `set_ms_proc` refuses before it would switch MS off (bf:2820).
   - While Cue is on, PH3/4 writes are held (up:628-629), so **a PH3/4 mute does not land**.
   - This happens only if alsactl or another tool set them.
3. **FX feedback:** not cleared on upstream (§1). Harmless while FX stays hidden.
