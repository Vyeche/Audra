# Changelog

## 0.1.10 — early preview (2027-01-01)

A safety fix for **Let Claude drive Audra** (Audra settings → Remote, off unless you switched it on). If you use it, please update.

- **48V stays yours:** a program working Audra could link AN1 and AN2 in a way that switched 48V on for AN2 without anyone pressing the key. Now it's refused, and the program is told that a person has to do it in Audra. The same goes for AN2's PAD and mute. Tested in Audra's simulation only, not yet on a real Babyface.
- **Snapshots from a program:** one that can't be read is now reported as such, where the answer was "ok".

## 0.1.9 — early preview (2027-01-01)

A safety fix: if you group faders and use Dim, please update. Earlier versions have this bug.

- **Dim with grouped faders:** with Dim on, moving one fader of a group no longer throws the others off: Main could push your headphones up to full volume, and the headphones could pull Main's own level far down. Tested in Audra's simulation only, not yet on a real Babyface.
- **Hear a sample:** a new press starts the clap again instead of piling claps up, louder each time. It stops when you lock the mix, record or open a mic, and says so when it can't play.
- **Your own helper figures:** add one again after redrawing a picture and the new picture is used; one with a damaged picture is refused with the reason, and your chosen helper stays. The built-in ones not tried yet stay on offer in Audra settings → App.
- **Quieter on air:** Audra's own chimes also hold back while Quick setup shows its open mic warning.
- **Open mic warning with Speaker B:** a mic playing on your second pair of speakers is warned about too, even when the first pair is turned down, and Audra's own sounds hold back there.
- **MIDI controllers:** a pedal or knob set to a key (Dim, Talkback, Lock) presses it once on the way up, not many times. Audra should no longer react to the lights it sends to a Mackie surface, and MIDI should carry on after a burst of lost messages (both not yet tried with a controller).
- **OSC and the control link:** a surface that connects sees which strips are soloed, and asking for a snapshot while the mix is locked is refused with the reason.
- **Tidier strips:** the keys beside each fader (T, the wrench, EQ, D, FX) stand on the same lines along a row, and in the narrowest window the device light stays whole.
- **Contributors:** safoora8877 is credited in the README for the Coffee theme and a bug report. Thank you!

## 0.1.8 — early preview (2026-12-24)

Record your mic with its EQ, hear Reverb and Echo before you use them, and meet Biscuit the puppy.

- **Record with EQ:** what you record can carry the mic's EQ and low cut, as you hear it, or stay clean: your choice, on the Babyface's own panel (click its name at the top right). It needs this release's driver and a restart. While it's on, AutoSet leaves the gain of a mic with EQ alone, as the meter then shows the sound after the EQ.
- **Hold DIM for Recall:** hold the DIM button on the Babyface for a second and your speakers go to your Recall level. A quick press still dims. This needs the new driver too.
- **Hear a sample:** with Reverb or Echo on, a small key plays a clap through your effects, so you can judge them without singing (not while you record or the mix is locked).
- **Biscuit the puppy:** a second built-in helper beside the cat and Bolt the robot (Audra settings → App → Which helper). The cat gets a **Tricks** menu: right-click it.
- **Tidier strips:** the keys at the foot of every strip ("Phones 3/4", LOOP) are one size and line up. Values sit under their knobs, and small labels are easier to read.
- **LOOP is harder to switch on by mistake:** a double-click no longer does it. Click once, then again.
- **Notes you won't miss:** a new note glows gently for a few seconds, or until you've pointed at it.
- **Scroll marks** line up on the strip they name, and a right-click clears one.
- **Themes from other people:** the first is **Coffee**, a warm light theme by safoora8877, in [docs/themes](docs/themes). Yours is welcome too.
- **Let Claude drive Audra** (Audra settings → Remote, off until you switch it on): a Claude session on the same computer can work Audra for you, for testing. It can't raise a fader above 0 dB, and only programs you run can reach it.
- **Support Audra:** a heart in the top bar opens the GitHub Sponsors page.
- **Fixed:** the playback strips are no longer squeezed beside the cat, the whole cat takes a click, its pounce rocks again, and `install.sh` replaces an older driver.
- **For contributors:** a timing test no longer fails on slower computers (thanks to safoora8877 for the report), and the libraries are up to date.

