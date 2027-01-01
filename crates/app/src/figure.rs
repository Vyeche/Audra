//! People's own helper figures (`docs/custom-figures.md`; the owner,
//! 2026-11-30: "another thing folks can do is add their own figure that
//! moves around in Audra").
//!
//! A figure is a folder in `~/.config/audra/figures/<name>/` with PNG
//! pictures and a `figure.json` naming them by pose. The helper's
//! behaviour (where it sits, walking, jumping, petting, napping, pointing
//! at tips, talking) stays the cat's (`helper.rs`); a figure only supplies
//! the pictures, so anyone who can draw can make one, with no code. The
//! pictures are decoded once, when the figure is loaded.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use iced::widget::image::Handle;

/// The poses a figure can have; only `Sit` is needed, a missing one
/// shows `Sit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pose {
    Sit,
    Walk,
    Jump,
    Pet,
    Sleep,
    Point,
    Talk,
}

impl Pose {
    pub const ALL: [Pose; 7] = [Pose::Sit, Pose::Walk, Pose::Jump, Pose::Pet, Pose::Sleep, Pose::Point, Pose::Talk];

    pub fn key(self) -> &'static str {
        match self {
            Pose::Sit => "sit",
            Pose::Walk => "walk",
            Pose::Jump => "jump",
            Pose::Pet => "pet",
            Pose::Sleep => "sleep",
            Pose::Point => "point",
            Pose::Talk => "talk",
        }
    }
}

/// One decoded picture.
#[derive(Clone, Debug)]
pub struct Picture {
    pub handle: Handle,
    /// The same picture mirrored, facing the other way (made once at load:
    /// a canvas mirrored by a negative scale turns pictures upside down).
    pub flipped: Handle,
    pub width: u32,
    pub height: u32,
}

/// A loaded figure.
#[derive(Clone, Debug)]
pub struct Figure {
    pub name: String,
    pub author: String,
    pub license: String,
    /// How tall it's drawn, in the helper's units (about 120 is the cat's
    /// height, speaker and all).
    pub height: f32,
    /// The point in its pictures (their pixels) that stands on the floor.
    pub feet: (f32, f32),
    /// Its pictures face right (else left); it's mirrored to face the
    /// other way.
    pub faces_right: bool,
    poses: HashMap<Pose, Vec<Picture>>,
}

/// Limits: a figure is a handful of pictures, never code.
pub const MAX_PICTURES: usize = 64;
pub const MAX_SIDE: u32 = 512;
/// All its pictures together, in pixels (kept in memory twice, as drawn
/// and mirrored): 32 pictures of 512 x 512.
pub const MAX_PIXELS: u64 = 8 * 1024 * 1024;
pub const MAX_BYTES: u64 = 16 * 1024 * 1024;

impl Figure {
    /// The pictures of `pose`, or of `Sit` when it has none.
    pub fn frames(&self, pose: Pose) -> &[Picture] {
        self.poses.get(&pose).filter(|v| !v.is_empty()).or_else(|| self.poses.get(&Pose::Sit)).map_or(&[], Vec::as_slice)
    }

    /// Which poses it has pictures of.
    pub fn has(&self, pose: Pose) -> bool {
        self.poses.get(&pose).is_some_and(|v| !v.is_empty())
    }
}

#[derive(serde::Deserialize)]
struct Manifest {
    name: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    license: String,
    #[serde(default)]
    height: Option<f32>,
    feet: [f32; 2],
    #[serde(default)]
    faces: Option<String>,
    poses: HashMap<String, Vec<String>>,
}

/// Where figures live: `figures/` beside the settings file.
pub fn dir() -> Option<PathBuf> {
    // Never the owner's own folder from a test.
    if cfg!(test) {
        return None;
    }
    crate::prefs::path().and_then(|p| p.parent().map(|d| d.join("figures")))
}

/// Every figure folder found, by name, each with its figure's name or why
/// it can't be used. Only checked (figure.json and each picture's header),
/// never decoded: that's for the one shown (`load`).
pub fn discover() -> Vec<(String, Result<String, String>)> {
    let Some(root) = dir() else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(&root) else { return Vec::new() };
    let mut found: Vec<(String, Result<String, String>)> = entries
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().to_str().map(|n| (n.to_string(), e.path())))
        .take(200)
        .map(|(id, path)| (id, check(&path)))
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

