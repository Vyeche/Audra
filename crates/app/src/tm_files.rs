//! TotalMix FX's own preset files, which Audra opens: the EQ's `.tmeq`
//! (`eq_presets::parse_tmeq`), the Reverb's `.tmrv` and the Echo's `.tmeo`.
//! RME doesn't document them; they were read from files TotalMix exported
//! (2026-12-05), each beside a note of what TotalMix showed. Each is a short
//! XML list of `<val e="NAME" v="NUMBER,"/>` under `<Preset><Reverb>` (or
//! `<Echo>`, `<Equalizer>`).
//!
//! Like Audra's own presets they hold no on/off: opening one switches
//! nothing on. Every value is held to the manual's range by the effect's
//! own `clamped()`, as a factory preset's is.

use std::collections::HashMap;

use audra_fx::{EchoKind, EchoParams, ReverbKind, ReverbParams};

/// TotalMix's Reverb preset file.
pub const TMRV_EXT: &str = "tmrv";
/// TotalMix's Echo preset file.
pub const TMEO_EXT: &str = "tmeo";

/// What each refusal ends with: the file is read whole before anything is
/// applied.
const KEPT: &str = "nothing was changed";

/// Every `<val …/>` tag's name and value, wherever it sits (one per line or
/// all on one), its `e` and `v` in either order, with either quote.
pub fn vals(text: &str) -> HashMap<String, String> {
    let mut vals = HashMap::new();
    for tag in text.split("<val").skip(1) {
        let tag = tag.split('>').next().unwrap_or("");
        if let (Some(key), Some(v)) = (xml_attr(tag, "e"), xml_attr(tag, "v")) {
            vals.insert(key, v);
        }
    }
    vals
}

/// Setting `key` as a number ("47.00," → 47). Only the settings Audra uses
/// must be numbers: another entry a later TotalMix adds is no reason to
/// refuse the file. `plain` names it in the refusal, `what` is the kind of
/// file ("EQ", "Reverb"), `kept` what the refusal says was left alone.
pub fn number(vals: &HashMap<String, String>, key: &str, plain: &str, what: &str, kept: &str) -> Result<f32, String> {
    let v = vals.get(key).ok_or_else(|| format!("this TotalMix {what} file has no {plain} setting, so {kept}"))?;
    v.trim()
        .trim_end_matches(',')
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|n| n.is_finite())
        .ok_or_else(|| format!("this TotalMix {what} file's {plain} setting isn't a number, so {kept}"))
}

/// The value of attribute `name` in the inside of an XML tag, `name="…"`
/// or `name='…'`.
fn xml_attr(tag: &str, name: &str) -> Option<String> {
    let mut rest = tag;
    while let Some(at) = rest.find(name) {
        let before_ok = at == 0 || rest[..at].ends_with(char::is_whitespace);
        let after = rest[at + name.len()..].trim_start();
        if before_ok {
            if let Some(after) = after.strip_prefix('=') {
                let after = after.trim_start();
                let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'')?;
                let body = &after[1..];
                return body.find(quote).map(|end| body[..end].to_string());
            }
        }
        rest = &rest[at + name.len()..];
    }
    None
}

/// The section's settings, or why the file isn't one.
fn section(text: &str, tag: &str, what: &str, ext: &str) -> Result<HashMap<String, String>, String> {
    if !text.contains(&format!("<{tag}")) {
        return Err(format!("this isn't a TotalMix {what} preset (.{ext}) file, so {KEPT}"));
    }
    // Only the section's own settings, from its tag to its end.
    let start = text.find(&format!("<{tag}")).unwrap_or(0);
    let body = &text[start..];
    let body = body.find(&format!("</{tag}>")).map_or(body, |end| &body[..end]);
    let vals = vals(body);
    if vals.is_empty() {
        return Err(format!("Audra couldn't find any settings in this TotalMix {what} file, so {KEPT}"));
    }
    Ok(vals)
}

/// TotalMix's Width, −1.00 (sides swapped) … 0 (mono) … +1.00, as Audra's
/// 0 (mono) … 100 (stereo). Audra's effects don't swap sides: a swapped
/// width comes in as wide as it is (a tail's sides sound alike).
fn width(w: f32) -> f32 {
    w.abs().min(1.0) * 100.0
}

