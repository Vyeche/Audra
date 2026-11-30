# Audra's helper character (idea notes)

The owner, 2026-11-25, for the next set of features: a cute animated helper in the spirit of Office's old paperclip assistant, replacing the tips that show at the bottom of the window. Audra is in bug-closing mode until then, so these are notes, not work.

Rules for it:
- **Audra's own, original character.** Clippy is a reference for the behaviour only (a helper with a speech bubble and choices), never for its looks, name or lines.
- **Never in the way.** It can be switched off, it never covers controls or the meters, and safety warnings (open mic, levels) stay where they are, not in its bubble.
- **No AI in it today** (see the Later list: an AI assistant needs its own design talk first).

## What the Terminal launcher's cat (Byte) does, from that session's notes

Byte is drawn in code (cairo), with no image files.
- **Poses** are values from 0 to 1 (blink per eye, ear twitch, tail swing, hop, raised paw, look direction, mouth shape, blush, sleep, walk phase, facing).
- **Each move** is a short sin(πt) envelope layered on the resting pose, so moves overlap: blink 0.18 s, wink 0.6 s, hop with blush 0.5 s, wave 1.1 s, nod 0.5 s.
- **Idle:** a tick once a second (about 22% blink, about 3% a random wink, tail, ear or look), asleep from 23:00 to 06:00. The frame timer runs only while something moves.
- **Roaming:** it roams in an overlay along routes that never cross content (down to the floor, along it, straight up). Only the cat takes clicks, and the pointer resting on it makes it step aside.
- **Bubbles:** a greeting with the date on open, and every 45 s a cycle of word, joke, tip and greeting. It also reacts to actions (a star, a badge, a build finished or failed).
- **Hold times:** reactions about 8 s, tips about 14 s, idle lines 10 s, then the bubble fades. Tips show once ever.
- **One voice per moment:** the cat replaces toasts for tips and badges; toasts stay for errors and buttons. At most one extra sound per action, 450 ms after the action's own sound; a badge beats a tip; small comments wait if it spoke less than 8 s ago.
- **Switches:** sounds, tips, the cat itself (hidden, its timers stopped). It follows the desktop's animation and sound settings.
- **That owner's wishlist:** a wobble when poked, with a bouncing bubble; Clippy-style bubbles with clickable choices ("Would you like help?" / don't show again); bigger; sounds (purr, babble); more expressive eyes and body (mood eyes, squash and stretch).
- **Lesson learned:** a toast once covered its line, so messages moved into the bubble.

## The owner's pick (2026-11-26)

From four objects (knob, cassette, mic, meters: "none of them, I want it to be closer to a cat") and then three cats (Tux in headphones, Cable with a jack-plug tail, Speaker): **the grey tabby sitting on a little speaker**. Built in `crates/app/src/helper.rs`: beside every foot card (tips, milestones, hints) as its speech bubble; blinks, glances between you and the bubble, hops when a card comes, smiles wider for a milestone; the woofer pulses with Main's level; still with Animations off; its own switch, Audra settings → App → "A cat beside the tips".