/// Adds the figure in `from` (a folder someone picked) to `dir()`.
pub fn add(from: &Path) -> Result<String, String> {
    add_to(from, &dir().ok_or("there's no settings folder to keep figures in")?)
}

/// One built-in figure's files, from its folder under docs/figures.
macro_rules! built_in {
    ($dir:literal) => {
        &[
            ("figure.json", include_bytes!(concat!("../../../docs/figures/", $dir, "/figure.json"))),
            ("sit-1.png", include_bytes!(concat!("../../../docs/figures/", $dir, "/sit-1.png"))),
            ("sit-2.png", include_bytes!(concat!("../../../docs/figures/", $dir, "/sit-2.png"))),
            ("walk-1.png", include_bytes!(concat!("../../../docs/figures/", $dir, "/walk-1.png"))),
            ("walk-2.png", include_bytes!(concat!("../../../docs/figures/", $dir, "/walk-2.png"))),
            ("walk-3.png", include_bytes!(concat!("../../../docs/figures/", $dir, "/walk-3.png"))),
            ("walk-4.png", include_bytes!(concat!("../../../docs/figures/", $dir, "/walk-4.png"))),
            ("jump.png", include_bytes!(concat!("../../../docs/figures/", $dir, "/jump.png"))),
            ("happy.png", include_bytes!(concat!("../../../docs/figures/", $dir, "/happy.png"))),
            ("sleep.png", include_bytes!(concat!("../../../docs/figures/", $dir, "/sleep.png"))),
            ("point.png", include_bytes!(concat!("../../../docs/figures/", $dir, "/point.png"))),
            ("talk-1.png", include_bytes!(concat!("../../../docs/figures/", $dir, "/talk-1.png"))),
            ("talk-2.png", include_bytes!(concat!("../../../docs/figures/", $dir, "/talk-2.png"))),
        ]
    };
}

/// The figures built in, so anyone can try one with one press: Bolt the
/// robot (`docs/figures/example`, the one people copy) and Biscuit the
/// puppy (`docs/figures/dog`; the owner, 2026-12-09: "another helper like
/// a dog instead of a cat").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Example {
    Bolt,
    Biscuit,
}

impl Example {
    pub const ALL: [Example; 2] = [Example::Bolt, Example::Biscuit];

    fn files(self) -> &'static [(&'static str, &'static [u8])] {
        match self {
            Example::Bolt => built_in!("example"),
            Example::Biscuit => built_in!("dog"),
        }
    }

    /// Its folder's name in the figures folder (`-2`, `-3`… if taken).
    pub fn folder(self) -> &'static str {
        match self {
            Example::Bolt => "bolt",
            Example::Biscuit => "biscuit",
        }
    }

    /// What a menu calls it.
    pub fn label(self) -> &'static str {
        match self {
            Example::Bolt => "Bolt the robot",
            Example::Biscuit => "Biscuit the puppy",
        }
    }

    /// Its own name, in its figure.json.
    fn name(self) -> &'static str {
        match self {
            Example::Bolt => "Bolt",
            Example::Biscuit => "Biscuit",
        }
    }

    /// Whether it's among the figures `found` already and usable: then a
    /// menu needn't offer it. By its name, whatever its folder is called (a
    /// "bolt-cutter" of someone's own hid Bolt; both reviews, 2026-12-27).
    pub fn added(self, found: &[(String, Result<String, String>)]) -> bool {
        found.iter().any(|(_, f)| f.as_deref() == Ok(self.name()))
    }
}

/// Puts a built-in figure in the figures folder (once: an existing copy is
/// used) and says its folder's name.
pub fn add_example(which: Example) -> Result<String, String> {
    add_example_to(&dir().ok_or("there's no settings folder to keep figures in")?, which)
}

fn add_example_to(root: &Path, which: Example) -> Result<String, String> {
    let files = which.files();
    if let Some(id) = same_figure(root, files) {
        return Ok(id);
    }
    let id = new_folder(root, which.folder())?;
    let to = root.join(&id);
    let write = || -> std::io::Result<()> {
        for (name, bytes) in files {
            std::fs::write(to.join(name), bytes)?;
        }
        Ok(())
    };
    write().map_err(|e| {
        let _ = std::fs::remove_dir_all(&to);
        format!("couldn't write it: {e}")
    })?;
    Ok(id)
}

