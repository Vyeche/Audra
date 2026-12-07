//! EQ presets (manual 21.3, docs/ui-spec.md §4.4): the settings of the
//! 3-band EQ and the Low Cut, stored and loaded on any channel with an EQ.
//!
//! - 16 user slots, shared by every channel, kept in the prefs (the manual
//!   keeps them in the workspace, not in snapshots; Audra has no
//!   workspaces, so they live with the window's own settings).
//! - A factory set of Audra's own, the manual's "Factory" list.
//! - Reset: every gain to 0 dB and the Low Cut to its lowest frequency,
//!   for no influence.
//!
//! A preset carries band types, frequencies, Q, gains and the Low Cut's
//! frequency and slope, never the EQ's or the Low Cut's on/off state: the
//! manual has a preset load "anytime" without switching anything on.

use serde::{Deserialize, Serialize};
use tuxmix_core::channel::{EqBandType, InputEq};

/// How many user slots there are (the manual's "EQ Preset 1 to 16").
pub const USER_SLOTS: usize = 16;

/// What the EQ panel's preset list loads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// The manual's "Reset": no influence.
    Reset,
    /// A factory preset, by index into `factory()`.
    Factory(usize),
    /// A user slot (0-based).
    User(usize),
}

/// One band of a preset.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PresetBand {
    pub band_type: EqBandType,
    pub freq_hz: u16,
    pub q: f32,
    pub gain_db: f32,
}

/// An EQ and Low Cut setting with a name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqPreset {
    pub name: String,
    pub bands: [PresetBand; 3],
    /// The Low Cut's frequency, used when the Low Cut is (or is later
    /// switched) on.
    pub low_cut_hz: u16,
    pub low_cut_slope: u8,
}

impl EqPreset {
    /// The channel's current EQ as a preset; `low_cut_hz` is the frequency
    /// the Low Cut has, or would have when switched on.
    pub fn capture(name: String, eq: &InputEq, low_cut_hz: u16) -> Self {
        let band = |i: usize| {
            let b = eq.bands[i];
            PresetBand {
                band_type: b.band_type,
                freq_hz: b.freq_hz,
                q: b.q,
                gain_db: b.gain_db,
            }
        };
        Self {
            name,
            bands: [band(0), band(1), band(2)],
            low_cut_hz,
            low_cut_slope: eq.low_cut_slope_db_oct,
        }
    }
}

const fn off() -> PresetBand {
    PresetBand {
        band_type: EqBandType::Off,
        freq_hz: 1000,
        q: 0.7,
        gain_db: 0.0,
    }
}

const fn bell(freq_hz: u16, gain_db: f32, q: f32) -> PresetBand {
    PresetBand {
        band_type: EqBandType::Bell,
        freq_hz,
        q,
        gain_db,
    }
}

const fn low_shelf(freq_hz: u16, gain_db: f32) -> PresetBand {
    PresetBand {
        band_type: EqBandType::LowShelf,
        freq_hz,
        q: 0.7,
        gain_db,
    }
}

const fn high_shelf(freq_hz: u16, gain_db: f32) -> PresetBand {
    PresetBand {
        band_type: EqBandType::HighShelf,
        freq_hz,
        q: 0.7,
        gain_db,
    }
}