/// TotalMix's reverb type, by its number in the file, as the Audra type
/// made for the same job. Large Room is 2 (the export). The rest are in
/// the order both the manual (BF §21.6) and TotalMix's own list
/// (`docs/totalmix-windows-findings.md`) give, as far as the two agree:
/// rooms S/M/L, Walls, Shorty (short, warm), Attack (a slapback), and at
/// 10 Grand Wide (a wide space). Swagger, Old School, Echoistic, 8plus9
/// and Thicker have no Audra counterpart. The last three disagree between
/// the two (Space, Envelope, Gated in the manual; Envelope, Gated, Space in
/// TotalMix's list), and a wrong guess would swap a gated burst for a long
/// tail, so they are refused until an export of each says which is which.
fn reverb_kind(n: i32) -> Option<ReverbKind> {
    Some(match n {
        0 => ReverbKind::SmallRoom,
        1 => ReverbKind::MediumRoom,
        2 => ReverbKind::LargeRoom,
        3 => ReverbKind::Walls,
        4 => ReverbKind::Warm,
        5 => ReverbKind::Slap,
        10 => ReverbKind::Space,
        _ => return None,
    })
}

/// A type number, which must be whole ("2.00"): 2.5 is no type.
fn whole(n: f32) -> Option<i32> {
    (n.fract() == 0.0 && n.abs() < 1000.0).then_some(n as i32)
}

/// The loudest an imported effect comes in: 0 dB, the effects' default
/// (Audra's loudest factory presets are -2 dB for a reverb and -6 dB for
/// an echo). A file can say up to +6 dB; the knob can still go there by
/// hand, but a file nobody has heard doesn't, in one step, with the effect
/// maybe on.
pub const IMPORT_VOLUME_MAX_DB: f32 = 0.0;

/// A TotalMix `.tmrv` file's reverb.
///
/// | Name | Audra |
/// |---|---|
/// | `Algorithm` | the type (`reverb_kind`) |
/// | `Pre Delay Time` | pre delay, ms |
/// | `Low Cut Freq`, `High Cut Freq` | the cuts, Hz |
/// | `Attack Time`, `Hold Time`, `Release Time` | Gated and Envelope, ms |
/// | `Room Scale` | the rooms' size |
/// | `Reverb Time`, `Reverb Damp Frq` | Long and bright's time (s) and high damp (Hz) |
/// | `Smoothness` | smooth, 0–100 |
/// | `Reverb Volume` | volume, dB |
/// | `Reverb Stereo Width` | width (`width`) |
pub fn parse_tmrv(text: &str) -> Result<ReverbParams, String> {
    let vals = section(text, "Reverb", "Reverb", TMRV_EXT)?;
    let get = |k: &str, plain: &str| number(&vals, k, plain, "Reverb", KEPT);
    let kind = whole(get("Algorithm", "type")?)
        .and_then(reverb_kind)
        .ok_or_else(|| format!("this file's reverb type is one Audra doesn't have, so {KEPT}"))?;
    let mut p = ReverbParams {
        kind,
        pre_delay_ms: get("Pre Delay Time", "pre delay")?,
        low_cut_hz: get("Low Cut Freq", "low cut")?,
        high_cut_hz: get("High Cut Freq", "high cut")?,
        smooth: get("Smoothness", "smooth")?,
        width: width(get("Reverb Stereo Width", "width")?),
        volume_db: get("Reverb Volume", "volume")?,
        room_scale: get("Room Scale", "room scale")?,
        time_s: get("Reverb Time", "reverb time")?,
        high_damp_hz: get("Reverb Damp Frq", "high damp")?,
        attack_ms: get("Attack Time", "attack")?,
        hold_ms: get("Hold Time", "hold")?,
        release_ms: get("Release Time", "release")?,
    }
    .clamped();
    p.volume_db = p.volume_db.min(IMPORT_VOLUME_MAX_DB);
    Ok(p)
}

/// A TotalMix `.tmeo` file's echo.
///
/// | Name | Audra |
/// |---|---|
/// | `Echo Type` | 0 Stereo (the export), 1 Cross, 2 Ping-pong (the manual's order) |
/// | `Echo Delay Time` | seconds (0.60 = 600 ms) |
/// | `Echo Feedback` | 0–100 |
/// | `Echo HighCut` | 0 = off (Audra's 20 kHz, its most open); a frequency in Hz is taken as one; any other value is refused |
/// | `Echo Volume` | dB |
/// | `Echo Stereo Width` | width (`width`) |
pub fn parse_tmeo(text: &str) -> Result<EchoParams, String> {
    let vals = section(text, "Echo", "Echo", TMEO_EXT)?;
    let get = |k: &str, plain: &str| number(&vals, k, plain, "Echo", KEPT);
    let kind = match whole(get("Echo Type", "type")?) {
        Some(0) => EchoKind::Stereo,
        Some(1) => EchoKind::Cross,
        Some(2) => EchoKind::Pong,
        _ => return Err(format!("this file's echo type is one Audra doesn't have, so {KEPT}")),
    };
    // TotalMix's High Cut is a choice, its "off" saved as 0; what its other
    // choices save isn't known yet (one more export will say).
    let high_cut_hz = match get("Echo HighCut", "high cut")? {
        0.0 => 20_000.0,
        hc if hc >= 2_000.0 => hc,
        _ => return Err(format!("this file's echo high cut is a setting Audra can't read yet, so {KEPT}")),
    };
    let mut p = EchoParams {
        kind,
        delay_ms: get("Echo Delay Time", "delay time")? * 1000.0,
        feedback: get("Echo Feedback", "feedback")?,
        width: width(get("Echo Stereo Width", "width")?),
        volume_db: get("Echo Volume", "volume")?,
        high_cut_hz,
    }
    .clamped();
    p.volume_db = p.volume_db.min(IMPORT_VOLUME_MAX_DB);
    Ok(p)
}