/// A folder in `root` holding exactly these files (figure.json first, then
/// the pictures it names): the same figure added before, so adding it again
/// picks that one, not a second "Bolt". The pictures count too: with
/// figure.json alone compared, one redrawn was quietly left out, and a copy
/// missing a picture was picked again instead of a whole one.
fn same_figure<N: AsRef<str>, B: AsRef<[u8]>>(root: &Path, files: &[(N, B)]) -> Option<String> {
    std::fs::read_dir(root).ok()?.filter_map(Result::ok).find_map(|e| {
        let same = files.iter().all(|(name, bytes)| {
            let bytes = bytes.as_ref();
            read_capped(&e.path().join(name.as_ref()), bytes.len() as u64).is_ok_and(|b| b == bytes)
        });
        same.then(|| e.file_name().to_str().map(str::to_string)).flatten()
    })
}

/// A new folder in `root` named `base`, or `base-2`, `base-3`… if that's
/// taken: made here, so two adds at once never share one (looked for and
/// made in two steps, both took the same name, and the one that failed
/// removed the other's copy; both reviews, 2027-01-01).
fn new_folder(root: &Path, base: &str) -> Result<String, String> {
    std::fs::create_dir_all(root).map_err(|e| format!("couldn't make the figures folder: {e}"))?;
    for n in 1..1000 {
        let id = if n == 1 { base.to_string() } else { format!("{base}-{n}") };
        match std::fs::create_dir(root.join(&id)) {
            Ok(()) => return Ok(id),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("couldn't make its folder: {e}")),
        }
    }
    Err("too many figures of that name".to_string())
}

/// Copies the figure in `from` into its own folder in `root`: loaded
/// first, its pictures decoded (a damaged one is refused here, with the
/// reason, not after it's copied), and only its figure.json and the pictures it names (nothing
/// else in the folder comes along). Its folder's name, from the picked
/// folder's (a new one beside a figure of the same name). A folder
/// already in `root` is used where it is, and one added before is picked
/// again rather than copied twice.
fn add_to(from: &Path, root: &Path) -> Result<String, String> {
    load(from)?;
    if let (Ok(a), Ok(b)) = (from.parent().unwrap_or(from).canonicalize(), root.canonicalize()) {
        if a == b {
            return from.file_name().and_then(|n| n.to_str()).map(str::to_string).ok_or_else(|| "that folder's name isn't readable".to_string());
        }
    }
    let json = String::from_utf8(read_capped(&from.join("figure.json"), MAX_JSON)?).map_err(|_| "figure.json isn't text".to_string())?;
    let m: Manifest = serde_json::from_str(&json).map_err(|e| format!("figure.json isn't readable: {e}"))?;
    let mut names: Vec<&String> = m.poses.values().flatten().collect();
    names.sort();
    names.dedup();
    // Read as `check` read it (a regular file, within the limit), never a
    // device or a pipe behind a link.
    let mut files = vec![("figure.json", json.into_bytes())];
    for name in names {
        files.push((name, read_capped(&from.join(name), MAX_BYTES)?));
    }
    if let Some(id) = same_figure(root, &files) {
        return Ok(id);
    }
    let picked = from.file_name().and_then(|n| n.to_str()).unwrap_or(&m.name);
    let mut base: String = picked.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c.to_ascii_lowercase() } else { '-' }).collect();
    base = base.trim_matches('-').to_string();
    if base.is_empty() {
        base = "figure".into();
    }
    let id = new_folder(root, &base)?;
    let to = root.join(&id);
    let copy = || -> std::io::Result<()> {
        for (name, bytes) in &files {
            std::fs::write(to.join(name), bytes)?;
        }
        Ok(())
    };
    copy().map_err(|e| {
        let _ = std::fs::remove_dir_all(&to);
        format!("couldn't copy it: {e}")
    })?;
    Ok(id)
}

/// The most figure.json may be.
const MAX_JSON: u64 = 64 * 1024;

/// A file's bytes, at most `limit`: only a regular file (a link to one is
/// fine), never a device or a pipe (a link to /dev/zero would read
/// forever), and never more than `limit` even if it grows while read.
fn read_capped(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let meta = std::fs::metadata(path).map_err(|e| format!("\"{name}\": {e}"))?;
    if !meta.is_file() {
        return Err(format!("\"{name}\" isn't a file"));
    }
    if meta.len() > limit {
        return Err(format!("\"{name}\" is too big"));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path).and_then(|f| f.take(limit + 1).read_to_end(&mut bytes)).map_err(|e| format!("\"{name}\": {e}"))?;
    if bytes.len() as u64 > limit {
        return Err(format!("\"{name}\" is too big"));
    }
    Ok(bytes)
}