/// Audra's factory presets: starting points, inside the manual's ranges
/// (±20 dB, Q 0.7–5, Low Cut 20–500 Hz). Names that need the Low Cut on
/// to sound as meant say so, as the manual's "Telephone (LC+EQ)" does.
pub fn factory() -> Vec<EqPreset> {
    let preset = |name: &str, bands: [PresetBand; 3], low_cut_hz: u16, low_cut_slope: u8| EqPreset {
        name: name.to_string(),
        bands,
        low_cut_hz,
        low_cut_slope,
    };
    vec![
        preset(
            "Vocal presence (LC+EQ)",
            [low_shelf(120, -2.0), bell(3000, 3.0, 1.2), high_shelf(10000, 2.0)],
            80,
            12,
        ),
        preset(
            "Speech clarity (LC+EQ)",
            [bell(250, -3.0, 1.0), bell(2500, 3.0, 1.0), high_shelf(8000, 1.5)],
            100,
            12,
        ),
        preset(
            "Podcast warmth",
            [low_shelf(150, 2.0), bell(400, -2.0, 1.4), high_shelf(9000, 2.0)],
            70,
            12,
        ),
        preset("Remove mud", [off(), bell(350, -4.0, 1.5), off()], 40, 12),
        preset("Air", [off(), off(), high_shelf(12000, 4.0)], 20, 12),
        preset("Soften sibilance", [off(), off(), bell(6500, -4.0, 3.0)], 20, 12),
        preset(
            "Acoustic guitar (LC+EQ)",
            [bell(200, -2.0, 1.0), bell(2500, 2.0, 1.0), high_shelf(10000, 2.0)],
            80,
            12,
        ),
        preset(
            "Electric guitar (LC+EQ)",
            [bell(300, -2.0, 1.0), bell(1800, 3.0, 1.5), high_shelf(6000, -2.0)],
            90,
            12,
        ),
        preset(
            "Bass",
            [low_shelf(80, 3.0), bell(700, -2.0, 1.5), bell(2500, 2.0, 2.0)],
            30,
            12,
        ),
        preset(
            "Kick",
            [bell(60, 4.0, 1.4), bell(350, -5.0, 1.5), bell(4000, 3.0, 2.0)],
            30,
            12,
        ),
        preset(
            "Telephone (LC+EQ)",
            [low_shelf(300, -12.0), bell(1500, 6.0, 1.0), high_shelf(4000, -15.0)],
            500,
            24,
        ),
        preset("Rumble cut (LC)", [off(), off(), off()], 100, 18),
        preset(
            "Loudness",
            [low_shelf(100, 4.0), off(), high_shelf(10000, 4.0)],
            20,
            12,
        ),
        preset("Mid scoop", [off(), bell(800, -4.0, 0.8), off()], 20, 12),
    ]
}

/// The extension of an exported preset file: Audra's own JSON.
pub const FILE_EXT: &str = "audraeq";

/// TotalMix FX's own EQ preset file, which Audra opens too (not documented
/// by RME; read from files TotalMix exported, `references/totalmix-files/`,
/// 2026-12-05).
pub const TMEQ_EXT: &str = "tmeq";

/// A preset file: the preset, marked with its format version so a file
/// from elsewhere is refused rather than misread.
#[derive(Serialize, Deserialize)]
struct PresetFile {
    audra_eq_preset: u32,
    #[serde(flatten)]
    preset: EqPreset,
}

const FILE_VERSION: u32 = 1;

/// Writes `preset` to `path` as an Audra EQ preset file.
pub fn write_file(path: &std::path::Path, preset: &EqPreset) -> Result<(), String> {
    let file = PresetFile {
        audra_eq_preset: FILE_VERSION,
        preset: preset.clone(),
    };
    let json = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

/// Reads an EQ preset file: Audra's own, or TotalMix's `.tmeq`. A file
/// of another kind, or a later format version, is refused with the reason.
pub fn read_file(path: &std::path::Path) -> Result<EqPreset, String> {
    let json = crate::prefs::read_capped(path).map_err(|e| e.to_string())?;
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(TMEQ_EXT)) {
        let name = path.file_stem().map_or_else(|| "TotalMix EQ".to_string(), |s| s.to_string_lossy().into_owned());
        return parse_tmeq(&json, name);
    }
    let file: PresetFile =
        serde_json::from_str(&json).map_err(|_| "not an Audra EQ preset file".to_string())?;
    if file.audra_eq_preset > FILE_VERSION {
        return Err(format!(
            "made by a newer Audra (format {}), this one reads format {FILE_VERSION}",
            file.audra_eq_preset
        ));
    }
    Ok(file.preset)
}