/// The file's name without its extension, held to the name field's limit:
/// what an imported preset is called.
pub fn preset_name(path: &std::path::Path) -> String {
    let stem = path.file_stem().map_or_else(|| "TotalMix preset".to_string(), |s| s.to_string_lossy().trim().to_string());
    crate::app::capped_name(if stem.is_empty() { "TotalMix preset".to_string() } else { stem })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// TotalMix's exports (`references/totalmix-files/`, 2026-12-05), kept
    /// here whole: that folder isn't in the public copy.
    const TMRV_KNOWN: &str = "<Preset>\n\t<Reverb>\n\t\t<Params>\n\t\t\t<val e=\"Algorithm\" v=\"2.00,\"/>\n\t\t\t<val e=\"Pre Delay Time\" v=\"47.00,\"/>\n\t\t\t<val e=\"Low Cut Freq\" v=\"20.00,\"/>\n\t\t\t<val e=\"High Cut Freq\" v=\"18000.00,\"/>\n\t\t\t<val e=\"Attack Time\" v=\"100.00,\"/>\n\t\t\t<val e=\"Hold Time\" v=\"80.00,\"/>\n\t\t\t<val e=\"Release Time\" v=\"200.00,\"/>\n\t\t\t<val e=\"Room Scale\" v=\"1.00,\"/>\n\t\t\t<val e=\"Reverb Time\" v=\"3.00,\"/>\n\t\t\t<val e=\"Reverb Damp Frq\" v=\"18000.00,\"/>\n\t\t\t<val e=\"Smoothness\" v=\"100.00,\"/>\n\t\t\t<val e=\"Reverb Volume\" v=\"-3.00,\"/>\n\t\t\t<val e=\"Reverb Stereo Width\" v=\"0.60,\"/>\n\t\t</Params>\n\t</Reverb>\n</Preset>\n";
    const TMEO_KNOWN: &str = "<Preset>\n\t<Echo>\n\t\t<Params>\n\t\t\t<val e=\"Echo Type\" v=\"0.00,\"/>\n\t\t\t<val e=\"Echo Delay Time\" v=\"0.60,\"/>\n\t\t\t<val e=\"Echo Feedback\" v=\"20.00,\"/>\n\t\t\t<val e=\"Echo HighCut\" v=\"0.00,\"/>\n\t\t\t<val e=\"Echo Volume\" v=\"-3.00,\"/>\n\t\t\t<val e=\"Echo Stereo Width\" v=\"0.60,\"/>\n\t\t</Params>\n\t</Echo>\n</Preset>\n";

    #[test]
    fn totalmix_reverb_and_echo_files_open_as_their_settings_say() {
        // reverb-known.txt: Large Room, pre delay 47 ms, room scale 1.00,
        // low cut 20 Hz, high cut 18.0 kHz, smooth 100 %, width +0.60,
        // volume -3.0 dB.
        let r = parse_tmrv(TMRV_KNOWN).unwrap();
        assert_eq!(r.kind, ReverbKind::LargeRoom);
        assert_eq!((r.pre_delay_ms, r.room_scale, r.low_cut_hz, r.high_cut_hz), (47.0, 1.0, 20.0, 18_000.0));
        assert_eq!((r.smooth, r.volume_db, r.time_s, r.high_damp_hz), (100.0, -3.0, 3.0, 18_000.0));
        assert!((r.width - 60.0).abs() < 1e-3);
        assert_eq!((r.attack_ms, r.hold_ms, r.release_ms), (100.0, 80.0, 200.0));
        // echo-known.txt: Stereo Echo, 0.60 s, feedback 20 %, high cut off,
        // width +0.60, volume -3.0 dB.
        let e = parse_tmeo(TMEO_KNOWN).unwrap();
        assert_eq!(e.kind, EchoKind::Stereo);
        assert!((e.delay_ms - 600.0).abs() < 1e-3);
        assert_eq!((e.feedback, e.high_cut_hz, e.volume_db), (20.0, 20_000.0, -3.0));
        assert!((e.width - 60.0).abs() < 1e-3);
    }

    #[test]
    fn out_of_range_is_held_and_unknowns_refused() {
        // A loud file comes in at 0 dB at most (the knob can go higher
        // by hand); a quiet one as it is.
        let loud = TMRV_KNOWN.replace("\"-3.00,", "\"30.00,");
        assert_eq!(parse_tmrv(&loud).unwrap().volume_db, IMPORT_VOLUME_MAX_DB);
        let loud_echo = TMEO_KNOWN.replace("Volume\" v=\"-3.00", "Volume\" v=\"5.00");
        assert_eq!(parse_tmeo(&loud_echo).unwrap().volume_db, IMPORT_VOLUME_MAX_DB);
        let long = TMEO_KNOWN.replace("\"0.60,\"/>\n\t\t\t<val e=\"Echo Feedback", "\"9.00,\"/>\n\t\t\t<val e=\"Echo Feedback");
        assert_eq!(parse_tmeo(&long).unwrap().delay_ms, 2000.0);
        let swapped = TMEO_KNOWN.replace("Width\" v=\"0.60", "Width\" v=\"-0.80");
        assert!((parse_tmeo(&swapped).unwrap().width - 80.0).abs() < 1e-3);
        // Each type number to its type; the uncertain and unmatched ones,
        // and a number that isn't whole, refused.
        let types = [
            ("0", Some(ReverbKind::SmallRoom)),
            ("1", Some(ReverbKind::MediumRoom)),
            ("2", Some(ReverbKind::LargeRoom)),
            ("3", Some(ReverbKind::Walls)),
            ("4", Some(ReverbKind::Warm)),
            ("5", Some(ReverbKind::Slap)),
            ("10", Some(ReverbKind::Space)),
            ("6", None),
            ("11", None),
            ("12", None),
            ("13", None),
            ("14", None),
            ("15", None),
            ("-1", None),
            ("2.5", None),
        ];
        for (n, kind) in types {
            let f = TMRV_KNOWN.replace("Algorithm\" v=\"2.00", &format!("Algorithm\" v=\"{n}"));
            assert_eq!(parse_tmrv(&f).ok().map(|p| p.kind), kind, "type {n}");
        }
        let half = TMEO_KNOWN.replace("Type\" v=\"0.00", "Type\" v=\"0.50");
        assert!(parse_tmeo(&half).is_err());
        // Settings outside the section don't count.
        let outside = TMRV_KNOWN.replace("</Preset>", "<Other><val e=\"Reverb Volume\" v=\"6.00,\"/></Other></Preset>");
        assert_eq!(parse_tmrv(&outside).unwrap().volume_db, -3.0);
        let cut = TMEO_KNOWN.replace("HighCut\" v=\"0.00", "HighCut\" v=\"3.00");
        assert!(parse_tmeo(&cut).unwrap_err().contains("high cut"));
        let hz = TMEO_KNOWN.replace("HighCut\" v=\"0.00", "HighCut\" v=\"8000.00");
        assert_eq!(parse_tmeo(&hz).unwrap().high_cut_hz, 8000.0);
        let pong = TMEO_KNOWN.replace("Type\" v=\"0.00", "Type\" v=\"2.00");
        assert_eq!(parse_tmeo(&pong).unwrap().kind, EchoKind::Pong);
        // The wrong kind of file, a missing setting, a non-number: refused
        // in plain words, nothing changed.
        assert!(parse_tmrv(TMEO_KNOWN).unwrap_err().contains("isn't a TotalMix Reverb"));
        assert!(parse_tmeo(TMRV_KNOWN).unwrap_err().contains("isn't a TotalMix Echo"));
        let missing = TMRV_KNOWN.replace("<val e=\"Smoothness\" v=\"100.00,\"/>", "");
        assert_eq!(parse_tmrv(&missing).unwrap_err(), "this TotalMix Reverb file has no smooth setting, so nothing was changed");
        let nan = TMEO_KNOWN.replace("\"20.00,", "\"inf,");
        assert!(parse_tmeo(&nan).unwrap_err().contains("feedback setting isn't a number"));
        assert!(parse_tmrv("<Preset><Reverb/></Preset>").unwrap_err().contains("couldn't find any settings"));
    }

    #[test]
    fn the_known_files_match_their_copies_in_references() {
        // Where the folder is there (the project, not the public copy).
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../references/totalmix-files");
        for (file, text) in [("reverb-known.tmrv", TMRV_KNOWN), ("echo-known.tmeo", TMEO_KNOWN)] {
            if let Ok(on_disk) = std::fs::read_to_string(dir.join(file)) {
                assert_eq!(on_disk.replace("\r\n", "\n").trim_end(), text.trim_end(), "{file}");
            }
        }
    }

    #[test]
    fn an_imported_preset_is_named_after_its_file() {
        assert_eq!(preset_name(std::path::Path::new("/x/Vocal plate.tmrv")), "Vocal plate");
        assert_eq!(preset_name(std::path::Path::new("/x/ .tmrv")), "TotalMix preset");
    }
}