/// Whether the figure in `path` can be used: its name, or why not. Reads
/// figure.json and each picture's header, decoding nothing.
pub fn check(path: &Path) -> Result<String, String> {
    read(path, false).map(|f| f.name)
}

/// The figure in folder `path`, its pictures decoded, or why it can't be
/// used.
pub fn load(path: &Path) -> Result<Figure, String> {
    read(path, true)
}

fn read(path: &Path, decode_pictures: bool) -> Result<Figure, String> {
    let json = read_capped(&path.join("figure.json"), MAX_JSON).map_err(|e| if e.contains("too big") { "figure.json is over 64 KB".to_string() } else { format!("no figure.json ({e})") })?;
    let m: Manifest = serde_json::from_slice(&json).map_err(|e| format!("figure.json isn't readable: {e}"))?;
    let name = m.name.trim();
    if name.is_empty() {
        return Err("figure.json needs a name".into());
    }
    // Short enough for the picker, the menu and the notices.
    if name.chars().count() > MAX_NAME {
        return Err(format!("its name is over {MAX_NAME} letters"));
    }
    if m.author.chars().count() > 80 || m.license.chars().count() > 80 {
        return Err("author and license: at most 80 letters each".into());
    }
    for key in m.poses.keys() {
        if !Pose::ALL.iter().any(|p| p.key() == key) {
            return Err(format!("unknown pose \"{key}\" (the poses are sit, walk, jump, pet, sleep, point, talk)"));
        }
    }
    if m.poses.get("sit").is_none_or(Vec::is_empty) {
        return Err("figure.json needs at least one \"sit\" picture".into());
    }
    let count: usize = m.poses.values().map(Vec::len).sum();
    if count > MAX_PICTURES {
        return Err(format!("{count} pictures: at most {MAX_PICTURES}"));
    }
    // About the cat's size, so where it's caught and where its words hang
    // (both the cat's) still fit it.
    let height = m.height.unwrap_or(120.0);
    if !(MIN_HEIGHT..=MAX_HEIGHT).contains(&height) {
        return Err(format!("height {height}: between {MIN_HEIGHT} and {MAX_HEIGHT}, please (120 is the cat's)"));
    }
    let faces_right = match m.faces.as_deref().unwrap_or("right") {
        "right" => true,
        "left" => false,
        other => return Err(format!("faces \"{other}\": \"right\" or \"left\"")),
    };
    let (fx, fy) = (m.feet[0], m.feet[1]);
    let mut total = 0u64;
    let mut pixels_total = 0u64;
    let mut poses = HashMap::new();
    for pose in Pose::ALL {
        let Some(files) = m.poses.get(pose.key()) else { continue };
        let mut pictures = Vec::new();
        for file in files {
            // A picture's own name only, never a path out of the folder.
            if file.contains('/') || file.contains('\\') || file.starts_with('.') || !file.to_ascii_lowercase().ends_with(".png") {
                return Err(format!("\"{file}\": a .png file's name in this folder, please"));
            }
            let bytes = read_capped(&path.join(file), MAX_BYTES)?;
            total += bytes.len() as u64;
            if total > MAX_BYTES {
                return Err("the pictures are over 16 MB together".into());
            }
            let (width, h) = header(&bytes).map_err(|why| format!("\"{file}\" {why}"))?;
            pixels_total += u64::from(width) * u64::from(h);
            if pixels_total > MAX_PIXELS {
                return Err("the pictures are too big together: at most 8 million pixels (say, 32 pictures of 512 x 512)".into());
            }
            // Not a sliver: drawn to its height, a very wide one would
            // stretch across the window.
            if width > 3 * h || h > 3 * width {
                return Err(format!("\"{file}\" is {width} x {h}: at most three times as wide as tall, or as tall as wide"));
            }
            if !(0.0..=width as f32).contains(&fx) || !(0.0..=h as f32).contains(&fy) {
                return Err(format!("feet [{fx}, {fy}] are outside \"{file}\" ({width} x {h})"));
            }
            if decode_pictures {
                let (width, h, pixels) = decode(&bytes).map_err(|why| format!("\"{file}\" {why}"))?;
                let flipped = mirror(width, &pixels);
                pictures.push(Picture { handle: Handle::from_rgba(width, h, pixels), flipped: Handle::from_rgba(width, h, flipped), width, height: h });
            }
        }
        poses.insert(pose, pictures);
    }
    Ok(Figure { name: name.to_string(), author: m.author.trim().to_string(), license: m.license.trim().to_string(), height, feet: (fx, fy), faces_right, poses })
}