## 0.1.7 — early preview (2026-12-07)

TotalMix's own preset files open in Audra, a split channel can sit anywhere between your speakers, and Room EQ gets friendlier.

- **Open TotalMix presets:** Import EQ preset reads TotalMix FX's `.tmeq` files, and the Reverb and Echo preset menus gain **Open a TotalMix preset…** for `.tmrv` and `.tmeo`. An imported preset never switches an effect on, comes in at no more than 0 dB, and never replaces a preset of yours. A file Audra can't read safely is refused in plain words, and nothing changes.
- **Pan on a split channel:** split a playback pair, or unlink an optical pair, and each channel's knob places it between the two speakers, each mix its own, at −3 dB a side in the centre (as TotalMix). It starts on its own side; a double-click puts it back; snapshots keep it; Cue plays the cued mix's.
- **EQ on the optical channels:** AS 1/2 and ADAT 3/4 get an EQ, inputs and outputs (ADAT 5 to 8 follow once TotalMix has been recorded using them).
- **Room EQ for a newcomer:** five starting points (Less boomy bass, Speakers near a wall, Desk speakers, Less harsh, Brighter), and what's playing drawn behind the curve, so you can see what a band does.
- **Clearer:** clicking a strip's gain number opens its drawer with the gain knob ringed; the scroll bookmarks say what they are; on a narrow window the device chip drops "Proprietary" before the name.
- **Safer:** while Cue, Talkback or Speaker B is on, Audra's regular check of the unit no longer takes the levels they play as your own mix.
- **Steadier checks:** the tests run on Ubuntu 26.04 too, and outside pull requests that touch the checks get a second look.

## 0.1.6 — early preview (2026-11-30)

Ready for contributors: you don't need a Babyface to help, the helper can be a figure you draw, and the cat gets livelier.