Next ideas then (not built at the time): idle and greeting lines (Lemonade's draft in target/helper/lines-draft.md, each line to be checked), sleeping sooner at night, "Would you like help?" bubbles with choices (built since as its right-click menu). (Built since: the wobble when poked, purring when picked up, the glance and the nod.)

## What fits Audra (first thoughts, before the pick)

- **What it says** is what the tips say now: Audra's existing tips, guide steps and celebrations, with "Got it" and "Don't show again" as clickable choices in the bubble.
- **Character ideas,** each to be drawn in Audra's own style (iced canvas, like the knobs and meters) and shown as pictures to pick from:
  - a little knob with eyes;
  - a cassette/tape reel;
  - a small microphone;
  - a VU-meter needle face.
- **Reacting to the mix:** it could react to wins the app already celebrates (first sound, a guide done), hum along when the meters move, and doze when nothing plays.
- **Where it lives:** the corner where the tips sit now, peeking in from the edge, never crossing the strips.
- **Sounds:** made with Audra's own UI sound engine, so they follow the UI sound switch and volume.

## Moods (built 2026-11-28)

The owner: "Improve the cat interaction with everything in the system". In `helper.rs` (`Mood`, `mood`, `with_mood`, `notice`, `now_words`): dozing after 3 minutes of nothing played or touched, on air (ears up, mouth shut, woofer lit red), worried while the unit is unplugged, a cheer when it's back, a flinch at an input's clip light. Body only; poked, it says what's going on (unplugged, recording, Dim, Talkback) once each before tips. Safety signs stay where they are; the cat only echoes them. Built 2026-11-28 too: it glances at a strip whose mute, solo or gain just changed, and nods when a snapshot is stored or loaded. Not built: sleeping sooner at night.

## Its look and where it sits (2026-11-29)

The owner: the white rim "looks a little bit too much like a sticker". Now a thin faint edge (light on a dark theme, a shade on a light one), a soft shadow under it and a lit top edge on its speaker (`Rim::Soft`, `halo`; `AUDRA_CAT_RIM` pins another for captures). It sits only where its ears stay clear of strips' keys, sideways scrollbars and the top bar's keys (`room_above`); with no such perch, on the top bar's gap if it fits (`pick_perches`), else it stays away.

## How it is now (2026-11-30, after the owner's six rounds of feedback)

This replaces "Its look and where it sits" above where they differ; the sections above are the history.

- **Size and place:** twice its first size, the same on every page where there's room. It rests on empty spots only: the open floor at the end of a row of strips, right of the Control Room, beside the Matrix's grid, and the page's empty foot under its rows (`PERCH_FLOOR_*`). Between them it jumps (`Leap`: a crouch, an arc, a soft landing), and it's never see-through. The walkway along the window's foot (`PERCH_GROUND`) is no longer used (round 5), and doors are gone (round 6, the owner: "Cats dont really open doors"). When the page changes it's on the new page's empty spot at once. Where the big cat has no empty spot (Quick setup at 1264x745, a narrow Matrix, 150%) it's its first size, solid, on the top bar's gap (the owner's pick).
- **Clicks:** a click pets it (a purr, happy eyes, a heart; five in a row and it's cross, with a sharp mew); a right-click opens its menu wherever it is: something to say, a tip, your badges, nap or wake, stay or wander, a boy (a collar and bell), a girl (a bow) or neither (also in Audra settings → App), hide. A tip about a strip's name or fader: it points a paw at the spot from where it sits (a ring spreads there), then it says it (round 6, the owner: "they might point to things to they want me to try"). When you use a strip in its row (mute, solo, the unit's gain wheel, or a fader or pan by hand: `strip_touched`), now and then (65%, at most every 15 s) it goes to that end of its spot and rubs against the panel there and purrs, or scratches its edge with both paws, leaving light claw marks (`fuss_near`, round 7). Pointing, its paw aims at the spot with a short dotted trail, its eyes on it, a ring pulsing there for the whole tip.
- **Moods and reactions:** easy, resting (eyes half shut after a quiet minute), dozing (after three), on air, worried while unplugged, a cheer, a flinch at a clip light, a nod at a snapshot, a glance at a strip that changed, rubbing against the panel beside it with a purr when you unmute something (not a mic into the speakers), an "aww" when something mutes, a tilt at Undo or Redo, cross. It talks out loud while its words are new (soft "mrrp" syllables on its mouth's openings).
- **Movement:** it breathes, an ear twitches now and then, its tail stands up beside its speaker and swishes; it walks three-quarter on, its face forward, on jointed legs one foot at a time, feet planted; it jumps between spots; now and then it stretches (a bow and a yawn, always on waking), grooms (licks a paw and wipes it over its ear), looks around or lies down for a while. With Animations off it sits still.

Ideas not built: sleeping sooner at night, greeting lines, a keyboard way to reach it.