/// A figure's name, at most this many letters.
pub const MAX_NAME: usize = 24;
/// Its height, in the cat's units (the cat is 120).
pub const MIN_HEIGHT: f32 = 80.0;
pub const MAX_HEIGHT: f32 = 160.0;

/// A PNG's size from its header, checked against the limits, decoding
/// nothing.
fn header(bytes: &[u8]) -> Result<(u32, u32), String> {
    let reader = png::Decoder::new(bytes).read_info().map_err(|_| "isn't a PNG Audra can read".to_string())?;
    let (width, height) = (reader.info().width, reader.info().height);
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(format!("is {width} x {height}: at most {MAX_SIDE} on a side"));
    }
    Ok((width, height))
}

/// A PNG as 8-bit RGBA, whatever its own colour type.
/// Its size is checked from its header first, so a small file claiming a
/// huge picture never gets the memory for it.
fn decode(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    const UNREADABLE: &str = "isn't a PNG Audra can read";
    let mut decoder = png::Decoder::new(bytes);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|_| UNREADABLE.to_string())?;
    let (width, height) = (reader.info().width, reader.info().height);
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(format!("is {width} x {height}: at most {MAX_SIDE} on a side"));
    }
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|_| UNREADABLE.to_string())?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err(UNREADABLE.to_string()),
    };
    Ok((info.width, info.height, rgba))
}