- **Start here, no Babyface needed:** the README and CONTRIBUTING.md now open with how to build Audra and run its simulated unit, pick a starter issue, and find your way around the code.
- **The cat pounces:** now and then it crouches low on its speaker, eyes wide and tail twitching, and hops up off it, landing with a little squash.
- **Softer jumps:** in the air its body tilts with the arc, its legs stretch out going up and reach for the landing coming down. It takes off from its speaker's top and lands on top of one; the speaker fades where it left and fades in where it lands, or slides along under it on a short hop. No shadow floats in the air.
- **Pointing:** a tidy dotted line from its paw toward the spot, and the point ends if the strip it points at scrolls away or folds.
- **It stays with its menu:** while its right-click menu is open, the cat no longer wanders, jumps or walks off to rub. With Animations off, a jump in progress lands at once.
- **Your own helper figure:** the cat can make way for a figure you draw (a robot, a dog, anything): a few PNG pictures and a small figure.json, and Audra walks it about, jumps it between headings, lets you pet it, and has it point and talk, just like the cat. Audra settings → App: **Try Bolt the robot** (built in), **Add a figure…**, and **Which helper** to switch. The labels, the helper's menu and its sounds follow the figure shown. New to drawing sprites? The wiki's [Make Your Own Helper](https://github.com/Vyeche/Audra/wiki/Helper-Figures) starts from the beginning, and [docs/figures/README.md](docs/figures/README.md) has the details. Share yours with a pull request or the new **A helper figure** issue form.
- **Ways to help:** starter issues for newcomers (build steps, themes, packaging, docs and the wiki, your own audio interface, drawing a figure), and the new-issue page links Discussions for questions, ideas and showing off.
- **The README's tour** is re-recorded, the cat included.
- **Steadier checks:** the Room EQ speed test no longer fails at random on busy shared machines.

## 0.1.5 — early preview (2026-11-30)

The helper cat comes alive: twice the size, it walks on four legs, jumps between its spots, has moods of its own, and answers a click and a right-click.

- **Bigger and easier to see:** twice the size, with a lighter grey coat and a soft glow instead of the white sticker outline. It rests on empty spots only: the open floor at the end of a row of strips, right of the Control Room, beside the Matrix's grid, or the empty space under the rows. Where a page has no room for it (a small window, 150% zoom), it sits small on the top bar instead.
- **It jumps between its spots:** a crouch, a leap in an arc and a soft landing, on every page. It's always solid and catches your click wherever it is. When you switch pages it's on the new page's empty spot at once.
- **Click it to pet it:** it purrs, squints happily and a heart floats up. Pet it too many times in a row and it gets cross for a moment.
- **Right-click it for its menu,** wherever it is: something to say (what's going on, then a tip or your badges), a tip, your badges, take a nap or wake up, stay here or wander about, which cat, and hide the cat.
- **Tips it shows you:** for a tip about a strip's name or fader it points its paw at the spot from where it sits, its eyes on it, a dotted trail and a ring there, then it tells you.
- **It talks:** soft little "mrrp" sounds while its words are new (they follow the UI sounds switch and stay quiet while you record or a mic is live).
- **Your cat, your choice:** a boy (a collar and bell), a girl (a bow) or neither, in its menu and in Audra settings → App.
- **Moods and reactions:** it rests with its eyes half shut after a quiet minute and dozes after three; when you unmute something it rubs against the panel beside it and purrs; now and then, when you use a strip in its row (a mute, a solo, a fader, a pan), it goes to that side and rubs against the panel there or scratches its edge with both paws; its ears droop when something mutes; it tilts its head at Undo; it nods at a snapshot, flinches at a clip light, and keeps quiet while you record or a mic is live. Its moods show in its body only, never as the only sign of anything.
- **It walks for real:** three-quarter on, its face forward, on legs that bend at the joint, one foot at a time, without sliding; it breathes, an ear twitches now and then, and its tail stands up beside its speaker and swishes. Now and then it stretches with a yawn, licks a paw and wipes it over its ear, looks around, or lies down for a while.
- **Its eyes follow the mouse**, and its speech bubble fades while the pointer is on it.
- **For testing:** Audra's control tools can pet the cat, open its menu, make it jump and read what it's doing, and draw it in any pose without opening a window.
- **Fixed:** clicking, dragging or pointing at the cat no longer counts as a change to your mix (it added empty Undo steps, marked your snapshot as changed, and was refused while the mix was locked).
- **Two libraries updated** (the log lines and the tray icon).
- **Checks:** the README shows how Audra's code is checked (a security scan and dependency updates on our own systems), and SECURITY.md says how.

## 0.1.4 — early preview (2026-11-27)

Room EQ for your speakers, a helper cat that walks about the window, and fixes from your tests.

- **Room EQ for your speakers** (Main's Settings → Room EQ): up to eight EQ bands, a delay and a level for each speaker, for what the computer plays to "Audra Main 1/2". Boosts are held to +6 dB at any frequency, and every change glides, switching off included. Your mic heard straight through the unit isn't tuned.
- **Every switch ticks on and off**, by mouse or keyboard.
- **A helper cat:** a grey tabby with its little speaker walks about the window, resting on the empty stretches (the top bar, the row headings) and never over the strips' controls. Drag it anywhere; poke it and it mews and says a tip you haven't found, or shows your badges. It blinks, sings along with your speakers, purrs when picked up. Switch it off on the View page or in Audra settings → App.
- **Make it heard can be undone in place** (Reverb & Echo): once pressed, its key stays, lit, as **Turn it back down**, which lowers only what Make it heard turned up, even after other changes. With an open mic in the speakers, the move to the headphones still comes first.
- **The top of the right-hand column no longer changes the sound in one click:** "Reverb not heard here · see how" opens Reverb & Echo, where the key is.
- **Control Room heading:** "where you listen" by its name, and "listening keys" over the Dim/Recall column.
- **Safer Undo with the effects:** a snapshot or Undo that brings an FX send back up fades the reverb in instead of bringing it in at once.
- **Small fixes from your tests:** PAD's chip has room beside the name; "Where it plugs in" has one size of icon, lined up; "In recordings" says what you hear stays the same.
- **README:** says which driver Audra's package is (babyface-pro-linux v0.2.2 with Audra's changes).

## 0.1.3 — early preview (2026-11-23)

A Mixer that looks like Audra's own, safer workspaces, and a README that says what Audra adds.

- **A new Mixer look:** each strip's name sits on cream label tape in Audra's serif, the strips stand side by side on one desk, and on wide windows the view tabs say what they're for ("start here", "a mix per output", "every route"). PAD, DIM and LOOP keep their warning colours, and pressing Dim never moves the row.
- **Workspaces keep what they replace:** loading a workspace file or a quick slot keeps your setup from before, and Workspaces → "Bring back the workspace from before" restores it (press again to undo). A file that doesn't fit the unit is refused before anything changes, Dim, Talkback and Live Mode included, and a file without snapshots or layouts leaves yours alone.
- **The "where it goes" map** now warns "open mic · can howl" when an open mic's reverb plays in your speakers.
- **README and wiki:** the README leads with what Audra adds and how it relates to TuxMix, and the pictures and animations show the new look.

## 0.1.2 — early preview (2026-11-23)

Security and safety fixes from a two-reviewer audit of everything that takes input from outside: files you open, OSC, MIDI, the control socket, the USB connection, and the build and release pipeline.

- **Files you open** (snapshots, workspaces, presets, themes) can't change what an input is, push a preamp or EQ past the panel's range, switch LOOP on, change the clock, or crash Audra with a malformed mix. A recall that leaves LOOP off says so.
- **OSC, MIDI and Mackie control** can't switch 48V or LOOP on by themselves (they wait for your own presses), and many small raises glide up like one big one instead of adding up to a loud jump. An OSC message for a channel the unit hasn't got is ignored instead of crashing Audra.
- **Safer by default:** private per-user folders instead of shared `/tmp` names; channel names can't add PipeWire settings; files over 16 MB aren't read; the USB connection no longer frees memory still in use after a fault.
- **Release pipeline:** the public copy and the packages are checked for personal data and secrets, and stop if any turns up. GitHub's CodeQL scanning is on.

## 0.1.1 — early preview (2026-11-23)

Fixes and small helpers after the first preview.

- **Copy these details for a bug report** (Help → About): the version, the device, the kernel, the system and the driver on the clipboard, ready for the issue form. Nothing personal goes in.
- **Fixed:** closing Audra while it drove the unit over USB directly (no kernel driver loaded) could crash it on the way out. The same fix as TuxMix's (ismail-bahloul/TuxMix#56).
- Libraries updated (log, rand, strum, alsa, rfd); the gauntlet now also runs HOL Guard's repository scan and checks the workflows themselves.

## 0.1.0 — early preview (2026-11-23, v0.1.0-preview)

The first public preview, for people willing to test. It has been tried on one Babyface Pro FS, the author's, on one machine; other units and systems haven't been tried yet. See the README's [Early preview](README.md#early-preview) section before you start.

What's in it:
- **Mixing like TotalMix FX:** input, playback and output rows, one submix per output, the Control Room (Main and Phones, Dim, Mono, Talkback, Cue, Speaker B, Cough), the routing Matrix, snapshots, groups, layouts and workspaces.
- **Quick setup:** your mic, its level and where you hear it, in three checked steps; ready-made setups for a podcast or call, a headphone mix, recording, streaming and a call on your speakers.
- **Reverb and Echo** run on the computer through the unit's FX send and return (the Babyface has no effects processor), with an open mic's reverb kept out of the speakers.
- **Voice and Dynamics:** what others hear from your mic, shaped on the computer (presets, noise removal, a level coach), while you hear yourself with no delay.
- **Rec:** recording to WAV files, as DURec does on bigger units.
- **Safety:** levels glide up and drop at once; open mics are kept out of the speakers by Audra's own setups and warned about anywhere else; the stream keeps your voice when Voice goes off.
- **Help that teaches:** guided tasks, milestones, plain words for every output, ten colour themes including High contrast, and a full keyboard path.
- **The gauntlet:** every pull request is built, tested (about 870 tests, the safety tests included), checked for secrets and internal files, and photographed off screen.