/// A TotalMix `.tmeq` file's settings, named `name`. The file is a short
/// XML list of `<val e="NAME" v="NUMBER,"/>` under `<Preset><Equalizer>`:
///
/// | Name | Meaning |
/// |---|---|
/// | `LC Grade` | the low cut's slope: 1 = 12 dB/oct, 3 = 24 (from TotalMix's exports); 0 = 6 and 2 = 18 follow |
/// | `LC Freq` | the low cut's frequency, Hz |
/// | `Band1..3 Freq`, `Q`, `Gain` | each band, Hz / Q / dB |
/// | `Band1 Type`, `Band3 Type` | 0 a bell, 1 a shelf (low on band 1, high on band 3); band 2 is always a bell |
///
/// Like Audra's own presets it holds no on/off: loading one switches
/// nothing on. Values are held to the manual's ranges, as every EQ value
/// in Audra is. A filter type Audra doesn't have (TotalMix's band 3 can be
/// a high cut) is refused rather than guessed.
pub fn parse_tmeq(text: &str, name: String) -> Result<EqPreset, String> {
    use crate::widgets::eq_plot::{clamp_gain, clamp_low_cut, clamp_q};
    // Nothing is applied unless the whole file reads: say so with each reason.
    const KEPT: &str = "your EQ was left as it was";
    if !text.contains("<Equalizer") {
        return Err("this isn't a TotalMix EQ preset (.tmeq) file".into());
    }
    // Every `<val …/>` tag, wherever it sits (one per line or all on one),
    // its `e` and `v` in either order, with either quote.
    let mut vals = std::collections::HashMap::new();
    for tag in text.split("<val").skip(1) {
        let tag = tag.split('>').next().unwrap_or("");
        let (Some(key), Some(v)) = (xml_attr(tag, "e"), xml_attr(tag, "v")) else {
            continue;
        };
        vals.insert(key, v);
    }
    if vals.is_empty() {
        return Err(format!("Audra couldn't find any settings in this TotalMix EQ file, so {KEPT}"));
    }
    // Only the settings Audra uses must be numbers: another entry a later
    // TotalMix adds is no reason to refuse the file.
    let get = |k: &str| -> Result<f32, String> {
        let v = vals.get(k).ok_or_else(|| format!("this TotalMix EQ file has no {} setting, so {KEPT}", plain(k)))?;
        v.trim().trim_end_matches(',').trim().parse::<f32>().ok().filter(|n| n.is_finite()).ok_or_else(|| {
            format!("this TotalMix EQ file's {} setting isn't a number, so {KEPT}", plain(k))
        })
    };
    let freq = |hz: f32| hz.round().clamp(20.0, 20_000.0) as u16;
    let kind = |band: usize| -> Result<EqBandType, String> {
        if band == 2 {
            return Ok(EqBandType::Bell);
        }
        match get(&format!("Band{band} Type"))?.round() as i32 {
            0 => Ok(EqBandType::Bell),
            1 if band == 1 => Ok(EqBandType::LowShelf),
            1 => Ok(EqBandType::HighShelf),
            _ => Err(format!("band {band} in this file is a filter Audra's EQ doesn't have (likely a cut), so {KEPT}")),
        }
    };
    let mut bands = [PresetBand { band_type: EqBandType::Bell, freq_hz: 1000, q: 1.0, gain_db: 0.0 }; 3];
    for (i, b) in bands.iter_mut().enumerate() {
        let n = i + 1;
        *b = PresetBand {
            band_type: kind(n)?,
            freq_hz: freq(get(&format!("Band{n} Freq"))?),
            q: clamp_q(get(&format!("Band{n} Q"))?),
            gain_db: clamp_gain(get(&format!("Band{n} Gain"))?),
        };
    }
    let low_cut_slope = match get("LC Grade")?.round() as i32 {
        0 => 6,
        1 => 12,
        2 => 18,
        3 => 24,
        _ => return Err(format!("this file's low cut slope is one Audra doesn't know, so {KEPT}")),
    };
    Ok(EqPreset {
        name,
        bands,
        low_cut_hz: clamp_low_cut(get("LC Freq")?.round().clamp(1.0, 20_000.0) as u16),
        low_cut_slope,
    })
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

/// A TotalMix setting's name in plain words: "Band2 Q" → "band 2 Q",
/// "LC Freq" → "low cut frequency".
fn plain(key: &str) -> String {
    match key {
        "LC Freq" => "low cut frequency".into(),
        "LC Grade" => "low cut slope".into(),
        k => match k.strip_prefix("Band") {
            Some(r) => {
                let (n, what) = r.split_once(' ').unwrap_or((r, ""));
                let what = match what {
                    "Freq" => "frequency",
                    "Gain" => "gain",
                    "Type" => "type",
                    w => w,
                };
                format!("band {n} {what}")
            }
            None => k.to_string(),
        },
    }
}

/// The user slots as kept in prefs: exactly `USER_SLOTS`, empty ones `None`.
pub fn normalized_slots(mut slots: Vec<Option<EqPreset>>) -> Vec<Option<EqPreset>> {
    slots.resize(USER_SLOTS, None);
    slots
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::eq_plot::{clamp_gain, clamp_low_cut, clamp_q};

    #[test]
    fn the_factory_set_keeps_to_the_manuals_ranges() {
        let set = factory();
        assert_eq!(set.len(), 14, "the manual's Factory list has 14");
        for p in &set {
            assert_eq!(clamp_low_cut(p.low_cut_hz), p.low_cut_hz, "{}", p.name);
            assert!([6, 12, 18, 24].contains(&p.low_cut_slope), "{}", p.name);
            for b in &p.bands {
                assert_eq!(clamp_gain(b.gain_db), b.gain_db, "{}", p.name);
                assert_eq!(clamp_q(b.q), b.q, "{}", p.name);
            }
        }
    }

    #[test]
    fn a_preset_file_round_trips_and_other_files_are_refused() {
        let dir = std::env::temp_dir().join(format!("audra-eq-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("vocal.{FILE_EXT}"));
        let preset = factory().remove(0);
        write_file(&path, &preset).unwrap();
        assert_eq!(read_file(&path).unwrap(), preset);
        let other = dir.join("other.json");
        std::fs::write(&other, r#"{"hello": 1}"#).unwrap();
        assert!(read_file(&other).is_err());
        let newer = dir.join("newer.audraeq");
        let text = std::fs::read_to_string(&path).unwrap().replace(
            "\"audra_eq_preset\": 1",
            "\"audra_eq_preset\": 99",
        );
        std::fs::write(&newer, text).unwrap();
        assert!(read_file(&newer).unwrap_err().contains("newer Audra"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn slots_are_always_sixteen() {
        assert_eq!(normalized_slots(Vec::new()).len(), USER_SLOTS);
        assert_eq!(normalized_slots(vec![None; 20]).len(), USER_SLOTS);
    }

    /// TotalMix's own exports (`references/totalmix-files/`, 2026-12-05),
    /// kept here whole: that folder isn't in the public copy.
    const TMEQ_KNOWN: &str = "<Preset>\n\t<Equalizer>\n\t\t<Params>\n\t\t\t<val e=\"LC Grade\" v=\"3.00,\"/>\n\t\t\t<val e=\"LC Freq\" v=\"20.00,\"/>\n\t\t\t<val e=\"Band1 Freq\" v=\"100.00,\"/>\n\t\t\t<val e=\"Band1 Q\" v=\"1.20,\"/>\n\t\t\t<val e=\"Band1 Gain\" v=\"5.00,\"/>\n\t\t\t<val e=\"Band2 Freq\" v=\"1000.00,\"/>\n\t\t\t<val e=\"Band2 Q\" v=\"1.00,\"/>\n\t\t\t<val e=\"Band2 Gain\" v=\"0.00,\"/>\n\t\t\t<val e=\"Band3 Freq\" v=\"5000.00,\"/>\n\t\t\t<val e=\"Band3 Q\" v=\"1.20,\"/>\n\t\t\t<val e=\"Band3 Gain\" v=\"5.00,\"/>\n\t\t\t<val e=\"Band1 Type\" v=\"1.00,\"/>\n\t\t\t<val e=\"Band3 Type\" v=\"1.00,\"/>\n\t\t</Params>\n\t</Equalizer>\n</Preset>\n";

    #[test]
    fn totalmix_eq_files_open_as_their_settings_say() {
        // eq-known.txt: low shelf +5 dB 100 Hz Q 1.2; bell 0 dB 1 kHz Q 1.0;
        // high shelf +5 dB 5 kHz Q 1.2; low cut 24 dB/oct at 20 Hz.
        let p = parse_tmeq(TMEQ_KNOWN, "eq-known".into()).unwrap();
        assert_eq!(p.name, "eq-known");
        assert_eq!(p.bands[0], PresetBand { band_type: EqBandType::LowShelf, freq_hz: 100, q: 1.2, gain_db: 5.0 });
        assert_eq!(p.bands[1], PresetBand { band_type: EqBandType::Bell, freq_hz: 1000, q: 1.0, gain_db: 0.0 });
        assert_eq!(p.bands[2], PresetBand { band_type: EqBandType::HighShelf, freq_hz: 5000, q: 1.2, gain_db: 5.0 });
        assert_eq!((p.low_cut_hz, p.low_cut_slope), (20, 24));
        // Out of range is held to the manual's; unknown types and other
        // files are refused, never guessed.
        let loud = TMEQ_KNOWN.replace("Band1 Gain\" v=\"5.00", "Band1 Gain\" v=\"40.00");
        assert_eq!(parse_tmeq(&loud, "x".into()).unwrap().bands[0].gain_db, 20.0);
        let hicut = TMEQ_KNOWN.replace("Band3 Type\" v=\"1.00", "Band3 Type\" v=\"2.00");
        assert!(parse_tmeq(&hicut, "x".into()).unwrap_err().contains("band 3"));
        let neg = TMEQ_KNOWN.replace("Band1 Type\" v=\"1.00", "Band1 Type\" v=\"-1.00");
        assert!(parse_tmeq(&neg, "x".into()).unwrap_err().contains("band 1"));
        let bell = TMEQ_KNOWN.replace("Band1 Type\" v=\"1.00", "Band1 Type\" v=\"0.00");
        assert_eq!(parse_tmeq(&bell, "x".into()).unwrap().bands[0].band_type, EqBandType::Bell);
        for (grade, slope) in [("0.00", Some(6)), ("2.00", Some(18)), ("4.00", None), ("-1.00", None)] {
            let f = TMEQ_KNOWN.replace("LC Grade\" v=\"3.00", &format!("LC Grade\" v=\"{grade}"));
            assert_eq!(parse_tmeq(&f, "x".into()).ok().map(|p| p.low_cut_slope), slope, "grade {grade}");
        }
        assert!(parse_tmeq("<Preset><Reverb/></Preset>", "x".into()).unwrap_err().contains("isn't a TotalMix EQ"));
        assert!(parse_tmeq("<Preset><Equalizer/></Preset>", "x".into()).unwrap_err().contains("left as it was"));
        let missing = TMEQ_KNOWN.replace("<val e=\"Band2 Q\" v=\"1.00,\"/>", "");
        assert_eq!(parse_tmeq(&missing, "x".into()).unwrap_err(), "this TotalMix EQ file has no band 2 Q setting, so your EQ was left as it was");
        // A shelf is never quietly turned into a bell.
        let no_type = TMEQ_KNOWN.replace("<val e=\"Band1 Type\" v=\"1.00,\"/>", "");
        assert!(parse_tmeq(&no_type, "x".into()).unwrap_err().contains("band 1 type"));
        let nan = TMEQ_KNOWN.replace("\"20.00,", "\"NaN,");
        assert!(parse_tmeq(&nan, "x".into()).unwrap_err().contains("low cut frequency"));
        // An entry Audra doesn't use needn't be a number.
        let extra = TMEQ_KNOWN.replace("<Params>", "<Params><val e=\"Version\" v=\"FX 1.95\"/>");
        assert_eq!(parse_tmeq(&extra, "eq-known".into()).unwrap(), p);
    }

    #[test]
    fn totalmix_eq_files_read_however_they_are_laid_out() {
        let p = parse_tmeq(TMEQ_KNOWN, "k".into()).unwrap();
        let crlf = TMEQ_KNOWN.replace('\n', "\r\n");
        let bom = format!("\u{feff}{TMEQ_KNOWN}");
        let one_line = TMEQ_KNOWN.replace(['\n', '\t'], "");
        let swapped = TMEQ_KNOWN.lines().map(|l| match l.trim().strip_prefix("<val e=\"").and_then(|r| r.split_once("\" v=\"")) {
            Some((k, v)) => format!("<val  v='{}' e='{k}' />", v.trim_end_matches("\"/>")),
            None => l.to_string(),
        }).collect::<Vec<_>>().join("\n");
        for (what, text) in [("crlf", crlf), ("bom", bom), ("one line", one_line), ("swapped", swapped)] {
            assert_eq!(parse_tmeq(&text, "k".into()).as_ref(), Ok(&p), "{what}");
        }
    }

    #[test]
    fn the_known_file_matches_its_copy_in_references() {
        // Where the folder is there (the project, not the public copy).
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../references/totalmix-files/eq-known.tmeq");
        if let Ok(text) = std::fs::read_to_string(&path) {
            assert_eq!(text.replace("\r\n", "\n").trim_end(), TMEQ_KNOWN.trim_end());
            assert_eq!(read_file(&path).unwrap().name, "eq-known");
        }
        // eq-flat.txt: 12 dB/oct at 20 Hz; low shelf 80 Hz, bell 1 kHz,
        // high shelf 5 kHz, all Q 1.0 and 0 dB.
        let flat = path.with_file_name("eq-flat.tmeq");
        if flat.exists() {
            let f = read_file(&flat).unwrap();
            assert_eq!(f, EqPreset {
                name: "eq-flat".into(),
                bands: [
                    PresetBand { band_type: EqBandType::LowShelf, freq_hz: 80, q: 1.0, gain_db: 0.0 },
                    PresetBand { band_type: EqBandType::Bell, freq_hz: 1000, q: 1.0, gain_db: 0.0 },
                    PresetBand { band_type: EqBandType::HighShelf, freq_hz: 5000, q: 1.0, gain_db: 0.0 },
                ],
                low_cut_hz: 20,
                low_cut_slope: 12,
            });
        }
    }

    #[test]
    fn a_tmeq_file_is_known_by_its_extension_in_any_case() {
        let dir = std::env::temp_dir().join(format!("audra-tmeq-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Vocal.TMEQ");
        std::fs::write(&path, TMEQ_KNOWN).unwrap();
        let read = read_file(&path);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(read.unwrap().name, "Vocal");
    }
}