/// RGBA rows mirrored left to right.
fn mirror(width: u32, rgba: &[u8]) -> Vec<u8> {
    let row = width as usize * 4;
    rgba.chunks_exact(row).flat_map(|r| r.chunks_exact(4).rev().flatten().copied()).collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A small RGBA PNG of `w` x `h`, for tests.
    pub fn png_bytes(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header().unwrap();
            writer.write_image_data(&vec![200u8; (w * h * 4) as usize]).unwrap();
        }
        out
    }

    /// The example people copy (`docs/figures/example`, drawn by
    /// `tools/checks/totalMix-example-figure.py`) always loads, with every
    /// pose.
    #[test]
    fn the_example_figure_loads() {
        let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/figures/example");
        let f = load(&d).expect("the example loads");
        assert_eq!(f.name, "Bolt");
        assert!(Pose::ALL.iter().all(|&p| f.has(p)), "every pose drawn");
    }

    /// Adding copies only the figure's own files into a folder of its own,
    /// never over another of the same name, and a broken one isn't added.
    #[test]
    fn adding_a_figure_copies_just_its_files() {
        let root = folder("added");
        let example = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/figures/example");
        let from = folder("My Robot!");
        for e in std::fs::read_dir(&example).unwrap() {
            let e = e.unwrap();
            std::fs::copy(e.path(), from.join(e.file_name())).unwrap();
        }
        std::fs::write(from.join("notes.txt"), "not a picture").unwrap();
        assert_eq!(add_to(&from, &root).as_deref(), Ok("my-robot"));
        assert!(load(&root.join("my-robot")).is_ok());
        assert!(!root.join("my-robot/notes.txt").exists(), "only what figure.json names");
        assert_eq!(add_to(&from, &root).as_deref(), Ok("my-robot"), "the same figure again: the one added before, not a second");
        // Changed, it's another figure: beside the first.
        let json = std::fs::read_to_string(from.join("figure.json")).unwrap().replace("\"Bolt\"", "\"Bolt 2\"");
        std::fs::write(from.join("figure.json"), json).unwrap();
        assert_eq!(add_to(&from, &root).as_deref(), Ok("my-robot-2"));
        // Picked from inside the figures folder: used where it is.
        assert_eq!(add_to(&root.join("my-robot"), &root).as_deref(), Ok("my-robot"));
        let bad = folder("broken");
        std::fs::write(bad.join("figure.json"), "{}").unwrap();
        assert!(add_to(&bad, &root).is_err());
        assert!(!root.join("broken").exists());
    }

    /// "Try Bolt": the built-in example is written once and loads; and so
    /// does Biscuit the puppy, beside it.
    #[test]
    fn a_new_folder_never_takes_one_that_is_there() {
        let root = std::env::temp_dir().join(format!("audra-figure-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(new_folder(&root, "bolt").as_deref(), Ok("bolt"));
        // Made, not only named: a second add gets its own, whether or not
        // the first has written anything yet.
        assert!(root.join("bolt").is_dir());
        assert_eq!(new_folder(&root, "bolt").as_deref(), Ok("bolt-2"));
        assert_eq!(new_folder(&root, "bolt").as_deref(), Ok("bolt-3"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_built_in_example_is_added_once() {
        let root = folder("example-root");
        assert_eq!(add_example_to(&root, Example::Bolt).as_deref(), Ok("bolt"));
        assert_eq!(load(&root.join("bolt")).map(|f| f.name).as_deref(), Ok("Bolt"));
        assert_eq!(add_example_to(&root, Example::Bolt).as_deref(), Ok("bolt"), "again: the same one");
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
        assert_eq!(add_example_to(&root, Example::Biscuit).as_deref(), Ok("biscuit"));
        assert_eq!(load(&root.join("biscuit")).map(|f| f.name).as_deref(), Ok("Biscuit"));
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 2);
    }

    const DOT: &str = r#"{"name":"Dot","feet":[8,16],"poses":{"sit":["sit.png"]}}"#;

    /// The same figure is added once, but one with a redrawn picture comes
    /// in beside it, and a copy missing a picture isn't picked again.
    #[test]
    fn a_figure_with_a_redrawn_picture_is_added_again() {
        let (from, root) = (folder("redrawn-src"), folder("redrawn-root"));
        std::fs::write(from.join("figure.json"), DOT).unwrap();
        std::fs::write(from.join("sit.png"), png_bytes(16, 16)).unwrap();
        assert_eq!(add_to(&from, &root).as_deref(), Ok("redrawn-src"));
        assert_eq!(add_to(&from, &root).as_deref(), Ok("redrawn-src"), "unchanged: the same one");
        std::fs::write(from.join("sit.png"), png_bytes(20, 20)).unwrap();
        assert_eq!(add_to(&from, &root).as_deref(), Ok("redrawn-src-2"));
        assert_eq!(add_example_to(&root, Example::Biscuit).as_deref(), Ok("biscuit"));
        std::fs::remove_file(root.join("biscuit/sit-1.png")).unwrap();
        assert_eq!(add_example_to(&root, Example::Biscuit).as_deref(), Ok("biscuit-2"));
        assert!(load(&root.join("biscuit-2")).is_ok());
    }

    /// A picture whose header is whole but whose data isn't is refused
    /// before anything is copied.
    #[test]
    fn a_figure_with_a_damaged_picture_is_not_added() {
        let (from, root) = (folder("damaged-src"), folder("damaged-root"));
        std::fs::write(from.join("figure.json"), DOT).unwrap();
        std::fs::write(from.join("sit.png"), &png_bytes(16, 16)[..45]).unwrap();
        assert!(add_to(&from, &root).is_err());
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
    }

    #[test]
    fn a_built_in_figure_is_offered_until_a_usable_copy_is_there() {
        let found = |id: &str, f: Result<&str, &str>| vec![(id.to_string(), f.map(str::to_string).map_err(str::to_string))];
        assert!(!Example::Biscuit.added(&[]));
        assert!(Example::Biscuit.added(&found("biscuit", Ok("Biscuit"))) && Example::Biscuit.added(&found("dog", Ok("Biscuit"))));
        assert!(!Example::Biscuit.added(&found("biscuit", Err("broken"))), "a broken copy: still offered");
        assert!(!Example::Bolt.added(&found("bolt-cutter", Ok("Cutter"))), "someone's own in a folder like it");
        for ex in Example::ALL {
            let json: serde_json::Value = serde_json::from_slice(ex.files()[0].1).unwrap();
            assert_eq!(json["name"], ex.name());
        }
    }

    #[test]
    fn mirroring_flips_each_row() {
        // Two pixels a row: red then blue, mirrored blue then red.
        let rgba = [255, 0, 0, 255, 0, 0, 255, 255, 1, 2, 3, 4, 5, 6, 7, 8];
        assert_eq!(mirror(2, &rgba), vec![0, 0, 255, 255, 255, 0, 0, 255, 5, 6, 7, 8, 1, 2, 3, 4]);
    }

    fn folder(name: &str) -> PathBuf {
        let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-figures").join(name);
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_figure_loads_and_missing_poses_show_sit() {
        let d = folder("robo");
        std::fs::write(d.join("sit.png"), png_bytes(64, 80)).unwrap();
        std::fs::write(d.join("walk-1.png"), png_bytes(64, 80)).unwrap();
        std::fs::write(d.join("walk-2.png"), png_bytes(64, 80)).unwrap();
        std::fs::write(d.join("figure.json"), r#"{"name":"Robo","feet":[32,78],"poses":{"sit":["sit.png"],"walk":["walk-1.png","walk-2.png"]}}"#).unwrap();
        let f = load(&d).expect("loads");
        assert_eq!((f.name.as_str(), f.height, f.faces_right), ("Robo", 120.0, true));
        assert_eq!(f.frames(Pose::Walk).len(), 2);
        assert!(f.has(Pose::Walk) && !f.has(Pose::Jump));
        assert_eq!(f.frames(Pose::Jump).len(), 1, "no jump pictures: it shows sit");
        assert_eq!(check(&d).as_deref(), Ok("Robo"), "checking it gives its name");
    }

    #[test]
    fn a_figure_that_breaks_the_rules_says_why() {
        let d = folder("bad");
        std::fs::write(d.join("sit.png"), png_bytes(8, 8)).unwrap();
        let try_json = |json: &str| {
            std::fs::write(d.join("figure.json"), json).unwrap();
            load(&d).err().unwrap_or_default()
        };
        assert!(try_json(r#"{"name":"X","feet":[1,1],"poses":{"walk":["sit.png"]}}"#).contains("sit"));
        assert!(try_json(r#"{"name":"X","feet":[1,1],"poses":{"sit":["../secret.png"]}}"#).contains("this folder"));
        assert!(try_json(r#"{"name":"X","feet":[1,1],"poses":{"sit":["sit.png"],"dance":["sit.png"]}}"#).contains("unknown pose"));
        assert!(try_json(r#"{"name":"X","feet":[1,1],"height":1000,"poses":{"sit":["sit.png"]}}"#).contains("height"));
        assert!(try_json(r#"{"name":"X","feet":[1,1],"poses":{"sit":["missing.png"]}}"#).contains("missing.png"));
        std::fs::write(d.join("big.png"), png_bytes(600, 4)).unwrap();
        assert!(try_json(r#"{"name":"X","feet":[1,1],"poses":{"sit":["big.png"]}}"#).contains("512"));
        // Too many pixels together, each picture within the side limit.
        std::fs::write(d.join("full.png"), png_bytes(512, 512)).unwrap();
        let many = vec!["\"full.png\""; 33].join(",");
        assert!(try_json(&format!(r#"{{"name":"X","feet":[1,1],"poses":{{"sit":[{many}]}}}}"#)).contains("too big together"));
        assert!(try_json(r#"{"name":"X","feet":[9,1],"poses":{"sit":["sit.png"]}}"#).contains("outside"));
        assert!(try_json(r#"{"name":"A name far too long for the picker","feet":[1,1],"poses":{"sit":["sit.png"]}}"#).contains("letters"));
        std::fs::write(d.join("thin.png"), png_bytes(40, 4)).unwrap();
        assert!(try_json(r#"{"name":"X","feet":[1,1],"poses":{"sit":["thin.png"]}}"#).contains("three times"));
        // A link to a device is never read (it would read forever).
        #[cfg(unix)]
        {
            let _ = std::fs::remove_file(d.join("zero.png"));
            std::os::unix::fs::symlink("/dev/zero", d.join("zero.png")).unwrap();
            assert!(try_json(r#"{"name":"X","feet":[1,1],"poses":{"sit":["zero.png"]}}"#).contains("isn't a file"));
        }
        std::fs::write(d.join("notpng.png"), b"hello").unwrap();
        assert!(try_json(r#"{"name":"X","feet":[1,1],"poses":{"sit":["notpng.png"]}}"#).contains("isn't a PNG"));
        assert!(try_json("not json").contains("readable"));
    }
}
