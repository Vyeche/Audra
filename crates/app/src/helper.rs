//! Audra's helper cat (the owner, 2026-11-25: "a cute animated
//! assistant"; 2026-11-26, from three cats: "the one with speaker is
//! good"; 2026-11-27: "the cat should always be there and walk around, have
//! lip sync", "make it work on all windows and the cat should move around
//! and be everywhere it wants", "the cat can be dragged too", "poked and
//! interacted, it can give tips, show badges").
//!
//! A grey tabby with its little speaker, drawn in code like the knobs and
//! meters, over the whole window in a layer of its own (`overlay`), under
//! the notices, panels and dialogs. It catches the pointer only on its own
//! body: every other press, drag, wheel and hover reaches the mixer under
//! it (checked with the probe: a mute beside it mutes, a wheel beside it
//! moves the fader).
//!
//! It rests only on perches, empty spots the layout marks as it draws them
//! (`widgets::overhang::perch`): the open floor at a row's end, beside the
//! Matrix's grid, the page's empty foot, and, for its first size, the row
//! headings and the top bar's gap, only where its ears stay clear of keys
//! (`room_above`, `pick_perches`). Resting, it sits on its speaker; it
//! jumps from one spot to another (`Leap`), or along one floor where a page
//! has a single spot, and now and then pounces where it sits. It's never
//! see-through (the old walkway along the window's foot, `PERCH_GROUND`,
//! and its doors are gone). Drag it anywhere: let go near a
//! perch it sits there, elsewhere it stays a while, then pops back. Click
//! it to pet it; right-click it for its menu (something to say, a tip, your
//! badges, nap, stay, which cat, hide). Its mouth moves while its words are new (lip sync) and sings
//! along with Main's level; it blinks, glances, hops when a card comes. With
//! Animations off it sits still (still draggable). Its own switch (Audra
//! settings → App, and the View page). Notes in docs/helper-character.md.

use iced::widget::canvas::{self, path, Frame, Geometry, Path, Stroke, Text};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use iced::{mouse, Color, Element, Length, Point, Radians, Rectangle, Renderer, Size, Theme, Vector};

use crate::app::{Message, TuxMix};
use tuxmix_core::ChannelId;
use crate::theme;

/// The perch ids (`widgets::overhang::perch`).
pub const PERCH_TOP_BAR: u8 = 0;
/// Open floor: the empty end of a row of strips, where a big cat has room
/// (the owner, 2026-11-29: bigger, and dropped beside the Control Room it
/// sat there well). The outputs' floor right of the Control Room, the
/// inputs' (or inputs and playback side by side) and the playback's.
pub const PERCH_FLOOR_OUTPUTS: u8 = 5;
pub const PERCH_FLOOR_INPUTS: u8 = 6;
pub const PERCH_FLOOR_PLAYBACK: u8 = 7;
/// The ground: along the window's foot, the whole width, on every page
/// (the owner, 2026-11-29: the same size everywhere, walking everywhere,
/// "See-through over controls"). It's over controls, so the cat is
/// see-through there (`GHOST`) and clicks go through it; it comes and goes
/// over the window's edges. Not drawn by the layout: made from the window's
/// size (`WINDOW`).
pub const PERCH_GROUND: u8 = 8;

/// How solid the cat is drawn on the ground, over controls.
const GHOST: f32 = 0.38;

thread_local! {
    /// The window's size, for the ground: set as the cat's layer is built
    /// and drawn (the UI thread only).
    static WINDOW: std::cell::Cell<Option<Size>> = const { std::cell::Cell::new(None) };
}

/// The ground perch at the cat's scale `s`, when the window's size is
/// known: tall enough for it standing at the window's foot.
/// No longer among its spots (round 5); kept with the walkway's id for a
/// later use.
#[allow(dead_code)]
fn ground(s: f32) -> Option<(u8, Rectangle)> {
    let w = WINDOW.with(std::cell::Cell::get)?;
    let h = (EARS + 14.0) * s;
    // In from the window's edges by its tail's room (Fable's review: a
    // wider margin on the walkway alone made its feet slip there).
    let inset = 16.0 * s;
    (w.width > 2.0 * inset && w.height > h).then(|| (PERCH_GROUND, Rectangle { x: inset, y: w.height - h, width: w.width - 2.0 * inset, height: h }))
}

/// Which cat (the owner, 2026-11-29: "give the cat different genders",
/// "allow the user to customize that"): a boy wears a collar with a bell,
/// a girl a bow by her ear, neither is plain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CatKind {
    Boy,
    Girl,
    #[default]
    Neither,
}

impl CatKind {
    /// Its key in the preferences.
    pub fn key(self) -> &'static str {
        match self {
            CatKind::Boy => "boy",
            CatKind::Girl => "girl",
            CatKind::Neither => "neither",
        }
    }

    pub fn from_key(key: &str) -> CatKind {
        match key {
            "boy" => CatKind::Boy,
            "girl" => CatKind::Girl,
            _ => CatKind::Neither,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CatKind::Boy => "Boy",
            CatKind::Girl => "Girl",
            CatKind::Neither => "Neither",
        }
    }
}

/// A pick from the cat's menu (a right-click on it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatPick {
    /// What's going on, each thing once; then a tip or your badges, in
    /// turn (what a poke did before the menu).
    Talk,
    Tip,
    Badges,
    /// Asleep until woken (a click or "Wake up").
    Nap,
    Wake,
    /// It stays where it is, or wanders about again.
    Stay,
    Wander,
    Kind(CatKind),
    /// The cat switched off (back from the View page or Audra settings).
    Hide,
    /// A page of the menu: its first, the helpers, or the tricks.
    Page(MenuPage),
    /// One of its animations, played now (the Tricks page: the owner,
    /// 2026-12-09, "so I can test all animations").
    Show(Show),
}

/// The pages of its menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MenuPage {
    #[default]
    Main,
    /// Which helper: the cat or a figure (the owner, 2026-12-09: "another
    /// helper like a dog instead of a cat").
    Helpers,
    Tricks,
}

/// What the Tricks page plays: each act and each moment it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    Stretch,
    Groom,
    LookAround,
    Loaf,
    Pounce,
    Pet,
    Flinch,
    Cheer,
    Angry,
    Nod,
    Rub,
    Aww,
    Tilt,
}

impl Show {
    pub const ALL: [Show; 13] = [
        Show::Stretch,
        Show::Groom,
        Show::LookAround,
        Show::Loaf,
        Show::Pounce,
        Show::Pet,
        Show::Flinch,
        Show::Cheer,
        Show::Angry,
        Show::Nod,
        Show::Rub,
        Show::Aww,
        Show::Tilt,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Show::Stretch => "Stretch",
            Show::Groom => "Wash",
            Show::LookAround => "Look around",
            Show::Loaf => "Lie down",
            Show::Pounce => "Pounce",
            Show::Pet => "Purr",
            Show::Flinch => "Flinch",
            Show::Cheer => "Cheer",
            Show::Angry => "Get cross",
            Show::Nod => "Nod",
            Show::Rub => "Rub",
            Show::Aww => "Aww",
            Show::Tilt => "Tilt head",
        }
    }
}

/// More open floor (the owner, 2026-11-30: "Switching screens makes the cat
/// transparent"): the empty foot of the page under its rows (worked out from
/// the page's box, `PAGE_AREA`), and the room beside the Matrix's grid.
pub const PERCH_FLOOR_FOOT: u8 = 9;
pub const PERCH_FLOOR_SIDE: u8 = 10;
/// The empty margin beside Quick setup's column (`page_side`).
pub const PERCH_FLOOR_MARGIN: u8 = 11;

/// Not perches: boxes the layout marks the same way. The page's box (for
/// its empty foot), and busy areas the cat goes see-through over on its
/// walkway: the right-hand column, each row's heading (its keys and words),
/// the Matrix's grid. The strips are busy too (`overhang::spots`).
pub const PAGE_AREA: u8 = 99;
pub const BUSY_SIDEBAR: u8 = 100;
pub const BUSY_HEADINGS: u8 = 101;
pub const BUSY_MATRIX: u8 = 110;
pub const BUSY_QUICK: u8 = 111;
pub const BUSY_OSC_LOG: u8 = 112;
/// The folded rows' bands, one id each (120 to 122).
pub const BUSY_FOLDED: u8 = 120;

/// Whether perch `id` is open floor (it stands inside it, at its foot).
pub fn is_floor(id: u8) -> bool {
    matches!(id, PERCH_FLOOR_OUTPUTS | PERCH_FLOOR_INPUTS | PERCH_FLOOR_PLAYBACK | PERCH_FLOOR_FOOT | PERCH_FLOOR_SIDE | PERCH_FLOOR_MARGIN)
}

/// The busy areas in sight: the boxes marked busy, and the strips.
fn busy_areas() -> Vec<Rectangle> {
    let marked = crate::widgets::overhang::perches().into_iter().filter(|(id, _)| *id >= BUSY_SIDEBAR).map(|(_, r)| r);
    marked.chain(crate::widgets::overhang::spots().into_iter().map(|(_, r)| r)).collect()
}

/// The page's empty foot under everything on it, when there's room for
/// the cat standing (at its scale `s`): from the lowest strip or heading to
/// the page's bottom.
/// The wider empty margin beside Quick setup's column inside the page,
/// full height, when it's at least as wide as the small cat needs (a
/// narrow window has one column, centred, with room each side).
fn page_side(all: &[(u8, Rectangle)], s: f32) -> Option<(u8, Rectangle)> {
    let page = all.iter().find(|(id, _)| *id == PAGE_AREA)?.1;
    let col = all.iter().find(|(id, _)| *id == BUSY_QUICK)?.1;
    let left = col.x - page.x;
    let right = page.x + page.width - (col.x + col.width);
    let (x, w) = if left >= right { (page.x, left) } else { (col.x + col.width, right) };
    (w >= 50.0 * s && page.height >= (EARS + 14.0) * s).then(|| (PERCH_FLOOR_MARGIN, Rectangle { x, y: page.y, width: w, height: page.height }))
}

fn page_foot(all: &[(u8, Rectangle)], s: f32) -> Option<(u8, Rectangle)> {
    let page = all.iter().find(|(id, _)| *id == PAGE_AREA)?.1;
    let inside = |r: &Rectangle| r.x < page.x + page.width && r.x + r.width > page.x && r.y < page.y + page.height;
    let low = busy_areas()
        .into_iter()
        .filter(|r| inside(r) && r.x >= page.x - 1.0)
        .chain(all.iter().filter(|(id, _)| *id < PAGE_AREA && !is_floor(*id) && *id != PERCH_TOP_BAR).map(|(_, r)| Rectangle { height: r.height + 10.0, ..*r }))
        .map(|r| r.y + r.height)
        .fold(page.y, f32::max);
    let room = page.y + page.height - low;
    (room >= (EARS + 14.0) * s && page.width >= FLOOR_MIN * s).then(|| (PERCH_FLOOR_FOOT, Rectangle { x: page.x, y: low, width: page.width, height: room }))
}

/// A row heading's perch id, by the heading's name.
pub fn perch_of_heading(name: &str) -> u8 {
    match name {
        "Hardware inputs" => 1,
        "Software playback" => 2,
        "Hardware outputs" => 3,
        _ => 4,
    }
}

/// The roaming cat's size against its first drawing: about 54 px tall
/// walking at 100%, about 70 on its speaker (the owner, 2026-11-27: "the
/// cat is too small").
const SIZE: f32 = 1.15;

/// The size it's drawn at (the owner, 2026-11-29: "the cat is a bit
/// small. It should be bigger", from a picture about twice as big as
/// `SIZE`), or a capture's pick (`AUDRA_CAT_SIZE`, for trying sizes side
/// by side).
#[cfg_attr(test, allow(dead_code))]
const BIG: f32 = 2.0;

#[cfg(not(test))]
fn size() -> f32 {
    static PIN: OnceLock<f32> = OnceLock::new();
    *PIN.get_or_init(|| std::env::var("AUDRA_CAT_SIZE").ok().and_then(|v| v.trim().parse().ok()).filter(|v: &f32| (0.5..=4.0).contains(v)).unwrap_or(BIG))
}

/// Tests measure at the first size, where their numbers were taken; the
/// big size is a multiplier on all of it (`scale_for`, tested on its own).
/// The video's sound log sets the big size (`TEST_SIZE`), so its walks
/// take as long as on screen.
#[cfg(test)]
fn size() -> f32 {
    TEST_SIZE.with(std::cell::Cell::get)
}

#[cfg(test)]
thread_local! {
    static TEST_SIZE: std::cell::Cell<f32> = const { std::cell::Cell::new(SIZE) };
}

/// How much bigger it is than the size its boxes and rules were measured
/// at (`SIZE`).
fn grow() -> f32 {
    size() / SIZE
}

/// The cat's own scale in a window at `ui` zoom: everything about the
/// cat (its drawing, the box that catches it, the room it needs, its
/// walks) is measured in it. Words in its bubble stay at the window's
/// zoom (`bubble_layout`).
///
/// Big only where it has room: on open floor (`is_floor`). In a window with
/// none it can use (a small window, or every row's strips filling it) it
/// is its first size (`SIZE`) on the headings and the top bar, as before,
/// rather than gone.
pub fn cat_scale(ui: f32) -> f32 {
    // The walkway isn't room to be: on a page with no empty spot for the big
    // cat it's its first size, solid, on the top bar's gap (the owner's pick,
    // 2026-11-30: "Small, solid, on the top bar").
    scale_for(ui, grow(), |s| usable(s, ui).iter().any(|(id, _)| *id != PERCH_GROUND))
}

/// `ui` grown `g` times, unless there's no room for that (`room_at`): then
/// `ui`.
fn scale_for(ui: f32, g: f32, room_at: impl Fn(f32) -> bool) -> f32 {
    let big = ui * g;
    if g <= 1.0 || room_at(big) {
        return big;
    }
    // Then the window's zoom, then smaller still where even that has no
    // room (Fable's round 5: at 150% and 1200 px there was no cat at all).
    [ui, ui.min(1.0), 0.75 * ui.min(1.0)].into_iter().find(|s| room_at(*s)).unwrap_or(ui)
}

/// A pose: what the animation moves. 0 is at rest.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pose {
    /// 0 open, 1 shut.
    pub blink: f32,
    /// -1 looking left, 1 right.
    pub look: f32,
    /// 0 a small smile, 1 a big happy one.
    pub joy: f32,
    /// How far up a hop has it, in points (0 sitting).
    pub hop: f32,
    /// The woofer's push, 0 still to 1 the loudest.
    pub pulse: f32,
    /// The mouth open, 0 closed (its little "w") to 1 wide.
    pub mouth: f32,
    /// Facing left (drawn mirrored), when walking that way.
    pub mirror: bool,
    /// A walk's step, in radians (its paws and its bob); 0 standing.
    pub step: f32,
    /// Where it's looking, in window pixels: the pointer (the owner,
    /// 2026-11-27: "the eyes should follow the mouse"). None: its own
    /// glances (`look`).
    pub gaze: Option<Point>,
    /// The ears: 0 up as usual, 1 flat back (startled, worried), -1
    /// pricked up (listening, cheering).
    pub ears: f32,
    /// Wide-eyed, 0 not to 1 just startled: the whites grow, the pupils
    /// shrink.
    pub startle: f32,
    /// Asleep: eyes shut, a little "z z" over its head.
    pub doze: bool,
    /// A nod, 0 not to 1 its head at the lowest (a snapshot landed).
    pub nod: f32,
    /// Keeping quiet on air: its mouth a small flat line, the woofer's
    /// middle lit in this colour (Rec's red, or the open mic's amber).
    pub hush: Option<Color>,
    /// Happy, being petted: its eyes squeezed into little arches.
    pub happy: bool,
    /// Eyelids down, 0 open to 1 shut (resting: about half).
    pub lids: f32,
    /// The whole cat leaning, in radians, toward the panel beside it
    /// (rubbing); positive leans left, where the strips are.
    pub lean: f32,
    /// The head tilted, in radians (curious).
    pub tilt: f32,
    /// Cross: eyes narrowed under frowning brows, a hissing mouth.
    pub angry: bool,
    /// Its tail puffed up, 0 not to 1 fully (cross).
    pub puff: f32,
    /// Its tail's sway, -1 to 1 (it swishes all the time it's awake), and
    /// how high it's held: 1 up and curled (happy), 0 as usual, -1 low.
    pub tail: f32,
    pub tail_up: f32,
    /// A stretch, 0 not to 1 at its fullest (a big yawn): after waking,
    /// and now and then.
    pub stretch: f32,
    /// Grooming: a front paw raised to its mouth, 0 down to 1 up; its
    /// tongue out licking it; the paw wiped from its mouth (0) over its ear
    /// (1).
    pub groom: f32,
    pub lick: bool,
    pub wipe: f32,
    /// Lying down, 0 sitting to 1 a loaf: body low and wide, paws tucked.
    pub loaf: f32,
    /// Its breath, -1 to 1: the body swells a touch and the head rises.
    pub breath: f32,
    /// An ear twitching: which (-1 its left, 1 its right) and how far.
    pub twitch: f32,
    /// A front paw raised to tap a control beside it, 0 down to 1 up, and
    /// the tap's jab forward (0 to 1).
    pub tap: f32,
    pub jab: f32,
    /// A jump: crouched (0 to 1) before it and on landing, and how far
    /// through the air (0 to 1): its legs reach out.
    pub crouch: f32,
    pub leap: f32,
    /// Pointing: where (window pixels) its raised paw points.
    pub aim: Option<Point>,
    /// Scratching a panel's edge: both front paws up (0 to 1) and where
    /// they are in their rake (radians).
    pub claw: f32,
    pub rake: f32,
    /// In the air, its body tilted along the arc (radians, nose up
    /// positive): up going up, down coming down.
    pub pitch: f32,
}

/// The cat's life: on which perch and where along it (0 to 1), the walk
/// under way, a perch it's leaving for, when it stepped off its perch's
/// end, when it popped up, when it rests
/// until, where it's held or was dropped, when it was poked, and what it's
/// saying.
#[derive(Clone, Debug)]
pub struct CatState {
    perch: Option<u8>,
    x: f32,
    walk: Option<(f32, f32, Instant, Pace)>,
    leaving_for: Option<u8>,
    /// Since when it walks off its perch's end and sinks out of sight,
    /// before it pops up on `leaving_for` (Fable's review, 2026-11-27: it
    /// vanished short of the end, with no pop-out), and its step then.
    gone: Option<(Instant, f32)>,
    popped: Option<Instant>,
    next_walk: Option<Instant>,
    held: Option<Point>,
    dropped: Option<(Point, Instant)>,
    poked: Option<Instant>,
    pokes: u32,
    bubble: Option<(String, Instant)>,
    /// Since when the pointer rests on its head over the keys (`shoo`).
    head_since: Option<Instant>,
    /// When it last flinched at an input's clip light (`Mood::Flinch`).
    flinch: Option<Instant>,
    /// When the unit came back after being unplugged (`Mood::Cheer`).
    back: Option<Instant>,
    /// Whether the unit was connected at the last tick, and whether it
    /// has been at all (no cheer for the first connection at start).
    was_connected: bool,
    seen_connected: bool,
    /// What's going on that it has told you when poked (`now_keys`), so
    /// the next poke goes on to the next thing, then a tip. Each is
    /// forgotten when it stops (`notice`), so it's said again next time.
    said: Vec<Going>,
    /// The strip that last changed (a mute, a solo, a gain from the unit's
    /// wheel), and when: it glances at it (`GLANCE`).
    glance: Option<(ChannelId, Instant)>,
    /// When a snapshot last landed (stored or recalled): it nods.
    nod: Option<Instant>,
    /// Its menu, open beside this box (the cat where it was right-clicked).
    menu: Option<Rectangle>,
    /// The menu's page showing.
    page: MenuPage,
    /// When it was last petted (a click): a happy squint, a purr and a
    /// heart floating up.
    petted: Option<Instant>,
    /// Asleep because you said so ("Take a nap"), until woken.
    napping: bool,
    /// When it was woken: no dozing off again for `DOZE_AFTER`.
    woke: Option<Instant>,
    /// Staying where it is ("Stay here"): no walks.
    staying: bool,
    /// When it last saw something it likes (it rubs and purrs), a strip
    /// muted (aww), an Undo (a tilt), and when it got cross.
    likes: Option<Instant>,
    aww: Option<Instant>,
    tilt: Option<Instant>,
    angry: Option<Instant>,
    /// Its recent pets, for getting cross at too many.
    pets: Vec<Instant>,
    /// What it's doing by itself (a stretch, a scratch) and since when,
    /// and when it may do the next.
    act: Option<(Act, Instant)>,
    next_act: Option<Instant>,
    /// A rub's start (after it has walked to the panel it rubs against)
    /// and which way it leans: 1 left, -1 right, 0 in place.
    rub_at: Option<Instant>,
    rub_dir: f32,
    /// Whether this rub's purr has played (a moment into it, clear of the
    /// key's own click, and never on air: Fable's review).
    purred: bool,
    /// Whether a mic was on air at the last tick: a mute that ends it is
    /// a good thing, not an "aww" (Fable's review).
    was_on_air: bool,
    /// Whether it was asleep at the last tick: waking, however it's woken,
    /// it stretches.
    was_dozing: bool,
    /// The words it's saying (their bubble's time) and how many syllables
    /// it has said of them.
    babble: Option<(Instant, u8)>,
    /// The empty spots in sight at the last tick: when they change (a page
    /// change) a cat on the walkway goes straight to one.
    solid_seen: Vec<u8>,
    /// A jump to another spot (the owner, 2026-11-30: "I dont really like
    /// the door thing... Maybe just jumps around").
    leap: Option<Leap>,
    /// A control it points at for a tip, and since when (the owner: "they
    /// might point to things they want me to try").
    point: Option<(Point, Instant)>,
    /// When it last rubbed or scratched beside a strip you used, and whether
    /// this rub is a scratch at the panel's edge instead.
    fussed: Option<Instant>,
    clawing: bool,
    /// A strip you moved a fader or pan of by hand, and when.
    touched: Option<(ChannelId, Instant)>,
    /// The page changes seen (`overhang::page_changes`).
    marks_gen: u32,
    /// A trip over to a control to tap it for a tip (the owner, 2026-11-29:
    /// "Doesnt touch things to give tips"; their pick: walk over and tap it).
    visit: Option<Visit>,
}

/// A jump from one spot to another: a crouch, a flight along an arc, a
/// soft landing.
#[derive(Clone, Copy, Debug)]
struct Leap {
    from: Point,
    to: Point,
    perch: u8,
    x: f32,
    start: Instant,
    fly: f32,
}

/// The crouch before a jump and the landing's give, in seconds.
const CROUCH: f32 = 0.18;
const LAND: f32 = 0.16;

impl Leap {
    fn secs(&self) -> f32 {
        CROUCH + self.fly + LAND
    }

    /// Where its feet are `a` seconds in, how far it's crouched (0 to 1) and
    /// how far through the air (0 to 1, 0 on the ground).
    fn at(&self, a: f32, s: f32) -> (Point, f32, f32) {
        if a < CROUCH {
            let k = a / CROUCH;
            return (self.from, (std::f32::consts::PI * k * 0.5).sin(), 0.0);
        }
        let t = a - CROUCH;
        if t < self.fly {
            let k = t / self.fly;
            let dist = self.from.distance(self.to);
            let high = (0.35 * dist).clamp(30.0 * s, 140.0 * s);
            let x = self.from.x + (self.to.x - self.from.x) * k;
            let y = self.from.y + (self.to.y - self.from.y) * k - high * 4.0 * k * (1.0 - k);
            return (Point::new(x, y), 0.0, (std::f32::consts::PI * k).sin());
        }
        let k = ((t - self.fly) / LAND).clamp(0.0, 1.0);
        (self.to, (std::f32::consts::PI * k).sin() * 0.7, 0.0)
    }

    /// Its body's tilt `a` seconds in: along the arc's slope, half of it
    /// and at most a quarter turn's fifth, eased in and out with the
    /// flight (Fable's review: level and stiff in the air).
    fn pitch(&self, a: f32, s: f32) -> f32 {
        let t = a - CROUCH;
        if t <= 0.0 || t >= self.fly {
            return 0.0;
        }
        let k = t / self.fly;
        let high = (0.35 * self.from.distance(self.to)).clamp(30.0 * s, 140.0 * s);
        let dy = (self.to.y - self.from.y) - high * 4.0 * (1.0 - 2.0 * k);
        let dx = (self.to.x - self.from.x).abs().max(1.0);
        (0.5 * (-dy).atan2(dx)).clamp(-0.45, 0.45) * (std::f32::consts::PI * k).sin().sqrt()
    }
}

/// A jump from where it is (spot `perch`, `x` along it) to `x_to` along
/// spot `to`, starting now; none when either spot isn't on the page.
fn leap_between(here: &[(u8, Rectangle)], s: f32, perch: Option<u8>, x: f32, to: u8, x_to: f32, now: Instant) -> Option<Leap> {
    let from = perch.and_then(|p| here.iter().find(|(id, _)| *id == p)).map(|(id, r)| feet_on(*id, *r, x, s))?;
    let (tid, tr) = here.iter().find(|(id, _)| *id == to).copied()?;
    let land = feet_on(tid, tr, x_to, s);
    let fly = (0.42 + from.distance(land) / (1500.0 * s)).clamp(0.45, 1.0);
    Some(Leap { from, to: land, perch: tid, x: x_to, start: now, fly })
}

/// The cat's walk to a control and back: from its spot `from` to `to`
/// (where its raised paw reaches `target`), started at `start`, `go`
/// seconds each way, `stay` seconds there tapping and talking.
#[derive(Clone, Debug)]
struct Visit {
    from: Point,
    to: Point,
    target: Point,
    start: Instant,
    go: f32,
    stay: f32,
    words: String,
    /// The strip it's going to (`overhang::spots`) and the part: checked
    /// each tick, so a page change, scroll or fold ends the visit.
    key: u32,
    spot: TipSpot,
}

impl Visit {
    /// Where it is and what it's doing `a` seconds in: its feet, walking or
    /// not, facing left, its step, and how far into the tap (None when it
    /// isn't there).
    fn at(&self, a: f32, s: f32) -> (Point, bool, bool, f32, Option<f32>) {
        let lerp = |p: Point, q: Point, k: f32| {
            let k = k * k * (3.0 - 2.0 * k);
            Point::new(p.x + (q.x - p.x) * k, p.y + (q.y - p.y) * k)
        };
        let dist = self.from.distance(self.to);
        // Its steps follow the eased ground it covers (Fable's review: they
        // ran at a steady rate and it slid at the middle).
        let ease = |k: f32| k * k * (3.0 - 2.0 * k);
        if a < self.go {
            let k = (a / self.go).clamp(0.0, 1.0);
            (lerp(self.from, self.to, k), true, self.to.x < self.from.x, dist * ease(k) / (STRIDE * s), None)
        } else if a < self.go + self.stay {
            (self.to, false, self.target.x < self.to.x, 0.0, Some(a - self.go))
        } else {
            let k = ((a - self.go - self.stay) / self.go).clamp(0.0, 1.0);
            (lerp(self.to, self.from, k), true, self.from.x < self.to.x, dist * ease(k) / (STRIDE * s), None)
        }
    }

    fn secs(&self) -> f32 {
        2.0 * self.go + self.stay
    }
}

/// Where on a strip a tip points, by the trick's id, as a share of the
/// strip's height from its top: its name, its M and S keys, its fader, its
/// level's dB value. None: a tip with nothing to tap (keys, other pages).
fn tip_spot(trick: &str) -> Option<TipSpot> {
    match trick {
        "rename" | "fold" | "select" | "space" => Some(TipSpot::Name),
        "nudge" | "reset" => Some(TipSpot::Fader),
        // M and S and the dB value sit at different heights on different
        // strips (Fable's review: taps by a share of the height missed
        // them): those tips are said, not tapped.
        _ => None,
    }
}

/// The part of a strip a tip taps: its name (a fixed way under its top)
/// or its fader (its middle).
#[derive(Clone, Copy, Debug, PartialEq)]
enum TipSpot {
    Name,
    Fader,
}

impl Default for CatState {
    fn default() -> Self {
        CatState { perch: None, x: 0.5, walk: None, leaving_for: None, gone: None, popped: None, next_walk: None, held: None, dropped: None, poked: None, pokes: 0, bubble: None, head_since: None, flinch: None, back: None, was_connected: false, seen_connected: false, said: Vec::new(), glance: None, nod: None, menu: None, page: MenuPage::Main, petted: None, napping: false, woke: None, staying: false, likes: None, aww: None, tilt: None, angry: None, pets: Vec::new(), act: None, next_act: None, rub_at: None, rub_dir: 0.0, purred: false, was_on_air: false, was_dozing: false, babble: None, visit: None, solid_seen: Vec::new(), leap: None, point: None, fussed: None, clawing: false, touched: None, marks_gen: 0 }
    }
}

/// How long the pointer rests on its head before it's shooed: passing
/// over it on the way to poke it, or up to its bubble, does nothing
/// (Fable's review).
const SHOO_DWELL: f32 = 0.35;

/// How long the bubble stays after a poke: long enough to read its
/// words at a first-time reader's pace (about 14 letters a second after a
/// moment to notice it; Fable's review), from 3 to 7 s. It hid what was under it for a full 6 s (the review's open
/// item, 2026-11-27).
fn bubble_for(words: &str) -> f32 {
    (1.5 + words.chars().count() as f32 / 14.0).clamp(3.0, 7.0)
}
/// How long a pop takes when it appears on a perch: as long as coming in
/// over an end takes, so the two finish together.
const POP: f32 = EXIT;
/// How long it takes to walk off a perch's end and sink out of sight: the
/// last 20 px at the pace it reaches the end (70 px a second).
const EXIT: f32 = 20.0 / 70.0;
/// How far its body goes per radian of its step, at its own scale 1: its
/// walking pace (70 px/s) over its steps' 9 radians a second, so over the
/// end, at that pace, it steps as it does along a perch.
const STRIDE: f32 = 70.0 / STEP_RATE;
/// Its steps a second, in radians, at its walking pace: quick enough that
/// with each foot planted still for half a step its legs don't cross
/// (Fable's review: at 9 the planted feet slid 18 px a step).
const STEP_RATE: f32 = 13.5;
/// How long the wobble takes when poked.
const WOBBLE: f32 = 0.6;
/// How long it stays where it was dropped off a perch before popping back.
const DROPPED_FOR: f32 = 10.0;
/// How long a flinch at a clip lasts, and at most one in this long.
const FLINCH: f32 = 0.7;
const FLINCH_EVERY: Duration = Duration::from_secs(4);
/// How long it cheers when the unit comes back.
const CHEER: f32 = 1.2;
/// How long it glances at a strip that changed.
const GLANCE: f32 = 1.5;
/// How long a nod takes when a snapshot lands.
const NOD: f32 = 0.6;

/// The strip it glances at now: one that changed in the last `GLANCE`,
/// with its eyes free to move (Animations on, not a capture), and awake.
fn glance_at(c: &CatState, follow: bool, now: Instant) -> Option<ChannelId> {
    c.glance.filter(|(_, at)| follow && now.saturating_duration_since(*at).as_secs_f32() < GLANCE).map(|(cid, _)| cid)
}

/// Where the strip showing `cid` is drawn, by `spot_at`: its own, or a
/// linked pair's, drawn as one strip under its first channel (Fable's
/// review: the right channel of a pair had no spot, so the unit's wheel
/// on it got no glance).
fn shown_in<T>(cid: ChannelId, spot_at: impl Fn(u32) -> Option<T>) -> Option<T> {
    let first = |i: usize| i - i % 2;
    let pair = match cid {
        ChannelId::Input(i) => ChannelId::Input(first(i)),
        ChannelId::Playback(i) => ChannelId::Playback(first(i)),
        ChannelId::Output(i) => ChannelId::Output(first(i)),
    };
    spot_at(spot_key(cid)).or_else(|| spot_at(spot_key(pair)))
}

/// A strip's key where it's drawn (`widgets::overhang::spot`).
pub fn spot_key(cid: ChannelId) -> u32 {
    match cid {
        ChannelId::Input(i) => i as u32,
        ChannelId::Playback(i) => 1000 + i as u32,
        ChannelId::Output(i) => 2000 + i as u32,
    }
}
/// Nothing played and nothing touched for this long: it dozes off.
const DOZE_AFTER: Duration = Duration::from_secs(180);
/// Resting (eyes half shut) after this long with nothing happening.
const REST_AFTER: Duration = Duration::from_secs(60);
/// How long a rub, an angry spell, an "aww" and a tilt last, in seconds.
const RUB: f32 = 1.8;
const ANGRY: f32 = 2.5;
const AWW: f32 = 1.2;
const TILT: f32 = 1.0;
/// So many pets within so long make it cross.
const ANGRY_PETS: usize = 5;
const ANGRY_WITHIN: Duration = Duration::from_secs(4);

/// How it feels about what's going on in Audra (the owner, 2026-11-28:
/// "improve the cat interaction with everything in the system"), shown
/// with its body only: never in its bubble unasked, and never the only
/// sign of anything (the banners, the on-air marks and the clip lights
/// stay where they are).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mood {
    Easy,
    /// Nothing played or touched for `DOZE_AFTER`: asleep, until anything
    /// happens. It stays put.
    Dozing,
    /// Recording, or a mic open into the speakers (`app::on_air`): ears
    /// up, mouth shut (no singing along), the woofer lit in the colour of
    /// Audra's own sign for it (`air_light`); it stays put. Its sounds are
    /// already silent then (`sounds::set_on_air`).
    OnAir(Color),
    /// The unit is unplugged: ears down, a frown, it stays put.
    Worried,
    /// The unit came back, `f32` seconds ago: a hop and a big smile.
    Cheer(f32),
    /// An input's clip light came on, `f32` seconds ago: a jump, ears
    /// flat, wide eyes.
    Flinch(f32),
    /// A snapshot landed, `f32` seconds ago: a nod ("got it").
    Nod(f32),
    /// Nothing played or touched for `REST_AFTER`: eyes half shut, before
    /// it dozes off (the owner, 2026-11-29: "sleep, rest, happy, angry").
    Resting,
    /// Something it likes, `f32` seconds ago (a mute let go, a snapshot
    /// stored, petted): it rubs against the panel beside it and purrs
    /// (the owner: "rub against different panels when it sees something it
    /// likes that I'm doing or purr").
    Rub(f32),
    /// Poked again and again (`ANGRY_PETS` pets in `ANGRY_WITHIN`), `f32`
    /// seconds ago: ears flat, eyes narrowed, a hiss, its tail puffed.
    Angry(f32),
    /// A strip muted, `f32` seconds ago: ears down a moment ("aww").
    Aww(f32),
    /// Undo, `f32` seconds ago: its head tilts ("hm?").
    Tilt(f32),
}

impl Mood {
    /// A mood it sits through, not wandering off.
    fn settled(self) -> bool {
        matches!(self, Mood::Dozing | Mood::Resting | Mood::OnAir(_) | Mood::Worried | Mood::Angry(_))
    }
}

/// The on-air light's colour, in the hue of Audra's own sign for it: Rec's
/// red while Rec records; the open mic's amber for a mic open into the
/// speakers or an app recording from Voice (`MIC_AMBER`). None: not on
/// air.
fn air_light(state: &TuxMix) -> Option<Color> {
    if state.recorder.is_some() {
        Some(theme::clip())
    } else if crate::app::on_air(state) {
        Some(MIC_AMBER)
    } else {
        None
    }
}

/// The open mic's amber on the woofer, bright on every theme: the woofer
/// is dark on all of them, and a light theme's darker `theme::attention`
/// read as a dull brown dot there (Fable's round 2).
const MIC_AMBER: Color = Color { r: 0.98, g: 0.70, b: 0.18, a: 1.0 };

/// Its mood now: a moment (a flinch, a cheer; only with Animations on)
/// over the mood it's in (`held_mood`).
fn mood(state: &TuxMix, now: Instant) -> Mood {
    if let Some(m) = pinned_mood() {
        return m;
    }
    let c = &state.cat;
    let age = |at: Option<Instant>| at.map(|t| now.saturating_duration_since(t).as_secs_f32());
    if !still(state) {
        if let Some(a) = age(c.flinch).filter(|a| *a < FLINCH) {
            return Mood::Flinch(a);
        }
        if let Some(a) = age(c.back).filter(|a| *a < CHEER) {
            return Mood::Cheer(a);
        }
        if let Some(a) = age(c.angry).filter(|a| *a < ANGRY) {
            return Mood::Angry(a);
        }
        if let Some(a) = age(c.nod).filter(|a| *a < NOD) {
            return Mood::Nod(a);
        }
        if !c.napping {
            // The newer of a rub and an "aww" (Fable's review: an unmute
            // then a mute still rubbed).
            let rub = c.rub_at.filter(|t| now >= *t).map(|t| (t, now.saturating_duration_since(t).as_secs_f32())).filter(|(_, a)| *a < RUB);
            let aww = c.aww.map(|t| (t, now.saturating_duration_since(t).as_secs_f32())).filter(|(_, a)| *a < AWW && c.likes != c.aww);
            match (rub, aww) {
                (Some((tr, a)), Some((ta, _))) if tr >= ta => return Mood::Rub(a),
                (Some((_, a)), None) => return Mood::Rub(a),
                (_, Some((_, a))) => return Mood::Aww(a),
                _ => {}
            }
            if let Some(a) = age(c.tilt).filter(|a| *a < TILT) {
                return Mood::Tilt(a);
            }
        }
    }
    held_mood(state, now)
}

/// The mood it's in, under any moment: worried, on air, dozing or easy. It
/// dozes off only resting (Fable's review: a walk under way went on asleep).
fn held_mood(state: &TuxMix, now: Instant) -> Mood {
    if let Some(m) = pinned_mood() {
        return if matches!(m, Mood::Cheer(_) | Mood::Flinch(_) | Mood::Nod(_) | Mood::Rub(_) | Mood::Angry(_) | Mood::Aww(_) | Mood::Tilt(_)) { Mood::Easy } else { m };
    }
    let c = &state.cat;
    if !state.connected {
        Mood::Worried
    } else if let Some(light) = air_light(state) {
        Mood::OnAir(light)
    } else if c.napping
        || (now.saturating_duration_since(state.last_activity) >= DOZE_AFTER
            && c.woke.is_none_or(|w| now.saturating_duration_since(w) >= DOZE_AFTER)
            && c.walk.is_none()
            && c.gone.is_none()
            && c.leaving_for.is_none())
    {
        Mood::Dozing
    } else if now.saturating_duration_since(state.last_activity) >= REST_AFTER && c.woke.is_none_or(|w| now.saturating_duration_since(w) >= REST_AFTER) && c.walk.is_none() && c.gone.is_none() && c.leaving_for.is_none() {
        Mood::Resting
    } else {
        Mood::Easy
    }
}

/// A capture's pinned mood (`AUDRA_CAT_MOOD`: easy, doze, onair (Rec),
/// mic (an open mic), worried, cheer, flinch or nod), for the moods sheet.
fn pinned_mood() -> Option<Mood> {
    static PIN: OnceLock<Option<Mood>> = OnceLock::new();
    *PIN.get_or_init(|| {
        Some(match std::env::var("AUDRA_CAT_MOOD").ok()?.trim() {
            "easy" => Mood::Easy,
            "doze" => Mood::Dozing,
            "onair" => Mood::OnAir(theme::clip()),
            "mic" => Mood::OnAir(MIC_AMBER),
            "worried" => Mood::Worried,
            "cheer" => Mood::Cheer(HOP / 2.0),
            "flinch" => Mood::Flinch(0.12),
            "nod" => Mood::Nod(NOD / 2.0),
            "rest" => Mood::Resting,
            "rub" => Mood::Rub(RUB / 6.0),
            "angry" => Mood::Angry(0.6),
            "aww" => Mood::Aww(0.4),
            "tilt" => Mood::Tilt(TILT * 0.4),
            _ => return None,
        })
    })
}

/// The mood on a pose (`held_mood`, then any moment over it): `talking`,
/// its card's words are new (its lips still move with them). On air stays
/// on air through a flinch or a cheer (Fable's review: a clip in a take
/// put its light out).
fn moods_on(pose: Pose, held: Mood, now: Mood, talking: bool) -> Pose {
    if now == held {
        return with_mood(pose, held, talking);
    }
    // A moment over the pose as it was; of the mood under it only on air's
    // light and shut mouth (Fable's round 2: a cheer after a long unplug
    // was drawn asleep).
    let mut pose = with_mood(pose, now, talking);
    if let Mood::OnAir(light) = held {
        pose.hush = Some(light);
        if !talking {
            pose.mouth = 0.0;
        }
    }
    pose
}

fn with_mood(mut pose: Pose, mood: Mood, talking: bool) -> Pose {
    match mood {
        Mood::Easy => {}
        Mood::Dozing => {
            pose.tail = 0.0;
            pose.tail_up = -0.6;
            pose.blink = 1.0;
            pose.doze = true;
            pose.hop = 0.0;
            pose.ears = 0.25;
            pose.look = 0.0;
            if !talking {
                pose.mouth = 0.0;
            }
        }
        Mood::OnAir(light) => {
            pose.ears = -1.0;
            pose.hush = Some(light);
            if !talking {
                pose.mouth = 0.0;
            }
        }
        Mood::Worried => {
            pose.ears = 0.75;
            pose.joy = -1.0;
            pose.look = 0.0;
            if !talking {
                pose.mouth = 0.0;
            }
        }
        Mood::Cheer(a) => {
            pose.hop = pose.hop.max(hop_height(a));
            pose.joy = 1.0;
            pose.ears = -0.6;
            pose.tail_up = 1.0;
        }
        Mood::Nod(a) => {
            // Down and back up once, eyes shut at the bottom, content.
            let k = (std::f32::consts::PI * (a / NOD).clamp(0.0, 1.0)).sin();
            pose.nod = k;
            pose.joy = pose.joy.max(0.7);
            // A content smile, not a yawn (Fable's review).
            if !talking {
                pose.mouth = 0.0;
            }
            if k > 0.7 {
                pose.blink = 1.0;
            }
        }
        Mood::Resting => {
            pose.tail *= 0.3;
            pose.lids = 0.55;
            pose.look = 0.0;
            if !talking {
                pose.mouth = 0.0;
            }
        }
        Mood::Rub(a) => {
            // Leaning into the panel beside it and back, three times,
            // eyes happy.
            // The lean's size; its side is the panel's (`rub_dir`, set
            // where the pose is made).
            let k = (a / RUB).clamp(0.0, 1.0);
            pose.lean = 0.24 * (std::f32::consts::PI * 3.0 * k).sin().abs() * (1.0 - k * 0.4);
            pose.happy = true;
            pose.joy = 1.0;
            pose.ears = -0.3;
            pose.tail_up = 1.0;
            if !talking {
                pose.mouth = 0.0;
            }
        }
        Mood::Angry(a) => {
            // Easing out over its last 0.4 s, not snapping back.
            let out = ((ANGRY - a) / 0.4).clamp(0.0, 1.0);
            let k = (1.0 - a / ANGRY).clamp(0.0, 1.0);
            pose.ears = out;
            pose.tail_up = 0.6 * out;
            pose.angry = out > 0.3;
            pose.puff = k.max(0.4) * out;
            pose.joy = -1.0;
            pose.blink = 0.0;
            if !talking {
                pose.mouth = 0.45;
            }
        }
        Mood::Aww(a) => {
            let k = (std::f32::consts::PI * (a / AWW).clamp(0.0, 1.0)).sin();
            pose.ears = 0.7 * k;
            pose.joy = -0.6 * k;
            pose.tail_up = -k;
            // Its frown shows, not its singing (Fable's review).
            if !talking {
                pose.mouth = 0.0;
            }
        }
        Mood::Tilt(a) => {
            let k = (std::f32::consts::PI * (a / TILT).clamp(0.0, 1.0)).sin();
            pose.tilt = 0.28 * k;
            pose.ears = -0.4 * k;
        }
        Mood::Flinch(a) => {
            let k = (1.0 - a / FLINCH).clamp(0.0, 1.0);
            // A quick jump in the first 0.3 s.
            let jump = if a < 0.3 { 4.0 * (std::f32::consts::PI * a / 0.3).sin() } else { 0.0 };
            pose.hop = pose.hop.max(jump);
            pose.ears = k;
            pose.startle = k;
            pose.blink = 0.0;
            if !talking {
                pose.mouth = 0.35 * k;
            }
        }
    }
    pose
}

fn still(state: &TuxMix) -> bool {
    if TRIP_RUNNING.load(std::sync::atomic::Ordering::Relaxed) {
        return false;
    }
    !state.animations || crate::app::CAPTURE_RUN.load(std::sync::atomic::Ordering::Relaxed)
}

/// The usable perches now: at least 90 px wide at scale 1 (a cat and room
/// to walk).
fn perches(state: &TuxMix) -> Vec<(u8, Rectangle)> {
    usable(cat_scale(state.ui_scale), state.ui_scale)
}

/// The perches drawn lately that are wide enough (90 px at scale 1: a
/// cat and room to walk) with room over them (`room_above`): not a
/// heading right under the top bar (the inputs', or the playback's in
/// the wide layout: the cat stood over the bar's keys), nor one with a
/// row's strips right above it (a short window: the page scrolls and its
/// strips run down to the headings at its foot, and the cat sat on their
/// Main 1/2 selectors). With none of those, the top bar's gap if the cat
/// fits on it at all (Fable's review: at 150%, or 900x480, there was no
/// perch left and the cat was gone). In a window too small even for that
/// (the bar's gap under 50 px, as at 700x600) it stays away rather than
/// cover a control.
fn usable(s: f32, ui: f32) -> Vec<(u8, Rectangle)> {
    let marked = crate::widgets::overhang::perches();
    let foot = page_foot(&marked, s);
    // The margin only when there's no foot: they'd be one empty area.
    let side = if foot.is_none() { page_side(&marked, s) } else { None };
    let all: Vec<(u8, Rectangle)> = marked.into_iter().filter(|(id, _)| *id < PAGE_AREA).chain(foot).chain(side).collect();
    let above = Above {
        ui,
        strips: crate::widgets::overhang::spots().into_iter().map(|(_, r)| r).collect(),
        rows: crate::widgets::overhang::scrolling_rows(),
        bar_foot: all.iter().find(|(id, _)| *id == PERCH_TOP_BAR).map(|(_, r)| r.y + r.height),
    };
    let picked = pick_perches(all, s, &above);
    // No walkway among its spots any more (Fable's round 5: a shoo or a
    // lost destination still sent it there, see-through); tips point now.
    picked
}

/// The perch ids the cat may use now (the `perches` probe).
pub fn usable_ids(s: f32, ui: f32) -> Vec<u8> {
    usable(s, ui).into_iter().map(|(id, _)| id).collect()
}

/// What's over the perches: the strips in sight, the rows scrolling
/// sideways, and the top bar's foot (when it's drawn).
struct Above {
    /// The window's zoom: the strips' own measures go with it, not with
    /// the cat's size (Fable's review: in a small window's fallback the
    /// cat's scale is the zoom, and dividing by its growth shrank them).
    ui: f32,
    strips: Vec<Rectangle>,
    rows: Vec<Rectangle>,
    bar_foot: Option<f32>,
}

fn pick_perches(all: Vec<(u8, Rectangle)>, s: f32, above: &Above) -> Vec<(u8, Rectangle)> {
    // Open floor may be a little narrower: the cat sits there more than it
    // strolls (at the owner's 1264 px window the inputs' floor is about
    // 152 px, the big cat 80 of its units wide with its speaker and room).
    let wide_enough = |id: u8, r: Rectangle| r.width >= if is_floor(id) { FLOOR_MIN } else { 90.0 } * s;
    let roomy: Vec<(u8, Rectangle)> = all.iter().copied().filter(|&(id, r)| wide_enough(id, r) && room_above(id, r, s, above)).collect();
    if !roomy.is_empty() {
        return roomy;
    }
    // Room only to sit (its speaker is about 40 px wide, inside the
    // perch's 20 px margins).
    // Only where it fits the bar's height too: the big cat (`BIG`) stood
    // half over the mixer below it. Open floor only as wide as the bar needs
    // will do too (Fable's review: at 1200 px the Matrix's 68 px floor and
    // a 31 px bar gap left no cat at all).
    all.into_iter()
        .filter(|&(id, r)| (id == PERCH_TOP_BAR && r.width >= 50.0 * s && r.height >= 40.0 * s) || (is_floor(id) && s <= above.ui * 1.01 && r.width >= 50.0 * s && room_above(id, r, s, above)))
        .collect()
}

/// How wide open floor must be, in the cat's own units (`pick_perches`;
/// `app::FLOOR_PERCH_MIN_W` is this at the big size).
pub const FLOOR_MIN: f32 = 74.0;

/// How far its ears reach above its feet, sitting on its speaker.
const EARS: f32 = 73.0;
/// How far a strip's card runs on under its last keys (its Main 1/2
/// selector).
const UNDER_KEYS: f32 = 13.0;

/// Whether the cat sitting on perch `id` (at `r`) keeps its ears below
/// the top bar and clear of what's over it: the keys of every strip in
/// sight (a strip's card runs on `UNDER_KEYS` under them), and all of a
/// row that scrolls sideways (its scrollbar runs along its foot, under
/// the strips: Fable's review). The top bar's gap has nothing over it.
fn room_above(id: u8, r: Rectangle, s: f32, above: &Above) -> bool {
    // The top bar's gap has nothing over it, but it's only so tall: the big
    // cat stood with its ears off the window's top and its feet over the
    // mixer (Fable's review, at 1366x768 and 1920x1080).
    if id == PERCH_TOP_BAR {
        return r.height >= 40.0 * s;
    }
    // Open floor is empty by what it is: room if it's tall enough for it
    // standing at its foot, ears and all.
    if is_floor(id) {
        // Empty by what it is, unless something busy lies over it (a
        // strip, a heading: the page's foot is worked out, not drawn).
        let clear = !above.strips.iter().any(|b| b.intersects(&Rectangle { y: r.y + r.height - (EARS + 6.0) * s, height: (EARS + 6.0) * s, ..r }));
        return r.height >= (EARS + 12.0) * s && clear;
    }
    let foot = feet_on(id, r, 0.0, s).y;
    let ears = foot - EARS * s;
    // Without the top bar drawn, still never the inputs' heading, right
    // under it.
    let under_bar = above.bar_foot.map_or(id == 1, |bar| ears < bar);
    let over = |b: &Rectangle, end: f32| b.x < r.x + r.width && b.x + b.width > r.x && b.y < foot && end > ears;
    !under_bar && !above.strips.iter().any(|b| over(b, b.y + b.height - UNDER_KEYS * above.ui)) && !above.rows.iter().any(|b| over(b, b.y + b.height))
}

/// Where the cat's feet stand on perch `r` at `x` (0 to 1 along it): the
/// foot of its row's empty stretch.
fn feet_on(id: u8, r: Rectangle, x: f32, s: f32) -> Point {
    let margin = 20.0 * s;
    let span = (r.width - 2.0 * margin).max(0.0);
    // The top bar's stretch starts at the window's top: the cat stands a
    // little under the bar's foot there, so its ears aren't cut off. On a
    // row heading it stands a little under the heading's words, down in
    // the heading's bar, so its ears stay clear of the row above's
    // controls (they touched the playback row's Main 1/2 selectors).
    // On open floor it stands inside it, a little above the strips' feet.
    let foot = if is_floor(id) || id == PERCH_GROUND {
        r.y + r.height - 6.0 * s
    } else if r.y < 1.0 {
        r.y + r.height + 9.0 * s
    } else {
        r.y + r.height + 4.0 * s
    };
    Point::new(r.x + margin + x.clamp(0.0, 1.0) * span, foot)
}

/// How a walk goes: a stroll starts and ends at rest; a walk off the end
/// (to another perch) reaches the end at its pace and walks on over it; a
/// walk in, after coming in over the end, starts at that pace.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pace {
    Stroll,
    Off,
    In,
}

impl Pace {
    /// How far along (0 to 1) it is at `k` of the walk's time.
    fn ease(self, k: f32) -> f32 {
        match self {
            Pace::Stroll => k * k * (3.0 - 2.0 * k),
            // Sets off at 40% of its average pace (Fable's look at the clip:
            // from rest it trod on the spot for nearly a second), ends at
            // its average pace (the slope there is 1), at most 1.2 times
            // it on the way.
            Pace::Off => off_ease(k),
            // The same backwards: starts at its average pace, slows to 40%
            // and stops.
            Pace::In => 1.0 - off_ease(1.0 - k),
        }
    }
}


/// A walk off: from `SET_OFF` of the average pace at the start to the
/// average pace at the end, a cubic (0 at 0, 1 at 1, slope 1 at 1).
fn off_ease(k: f32) -> f32 {
    let s0 = SET_OFF;
    k * (s0 + k * ((2.0 - 2.0 * s0) + k * (s0 - 1.0)))
}

/// How fast a walk off sets off, against its average pace.
const SET_OFF: f32 = 0.4;

/// How long a walk across `frac` of a perch `width` px wide takes: about
/// 70 px a second, from 0.8 to 6 s. A walk off the end or in from it goes
/// by the ground it really covers (the perch less its margins), with no
/// least or most time, so it meets the end at 70 px a second, the pace it
/// walks over the end at (Fable's review: on a short heading it came at
/// 20-40 and left at 67; on a wide one the 6 s cap sped it up).
fn walk_secs(frac: f32, width: f32, s: f32, pace: Pace) -> f32 {
    match pace {
        Pace::Off | Pace::In => frac.abs() * (width - 40.0 * s).max(0.0) / (70.0 * s),
        Pace::Stroll => (frac.abs() * width / (70.0 * s)).clamp(0.8, 6.0),
    }
}

/// A number from 0 to 1 from the clock, for the cat's choices: `die`
/// picks which of its dice, so two choices made on the same tick differ.
/// Not cryptography (GitHub's CodeQL took a parameter named "salt" for a
/// hard-coded cryptographic salt, 15 alerts on the 0.1.5 pull request).
fn roll(now: Instant, die: u64) -> f32 {
    hash01(now.saturating_duration_since(epoch()).as_millis() as u64 ^ die)
}

/// On the tick: a walk ends where it was going (or off its perch's end, to
/// pop up on another), the next starts after a rest of 8 to 20 s (it
/// walked 30-50% of the time at 4 to 12), a dropped
/// cat pops back to a perch after a while. Nothing moves with Animations
/// off or in a capture; the cat still finds a perch to sit on.
pub fn tick(state: &mut TuxMix, now: Instant) {
    // With the cat off too: switched on while the unit is unplugged, it
    // still cheers when it's back (Fable's review).
    notice(state, now);
    if !state.helper_cat {
        return;
    }
    babble(state, now);
    // A page change: a jump or a point aimed at the old page's places
    // goes (Fable's review: they finished on old coordinates); the tick
    // puts it on the new page's spot.
    let gen = crate::widgets::overhang::page_changes();
    if gen != state.cat.marks_gen {
        state.cat.marks_gen = gen;
        state.cat.point = None;
        if let Some(l) = state.cat.leap.take() {
            state.cat.perch = Some(l.perch);
            state.cat.x = l.x;
        }
    }
    // Pointing ends with its words (`cat_state` showed it pointing forever),
    // or when the strip it points at scrolls away or folds (its ring would
    // sit on whatever moved in there).
    if let Some((target, at)) = state.cat.point {
        let hold = state.cat.bubble.as_ref().map_or(3.0, |(w, _)| bubble_for(w));
        let gone = !crate::widgets::overhang::spots().iter().any(|(_, r)| r.contains(target));
        if gone || now.saturating_duration_since(at).as_secs_f32() > hold + 0.5 {
            state.cat.point = None;
        }
    }
    // A jump under way: it lands on its new spot when it's done; nothing
    // else moves it meanwhile.
    if let Some(l) = state.cat.leap {
        // Animations switched off mid-jump: it's simply there.
        if still(state) || now.saturating_duration_since(l.start).as_secs_f32() >= l.secs() {
            state.cat.leap = None;
            state.cat.perch = Some(l.perch);
            state.cat.x = l.x;
            state.cat.walk = None;
            state.cat.next_walk = Some(now + Duration::from_secs_f32(8.0 + 12.0 * roll(now, 1)));
        } else {
            return;
        }
    }
    if let Some(v) = state.cat.visit.clone() {
        let a = now.saturating_duration_since(v.start).as_secs_f32();
        // The strip moved, went (a page change, a scroll, a fold, a zoom),
        // or Animations went off: it says the words where it is instead.
        let moved = crate::widgets::overhang::spot_at(v.key).is_none_or(|r| spot_on(r, v.spot, state.ui_scale).distance(v.target) > 12.0);
        if (moved || still(state)) && a < v.go + v.stay {
            state.cat.visit = None;
            state.cat.bubble = Some((v.words.clone(), now));
            return;
        }
        if a >= v.go + TAP && state.cat.bubble.is_none() {
            // No hop: its paw stays on the control.
            state.cat.bubble = Some((v.words.clone(), now));
        }
        if a >= v.secs() {
            state.cat.visit = None;
            state.cat.next_walk = Some(now + Duration::from_secs(6));
        }
        // Away from its spot: nothing else moves it meanwhile.
        if state.cat.visit.is_some() {
            return;
        }
    }
    // A trip capture: worked out once (`trip`), stepping this tick; its
    // own ticks go on below.
    if let Some(t) = pinned_trip().filter(|_| !TRIP_RUNNING.load(std::sync::atomic::Ordering::Relaxed)) {
        trip(state, now, t);
        return;
    }
    if state.cat.head_since.is_some_and(|t| now.saturating_duration_since(t).as_secs_f32() >= SHOO_DWELL) {
        shoo(state, now);
    }
    let s = cat_scale(state.ui_scale);
    let here = perches(state);
    let mut cat = state.cat.clone();
    // A perch that went (a row folded): the cat pops up on another.
    // On the walkway with an empty spot in sight (a page change brought one):
    // straight up there too (Fable's review: the walkway is on every page,
    // so it stayed on it, see-through; the owner: "still goes transparent
    // when switching to quick setup or matrix").
    // Only when the empty spots changed (a page change), not after each walk
    // along the walkway (Strata's second look: it popped off every time).
    let solid: Vec<u8> = here.iter().map(|(id, _)| *id).filter(|id| *id != PERCH_GROUND).collect();
    let changed = solid != cat.solid_seen;
    cat.solid_seen = solid;
    // Even mid-walk on it (the owner: "the cat shouldnt be transparent when
    // switching between screens").
    let stuck_on_walkway = changed && cat.perch == Some(PERCH_GROUND) && here.iter().any(|(id, _)| *id != PERCH_GROUND) && cat.visit.is_none();
    if stuck_on_walkway {
        cat.walk = None;
        cat.gone = None;
        cat.leaving_for = None;
    }
    // Any perch change from a page change: it settles in before it sets off
    // anywhere (Fable's review: the old timer sent it off seconds later).
    if changed {
        cat.next_walk = Some(now + Duration::from_secs_f32(8.0 + 12.0 * roll(now, 2)));
    }
    if (stuck_on_walkway || cat.perch.is_none_or(|p| !here.iter().any(|(id, _)| *id == p))) && cat.held.is_none() && cat.dropped.is_none() {
        cat.perch = here.first().map(|(id, _)| *id);
        cat.x = 0.5;
        cat.walk = None;
        cat.leaving_for = None;
        cat.gone = None;
        // Only when there's somewhere to pop up (Fable's review: with no
        // perch, a page with no headings, it popped every tick and kept the
        // tick fast for good).
        cat.popped = (!still(state) && cat.perch.is_some()).then_some(now);
    }
    // Told to stay, or napping, a dropped cat stays where it was put
    // (Fable's review: after 10 s it popped back to a perch anyway).
    let keep = cat.staying || cat.napping;
    if let Some((_, at)) = cat.dropped.filter(|_| still(state)) {
        // With Animations off it still goes back to a perch, without a pop.
        if !keep && now.saturating_duration_since(at).as_secs_f32() >= DROPPED_FOR {
            cat.dropped = None;
            cat.perch = here.first().map(|(id, _)| *id);
        }
    }
    if still(state) || cat.held.is_some() {
        cat.walk = None;
        cat.leaving_for = None;
        cat.gone = None;
        state.cat = cat;
        return;
    }
    if let Some((_, at)) = cat.dropped {
        if !keep && now.saturating_duration_since(at).as_secs_f32() >= DROPPED_FOR {
            cat.dropped = None;
            let spots: Vec<&(u8, Rectangle)> = here.iter().filter(|(id, _)| *id != PERCH_GROUND).collect();
            let pick = spots.get((roll(now, 3) * spots.len() as f32) as usize).copied().or(spots.first().copied());
            cat.perch = pick.map(|(id, _)| *id);
            cat.x = roll(now, 4);
            cat.popped = Some(now);
        }
        state.cat = cat;
        return;
    }
    let width = cat.perch.and_then(|p| here.iter().find(|(id, _)| *id == p)).map_or(200.0, |(_, r)| r.width);
    if let Some((from, to, start, pace)) = cat.walk {
        let secs = walk_secs(to - from, width, s, pace);
        if now.saturating_duration_since(start).as_secs_f32() >= secs {
            cat.x = to;
            cat.walk = None;
            // On the walkway it pauses only a moment, standing, then walks on.
            let pause = if cat.perch == Some(PERCH_GROUND) { 1.0 + 2.0 * roll(now, 1) } else { 8.0 + 12.0 * roll(now, 1) };
            cat.next_walk = Some(now + Duration::from_secs_f32(pause));
            // At the end of a walk off its perch: on over the end, sinking.
            if cat.leaving_for.is_some() {
                cat.gone = Some((now, (to - from).abs() * (width - 40.0 * s).max(1.0) / (STRIDE * s)));
                cat.next_walk = None;
            }
        }
        state.cat = cat;
        return;
    }
    if let Some((at, _)) = cat.gone {
        // Gone off the end: up on the perch it was going to, at the end it
        // comes in from, walking in over it as it grows, then on in. If that perch went meanwhile
        // (a row folded, Fable's review), another, or back on this one.
        if now.saturating_duration_since(at).as_secs_f32() >= EXIT {
            cat.gone = None;
            if let Some(next) = cat.leaving_for.take() {
                let next = if here.iter().any(|(id, _)| *id == next) {
                    next
                } else {
                    here.iter().map(|(id, _)| *id).find(|id| Some(*id) != cat.perch).or(cat.perch).unwrap_or(next)
                };
                let from_right = cat.x > 0.5;
                cat.perch = Some(next);
                cat.x = if from_right { 0.0 } else { 1.0 };
                cat.popped = Some(now);
                if state.ui_sounds {
                    crate::sounds::play(crate::sounds::Sound::Chirp, state.ui_sound_db - 6.0);
                }
                // In over the end first (EXIT, growing), then on in 60 to
                // 300 px: by pixels, so a walk in on a wide heading isn't
                // a long one at a pace it didn't come in at (Fable's review).
                let span = here.iter().find(|(id, _)| *id == next).map_or(200.0, |(_, r)| (r.width - 40.0 * s).max(1.0));
                let depth = ((60.0 + 240.0 * roll(now, 5)) * s / span).min(0.7);
                let inward = if cat.x == 0.0 { depth } else { 1.0 - depth };
                cat.walk = Some((cat.x, inward, now + Duration::from_secs_f32(EXIT), Pace::In));
                cat.next_walk = None;
            }
        }
        state.cat = cat;
        return;
    }
    // Now and then, awake and easy and not going anywhere, a stretch or a
    // scratch; it doesn't set off while one's under way.
    let acting = cat.act.is_some_and(|(act, at)| now.saturating_duration_since(at).as_secs_f32() < act.secs());
    // Woken from a doze by anything (a sound, a click elsewhere): a stretch.
    let dozing = matches!(held_mood(state, now), Mood::Dozing);
    if std::mem::replace(&mut cat.was_dozing, dozing) && !dozing && cat.act.is_none() && air_light(state).is_none() {
        cat.act = Some((Act::Stretch, now));
    }
    let speaking = cat.bubble.as_ref().is_some_and(|(w, at)| now.saturating_duration_since(*at).as_secs_f32() < bubble_for(w));
    let walkway = cat.perch == Some(PERCH_GROUND);
    if !acting && !speaking && !walkway && cat.menu.is_none() && cat.walk.is_none() && cat.gone.is_none() && matches!(mood(state, now), Mood::Easy) {
        match cat.next_act {
            None => cat.next_act = Some(now + Duration::from_secs_f32(ACT_EVERY.0 + (ACT_EVERY.1 - ACT_EVERY.0) * roll(now, 11))),
            Some(at) if now >= at => {
                cat.act = Some((pick_act(cat.act.map(|(a, _)| a), roll(now, 12)), now));
                cat.next_act = None;
            }
            Some(_) => {}
        }
    }
    // Busy with an act, or its menu open: it stays put (a jump or a stroll
    // would leave the menu pointing at an empty spot).
    if acting || cat.menu.is_some() {
        cat.next_walk = cat.next_walk.map(|w| w.max(now + Duration::from_secs(2)));
        state.cat = cat;
        return;
    }
    match cat.next_walk {
        None => cat.next_walk = Some(now + Duration::from_secs(3)),
        Some(at) if now >= at => {
            let others: Vec<u8> = here.iter().map(|(id, _)| *id).filter(|id| Some(*id) != cat.perch).collect();
            // Not while it's talking: its words would jump across the
            // window with it (Fable's review). A stroll keeps them near.
            let talking = cat.bubble.as_ref().is_some_and(|(w, at)| now.saturating_duration_since(*at).as_secs_f32() < bubble_for(w));
            // A moment (a nod, a tilt, a rub) over a held mood doesn't free
            // it to walk off asleep or on air (Fable's review).
            let rubbing = cat.rub_at.is_some_and(|t| now >= t && now.saturating_duration_since(t).as_secs_f32() < RUB);
            if held_mood(state, now).settled() || mood(state, now).settled() || cat.staying || rubbing {
                // Dozing, on air, worried, or told to stay: it stays where
                // it is.
                cat.next_walk = Some(now + Duration::from_secs(5));
                state.cat = cat;
                return;
            }
            // On the one open floor there is (the owner's 1264 px window
            // has one), a jump along it to another place on it.
            let others = if others.is_empty() && cat.perch.is_some_and(is_floor) { cat.perch.into_iter().collect() } else { others };
            // The ground is for getting about: off it as soon as there's an
            // empty spot, and the empty spots come first (it rests there,
            // solid and clickable).
            // Never to the walkway (the owner, again: "the cat shouldnt be
            // transparent when switching between screens"; Fable's round 4:
            // on a page with one empty spot it was the only other place, so
            // it went see-through over the grid): between empty spots only,
            // by jumping; on one floor, along it.
            let on_ground = cat.perch == Some(PERCH_GROUND);
            let solid: Vec<u8> = others.iter().copied().filter(|id| *id != PERCH_GROUND).collect();
            let solid = if solid.is_empty() && cat.perch.is_some_and(is_floor) { cat.perch.into_iter().collect() } else { solid };
            let pool = solid;
            let leave_ground = on_ground && pool.iter().any(|id| *id != PERCH_GROUND);
            if !pool.is_empty() && !talking && (leave_ground || roll(now, 6) < 0.35) {
                // Off to another spot: it jumps there from where it is (on one
                // floor, along to another place on it).
                let next = pool[(roll(now, 7) * pool.len() as f32) as usize % pool.len()];
                let mut x = 0.15 + 0.7 * roll(now, 13);
                if Some(next) == cat.perch && (x - cat.x).abs() < 0.3 {
                    x = if cat.x < 0.5 { 0.8 } else { 0.2 };
                }
                cat.leap = leap_between(&here, s, cat.perch, cat.x, next, x, now);
            } else {
                let to = (cat.x + 0.25 + 0.5 * roll(now, 8)) % 1.0;
                cat.walk = Some((cat.x, to, now, Pace::Stroll));
            }
            cat.next_walk = None;
        }
        Some(_) => {}
    }
    state.cat = cat;
}

/// The strips' blooms and cools (`TuxMix::blooms`).
type HashMapLike = std::collections::HashMap<crate::motion::Bloom, Instant>;

/// An Undo or a Redo: its head tilts ("hm?"); the mutes it brings back
/// don't count as yours (Fable's review: they outranked the tilt).
pub fn undo_seen(state: &mut TuxMix) {
    if !state.cat.napping {
        state.cat.tilt = Some(Instant::now());
    }
}

/// You used a strip near it (a mute, a solo, a gain): now and then (at most
/// every 15 s, about half the times), it goes to that side of its spot and
/// rubs against the panel with a purr, or scratches its edge like a post
/// (the owner, 2026-11-30: "They scratch and purr and rub against things
/// while interaction happens on the controls").
fn fuss_near(state: &mut TuxMix, cid: ChannelId, now: Instant) {
    let c = &state.cat;
    if c.fussed.is_some_and(|t| now.saturating_duration_since(t) < Duration::from_secs(15)) || roll(now, 21) < 0.35 {
        return;
    }
    let Some(strip) = shown_in(cid, crate::widgets::overhang::spot_at) else { return };
    let s = cat_scale(state.ui_scale);
    let here = perches(state);
    let Some((id, r)) = state.cat.perch.and_then(|p| here.iter().find(|(i, _)| *i == p)).copied() else { return };
    if !is_floor(id) {
        return;
    }
    // Any strip in its row (Fable's review: only the last two beside its
    // spot counted, never AN1 or AN2): it goes to that end and rubs or
    // scratches the panel there.
    let _ = s;
    let in_row = strip.y < r.y + r.height && strip.y + strip.height > r.y;
    let left = strip.x + strip.width <= r.x + 2.0;
    let right = strip.x >= r.x + r.width - 2.0;
    if !in_row || (!left && !right) {
        return;
    }
    state.cat.fussed = Some(now);
    state.cat.clawing = roll(now, 22) < 0.45;
    plan_rub_to(state, now, Some(if left { 0.0 } else { 1.0 }));
}

/// It liked something: on open floor or a heading, free to move, it walks
/// to the nearer end, beside the panel there, and rubs against it (the
/// owner: "rub against different panels"); else it rubs where it is,
/// without leaning.
fn plan_rub(state: &mut TuxMix, now: Instant) {
    state.cat.clawing = false;
    plan_rub_to(state, now, None);
}

/// A rub (or a scratch, `clawing`) at the end `end` of its spot, or the
/// nearer one.
fn plan_rub_to(state: &mut TuxMix, now: Instant, end: Option<f32>) {
    let s = cat_scale(state.ui_scale);
    state.cat.purred = false;
    state.cat.act = None;
    let free = !state.cat.staying && !state.cat.napping && state.cat.menu.is_none() && state.cat.visit.is_none() && state.cat.leap.is_none() && state.cat.dropped.is_none() && state.cat.held.is_none() && state.cat.gone.is_none() && state.cat.leaving_for.is_none() && state.cat.perch != Some(PERCH_GROUND);
    let here = perches(state);
    let perch = state.cat.perch.and_then(|p| here.iter().find(|(id, _)| *id == p)).copied();
    match perch.filter(|(id, _)| free && *id != PERCH_TOP_BAR && state.animations) {
        Some((_, r)) => {
            settle(state, now, s);
            let end = end.unwrap_or(if state.cat.x < 0.5 { 0.0 } else { 1.0 });
            let secs = if (state.cat.x - end).abs() < 1e-3 { 0.0 } else { walk_secs(end - state.cat.x, r.width, s, Pace::Stroll) };
            if secs > 0.0 {
                state.cat.walk = Some((state.cat.x, end, now, Pace::Stroll));
            }
            state.cat.rub_at = Some(now + Duration::from_secs_f32(secs));
            state.cat.rub_dir = if end == 0.0 { 1.0 } else { -1.0 };
            state.cat.next_walk = Some(now + Duration::from_secs_f32(secs + RUB + 6.0));
        }
        None => {
            state.cat.rub_at = Some(now);
            state.cat.rub_dir = 0.0;
        }
    }
}

/// What it notices on the tick, Animations on or off: an input's clip
/// light coming on (a flinch, at most one per `FLINCH_EVERY`), the unit
/// coming back after being unplugged (a cheer), a strip changing (a
/// glance), a snapshot landing (a nod).
fn notice(state: &mut TuxMix, now: Instant) {
    let connected = state.connected;
    let c = &mut state.cat;
    let came_back = connected && !c.was_connected && c.seen_connected;
    if came_back {
        c.back = Some(now);
    }
    c.was_connected = connected;
    c.seen_connected |= connected;
    if came_back {
        // The unit coming back wakes it, as anything happening does.
        state.last_activity = state.last_activity.max(now);
    }
    if !state.cat.said.is_empty() {
        let on = now_keys(state);
        state.cat.said.retain(|k| on.contains(k));
    }
    // A strip that changed: a mute or solo going on (a bloom) or off (a
    // cool), or an input's gain from the unit's wheel; it glances at the
    // newest, if it's new.
    use crate::motion::Bloom;
    let strip_of = |b: &Bloom| match *b {
        Bloom::Mute(cid) | Bloom::Solo(cid) => Some(cid),
        _ => None,
    };
    let changed = state.blooms.iter().chain(state.cools.iter()).filter_map(|(b, at)| strip_of(b).map(|cid| (cid, *at)));
    let gains = state.gain_flash.iter().map(|(i, at)| (ChannelId::Input(*i), *at)).chain(state.cat.touched);
    // Not for a snapshot landing: it changes many strips at once, and
    // the cat nods instead (Fable's review: it glanced at whichever).
    let landing = state.slot_landed.is_some_and(|(_, at)| now.saturating_duration_since(at) < Duration::from_secs(1));
    if let Some((cid, at)) = changed.chain(gains).max_by_key(|(_, at)| *at).filter(|_| !landing) {
        let fresh = now.saturating_duration_since(at) < Duration::from_secs(1);
        if fresh && state.cat.glance.is_none_or(|(_, seen)| at > seen) {
            state.cat.glance = Some((cid, at));
            fuss_near(state, cid, now);
        }
    }
    // A mute going on: "aww"; a mute let go: it likes that, and rubs
    // (the owner, 2026-11-29: "it should react differently when I change
    // something in the app"). The newest, once, not for a snapshot.
    // Only one strip's mute: a press that flips many (the M master, a
    // preset, a setup, a workspace, a reset) or a snapshot isn't one
    // thing it saw you do (Fable's review). Not just after a snapshot, an
    // Undo or a Redo either: their mutes are stamped a moment after.
    let fresh_mute = |m: &HashMapLike| {
        let newest = m.iter().filter(|(b, _)| matches!(b, Bloom::Mute(_))).map(|(_, at)| *at).max()?;
        let same = m.iter().filter(|(b, at)| matches!(b, Bloom::Mute(_)) && at.saturating_duration_since(newest) < Duration::from_millis(5) && newest.saturating_duration_since(**at) < Duration::from_millis(5)).count();
        (same == 1 && now.saturating_duration_since(newest) < Duration::from_secs(1)).then_some(newest)
    };
    let after = |stamp: Option<Instant>, at: Instant| stamp.is_some_and(|t| at.saturating_duration_since(t) < Duration::from_millis(400) && at >= t);
    let quiet = state.cat.napping || state.slot_landed.is_some_and(|(_, t)| now.saturating_duration_since(t) < Duration::from_millis(1400));
    let on_air = air_light(state).is_some();
    let was_on_air = std::mem::replace(&mut state.cat.was_on_air, on_air);
    if landing || quiet {
        // Seen, so they don't go off once the moment has passed.
        for m in [&state.blooms, &state.cools] {
            if let Some(at) = m.iter().filter(|(b, _)| matches!(b, Bloom::Mute(_))).map(|(_, at)| *at).max() {
                state.cat.aww = state.cat.aww.max(Some(at));
                state.cat.likes = state.cat.likes.max(Some(at));
            }
        }
    } else {
        let tilt = state.cat.tilt;
        let undone = |at: Instant| after(tilt, at);
        let muted = fresh_mute(&state.blooms).filter(|at| !undone(*at));
        let unmuted = fresh_mute(&state.cools).filter(|at| !undone(*at));
        if let Some(at) = muted {
            if state.cat.aww.is_none_or(|seen| at > seen) {
                state.cat.aww = Some(at);
                // A mute that takes a mic off the air is the fix Audra asks
                // for: it likes that.
                if was_on_air && !on_air {
                    state.cat.likes = Some(at);
                    plan_rub(state, now);
                }
            }
        }
        if let Some(at) = unmuted {
            if state.cat.likes.is_none_or(|seen| at > seen) {
                state.cat.likes = Some(at);
                // Unmuting a mic into the speakers isn't something to cheer.
                if !on_air {
                    plan_rub(state, now);
                }
            }
        }
    }
    // The rub's purr, a moment in, never on air nor while cross.
    if let Some(start) = state.cat.rub_at {
        let a = now.saturating_duration_since(start).as_secs_f32();
        let cross = state.cat.angry.is_some_and(|t| now.saturating_duration_since(t).as_secs_f32() < ANGRY);
        if now >= start && a >= 0.18 && a < RUB && !state.cat.purred && !on_air && !cross && !state.cat.clawing {
            state.cat.purred = true;
            if state.ui_sounds {
                crate::sounds::play(cat_or_figure(state, crate::sounds::Sound::Purr), state.ui_sound_db);
            }
        }
    }
    // A snapshot landed: a nod, once for each.
    if let Some((_, at)) = state.slot_landed {
        if now.saturating_duration_since(at) < Duration::from_secs(1) && state.cat.nod.is_none_or(|seen| at > seen) {
            state.cat.nod = Some(at);
        }
    }
    let c = &mut state.cat;
    let newest = state.input_meters.iter().filter_map(|m| m.frame().clip_at).max();
    if let Some(at) = newest {
        let fresh = now.saturating_duration_since(at) < Duration::from_secs(1);
        if fresh && c.flinch.is_none_or(|f| at > f + FLINCH_EVERY) {
            c.flinch = Some(now);
        }
    }
}

/// A capture's trip (`AUDRA_CAT_TRIP="t"`, seconds): the cat sits on the
/// playback row's heading, sets off after `TRIP_LEAD` for the top bar
/// (off over the heading's end, in over the bar's), drawn `t` seconds in;
/// frames of it make the trip clip (`tools/checks/totalMix-cat-trip.sh`).
fn pinned_trip() -> Option<f32> {
    static PIN: OnceLock<Option<f32>> = OnceLock::new();
    *PIN.get_or_init(|| std::env::var("AUDRA_CAT_TRIP").ok()?.trim().parse().ok())
}

/// How long it sits before setting off, in a trip capture.
const TRIP_LEAD: f32 = 0.5;
/// While a trip capture's walk is worked out: the cat moves as with
/// Animations on (`still`), its sounds off.
static TRIP_RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The moment a trip capture draws (`overlay`).
static TRIP_AT: OnceLock<Instant> = OnceLock::new();

/// A trip capture's trip, worked out once the perches are drawn: the real
/// tick stepped 30 times a second from its start to now, which is the
/// moment drawn.
fn trip(state: &mut TuxMix, now: Instant, t: f32) {
    let here = perches(state);
    let has = |id: u8| here.iter().any(|(i, _)| *i == id);
    if TRIP_AT.get().is_some() || !has(2) || !has(PERCH_TOP_BAR) {
        return;
    }
    let Some(begin) = now.checked_sub(Duration::from_secs_f32(t.max(0.0))) else { return };
    let _ = TRIP_AT.set(now);
    let sounds = state.ui_sounds;
    state.ui_sounds = false;
    TRIP_RUNNING.store(true, std::sync::atomic::Ordering::Relaxed);
    let c = &mut state.cat;
    c.perch = Some(2);
    c.x = 0.7;
    c.walk = Some((0.7, 1.0, begin + Duration::from_secs_f32(TRIP_LEAD), Pace::Off));
    c.leaving_for = Some(PERCH_TOP_BAR);
    (c.gone, c.popped, c.next_walk) = (None, None, None);
    let mut at = begin;
    while at < now {
        tick(state, at);
        at += Duration::from_secs_f32(1.0 / 30.0);
    }
    tick(state, now);
    TRIP_RUNNING.store(false, std::sync::atomic::Ordering::Relaxed);
    state.ui_sounds = sounds;
}

/// The pointer came onto its head over the keys, or left it.
pub fn head_hover(state: &mut TuxMix, on: bool, now: Instant) {
    state.cat.head_since = on.then_some(now);
}

/// Shooed (the pointer rested on its head over the keys, `SHOO_DWELL`):
/// it walks to the far side of its heading, or off to another perch when
/// the heading is too short to clear the way, with a little chirp. Not in
/// the top bar (nothing above it there), nor while held, dropped,
/// walking or going off its perch's end, saying something or just poked (Fable's review: reaching for
/// it, or up to its bubble, crossed its head). With Animations off it's
/// simply there. Whether it went.
pub fn shoo(state: &mut TuxMix, now: Instant) -> bool {
    let c = &state.cat;
    let age = |at: Option<Instant>| at.map(|t| now.saturating_duration_since(t).as_secs_f32());
    let talking = c.bubble.as_ref().is_some_and(|(w, at)| now.saturating_duration_since(*at).as_secs_f32() < bubble_for(w));
    // Not a napping cat (it would walk asleep), nor one told to stay.
    if !state.helper_cat || c.napping || c.staying || c.held.is_some() || c.dropped.is_some() || c.walk.is_some() || c.gone.is_some() || c.perch.is_none_or(|p| p == PERCH_TOP_BAR) || talking || age(c.poked).is_some_and(|a| a < 1.5) {
        return false;
    }
    let s = cat_scale(state.ui_scale);
    let here = perches(state);
    let to = if c.x < 0.5 { 0.85 } else { 0.15 };
    // How far that is on screen; a short heading can't clear its head.
    let span = c.perch.and_then(|p| here.iter().find(|(id, _)| *id == p)).map_or(f32::MAX, |(_, r)| r.width - 40.0 * s);
    let clears = (to - c.x).abs() * span >= 50.0 * s;
    let elsewhere = here.iter().map(|(id, _)| *id).find(|id| Some(*id) != c.perch);
    // Too short a heading and nowhere else: it stays (no ping-pong).
    if !clears && elsewhere.is_none() {
        return false;
    }
    let mut cat = c.clone();
    cat.head_since = None;
    if still(state) {
        match (clears, elsewhere) {
            (false, Some(next)) => {
                cat.perch = Some(next);
                cat.x = 0.5;
            }
            _ => cat.x = to,
        }
    } else {
        match (clears, elsewhere) {
            // Up and over to the other spot (the owner, 2026-11-30: no
            // doors, "Maybe just jumps around").
            (false, Some(next)) => cat.leap = leap_between(&here, s, cat.perch, cat.x, next, 0.5, now),
            _ => cat.walk = Some((cat.x, to, now, Pace::Stroll)),
        }
        cat.next_walk = None;
        // One chirp as it goes.
        if state.ui_sounds {
            crate::sounds::play(crate::sounds::Sound::Chirp, state.ui_sound_db - 6.0);
        }
    }
    state.cat = cat;
    true
}

/// Whether anything of the cat moves now: the tick runs at its fast rate
/// only then (`app::tick_interval`): a walk, going off a perch's end, a
/// pop, a wobble, words being said, a drag.
/// Whether it's awake in sight with Animations on: it breathes, its tail
/// swishes and its ears twitch, so the app draws it smoothly (the owner:
/// "Animations feels stiff": in a quiet app it moved twice a second).
/// Some(true) awake and easy; Some(false) resting (its breath only, a
/// slower tick); None asleep, on air, unplugged, still, off, on the
/// waiting screen, or nowhere to be (Fable's review: on air or unplugged it
/// never dozes, and kept 15 ticks a second for hours).
pub fn alive(state: &TuxMix) -> Option<bool> {
    if !state.helper_cat || still(state) || state.no_device.is_some() || perches(state).is_empty() {
        return None;
    }
    match held_mood(state, Instant::now()) {
        Mood::Easy => Some(true),
        Mood::Resting => Some(false),
        _ => None,
    }
}

/// Whether it's walking (a walk on a perch, over an end, or to a control
/// and back): drawn at the full rate.
pub fn walking(state: &TuxMix) -> bool {
    let c = &state.cat;
    c.walk.is_some() || c.gone.is_some() || c.visit.is_some() || c.leap.is_some()
}

pub fn moving(state: &TuxMix) -> bool {
    if !state.helper_cat || still(state) {
        return false;
    }
    let now = Instant::now();
    let fresh = |at: Option<Instant>, d: f32| at.is_some_and(|at| now.saturating_duration_since(at).as_secs_f32() < d);
    let c = &state.cat;
    // A stretch, a scratch, a rub and a pet are motion too (Fable's
    // review: in a quiet app they ran at 2 frames a second).
    let acting = c.act.is_some_and(|(act, at)| fresh(Some(at), act.secs()));
    acting || c.visit.is_some() || c.leap.is_some() || fresh(c.rub_at, RUB) || fresh(c.petted, PET) || c.walk.is_some() || c.gone.is_some() || c.held.is_some() || fresh(c.popped, POP) || fresh(c.poked, WOBBLE) || fresh(c.bubble.as_ref().map(|b| b.1), TALK) || fresh(c.head_since, SHOO_DWELL + 0.2) || fresh(c.flinch, FLINCH) || fresh(c.back, CHEER) || fresh(c.nod, NOD) || fresh(c.angry, ANGRY) || fresh(c.aww, AWW) || fresh(c.tilt, TILT)
}

/// The pointer on the cat: a poke (a wobble and a tip or badges), a drag
/// (it follows), a drop (onto a perch if near one, else where it is).
pub fn on_pointer(state: &mut TuxMix, message: &Message) {
    let now = Instant::now();
    let s = cat_scale(state.ui_scale);
    match *message {
        Message::CatPoke => {
            // A click pets it: a purr, a happy squint and a heart; it wakes
            // if asleep (the owner, 2026-11-29: left and right click do
            // different things; its words are in the menu now).
            state.cat.held = None;
            state.cat.head_since = None;
            state.cat.menu = None;
            if state.cat.napping || matches!(held_mood(state, now), Mood::Dozing) {
                state.cat.napping = false;
                state.cat.woke = Some(now);
                // Dropped long ago, it doesn't pop away the moment it wakes.
                if let Some((p, _)) = state.cat.dropped {
                    state.cat.dropped = Some((p, now));
                }
                // Woken, it has a big stretch (not on air: a yawn there
                // would cover its quiet mouth).
                if air_light(state).is_none() {
                    state.cat.act = Some((Act::Stretch, now));
                }
            }
            // Too many pets in a row and it gets cross (no purr then).
            state.cat.pets.retain(|t| now.saturating_duration_since(*t) < ANGRY_WITHIN);
            state.cat.pets.push(now);
            if state.cat.pets.len() >= ANGRY_PETS && !still(state) {
                state.cat.angry = Some(now);
                // A sharp mew: "enough!" (its meow's job now that it talks).
                // Someone's own figure isn't a cat: no mew, a plain "nope".
                if state.ui_sounds {
                    crate::sounds::play(if state.figure.is_some() { crate::sounds::Sound::Nope } else { crate::sounds::Sound::Meow }, state.ui_sound_db);
                }
                state.cat.pets.clear();
                state.cat.petted = None;
                return;
            }
            if state.cat.angry.is_some_and(|a| now.saturating_duration_since(a).as_secs_f32() < ANGRY) {
                return;
            }
            if state.ui_sounds {
                crate::sounds::play(cat_or_figure(state, crate::sounds::Sound::Purr), state.ui_sound_db);
            }
            state.cat.petted = Some(now);
        }
        Message::CatMenu(r) => {
            state.cat.held = None;
            state.cat.head_since = None;
            settle(state, now, s);
            state.cat.menu = Some(r);
            state.cat.page = MenuPage::Main;
        }
        Message::CatMenuClose => state.cat.menu = None,
        // A page turn, or a trick: the menu stays, to try the next.
        Message::CatPick(CatPick::Page(p)) => state.cat.page = p,
        Message::CatPick(CatPick::Show(show)) => play(state, show, now, s),
        Message::CatPick(pick) => {
            state.cat.menu = None;
            pick_from_menu(state, pick, now, s);
        }
        _ => on_pointer_drag(state, message, now, s),
    }
}

/// One of its animations, now, as if what sets it off had happened.
fn play(state: &mut TuxMix, show: Show, now: Instant, s: f32) {
    // With Animations off it stays still: say so, and change nothing.
    if !state.animations {
        state.cat.poked = Some(now);
        state.cat.bubble = Some(("Animations are off: switch them on in View.".to_string(), now));
        return;
    }
    // No yawn on air (as a stretch it does by itself).
    if show == Show::Stretch && air_light(state).is_some() {
        return;
    }
    settle(state, now, s);
    let c = &mut state.cat;
    c.napping = false;
    // Woken by the trick, not stretching on top of it (Fable's review).
    c.was_dozing = false;
    c.woke = Some(now);
    c.act = None;
    c.flinch = None;
    c.back = None;
    c.angry = None;
    c.nod = None;
    c.rub_at = None;
    c.aww = None;
    c.tilt = None;
    c.petted = None;
    match show {
        Show::Stretch => c.act = Some((Act::Stretch, now)),
        Show::Groom => c.act = Some((Act::Groom, now)),
        Show::LookAround => c.act = Some((Act::LookAround, now)),
        Show::Loaf => c.act = Some((Act::Loaf, now)),
        Show::Pounce => c.act = Some((Act::Pounce, now)),
        Show::Pet => c.petted = Some(now),
        Show::Flinch => c.flinch = Some(now),
        Show::Cheer => c.back = Some(now),
        Show::Angry => c.angry = Some(now),
        Show::Nod => c.nod = Some(now),
        Show::Rub => {
            c.likes = Some(now);
            c.rub_at = Some(now);
            c.rub_dir = 0.0;
            c.purred = false;
        }
        Show::Aww => c.aww = Some(now),
        Show::Tilt => c.tilt = Some(now),
    }
    if show == Show::Pet && state.ui_sounds {
        crate::sounds::play(cat_or_figure(state, crate::sounds::Sound::Purr), state.ui_sound_db);
    }
}

/// What a pick from its menu does.
fn pick_from_menu(state: &mut TuxMix, pick: CatPick, now: Instant, s: f32) {
    let say = |state: &mut TuxMix, words: String| {
        state.cat.poked = Some(now);
        state.cat.bubble = Some((words, now));
    };
    if matches!(pick, CatPick::Tip | CatPick::Badges | CatPick::Nap | CatPick::Stay) {
        settle(state, now, s);
    }
    match pick {
        CatPick::Tip => {
            let unfound: Vec<&crate::tricks::Trick> = crate::tricks::TRICKS.iter().filter(|t| !crate::tricks::found(state, t.id)).collect();
            let trick = unfound.get(state.cat.pokes as usize % unfound.len().max(1)).copied();
            let words = match trick {
                Some(t) => format!("Tip: {}", t.words),
                None => "You've found every trick there is!".to_string(),
            };
            state.cat.pokes = state.cat.pokes.wrapping_add(1);
            // A tip about a strip: it walks over and taps the spot, then
            // says it there (with Animations off, or told to stay, it just
            // says it).
            // A tip about a strip: it points at the spot from where it is,
            // a ring pulsing there, as it says it (the owner, 2026-11-30:
            // "they might point to things they want me to try"; walking over
            // to tap it was too much).
            if let Some(target) = trick.and_then(|t| tip_spot(t.id)).and_then(|k| point_target(state, s, k)) {
                state.cat.act = None;
                state.cat.point = Some((target, now));
            }
            say(state, words);
        }
        CatPick::Badges => {
            let words = poke_words(state, 1);
            say(state, words);
        }
        CatPick::Nap => state.cat.napping = true,
        CatPick::Wake => {
            state.cat.napping = false;
            state.cat.woke = Some(now);
            if let Some((p, _)) = state.cat.dropped {
                state.cat.dropped = Some((p, now));
            }
            if air_light(state).is_none() {
                state.cat.act = Some((Act::Stretch, now));
            }
        }
        CatPick::Stay => state.cat.staying = true,
        CatPick::Wander => {
            state.cat.staying = false;
            if let Some((p, _)) = state.cat.dropped {
                state.cat.dropped = Some((p, now));
            }
            state.cat.next_walk = Some(now + Duration::from_secs(2));
        }
        CatPick::Kind(k) => {
            state.cat_kind = k;
            state.prefs_dirty = true;
        }
        CatPick::Hide => {
            state.helper_cat = false;
            state.prefs_dirty = true;
            state.notice = Some((format!("{} is hidden. Bring it back on the View page, or in Audra settings \u{2192} App.", helper_name(state, true)), now));
        }
        CatPick::Talk => talk(state, now, s),
        // Handled in `on_pointer`: the menu stays open for them.
        CatPick::Page(_) | CatPick::Show(_) => {}
    }
}

/// The walk over to the strip nearest the cat to tap the part `k` of the
/// way down it, from where the cat is now.
// Tips point now (`point_target`); the walk over is kept for its tests.
#[allow(dead_code)]
fn plan_visit(state: &TuxMix, now: Instant, s: f32, spot: TipSpot, words: &str) -> Option<Visit> {
    if still(state) || state.cat.staying || state.cat.napping || state.cat.held.is_some() || state.cat.gone.is_some() {
        return None;
    }
    let here = perches(state);
    let from = match (state.cat.dropped, state.cat.perch.and_then(|p| here.iter().find(|(id, _)| *id == p))) {
        (Some((p, _)), _) => p,
        (None, Some((id, r))) => feet_on(*id, *r, state.cat.x, s),
        _ => return None,
    };
    // Only a strip wholly in sight (a sliver scrolled half away isn't one
    // to walk to).
    let ui = state.ui_scale;
    let (key, strip) = crate::widgets::overhang::spots().into_iter().filter(|(_, r)| r.height >= 300.0 * ui).min_by(|(_, a), (_, b)| {
        let d = |r: &Rectangle| Point::new(r.x + r.width / 2.0, r.y + r.height / 2.0).distance(from);
        d(a).total_cmp(&d(b))
    })?;
    let target = spot_on(strip, spot, ui);
    // Standing so its raised paw reaches the spot: beside it, on the side
    // it comes from, a little off so its head doesn't hide it.
    let u = s * SIZE * 0.78;
    let side = if from.x < target.x { -1.0 } else { 1.0 };
    let to = Point::new(target.x + side * 25.0 * u, target.y + 28.0 * u);
    let go = (from.distance(to) / (70.0 * s)).max(0.6);
    VISIT_SCALE.with(|c| c.set(s));
    Some(Visit { from, to, target, start: now, go, stay: TAP + bubble_for(words), words: words.to_string(), key, spot })
}

/// Where it points for a tip about `spot`: on the strip nearest it that's
/// wholly in sight. No walk, so a cat told to stay points too (Fable's
/// review); not while asleep, held, gone, or with Animations off.
fn point_target(state: &TuxMix, s: f32, spot: TipSpot) -> Option<Point> {
    if still(state) || state.cat.napping || state.cat.held.is_some() || state.cat.gone.is_some() {
        return None;
    }
    let here = perches(state);
    let from = match (state.cat.dropped, state.cat.perch.and_then(|p| here.iter().find(|(id, _)| *id == p))) {
        (Some((p, _)), _) => p,
        (None, Some((id, r))) => feet_on(*id, *r, state.cat.x, s),
        _ => return None,
    };
    let ui = state.ui_scale;
    let (_, strip) = crate::widgets::overhang::spots().into_iter().filter(|(_, r)| r.height >= 300.0 * ui).min_by(|(_, a), (_, b)| {
        let d = |r: &Rectangle| Point::new(r.x + r.width / 2.0, r.y + r.height / 2.0).distance(from);
        d(a).total_cmp(&d(b))
    })?;
    Some(spot_on(strip, spot, ui))
}

/// Where on `strip` its part `spot` is: the name a fixed way under its
/// top, the fader at its middle.
fn spot_on(strip: Rectangle, spot: TipSpot, ui: f32) -> Point {
    let y = match spot {
        TipSpot::Name => strip.y + 12.0 * ui,
        TipSpot::Fader => strip.y + strip.height * 0.5,
    };
    Point::new(strip.x + strip.width / 2.0, y)
}

/// The cat's scale for a visit's steps: as it was when the visit was
/// planned is near enough; the window's zoom times its growth.
fn visit_scale() -> f32 {
    VISIT_SCALE.with(std::cell::Cell::get)
}

thread_local! {
    static VISIT_SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
    /// The cat's scale for a capture's pinned tap: set as the layer is
    /// built.
    static PIN_SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

/// The scale to work a jump's arc at: its height only, so near enough.
fn visit_scale_or(l: &Leap) -> f32 {
    (l.from.distance(l.to) / 400.0).clamp(1.0, 2.0)
}

/// How long the tap lasts, before it talks.
const TAP: f32 = 0.7;

/// It stops where it is now, partway along a walk of any pace, and gives
/// up a trip to another perch: to talk, nap, stay or open its menu (its
/// words or its menu would jump across the window with it; Fable's review:
/// a nap snapped it back to where the walk began).
fn settle(state: &mut TuxMix, now: Instant, s: f32) {
    if let (Some((from, to, start, pace)), Some(r)) = (state.cat.walk, state.cat.perch.and_then(|p| perches(state).into_iter().find(|(id, _)| *id == p)).map(|(_, r)| r)) {
        let whole = walk_secs(to - from, r.width, s, pace);
        let k = if whole > 0.0 { (now.saturating_duration_since(start).as_secs_f32() / whole).clamp(0.0, 1.0) } else { 1.0 };
        state.cat.x = from + (to - from) * pace.ease(k);
        state.cat.walk = None;
        state.cat.next_walk = Some(now + Duration::from_secs(8));
    }
    if state.cat.gone.is_none() {
        state.cat.leaving_for = None;
    }
}

/// What a poke did before the menu: what's going on, each thing once;
/// then a tip you haven't found or your badges, in turn.
fn talk(state: &mut TuxMix, now: Instant, s: f32) {
    {
        {
            // Poked on its way to another perch: it stays to talk, where it
            // is now (its words would jump across the window with it).
            settle(state, now, s);
            // No meow: it says its words out loud now, and the meow sat on
            // its first syllables (Fable's review).
            state.cat.poked = Some(now);
            // What's going on first, each thing once; then tips and badges.
            let unsaid = now_keys(state).into_iter().find(|k| !state.cat.said.contains(k)).map(|k| (k, words_for(state, k)));
            let words = match unsaid {
                Some((k, w)) => {
                    state.cat.said.push(k);
                    w
                }
                None => {
                    let w = poke_words(state, state.cat.pokes);
                    state.cat.pokes = state.cat.pokes.wrapping_add(1);
                    w
                }
            };
            state.cat.bubble = Some((words, now));
        }
    }
}

/// The pointer on the cat, continued: a drag (it follows), a drop.
fn on_pointer_drag(state: &mut TuxMix, message: &Message, now: Instant, s: f32) {
    match *message {
        Message::CatDrag(x, y) => {
            state.cat.act = None;
                    // Picked up, it wakes (Fable's review: it was carried asleep).
            if state.cat.napping {
                state.cat.napping = false;
                state.cat.woke = Some(now);
            }
            if state.cat.held.is_none() && state.ui_sounds {
                crate::sounds::play(cat_or_figure(state, crate::sounds::Sound::Purr), state.ui_sound_db);
            }
            state.cat.held = Some(Point::new(x, y));
            state.cat.head_since = None;
            state.cat.walk = None;
            state.cat.leaving_for = None;
            state.cat.gone = None;
        }
        Message::CatDrop(x, y) => {
            state.cat.held = None;
            let at = Point::new(x, y);
            let near = perches(state).into_iter().filter(|(id, _)| *id != PERCH_GROUND).find(|(id, r)| {
                let feet = feet_on(*id, *r, 0.5, s);
                (at.y - feet.y).abs() < 30.0 * s && at.x >= r.x && at.x <= r.x + r.width
            });
            match near {
                Some((id, r)) => {
                    state.cat.perch = Some(id);
                    let margin = 20.0 * s;
                    state.cat.x = ((at.x - r.x - margin) / (r.width - 2.0 * margin).max(1.0)).clamp(0.0, 1.0);
                    state.cat.dropped = None;
                }
                None => state.cat.dropped = Some((at, now)),
            }
            state.cat.next_walk = Some(now + Duration::from_secs(5));
        }
        _ => {}
    }
}

/// What's going on that the cat tells you when poked, before its tips,
/// most important first: the unit unplugged, why its light is on (Rec, an
/// open mic, an app recording), Dim, Talkback. Only when asked (a poke),
/// and each beside its own sign on screen, never instead of it.
/// One thing going on that the cat can tell you about (`now_keys`).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Going {
    Unplugged,
    Recording,
    OpenMic,
    AppRecording,
    Dim,
    Talkback,
}

/// What's going on, most important first, by name only (`words_for` has
/// the words): cheap enough for the tick.
fn now_keys(state: &TuxMix) -> Vec<Going> {
    let mut on = Vec::new();
    if !state.connected && state.no_device.is_none() {
        on.push(Going::Unplugged);
    }
    if state.recorder.is_some() {
        on.push(Going::Recording);
    }
    if crate::sidebar::open_mic_shown(state).is_some() {
        on.push(Going::OpenMic);
    }
    if state.dyn_heard == Some(true) {
        on.push(Going::AppRecording);
    }
    if state.control_room.is_dimmed() {
        on.push(Going::Dim);
    }
    if state.control_room.talkback {
        on.push(Going::Talkback);
    }
    on
}

/// The words for one thing going on: every one has some (the match is
/// whole, so a new one can't be left without).
fn words_for(state: &TuxMix, key: Going) -> String {
    match key {
        Going::Unplugged => {
            use tuxmix_core::RmeDevice as _;
            let name = state.device.model_name();
            let model = name.strip_suffix(" (mock)").unwrap_or(name);
            format!("{model} isn't connected. I'll wait with you; Audra puts the mix back when it's back.")
        }
        Going::Recording => "We're recording, so I'm keeping quiet.".into(),
        Going::OpenMic => "A mic is open into your speakers, so I'm keeping quiet. Click Open mic to see what to do.".into(),
        Going::AppRecording => "An app is recording your voice, so I'm keeping quiet.".into(),
        Going::Dim => "Main is dimmed. Press Dim again for your full level.".into(),
        Going::Talkback => "Talkback is on. Press Talkback again to turn it off.".into(),
    }
}

/// What the cat says when poked: a tip you haven't found yet, then your
/// badges, in turn.
fn poke_words(state: &TuxMix, n: u32) -> String {
    if n.is_multiple_of(2) {
        let unfound: Vec<&crate::tricks::Trick> = crate::tricks::TRICKS.iter().filter(|t| !crate::tricks::found(state, t.id)).collect();
        if let Some(t) = unfound.get((n / 2) as usize % unfound.len().max(1)) {
            return format!("Tip: {}", t.words);
        }
    }
    let (m, of) = crate::celebrate::reached_count(state);
    let (t, tof) = crate::tricks::found_count(state);
    format!("Your badges: {m} of {of} milestones, {t} of {tof} tricks found")
}

/// Where the cat is, as the overlay is built: worked out into a point when
/// it's drawn (`Spot::feet`), after the perches it stands on have been
/// drawn that frame.
#[derive(Clone, Copy, Debug)]
enum Spot {
    /// At a point in the window (pinned for a capture, held, or dropped).
    At(Point),
    /// On a perch (the first one there is when none is chosen yet), at `x`,
    /// or walking from `x` to `to` for `secs` so far at `pace`, or over
    /// the end beside `x` (`edge`: going off it, or coming in).
    Perch { id: Option<u8>, x: f32, walk: Option<(f32, f32, Pace)>, edge: Option<Edge> },
    /// Over at a control for a tip, or on its way there or back: its feet,
    /// walking or not, facing left, its step.
    Visit { at: Point, walking: bool, mirror: bool, step: f32 },
    /// Jumping: its feet (in the air), facing left.
    Leap { at: Point, mirror: bool },
}

/// The cat over a perch's end: `past` of the margin's 20 px beyond the end
/// (0 to 1), coming in or going off, and its step.
#[derive(Clone, Copy, Debug)]
struct Edge {
    past: f32,
    inward: bool,
    step: f32,
}

impl Spot {
    /// The feet's point, whether walking, facing left, the step, and
    /// whether it sits on its speaker (not on the inputs' heading, where
    /// the speaker would lift it into the top bar's keys).
    fn feet(&self, s: f32, ui: f32) -> Option<(Point, bool, bool, f32, bool)> {
        match *self {
            Spot::Visit { at, walking, mirror, step } => Some((at, walking, mirror, step, false)),
            Spot::Leap { at, mirror } => Some((at, true, mirror, 0.0, false)),
            Spot::At(p) => {
                let walking = pinned_walking();
                Some((p, walking, walking && pinned_walk_left(), if walking { pinned_clock().unwrap_or(0.0) * STEP_RATE } else { 0.0 }, !walking))
            }
            Spot::Perch { id, x, walk, edge } => {
                let here = usable(s, ui);
                // Its perch went (a page change): nothing for the frame or
                // two before the tick pops it up on one here, rather than a
                // wrong size at a wrong spot (Fable's review).
                if id.is_some_and(|p| !here.iter().any(|(i, _)| *i == p)) {
                    return None;
                }
                let (pid, r) = id.and_then(|p| here.iter().find(|(i, _)| *i == p)).or(here.first())?;
                // In the top bar it sits without its speaker: the bar is
                // only so tall.
                let speaker = *pid != PERCH_TOP_BAR;
                if let Some(e) = edge {
                    // Over the end at its walking pace (the margin's 20 px
                    // in EXIT), facing the way it goes, in step.
                    let left_end = x < 0.5;
                    let at = feet_on(*pid, *r, x, s);
                    let past = 20.0 * s * e.past.clamp(0.0, 1.0);
                    let facing_left = left_end != e.inward;
                    return Some((Point::new(if left_end { at.x - past } else { at.x + past }, at.y), true, facing_left, e.step, false));
                }
                Some(match walk {
                    Some((to, secs, pace)) => {
                        let whole = walk_secs(to - x, r.width, s, pace);
                        let k = if whole > 0.0 { (secs / whole).clamp(0.0, 1.0) } else { 1.0 };
                        // Its legs step with the ground it covers, so its feet
                        // never slide (the owner, 2026-11-29: "The cat walk
                        // should be real, its not sliding on the screen"): a
                        // stroll's ease slows its steps with it. A walk in goes
                        // on in step from coming in over the end.
                        let span = (r.width - 40.0 * s).max(1.0);
                        let covered = ((to - x) * pace.ease(k)).abs() * span;
                        let step = covered / (STRIDE * s) + if pace == Pace::In { EXIT * STEP_RATE } else { 0.0 };
                        (feet_on(*pid, *r, x + (to - x) * pace.ease(k), s), true, to < x, step, false)
                    }
                    // On the walkway it stands, it doesn't sit down on its
                    // speaker over controls (Fable's review).
                    None => (feet_on(*pid, *r, x, s), false, false, 0.0, speaker && *pid != PERCH_GROUND),
                })
            }
        }
    }
}

thread_local! {
    /// Since when the cat has been over controls, as last drawn.
    static GHOST_SINCE: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}

/// How solid to draw it, heading for `target`: down to see-through over a
/// third of a second, straight back to solid. Captures draw the target.
fn fade_ghost(target: f32) -> f32 {
    if target >= 1.0 {
        GHOST_SINCE.with(|c| c.set(None));
        return 1.0;
    }
    if crate::app::CAPTURE_RUN.load(std::sync::atomic::Ordering::Relaxed) || pinned_ground().is_some() || pinned_tap().is_some() {
        return target;
    }
    let now = Instant::now();
    let since = GHOST_SINCE.with(|c| {
        let t = c.get().unwrap_or(now);
        c.set(Some(t));
        t
    });
    let k = (now.saturating_duration_since(since).as_secs_f32() / 0.33).min(1.0);
    1.0 - (1.0 - target) * k
}

/// What the cat is drawn with: its frame, every colour faded by `a` (1
/// solid; less while it walks over controls, the owner's pick: "See-through
/// over controls").
struct Pen<'a> {
    f: &'a mut Frame,
    a: f32,
}

impl Pen<'_> {
    fn fill(&mut self, path: &Path, c: Color) {
        self.f.fill(path, Color { a: c.a * self.a, ..c });
    }

    fn stroke(&mut self, path: &Path, st: Stroke<'_>) {
        let style = match st.style {
            canvas::Style::Solid(c) => canvas::Style::Solid(Color { a: c.a * self.a, ..c }),
            other => other,
        };
        self.f.stroke(path, Stroke { style, ..st });
    }
}

/// The cat over the whole window, with what it's saying beside it.
pub fn overlay<'a>(state: &TuxMix) -> Element<'a, Message> {
    if let Some((w, h)) = state.window_size {
        WINDOW.with(|c| c.set(Some(Size::new(w, h))));
    }
    if pinned_tap().is_some() {
        PIN_SCALE.with(|c| c.set(cat_scale(state.ui_scale)));
    }
    // A trip capture draws the moment its trip was worked out to.
    let now = TRIP_AT.get().copied().unwrap_or_else(Instant::now);
    let c = &state.cat;
    let (spot, pop) = spot_and_size(c, now);
    let mut pose = pose_now(state, now);
    let age = |at: Option<Instant>| at.map(|at| now.saturating_duration_since(at).as_secs_f32());
    // A capture's pet (`AUDRA_CAT_PET`) bounces as a click does, so the
    // bounce can be checked in pictures (Fable's review couldn't see it).
    if let Some(a) = age(c.poked).filter(|a| *a < WOBBLE).or(pinned_pet().filter(|a| *a < WOBBLE)) {
        pose.hop = hop_height(a * HOP / WOBBLE);
        pose.joy = 1.0;
    }
    let bubble = pinned_say().map(|w| (w, 0.3)).or_else(|| c.bubble.as_ref().filter(|(w, at)| now.saturating_duration_since(*at).as_secs_f32() < bubble_for(w)).map(|(w, at)| (w.clone(), now.saturating_duration_since(*at).as_secs_f32())));
    if let Some((_, a)) = &bubble {
        if *a < TALK {
            pose.mouth = pose.mouth.max(talk_mouth(*a));
        }
    }
    let follow = state.animations && state.capture_burst_t.is_none() && !crate::app::CAPTURE_RUN.load(std::sync::atomic::Ordering::Relaxed);
    // Glancing at the strip that just changed, where it's drawn (the owner,
    // 2026-11-28): its top third, where its name and keys are.
    let glance = pinned_glance()
        .or_else(|| glance_at(c, follow, now))
        .and_then(|cid| shown_in(cid, crate::widgets::overhang::spot_at))
        .map(|r| Point::new(r.x + r.width / 2.0, r.y + r.height / 3.0));
    // Petted: a happy squint and a big smile while it purrs, and a heart
    // floating up from it.
    let petted = pinned_pet().or_else(|| age(c.petted).filter(|a| *a < PET));
    if petted.is_some() {
        pose.happy = true;
        pose.joy = 1.0;
        pose.doze = false;
        pose.tail_up = 1.0;
        // Its smile shows, not its singing (on air its quiet flat mouth
        // stays: Fable's review).
        pose.mouth = 0.0;
    }
    // A stretch (and a yawn) or a scratch behind the ear: only sitting
    // free, with Animations on (Fable's review: one went on while it was
    // carried, walking or still).
    // A lean an act makes itself (the pounce's rock): already on its own
    // side, so the rub's panel side below doesn't scale or flip it.
    let mut act_lean: Option<f32> = None;
    let free_to_act = !still(state) && c.held.is_none() && c.walk.is_none() && c.gone.is_none();
    if let Some((act, a)) = pinned_act().or_else(|| c.act.filter(|_| free_to_act).map(|(act, at)| (act, now.saturating_duration_since(at).as_secs_f32()))) {
        match act {
            Act::Stretch if a < STRETCH => {
                let k = (std::f32::consts::PI * (a / STRETCH).clamp(0.0, 1.0)).sin();
                pose.stretch = k;
                if k > 0.45 {
                    pose.blink = 1.0;
                    pose.mouth = pose.mouth.max(0.9 * k);
                }
            }
            Act::LookAround if a < LOOK_AROUND => {
                // Left, right, back: its eyes and face turn, ears follow.
                let k = a / LOOK_AROUND;
                pose.gaze = None;
                pose.look = (std::f32::consts::TAU * k).sin() * (1.0 - (2.0 * k - 1.0).powi(8));
                pose.ears = -0.4 * pose.look.abs();
            }
            Act::Loaf if a < LOAF => {
                // Down over 0.6 s, up over the last 0.6.
                let k = (a / 0.6).min(1.0).min((LOAF - a) / 0.6).clamp(0.0, 1.0);
                pose.loaf = k * k * (3.0 - 2.0 * k);
                pose.lids = pose.lids.max(0.35 * pose.loaf);
                // Cosy, not grumpy: mouth shut in a small smile (Fable's
                // review).
                pose.mouth = 0.0;
                pose.joy = pose.joy.max(0.5);
                pose.tail_up = pose.tail_up.min(-0.6 * pose.loaf);
            }
            Act::Pounce if a < POUNCE => {
                // Down low and wiggling (0.9 s: the tail twitching, the
                // body rocking a touch), up off its speaker (0.35 s), a
                // give on landing.
                let ease = |k: f32| k * k * (3.0 - 2.0 * k);
                let low = if a < 0.9 { ease((a / 0.25).min(1.0)) } else { 1.0 - ease(((a - 0.9) / 0.12).min(1.0)) };
                // A give on landing: a short squash back down.
                let give = if (1.25..1.45).contains(&a) { 0.35 * (std::f32::consts::PI * (a - 1.25) / 0.2).sin() } else { 0.0 };
                pose.loaf = (0.8 * low).max(give);
                act_lean = Some(if a < 0.9 { 0.035 * (std::f32::consts::TAU * 3.2 * a).sin() * low } else { 0.0 });
                pose.tail = (std::f32::consts::TAU * 4.0 * a).sin();
                pose.tail_up = pose.tail_up.min(-0.3 * low);
                pose.ears = -0.6;
                pose.lids = 0.0;
                pose.mouth = 0.0;
                if (0.9..1.25).contains(&a) {
                    pose.hop = pose.hop.max(18.0 * (std::f32::consts::PI * (a - 0.9) / 0.35).sin());
                    pose.stretch = pose.stretch.max(0.35 * (std::f32::consts::PI * (a - 0.9) / 0.35).sin());
                }
            }
            Act::Groom if a < GROOM => {
                // Paw up (0.3 s), three licks, a wipe over its ear and back,
                // paw down (the last 0.3 s).
                let ease = |k: f32| k * k * (3.0 - 2.0 * k);
                pose.groom = ease((a / 0.3).min(1.0).min((GROOM - a) / 0.3).clamp(0.0, 1.0));
                pose.lick = (0.35..1.75).contains(&a) && (a * 4.2).fract() < 0.55;
                pose.wipe = if a < 1.8 { 0.0 } else { ease(((a - 1.8) / 0.4).min(1.0).min((GROOM - 0.3 - a) / 0.4).clamp(0.0, 1.0)) };
                pose.happy = true;
                pose.tilt = -0.16 * pose.wipe;
                pose.mouth = 0.0;
            }
            _ => {}
        }
    }
    // Jumping: crouched before, legs reaching in the air, a give on landing.
    let leap_now = pinned_leap().map(|(l, t)| (l, t)).or_else(|| c.leap.map(|l| (l, now.saturating_duration_since(l.start).as_secs_f32())));
    if let Some((l, t)) = leap_now {
        let (_, crouch, air) = l.at(t, visit_scale_or(&l));
        pose.crouch = crouch;
        pose.leap = air;
        pose.pitch = l.pitch(t, visit_scale_or(&l));
        pose.tail_up = pose.tail_up.max(0.6 * air);
    }
    // A rub leans toward the panel it walked to, its cheek leading; in
    // place (no panel beside it) it doesn't lean. A scratch: a paw raking
    // the panel's edge instead, eyes on it.
    let dir = if pinned_mood().is_some() { 1.0 } else { c.rub_dir };
    let scratching = c.clawing && c.rub_at.is_some_and(|t| now >= t && now.saturating_duration_since(t).as_secs_f32() < RUB) && dir != 0.0;
    if scratching || pinned_claw() {
        // Both front paws up against the panel, raking down in turn
        // (Fable's review: one raised paw read as the pointing wave).
        let a = if pinned_claw() { pinned_clock().unwrap_or(0.6) } else { c.rub_at.map_or(0.6, |t| now.saturating_duration_since(t).as_secs_f32()) };
        pose.lean = 0.06 * dir;
        pose.happy = false;
        pose.claw = if pinned_claw() { 1.0 } else { (a / 0.2).min((RUB - a) / 0.25).clamp(0.0, 1.0) };
        pose.rake = std::f32::consts::TAU * 2.4 * a;
        pose.ears = -0.5;
    } else {
        pose.lean = lean_on_side(pose.lean, act_lean, dir);
    }
    pose.tilt += 1.2 * pose.lean;
    let claw_side = (scratching || pinned_claw()).then_some(if dir >= 0.0 { -1.0 } else { 1.0 });
    // Over at a control: its paw up, tapping twice, then held while it
    // talks; a ring pulses where it taps.
    let mut ring = None;
    // Pointing at a control for a tip: its paw toward it while it talks,
    // two rings pulsing there.
    let mut pointing = None;
    let point_now = pinned_point().or_else(|| c.point.map(|(p, at)| (p, now.saturating_duration_since(at).as_secs_f32())));
    if let Some((target, t)) = point_now {
        let hold = c.bubble.as_ref().map_or(3.0, |(w, _)| bubble_for(w));
        if t < hold {
            let ease = |k: f32| k * k * (3.0 - 2.0 * k);
            pose.tap = ease((t / 0.25).min(1.0).min((hold - t) / 0.3).clamp(0.0, 1.0));
            pose.jab = if t < 0.9 { 0.6 * (std::f32::consts::TAU * 2.0 * t / 0.9).sin().max(0.0) } else { 0.0 };
            pose.gaze = Some(target);
            pose.aim = Some(target);
            // Pulsing for as long as it points (Fable's review: 1.5 s,
            // small, gone while the paw was still up).
            ring = Some((target, (t % 0.9) / 0.9));
            pointing = Some(target);
        }
    }
    if let Some((target, t)) = pinned_tap() {
        pose.tap = 1.0;
        pose.jab = (std::f32::consts::TAU * 2.0 * t / TAP).sin().max(0.0);
        pose.gaze = None;
        ring = Some((target, (t / (TAP + 0.4)).min(1.0)));
    }
    if let Some(v) = c.visit.as_ref().filter(|_| pinned_tap().is_none()) {
        if let (_, _, _, _, Some(t)) = v.at(now.saturating_duration_since(v.start).as_secs_f32(), visit_scale()) {
            let ease = |k: f32| k * k * (3.0 - 2.0 * k);
            pose.tap = ease((t / 0.25).min(1.0).min((v.stay - t) / 0.3).clamp(0.0, 1.0));
            pose.jab = if t < TAP { (std::f32::consts::TAU * 2.0 * t / TAP).sin().max(0.0) } else { 0.0 };
            pose.gaze = None;
            if t < TAP + 0.4 {
                ring = Some((v.target, t / (TAP + 0.4)));
            }
        }
    }
    let kind = pinned_kind().unwrap_or(state.cat_kind);
    let leap_ends = pinned_leap().or_else(|| c.leap.map(|l| (l, now.saturating_duration_since(l.start).as_secs_f32()))).map(|(l, t)| (l.from, l.to, (t / l.secs()).clamp(0.0, 1.0), CROUCH / l.secs(), (CROUCH + l.fly) / l.secs()));
    let cat: Element<'a, Message> = canvas::Canvas::new(Roamer { spot, held_at: c.held, pose, pop, bubble, scale: state.ui_scale, follow, glance, kind, heart: petted, menu_open: c.menu.is_some(), ring, pointing, claw_side, leap_ends, figure: state.figure.clone() })
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
    // A capture's pinned menu opens beside its pinned cat.
    let menu = c.menu.or_else(|| {
        let k = cat_scale(state.ui_scale);
        std::env::var_os("AUDRA_CAT_MENU").and(pinned_at()).map(|p| cat_box(p, k).union(&head_box(p, k)))
    });
    match menu {
        Some(at) => iced::widget::stack(vec![cat, menu_layer(state, at)]).width(Length::Fill).height(Length::Fill).into(),
        None => cat,
    }
}

/// A capture's jump (`AUDRA_CAT_LEAP`: "x0,y0,x1,y1,seconds" in) and point
/// (`AUDRA_CAT_POINT`: "x,y,seconds" in) at a spot.
fn pinned_leap() -> Option<(Leap, f32)> {
    static PIN: OnceLock<Option<(Point, Point, f32)>> = OnceLock::new();
    let (from, to, t) = (*PIN.get_or_init(|| {
        let n: Vec<f32> = std::env::var("AUDRA_CAT_LEAP").ok()?.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        (n.len() == 5).then(|| (Point::new(n[0], n[1]), Point::new(n[2], n[3]), n[4]))
    }))?;
    let fly = (0.42 + from.distance(to) / (1500.0 * 1.74)).clamp(0.45, 1.0);
    Some((Leap { from, to, perch: 0, x: 0.5, start: Instant::now(), fly }, t))
}

fn pinned_point() -> Option<(Point, f32)> {
    static PIN: OnceLock<Option<(Point, f32)>> = OnceLock::new();
    *PIN.get_or_init(|| {
        let n: Vec<f32> = std::env::var("AUDRA_CAT_POINT").ok()?.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        (n.len() == 3).then(|| (Point::new(n[0], n[1]), n[2]))
    })
}

/// A capture's scratch at the panel on its left (`AUDRA_CAT_CLAW`).
fn pinned_claw() -> bool {
    static PIN: OnceLock<bool> = OnceLock::new();
    *PIN.get_or_init(|| std::env::var_os("AUDRA_CAT_CLAW").is_some())
}

/// A capture's cat on the ground at x, 0 to 1 (`AUDRA_CAT_GROUND`).
fn pinned_ground() -> Option<f32> {
    static PIN: OnceLock<Option<f32>> = OnceLock::new();
    *PIN.get_or_init(|| std::env::var("AUDRA_CAT_GROUND").ok()?.trim().parse().ok())
}

/// A capture's tap (`AUDRA_CAT_TAP`: "x,y,seconds" into the tap) at a
/// spot in the window.
fn pinned_tap() -> Option<(Point, f32)> {
    static PIN: OnceLock<Option<(Point, f32)>> = OnceLock::new();
    *PIN.get_or_init(|| {
        let v = std::env::var("AUDRA_CAT_TAP").ok()?;
        let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        (n.len() == 3).then(|| (Point::new(n[0], n[1]), n[2]))
    })
}

/// A capture's pinned pet (`AUDRA_CAT_PET`, seconds since) and cat
/// (`AUDRA_CAT_KIND`: boy, girl or neither).
fn pinned_pet() -> Option<f32> {
    static PIN: OnceLock<Option<f32>> = OnceLock::new();
    *PIN.get_or_init(|| std::env::var("AUDRA_CAT_PET").ok()?.trim().parse().ok())
}

fn pinned_kind() -> Option<CatKind> {
    static PIN: OnceLock<Option<CatKind>> = OnceLock::new();
    *PIN.get_or_init(|| std::env::var("AUDRA_CAT_KIND").ok().map(|k| CatKind::from_key(k.trim())))
}

/// Something it does now and then by itself (the owner, 2026-11-29: "the
/// cat should stretch and scratch too").
#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Stretch,
    /// It licks a front paw and wipes it over its ear (the owner: "the cat
    /// should stretch and scratch too"; "The arms appear strange when it
    /// touches itself to clean itself": a soft paw on a short forearm now).
    Groom,
    /// It looks one way and the other, ears turning (the owner: "Its to
    /// repeative").
    LookAround,
    /// It lies down on its speaker for a while, paws tucked, eyes heavy.
    Loaf,
    /// It crouches low on its speaker, eyes wide and tail twitching, then
    /// hops up and lands back on it (the owner's pick, 2026-11-30:
    /// livelier hops where a page has room for it in one place only).
    Pounce,
}

impl Act {
    /// How long it lasts, in seconds.
    fn secs(self) -> f32 {
        match self {
            Act::Stretch => STRETCH,
            Act::Groom => GROOM,
            Act::LookAround => LOOK_AROUND,
            Act::Loaf => LOAF,
            Act::Pounce => POUNCE,
        }
    }
}

/// How long each lasts, in seconds, and how often one comes (a random
/// gap between these, while it's awake and easy).
const STRETCH: f32 = 2.2;
const GROOM: f32 = 3.0;
const LOOK_AROUND: f32 = 2.6;
const LOAF: f32 = 9.0;
const POUNCE: f32 = 1.6;
const ACT_EVERY: (f32, f32) = (18.0, 55.0);

/// The next thing it does by itself: by chance, weighted, never the one it
/// did last.
fn pick_act(last: Option<Act>, r: f32) -> Act {
    let all = [(Act::LookAround, 0.28), (Act::Stretch, 0.18), (Act::Groom, 0.18), (Act::Loaf, 0.18), (Act::Pounce, 0.18)];
    let open: Vec<(Act, f32)> = all.into_iter().filter(|(a, _)| Some(*a) != last).collect();
    let total: f32 = open.iter().map(|(_, w)| w).sum();
    let mut x = r.clamp(0.0, 0.9999) * total;
    for (a, w) in &open {
        if x < *w {
            return *a;
        }
        x -= w;
    }
    open[0].0
}

/// A capture's pinned act (`AUDRA_CAT_ACT`: "stretch" or "scratch", with
/// its seconds after a comma, e.g. "scratch,0.6").
/// The lean drawn: a rub's turned to the side of its panel (`dir`, 0 with
/// no panel beside it); an act's own lean (the pounce's rock) as it is.
fn lean_on_side(rub_lean: f32, act_lean: Option<f32>, dir: f32) -> f32 {
    act_lean.unwrap_or(rub_lean * dir)
}

fn pinned_act() -> Option<(Act, f32)> {
    static PIN: OnceLock<Option<(Act, f32)>> = OnceLock::new();
    *PIN.get_or_init(|| {
        let v = std::env::var("AUDRA_CAT_ACT").ok()?;
        let mut it = v.split(',');
        let act = match it.next()?.trim() {
            "stretch" => Act::Stretch,
            "groom" | "scratch" => Act::Groom,
            "look" => Act::LookAround,
            "loaf" => Act::Loaf,
            "pounce" => Act::Pounce,
            _ => return None,
        };
        Some((act, it.next().and_then(|t| t.trim().parse().ok()).unwrap_or(0.5)))
    })
}

/// What the helper is called: "the cat", or a figure of the user's own by
/// its name ("Bolt"), with a capital to start a sentence.
pub fn helper_name(state: &TuxMix, capital: bool) -> String {
    match &state.figure {
        Some(f) => f.name.clone(),
        None if capital => "The cat".into(),
        None => "the cat".into(),
    }
}

/// A cat's own sound (its purr), or a figure's: a chirp (the owner,
/// 2026-11-30: "it wont always be a cat").
fn cat_or_figure(state: &TuxMix, cat: crate::sounds::Sound) -> crate::sounds::Sound {
    if state.figure.is_some() { crate::sounds::Sound::Chirp } else { cat }
}

/// How long a pet shows: the squint, the smile and the heart.
const PET: f32 = 1.6;

/// The cat's menu, opened by a right-click on it, beside where it was
/// clicked and kept inside the window. A press anywhere else closes it
/// (and goes no further, as a menu's does).
fn menu_layer<'a>(state: &TuxMix, cat: Rectangle) -> Element<'a, Message> {
    use iced::widget::{button, column, container, mouse_area, opaque, text};
    let ui = state.ui_scale;
    let c = &state.cat;
    let item = |label: &str, pick: CatPick| {
        button(text(label.to_string()).size(crate::theme::TEXT_SM * ui))
            .width(Length::Fill)
            .padding([4.0 * ui, 10.0 * ui])
            .style(crate::theme::ghost_button)
            .on_press(Message::CatPick(pick))
    };
    let item_msg = |label: &str, msg: Message| {
        button(text(label.to_string()).size(crate::theme::TEXT_SM * ui))
            .width(Length::Fill)
            .padding([4.0 * ui, 10.0 * ui])
            .style(crate::theme::ghost_button)
            .on_press(msg)
    };
    // As it looks: asleep only when it's drawn asleep (Fable's review: on
    // air or unplugged a napping cat looks awake, and "Wake up" misled).
    let asleep = matches!(held_mood(state, Instant::now()), Mood::Dozing);
    let cells: Vec<(&'static str, bool, Option<Message>)> = [CatKind::Boy, CatKind::Girl, CatKind::Neither]
        .into_iter()
        .map(|k| (k.label(), state.cat_kind == k, Some(Message::CatPick(CatPick::Kind(k)))))
        .collect();
    let back = || item("\u{2039} Back", CatPick::Page(MenuPage::Main));
    let menu = match c.page {
        MenuPage::Main => column![
            item("Say something", CatPick::Talk),
            item("A tip", CatPick::Tip),
            item("My badges", CatPick::Badges),
            if asleep { item("Wake up", CatPick::Wake) } else { item("Take a nap", CatPick::Nap) },
            if c.staying { item("Wander about", CatPick::Wander) } else { item("Stay here", CatPick::Stay) },
        ]
        // The same segmented track as Audra settings' "Your cat" (not for a
        // figure of the user's own: it would change nothing).
        .push(state.figure.is_none().then(|| container(crate::sidebar::segmented(&cells, ui)).padding([3.0 * ui, 4.0 * ui])))
        .push(item("Change helper \u{203a}", CatPick::Page(MenuPage::Helpers)))
        // The cat's own animations: a figure has only its few poses.
        .push(state.figure.is_none().then(|| item("Tricks \u{203a}", CatPick::Page(MenuPage::Tricks))))
        .push(item(&format!("Hide {}", helper_name(state, false)), CatPick::Hide)),
        MenuPage::Helpers => {
            // Lit as drawn: the cat while a chosen figure can't be shown.
            let pick = |label: String, lit: bool, msg: Message| {
                button(text(if lit { format!("\u{2713} {label}") } else { format!("   {label}") }).size(crate::theme::TEXT_SM * ui))
                    .width(Length::Fill)
                    .padding([4.0 * ui, 10.0 * ui])
                    .style(crate::theme::ghost_button)
                    .on_press(msg)
            };
            let mut col = column![back(), pick("The cat".into(), state.figure.is_none(), Message::SetHelperFigure(None))];
            for (id, f) in &state.figures_found {
                if let Ok(name) = f {
                    col = col.push(pick(name.clone(), state.figure.is_some() && state.helper_figure.as_ref() == Some(id), Message::SetHelperFigure(Some(id.clone()))));
                }
            }
            // The built-in ones not added yet, one press each.
            for ex in crate::figure::Example::ALL {
                let added = state.figures_found.iter().any(|(id, f)| f.is_ok() && (id == ex.folder() || id.strip_prefix(ex.folder()).is_some_and(|r| r.starts_with('-'))));
                if !added {
                    col = col.push(pick(ex.label().into(), false, Message::FigureTryExample(ex)));
                }
            }
            col.push(item_msg("   Add your own\u{2026}", Message::FigureAdd))
        }
        MenuPage::Tricks => {
            let mut col = column![back()];
            for pair in Show::ALL.chunks(2) {
                let mut r = iced::widget::row![].spacing(1.0 * ui);
                for &sh in pair {
                    r = r.push(item(sh.label(), CatPick::Show(sh)));
                }
                col = col.push(r);
            }
            col
        }
    }
    .spacing(1.0 * ui)
    .width(Length::Fixed(MENU_W * ui));
    // Presses on the card's own padding stay on it (they closed it).
    let card = opaque(container(menu).padding(4.0 * ui).style(crate::theme::floating_card));
    // Beside the cat, not over it: right of it where there's room, else
    // left of it (Fable's review: 12 px from the click it hid the cat's
    // half, and flipped over its face at the right edge).
    let (w, h) = state.window_size.unwrap_or((1280.0, 725.0));
    // Its height as the page has rows (the helpers page grows a row a
    // figure; Fable's review: placed by a fixed height it ran off the foot).
    let rows = match c.page {
        MenuPage::Main => 9.0,
        MenuPage::Helpers => 5.0 + state.figures_found.len() as f32,
        MenuPage::Tricks => 8.0,
    };
    let (mw, mh) = (MENU_W * ui + 8.0 * ui, (rows * MENU_ROW + 8.0).max(MENU_H) * ui);
    let gap = 8.0 * ui;
    let right = cat.x + cat.width + gap;
    let x = if right + mw <= w - 8.0 { right } else { (cat.x - gap - mw).max(8.0) };
    let y = (cat.y + cat.height / 2.0 - mh / 2.0).clamp(8.0, (h - mh - 8.0).max(8.0));
    mouse_area(container(card).padding(iced::Padding { top: y, left: x, right: 0.0, bottom: 0.0 }).width(Length::Fill).height(Length::Fill))
        .on_press(Message::CatMenuClose)
        // Right presses go on to the cat under it: on the cat the menu
        // opens there again, elsewhere the cat closes it (the owner: "Right
        // click only works once": this layer took the second one).
        .on_scroll(|_| Message::CatMenuClose)
        .into()
}

/// The menu's width and about its height, at scale 1.
const MENU_W: f32 = 190.0;
const MENU_H: f32 = 120.0;
/// One row of the menu, about, at scale 1.
const MENU_ROW: f32 = 26.0;

/// The cat as the control socket reports it (`audra_cat_state`, for
/// testing its interactions; the owner, 2026-11-30: "we might need a mcp
/// layer added to test the cat different interactions and screenshots").
pub fn report(state: &TuxMix) -> serde_json::Value {
    let now = Instant::now();
    let c = &state.cat;
    let s = cat_scale(state.ui_scale);
    let here = perches(state);
    let feet = c.perch.and_then(|p| here.iter().find(|(id, _)| *id == p)).map(|(id, r)| feet_on(*id, *r, c.x, s));
    serde_json::json!({
        "shown": state.helper_cat,
        "kind": state.cat_kind.key(),
        "scale": s,
        "big": s > state.ui_scale * 1.01,
        "perch": c.perch,
        "x": c.x,
        "feet": feet.map(|p| [p.x, p.y]),
        "spots": here.iter().map(|(id, r)| serde_json::json!({"id": id, "x": r.x, "y": r.y, "w": r.width, "h": r.height})).collect::<Vec<_>>(),
        "mood": format!("{:?}", mood(state, now)),
        "held_mood": format!("{:?}", held_mood(state, now)),
        "act": c.act.map(|(a, at)| serde_json::json!({"act": format!("{a:?}"), "for_s": now.saturating_duration_since(at).as_secs_f32()})),
        "walking": c.walk.is_some(),
        "jumping": c.leap.is_some(),
        "pointing": c.point.map(|(p, _)| [p.x, p.y]),
        "menu_open": c.menu.is_some(),
        "saying": c.bubble.as_ref().map(|(w, _)| w.clone()),
        "napping": c.napping,
        "staying": c.staying,
        "dropped": c.dropped.map(|(p, _)| [p.x, p.y]),
    })
}

/// One of the cat's interactions by name, as the pointer or its menu would
/// do it: the message to send, or why not.
pub fn action(state: &TuxMix, name: &str) -> Result<Message, String> {
    let pick = |p: CatPick| Ok(Message::CatPick(p));
    match name {
        "pet" => Ok(Message::CatPoke),
        "menu" => {
            let s = cat_scale(state.ui_scale);
            let here = perches(state);
            let feet = state
                .cat
                .perch
                .and_then(|p| here.iter().find(|(id, _)| *id == p))
                .map(|(id, r)| feet_on(*id, *r, state.cat.x, s))
                .or(state.cat.dropped.map(|(p, _)| p))
                .ok_or("the cat isn't anywhere to right-click")?;
            Ok(Message::CatMenu(cat_box(feet, s).union(&head_box(feet, s))))
        }
        "close" => Ok(Message::CatMenuClose),
        "talk" => pick(CatPick::Talk),
        "tip" => pick(CatPick::Tip),
        "badges" => pick(CatPick::Badges),
        "nap" => pick(CatPick::Nap),
        "wake" => pick(CatPick::Wake),
        "stay" => pick(CatPick::Stay),
        "wander" => pick(CatPick::Wander),
        "hide" => pick(CatPick::Hide),
        "boy" => pick(CatPick::Kind(CatKind::Boy)),
        "girl" => pick(CatPick::Kind(CatKind::Girl)),
        "neither" => pick(CatPick::Kind(CatKind::Neither)),
        "show" => Ok(Message::SetHelperCat(true)),
        "tricks" => pick(CatPick::Page(MenuPage::Tricks)),
        "helpers" => pick(CatPick::Page(MenuPage::Helpers)),
        n if Show::ALL.iter().any(|s| s.label().eq_ignore_ascii_case(n)) => {
            pick(CatPick::Show(*Show::ALL.iter().find(|s| s.label().eq_ignore_ascii_case(n)).unwrap()))
        }
        _ => Err(format!("no cat action {name}: pet, menu, close, talk, tip, badges, nap, wake, stay, wander, hide, boy, girl, neither, show, jump, tricks, helpers, or a trick by its name")),
    }
}

/// A fader or pan of strip `cid` moved by hand: it notices, as it does a
/// mute or solo (Fable's review: only those and the gain wheel counted).
pub fn strip_touched(state: &mut TuxMix, cid: ChannelId) {
    if !state.from_remote {
        state.cat.touched = Some((cid, Instant::now()));
    }
}

/// Makes it jump to another spot now (the control socket's "jump").
pub fn jump_now(state: &mut TuxMix) -> Result<(), String> {
    let c = &state.cat;
    if !state.helper_cat || !state.animations || c.held.is_some() || c.dropped.is_some() || c.napping || c.staying {
        return Err("not now: hidden, Animations off, held, dropped, napping or told to stay".into());
    }
    let now = Instant::now();
    let s = cat_scale(state.ui_scale);
    let here = perches(state);
    let cur = state.cat.perch.filter(|p| here.iter().any(|(id, _)| id == p)).ok_or("the cat isn't on a spot")?;
    let next = here.iter().map(|(id, _)| *id).find(|id| *id != cur).unwrap_or(cur);
    let x = if next == cur { if state.cat.x < 0.5 { 0.8 } else { 0.2 } } else { 0.5 };
    let leap = leap_between(&here, s, Some(cur), state.cat.x, next, x, now).ok_or("nowhere to jump to")?;
    state.cat.walk = None;
    state.cat.leap = Some(leap);
    Ok(())
}

/// Whether its menu is open (Escape closes it first).
pub fn menu_open(state: &TuxMix) -> bool {
    state.cat.menu.is_some()
}

pub fn close_menu(state: &mut TuxMix) {
    state.cat.menu = None;
}

/// Where the cat is drawn at `now`, and how far it has grown (0 to 1).
fn spot_and_size(c: &CatState, now: Instant) -> (Spot, f32) {
    // Captures: on the ground at x (`AUDRA_CAT_GROUND`), or tapping a spot
    // (`AUDRA_CAT_TAP`).
    if let Some(x) = pinned_ground() {
        return (Spot::Perch { id: Some(PERCH_GROUND), x, walk: None, edge: None }, 1.0);
    }
    if let Some((target, _)) = pinned_tap() {
        let u = PIN_SCALE.with(std::cell::Cell::get) * SIZE * 0.78;
        return (Spot::Visit { at: Point::new(target.x - 25.0 * u, target.y + 28.0 * u), walking: false, mirror: false, step: 0.0 }, 1.0);
    }
    if let Some(v) = &c.visit {
        let (at, walking, mirror, step, _) = v.at(now.saturating_duration_since(v.start).as_secs_f32(), visit_scale());
        return (Spot::Visit { at, walking, mirror, step }, 1.0);
    }
    if let Some((l, t)) = pinned_leap() {
        let (at, _, _) = l.at(t, visit_scale_or(&l));
        return (Spot::Leap { at, mirror: l.to.x < l.from.x }, 1.0);
    }
    if let Some(l) = &c.leap {
        let (at, _, _) = l.at(now.saturating_duration_since(l.start).as_secs_f32(), visit_scale_or(l));
        return (Spot::Leap { at, mirror: l.to.x < l.from.x }, 1.0);
    }
    let spot = if let Some(at) = pinned_at().or(c.held).or(c.dropped.map(|d| d.0)) {
        Spot::At(at)
    } else {
        let walk = c.walk.filter(|w| now >= w.2).map(|(from, to, start, pace)| (from, to, now.saturating_duration_since(start).as_secs_f32(), pace));
        match walk {
            Some((from, to, secs, pace)) => Spot::Perch { id: c.perch, x: from, walk: Some((to, secs, pace)), edge: None },
            None => Spot::Perch { id: c.perch, x: if pinned_edge().is_some() { 1.0 } else { c.x }, walk: None, edge: edge_now(c, now) },
        }
    };
    let age = |at: Option<Instant>| at.map(|at| now.saturating_duration_since(at).as_secs_f32());
    // Popping up grows it from its feet; going off the end shrinks it
    // back, the one played backwards; coming in over an end it grows as it
    // walks in. Gently at both ends: the app draws the cat 20 to 30 times
    // a second, so it's about 8% of its size or less in the last frame
    // before it goes or the first as it comes (Fable's review: with a
    // steep end it vanished from about a quarter).
    let ease = |k: f32| {
        let k = k.clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    };
    let pop = match edge_now(c, now) {
        Some(e) if pinned_at().is_none() && c.held.is_none() && c.dropped.is_none() => 1.0 - ease(e.past),
        _ => age(c.popped).map_or(1.0, |a| ease(a / POP)),
    };
    (spot, pop)
}

/// Where it is over its perch's end, when it is: going off it to another
/// perch, or coming in over it from one (the EXIT before its walk in), or
/// pinned for a capture at the right end of the first perch.
fn edge_now(c: &CatState, now: Instant) -> Option<Edge> {
    let k = |at: Instant| (now.saturating_duration_since(at).as_secs_f32() / EXIT).clamp(0.0, 1.0);
    if let Some(e) = pinned_edge() {
        return Some(e);
    }
    if let Some((at, step)) = c.gone {
        let k = k(at);
        return Some(Edge { past: k, inward: false, step: step + k * EXIT * STEP_RATE });
    }
    match (c.popped, c.walk) {
        (Some(at), Some((_, _, start, Pace::In))) if now < start => {
            let k = k(at);
            Some(Edge { past: 1.0 - k, inward: true, step: k * EXIT * STEP_RATE })
        }
        _ => None,
    }
}

/// A capture's cat pinned over the right end of the first perch:
/// `AUDRA_CAT_GONE="k"` going off it (k of the way), `AUDRA_CAT_IN="k"`
/// coming in.
fn pinned_edge() -> Option<Edge> {
    static PIN: OnceLock<Option<Edge>> = OnceLock::new();
    *PIN.get_or_init(|| {
        let k = |name: &str| std::env::var(name).ok()?.trim().parse::<f32>().ok();
        k("AUDRA_CAT_GONE").map(|k| Edge { past: k, inward: false, step: 0.0 }).or_else(|| k("AUDRA_CAT_IN").map(|k| Edge { past: 1.0 - k, inward: true, step: 0.0 }))
    })
}

/// A capture's cat pinned in window pixels (`AUDRA_CAT_AT="x,y"`: where
/// its feet stand), for the pass-through test and pictures.
fn pinned_at() -> Option<Point> {
    static PIN: OnceLock<Option<Point>> = OnceLock::new();
    *PIN.get_or_init(|| {
        let v = std::env::var("AUDRA_CAT_AT").ok()?;
        let mut it = v.split(',').map(|p| p.trim().parse::<f32>().ok());
        Some(Point::new(it.next()??, it.next()??))
    })
}

/// A capture's pointer for the cat to look at (`AUDRA_CAT_LOOK="x,y"`, in
/// window pixels).
fn pinned_look() -> Option<Point> {
    static PIN: OnceLock<Option<Point>> = OnceLock::new();
    *PIN.get_or_init(|| {
        let v = std::env::var("AUDRA_CAT_LOOK").ok()?;
        let mut it = v.split(',').map(|p| p.trim().parse::<f32>().ok());
        Some(Point::new(it.next()??, it.next()??))
    })
}

/// A capture's pinned cat walking (`AUDRA_CAT_AT="x,y,1"`).
fn pinned_walking() -> bool {
    std::env::var("AUDRA_CAT_AT").ok().and_then(|v| v.split(',').nth(2).map(|w| matches!(w.trim(), "1" | "-1"))).unwrap_or(false)
}

/// Walking to the left (`AUDRA_CAT_AT="x,y,-1"`).
fn pinned_walk_left() -> bool {
    std::env::var("AUDRA_CAT_AT").ok().and_then(|v| v.split(',').nth(2).map(|w| w.trim() == "-1")).unwrap_or(false)
}

/// A capture's pinned words in its bubble (`AUDRA_CAT_SAY`), said for a
/// second so its mouth is open.
fn pinned_say() -> Option<String> {
    std::env::var("AUDRA_CAT_SAY").ok().filter(|w| !w.is_empty())
}

/// A capture's strip for the cat to glance at (`AUDRA_CAT_GLANCE`: in1,
/// pb3, out2, counting from 1).
fn pinned_glance() -> Option<ChannelId> {
    static PIN: OnceLock<Option<ChannelId>> = OnceLock::new();
    *PIN.get_or_init(|| {
        let v = std::env::var("AUDRA_CAT_GLANCE").ok()?;
        let v = v.trim();
        let (kind, n) = v.split_at(v.find(|c: char| c.is_ascii_digit())?);
        let i = n.parse::<usize>().ok()?.checked_sub(1)?;
        Some(match kind {
            "in" => ChannelId::Input(i),
            "pb" => ChannelId::Playback(i),
            "out" => ChannelId::Output(i),
            _ => return None,
        })
    })
}

/// A capture's pinned clock (`AUDRA_CAT="t"`, seconds), for its blinks.
fn pinned_clock() -> Option<f32> {
    static PIN: OnceLock<Option<f32>> = OnceLock::new();
    *PIN.get_or_init(|| std::env::var("AUDRA_CAT").ok()?.split(',').next()?.trim().parse().ok())
}

struct Roamer {
    spot: Spot,
    /// Where it was last held (a release outside the window lands there).
    held_at: Option<Point>,
    pose: Pose,
    /// How far it has popped up, 0 to 1.
    pop: f32,
    /// What it's saying, and for how long.
    bubble: Option<(String, f32)>,
    /// The window's zoom (the cat's own scale is `s`).
    scale: f32,
    /// Whether its eyes follow the pointer: not with Animations off or in
    /// a capture (unless one pins where it looks, `AUDRA_CAT_LOOK`).
    follow: bool,
    /// A strip that just changed, on screen: it looks there for a moment,
    /// before the pointer.
    glance: Option<Point>,
    /// Which cat: a collar and bell, a bow, or plain.
    kind: CatKind,
    /// Petted this long ago (seconds): a heart floats up.
    heart: Option<f32>,
    /// Its menu is open: a right press elsewhere closes it.
    menu_open: bool,
    /// Where it taps a control for a tip, and how far the ring has spread
    /// (0 to 1).
    ring: Option<(Point, f32)>,
    /// A control it points at: it faces that way.
    pointing: Option<Point>,
    /// Scratching the panel on this side (-1 left, 1 right): its paw there.
    claw_side: Option<f32>,
    /// A jump under way: where it took off and lands, how far through it
    /// is (0 to 1), and where its crouch ends and its landing starts (the
    /// same scale), for its speaker fading out and in there.
    leap_ends: Option<(Point, Point, f32, f32, f32)>,
    /// A figure of the user's own, drawn instead of the cat
    /// (`docs/custom-figures.md`).
    figure: Option<std::sync::Arc<crate::figure::Figure>>,
}

/// The cat's body and its speaker, the lower 34 px above its feet: this
/// always catches the pointer. Its head (`head_box`) catches too, unless it
/// stands over controls (`Roamer::head_over_keys`, `Roamer::catch_box`).
fn cat_box(feet: Point, s: f32) -> Rectangle {
    Rectangle { x: feet.x - 22.0 * s, y: feet.y - 34.0 * s, width: 44.0 * s, height: 36.0 * s }
}

/// Its head and ears above its body (`cat_box`), sitting on its speaker:
/// on a heading it can stand over the controls above.
fn head_box(feet: Point, s: f32) -> Rectangle {
    Rectangle { x: feet.x - 20.0 * s, y: feet.y - 72.0 * s, width: 40.0 * s, height: 38.0 * s }
}

/// The pointer's hold on the cat: where it was pressed, and whether it has
/// moved far enough to be a drag.
#[derive(Default)]
pub struct Hold {
    from: Option<Point>,
    dragged: bool,
    /// The look last drawn (`look_key`): a redraw is asked for only when
    /// the pointer changes it.
    seen: Option<[i32; 5]>,
    /// The pointer is on its head (`head_box`), as last told the app
    /// (`Message::CatHead`).
    on_head: bool,
}

impl Roamer {
    /// The cat's own scale (`cat_scale`), worked out when it's drawn or
    /// asked: after the frame's perches are marked, so it's big from the
    /// first frame where there's floor for it (a capture builds the view
    /// before anything is drawn, and had it small on the top bar).
    fn s(&self) -> f32 {
        cat_scale(self.scale)
    }

    /// Whether the pointer at `p` is on or near the bubble: within 8
    /// points to come over it, 14 to stay (no flicker at its edge).
    fn over_bubble(&self, feet: Point, p: Point, size: Size, was_over: bool) -> bool {
        self.bubble.as_ref().is_some_and(|(words, _)| {
            let (r, ..) = bubble_layout(feet, words, self.s(), self.scale, size);
            let m = if was_over { 14.0 } else { 8.0 } * self.s();
            Rectangle { x: r.x - m, y: r.y - m, width: r.width + 2.0 * m, height: r.height + 2.0 * m }.contains(p)
        })
    }
}

impl Roamer {
    /// Whether a press can catch it: not while it's over its perch's end
    /// (Fable's review: its full-size box slid past the end onto the Rec
    /// key or a heading's fold press while it shrank).
    fn catchable(&self) -> bool {
        if matches!(self.spot, Spot::Perch { edge: Some(_), .. } | Spot::Visit { .. } | Spot::Leap { .. }) {
            return false;
        }
        // On the walkway, only where it's solid (over empty space).
        !self.on_ground() || self.spot.feet(self.s(), self.scale).is_some_and(|(feet, ..)| !self.over_controls(feet))
    }

    /// Whether, on its walkway or on a visit, its body is over something
    /// busy (`busy_areas`): it's see-through there, and clicks go through.
    fn over_controls(&self, feet: Point) -> bool {
        let roaming = matches!(self.spot, Spot::Visit { .. }) || self.on_ground();
        roaming && {
            // Side on its head and tail reach a little further.
            let me = cat_box(feet, self.s()).union(&head_box(feet, self.s()));
            let me = Rectangle { x: me.x - 6.0 * self.s(), width: me.width + 12.0 * self.s(), ..me };
            busy_areas().iter().any(|b| b.intersects(&me))
        }
    }

    /// Whether it's on the ground, over controls (see-through, and clicks
    /// go through it).
    fn on_ground(&self) -> bool {
        match self.spot {
            Spot::Perch { id, .. } => {
                let here = usable(self.s(), self.scale);
                id.and_then(|p| here.iter().find(|(i, _)| *i == p)).or(here.first()).is_some_and(|(i, _)| *i == PERCH_GROUND)
            }
            Spot::At(_) | Spot::Visit { .. } | Spot::Leap { .. } => false,
        }
    }

    /// Where a press catches it at `feet`: the whole cat, head and ears
    /// too (the owner, 2026-12-09: "helper click box isnt the whole cat").
    /// Only on a perch whose head stands over keys or strips above it (a
    /// heading) does the head let presses through to them (`head_over_keys`).
    /// Dropped or pinned in open space the head always catches (the owner:
    /// dropped beside the Control Room, a press on its head did nothing).
    fn catch_box(&self, feet: Point) -> Rectangle {
        let body = cat_box(feet, self.s());
        match self.spot {
            Spot::Perch { .. } if self.head_over_keys(feet) => body,
            _ => body.union(&head_box(feet, self.s())),
        }
    }

    /// Whether its head, sitting on a perch, stands over something busy
    /// (`busy_areas`: the strips and their Main 1/2 selectors, a folded
    /// row's band, a heading's keys and words, the right-hand column):
    /// there a press on the head goes through to it, and resting the
    /// pointer there shoos it along (`Message::CatHead`). Its own heading
    /// never reaches its head (it sits low in that row), so headings count
    /// too: another row's title above it is a control (Opus's review).
    fn head_over_keys(&self, feet: Point) -> bool {
        let head = head_box(feet, self.s());
        busy_areas().iter().any(|b| b.intersects(&head))
    }
}

impl canvas::Program<Message> for Roamer {
    type State = Hold;

    fn update(&self, hold: &mut Hold, event: &canvas::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Message>> {
        let pos = cursor.position_in(bounds);
        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let (feet, pos) = (self.spot.feet(self.s(), self.scale)?.0, pos?);
                if !self.catchable() || !self.catch_box(feet).contains(pos) {
                    return None;
                }
                *hold = Hold { from: Some(pos), dragged: false, seen: hold.seen, on_head: hold.on_head };
                Some(canvas::Action::capture())
            }
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                // A right-click on it opens its menu (the owner: left and
                // right click do different things).
                let (feet, pos) = (self.spot.feet(self.s(), self.scale)?.0, pos?);
                // A right-click on its body always opens its menu, even where
                // it's see-through and left clicks go through it (Fable's
                // review: on a page with only the walkway it could never be
                // reached).
                let edge = matches!(self.spot, Spot::Perch { edge: Some(_), .. } | Spot::Visit { walking: true, .. });
                if edge || !self.catch_box(feet).contains(pos) {
                    // Elsewhere, with its menu open: the menu closes, and the
                    // press goes no further (as a left press there does).
                    return self.menu_open.then(|| canvas::Action::publish(Message::CatMenuClose).and_capture());
                }
                // Its tail reaches out left of its box: the menu keeps clear
                // of that too (Fable's review).
                let b = self.catch_box(feet);
                let tail = 12.0 * self.s();
                Some(canvas::Action::publish(Message::CatMenu(Rectangle { x: b.x + bounds.x - tail, y: b.y + bounds.y, width: b.width + tail, height: b.height })).and_capture())
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) if hold.from.is_none() => {
                // The eyes follow: redraw when the look the pointer gives
                // changes by a quarter point, never catching the move (the
                // mixer under still gets it). Far off, a sweep barely
                // changes it, so it barely redraws (Fable's review).
                // Sitting on a heading, its head stands over the keys
                // above: the pointer resting there shoos it along the row
                // (`shoo`, on the tick), never catching the move (the
                // review: at 1.15x the head hid keys). Only on a heading
                // (not a dropped or pinned cat), and only with the pointer
                // really on it, not on a panel or dialog above (Fable's
                // review: so the un-landed cursor).
                let on_head = match (self.spot, self.spot.feet(self.s(), self.scale), cursor.position_in(bounds)) {
                    (Spot::Perch { .. }, Some((feet, false, _, _, true)), Some(p)) => head_box(feet, self.s()).contains(p) && self.head_over_keys(feet),
                    _ => false,
                };
                if on_head != hold.on_head {
                    hold.on_head = on_head;
                    return Some(canvas::Action::publish(Message::CatHead(on_head)));
                }
                // The bubble steps aside under the pointer (with
                // Animations off too: it's no motion).
                if !self.follow && self.bubble.is_none() {
                    hold.seen = None;
                    return None;
                }
                let feet = self.spot.feet(self.s(), self.scale)?.0;
                // Its drawn place, hop and all (the bubble rides it).
                let hopped = Point::new(feet.x, feet.y - self.pose.hop * self.s());
                let was_over = hold.seen.is_some_and(|k| k[4] == 1);
                let seen = cursor.land().position_in(bounds).map(|p| {
                    let [a, b, c, d] = if self.follow { look_key(feet, p, self.s()) } else { [0; 4] };
                    [a, b, c, d, i32::from(self.over_bubble(hopped, p, bounds.size(), was_over))]
                });
                (seen != hold.seen).then(|| {
                    hold.seen = seen;
                    canvas::Action::request_redraw()
                })
            }
            canvas::Event::Mouse(mouse::Event::CursorLeft) => {
                if std::mem::take(&mut hold.on_head) {
                    hold.seen = None;
                    return Some(canvas::Action::publish(Message::CatHead(false)));
                }
                hold.seen.take().map(|_| canvas::Action::request_redraw())
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let from = hold.from?;
                let pos = cursor.land().position_in(bounds)?;
                if !hold.dragged && from.distance(pos) < 5.0 * self.s() {
                    return Some(canvas::Action::capture());
                }
                hold.dragged = true;
                // Held by its middle: the feet a little under the pointer.
                Some(canvas::Action::publish(Message::CatDrag(pos.x, pos.y + 18.0 * self.s())).and_capture())
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                hold.from?;
                let dragged = hold.dragged;
                *hold = Hold { seen: hold.seen, ..Hold::default() };
                // A press made just before it went over its perch's end:
                // no poke (Fable's review: the bubble jumped perches).
                if !self.catchable() {
                    return Some(canvas::Action::capture());
                }
                // Let go outside the window: where it was last held.
                let at = cursor.land().position_in(bounds).unwrap_or_else(|| self.held_at.unwrap_or(Point::new(bounds.width / 2.0, bounds.height / 2.0)));
                Some(canvas::Action::publish(if dragged { Message::CatDrop(at.x, at.y + 18.0 * self.s()) } else { Message::CatPoke }).and_capture())
            }
            _ => None,
        }
    }

    fn draw(&self, hold: &Hold, renderer: &Renderer, _theme: &Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        WINDOW.with(|c| c.set(Some(bounds.size())));
        let s = self.s();
        let Some((feet, walking, mirror, step, on_speaker)) = self.spot.feet(s, self.scale) else { return vec![frame.into_geometry()] };
        // Pointing, it looks where it points (Fable's review: its eyes
        // followed the mouse instead).
        let gaze = self.pointing.or_else(pinned_look).or(self.glance).or_else(|| if self.follow { cursor.land().position_in(bounds) } else { None }).filter(|_| !self.pose.doze);
        // Pointing (or scratching) to one side: its paw on that side.
        let mirror = match (self.pointing, self.claw_side) {
            (Some(t), _) if !walking => t.x < feet.x,
            (_, Some(side)) if !walking => side < 0.0,
            _ => mirror,
        };
        let pose = Pose { mirror, step, gaze, ..self.pose };
        let m = SIZE * self.pop.max(0.05);
        let line = Stroke::default().with_color(ink()).with_width(1.4 * s);
        // On the ground along the window's foot it's over controls:
        // see-through (and clicks go through it: `catchable`).
        // Over at a control for a tip, the same (a little more solid while
        // it taps, so the tap reads).
        // Only while it's over something busy: over empty space on its
        // walkway it's solid (the owner: "Switching screens makes the cat
        // transparent").
        let over = self.over_controls(feet);
        let target = match self.spot {
            Spot::Visit { walking: false, .. } if over => 0.6,
            _ if over => GHOST,
            _ => 1.0,
        };
        // Into see-through gradually (a third of a second), back at once: a
        // moment over a control, or the first frame on a new page, never
        // flashes see-through.
        let ghost = fade_ghost(target);
        let mut f = Pen { f: &mut frame, a: ghost };
        let feet = Point::new(feet.x, feet.y - pose.hop * s);
        // Fully shrunk away (the end of going off a perch): no cat, not a
        // dot; its words stay (Fable's review: they blinked).
        if self.pop <= 0.0 {
        } else if let Some(fig) = &self.figure {
            // Someone's own figure: its picture for what the cat is doing.
            let airborne = matches!(self.spot, Spot::Leap { .. }) || self.leap_ends.is_some_and(|(_, _, k, crouch_end, land_start)| k > crouch_end && k < land_start);
            if !airborne {
                ground_shadow(&mut f, Point::new(feet.x, feet.y + pose.hop * s), 30.0 * m * s, s);
            }
            draw_figure(&mut f, fig, figure_pose(airborne, walking, self.heart.is_some(), self.pointing.is_some(), self.bubble.is_some(), pose.doze), feet, s * self.pop.max(0.05), mirror, step, self.follow);
        } else if walking || (self.on_ground() && !on_speaker) {
            // Side on, on four legs that step with the ground it covers;
            // pausing on the walkway it stands so, legs still (Fable's
            // review: it sat down over controls).
            // Jumping: its speaker stays where it took off, fading, and
            // fades in where it lands (Fable's review: it vanished at
            // take-off and snapped back on landing).
            // It crouches on its speaker's top and takes off from there,
            // and lands back on top of it (17 of its units up).
            let mut stand = feet;
            if let Some((from, to, k, crouch_end, land_start)) = self.leap_ends {
                let sm = s * m;
                let ghost = f.a;
                if from.distance(to) < 75.0 * s {
                    // A short hop along one floor (the owner's window gives
                    // 27-60 px ones): one speaker slides along under it
                    // with it, rather than fading out and back almost in
                    // place (Fable's review).
                    let along = ((k - crouch_end) / (land_start - crouch_end).max(0.01)).clamp(0.0, 1.0);
                    let e = along * along * (3.0 - 2.0 * along);
                    let at = Point::new(from.x + (to.x - from.x) * e, from.y + (to.y - from.y) * e);
                    speaker_box(&mut f, Point::new(at.x, at.y - 26.0 * sm), sm, Pose::default(), line, false);
                    stand.y -= 17.0 * sm;
                } else {
                    let gone = 1.0 - ((k - crouch_end) / 0.3).clamp(0.0, 1.0);
                    let back = ((k - (land_start - 0.2)) / 0.2).clamp(0.0, 1.0);
                    for (at, alpha) in [(from, gone), (to, back)] {
                        if alpha > 0.01 {
                            let mut faded = Pen { f: &mut *f.f, a: ghost * alpha };
                            speaker_box(&mut faded, Point::new(at.x, at.y - 26.0 * sm), sm, Pose::default(), line, false);
                        }
                    }
                    stand.y -= 17.0 * sm * gone.max(back);
                }
            }
            // No shadow sailing through the air with it (Fable's review);
            // on the ground, under it.
            let airborne = self.leap_ends.is_some_and(|(_, _, k, crouch_end, land_start)| k > crouch_end && k < land_start);
            if !airborne {
                ground_shadow(&mut f, Point::new(feet.x, feet.y + pose.hop * s), 40.0 * 0.78 * m * s, s);
            }
            cat_side(&mut f, stand, s * m, pose, line, &grey_fur(self.kind), walking);
        } else if !on_speaker {
            let k = 0.78 * m;
            let c = Point::new(feet.x, feet.y - 26.0 * k * s);
            ground_shadow(&mut f, Point::new(feet.x, feet.y + pose.hop * s), 30.0 * k * s, s);
            cat_walking_tail(&mut f, c, s * m, pose);
            cat(&mut f, c, s, k, pose, line, &grey_fur(self.kind), true);
        } else {
            // Sitting on its speaker: the speaker's foot at the feet. A hop
            // lifts the cat only; the speaker stays on the floor (Fable's
            // review: the pounce lifted the box with it, a bounce, not a
            // hop off it).
            let sm = s * m;
            let c = Point::new(feet.x, feet.y - 26.0 * sm);
            let floor = Point::new(c.x, c.y + pose.hop * s);
            ground_shadow(&mut f, Point::new(feet.x, feet.y + pose.hop * s), 40.0 * sm, s);
            speaker_box(&mut f, floor, sm, pose, line, false);
            let up = Point::new(c.x, c.y - 7.0 * sm);
            let at = Point::new(up.x, up.y - 5.0 * sm);
            sitting_tail(&mut f, at, sm * 0.78, pose);
            cat(&mut f, at, sm, 0.78, pose, line, &grey_fur(self.kind), true);
        }
        if let Some((at, k)) = self.ring {
            // A ring spreading from where it points, fading, over a steady
            // mark on the spot, so the place never vanishes between pulses
            // (Fable's review: small, faint and soon gone). Solid, so it
            // shows over the control.
            let accent = crate::theme::accent();
            let r = (10.0 + 24.0 * k) * self.scale;
            f.f.stroke(&Path::circle(at, r), Stroke::default().with_color(Color { a: 0.95 * (1.0 - k).powf(0.7), ..accent }).with_width(3.0 * self.scale));
            f.f.stroke(&Path::circle(at, 8.0 * self.scale), Stroke::default().with_color(Color { a: 0.9, ..accent }).with_width(2.5 * self.scale));
            f.f.fill(&Path::circle(at, 2.5 * self.scale), Color { a: 0.9, ..accent });
        }
        if let Some(a) = self.heart.filter(|_| self.pop > 0.0) {
            // Petted: a heart floats up from its head and fades (still,
            // with Animations off).
            let k = (a / PET).clamp(0.0, 1.0);
            let rise = if self.follow { 22.0 * k } else { 0.0 };
            let at = Point::new(feet.x + 10.0 * s, feet.y - (EARS + 8.0 + rise) * s);
            heart(&mut f, at, 5.0 * s, 1.0 - k * k);
        }
        // The pen's borrow of the frame ends here, its last use (a
        // `drop(f)` did nothing more, and CI's clippy refuses it).
        if let Some((words, _)) = &self.bubble {
            // Faint under the pointer, so what's under it shows, yet
            // still readable (Fable's review). The pointer's state is the
            // one `update` worked out (a capture pins it).
            let over = match pinned_look() {
                Some(p) => self.over_bubble(feet, p, bounds.size(), false),
                None => hold.seen.is_some_and(|k| k[4] == 1) && cursor.land().position_in(bounds).is_some(),
            };
            bubble(&mut frame, feet, words, s, self.scale, bounds.size(), if over { 0.35 } else { 1.0 });
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, hold: &Hold, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if hold.dragged {
            return mouse::Interaction::Grabbing;
        }
        match (self.spot.feet(self.s(), self.scale), cursor.position_in(bounds)) {
            (Some((feet, ..)), Some(pos)) if self.catchable() && self.catch_box(feet).contains(pos) => mouse::Interaction::Grab,
            _ => mouse::Interaction::None,
        }
    }
}

/// Which of a figure's poses fits what the cat is doing, the first that
/// applies: jumping, walking, just petted, pointing at a tip, talking,
/// napping, else sitting.
fn figure_pose(jumping: bool, walking: bool, petted: bool, pointing: bool, talking: bool, napping: bool) -> crate::figure::Pose {
    use crate::figure::Pose;
    [(jumping, Pose::Jump), (walking, Pose::Walk), (petted, Pose::Pet), (pointing, Pose::Point), (talking, Pose::Talk), (napping, Pose::Sleep)]
        .into_iter()
        .find_map(|(yes, pose)| yes.then_some(pose))
        .unwrap_or(Pose::Sit)
}

/// The window's clock for a figure's pictures playing in turn.
fn figure_clock() -> f32 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f32()
}

/// A figure's picture standing at `feet`: as tall as its `height` (120 is
/// the cat's, the height `cat_box` and `head_box` catch), its own feet on
/// the floor, facing left when `mirror`. Walking plays its pictures with
/// the steps; the others play four a second, and stay on the first with
/// Animations off (`moving` false).
fn draw_figure(f: &mut Pen, fig: &crate::figure::Figure, pose: crate::figure::Pose, feet: Point, s: f32, mirror: bool, step: f32, moving: bool) {
    use crate::figure::Pose;
    let frames = fig.frames(pose);
    let n = frames.len().max(1);
    let t = if moving { figure_clock() } else { 0.0 };
    let i = match pose {
        // One round of its walking pictures for each full step cycle.
        Pose::Walk => (step.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU * n as f32) as usize,
        // Sitting, napping (and a missing pose shown as sitting): the
        // first picture held, the others a blink at the end of every
        // four seconds (Fable's review: four a second, Bolt's eyes were
        // shut half the time).
        Pose::Sit | Pose::Sleep => {
            let k = t % 4.0;
            if n > 1 && k > 3.75 { 1 + ((k - 3.75) / 0.25 * (n - 1) as f32) as usize } else { 0 }
        }
        _ if !fig.has(pose) => 0,
        // Talking, pointing, petted, jumping: four a second.
        _ => (t * 4.0) as usize,
    };
    let Some(pic) = frames.get(i % n) else { return };
    let k = fig.height * 0.6 * s / pic.height as f32;
    let (w, h) = (pic.width as f32 * k, pic.height as f32 * k);
    // Facing the other way than its pictures: the mirrored copy, its feet
    // measured from the other side.
    let flip = mirror == fig.faces_right;
    let fx = if flip { pic.width as f32 - fig.feet.0 } else { fig.feet.0 } * k;
    let at = Rectangle { x: feet.x - fx, y: feet.y - fig.feet.1 * k, width: w, height: h };
    let handle = if flip { &pic.flipped } else { &pic.handle };
    f.f.draw_image(at, iced::advanced::image::Image::new(handle.clone()).opacity(f.a));
}

/// The speech bubble beside the cat: its words in lines of at most 34
/// letters, above it, kept inside the window.
/// Where the bubble goes: its box (above the cat, or below it when
/// there's no room), whether it's below, and its lines.
fn bubble_layout(feet: Point, words: &str, s: f32, ui: f32, size: Size) -> (Rectangle, bool, Vec<String>) {
    // Words at the window's zoom (`ui`); only how far above its feet it
    // hangs goes with the cat's size.
    let t = ui;
    let mut lines: Vec<String> = Vec::new();
    for word in words.split_whitespace() {
        match lines.last_mut() {
            Some(l) if l.chars().count() + 1 + word.chars().count() <= 34 => {
                l.push(' ');
                l.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    let lh = theme::TEXT_SM * 1.35 * t;
    let w = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32 * theme::TEXT_SM * 0.55 * t + 20.0 * t;
    let h = lines.len() as f32 * lh + 14.0 * t;
    let mut x = feet.x - w / 2.0;
    x = x.clamp(6.0 * t, (size.width - w - 6.0 * t).max(6.0 * t));
    // Clear of its ears on its speaker (Fable's review: at the big size the
    // card covered them).
    let mut y = feet.y - (EARS + 6.0) * s - h;
    let below = y < 4.0 * t;
    if below {
        y = feet.y + 10.0 * s;
    }
    (Rectangle { x, y, width: w, height: h }, below, lines)
}

/// The bubble drawn, `alpha` faint (0) to full (1).
fn bubble(f: &mut Frame, feet: Point, words: &str, s: f32, ui: f32, size: Size, alpha: f32) {
    let (Rectangle { x, y, width: w, height: h }, below, lines) = bubble_layout(feet, words, s, ui, size);
    let t = ui;
    let lh = theme::TEXT_SM * 1.35 * t;
    let fade = |c: Color| Color { a: c.a * alpha, ..c };
    let card = Path::rounded_rectangle(Point::new(x, y), Size::new(w, h), (8.0 * t).into());
    let tip_x = feet.x.clamp(x + 12.0 * t, x + w - 12.0 * t);
    let tail = Path::new(|b| {
        if below {
            b.move_to(Point::new(tip_x - 6.0 * t, y + 1.0));
            b.line_to(Point::new(tip_x, y - 8.0 * t));
            b.line_to(Point::new(tip_x + 6.0 * t, y + 1.0));
        } else {
            b.move_to(Point::new(tip_x - 6.0 * t, y + h - 1.0));
            b.line_to(Point::new(tip_x, y + h + 8.0 * t));
            b.line_to(Point::new(tip_x + 6.0 * t, y + h - 1.0));
        }
        b.close();
    });
    f.fill(&card, fade(theme::surface()));
    f.fill(&tail, fade(theme::surface()));
    f.stroke(&card, Stroke::default().with_color(fade(theme::tip_card_edge())).with_width(theme::SPLIT_EDGE_W));
    for (i, l) in lines.iter().enumerate() {
        f.fill_text(Text {
            content: l.clone(),
            position: Point::new(x + 10.0 * t, y + 7.0 * t + i as f32 * lh),
            color: fade(theme::text_primary()),
            size: (theme::TEXT_SM * t).into(),
            ..Text::default()
        });
    }
}

/// While its words are new it talks: a soft "mrrp" a word, about six a
/// second, up to seven, on the tick (the owner: "When it talks it makes no
/// sounds"). Quiet on air and with UI sounds off (`sounds::play`).
fn babble(state: &mut TuxMix, now: Instant) {
    // With Animations off its mouth doesn't move: no voice either.
    if still(state) {
        return;
    }
    let Some((words, at)) = state.cat.bubble.clone() else { return };
    let age = now.saturating_duration_since(at).as_secs_f32() - SYLLABLE / 2.0;
    if age < 0.0 {
        return;
    }
    let played = match state.cat.babble {
        Some((t, n)) if t == at => n,
        _ => 0,
    };
    let want = (words.split_whitespace().count().min(9) as f32).min((age / SYLLABLE).floor() + 1.0) as u8;
    if age < TALK - SYLLABLE && played < want {
        if state.ui_sounds {
            // A little offset by the words, so the same tip doesn't always
            // start on the same note.
            let n = played.wrapping_add(words.len() as u8);
            crate::sounds::play(crate::sounds::Sound::Babble(n), state.ui_sound_db - 2.0);
        }
        state.cat.babble = Some((at, played + 1));
    }
}

/// Seconds between its talking syllables: one on each opening of its mouth
/// (`talk_mouth`, |sin 13t|), the first half a syllable in (Fable's review:
/// at 0.17 s they ran ahead of the mouth and stopped halfway).
const SYLLABLE: f32 = std::f32::consts::PI / 13.0;

/// An ear's twitch at clock `t`: once in each 4 to 9 s, one ear or the
/// other, a 0.2 s flick.
fn ear_twitch(t: f32) -> f32 {
    let slot = (t / 6.5).floor();
    let at = slot * 6.5 + 1.0 + 4.0 * hash01(slot as u64 * 7 + 3);
    let side = if hash01(slot as u64 * 13 + 5) < 0.5 { -1.0 } else { 1.0 };
    let a = t - at;
    if (0.0..0.2).contains(&a) {
        side * (std::f32::consts::PI * a / 0.2).sin()
    } else {
        0.0
    }
}

/// When the cat's clock started: its blinks and glances are worked out
/// from the time since, so they need no state of their own.
fn epoch() -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

/// A number from 0 to 1 that looks random but is the same for the same `n`.
fn hash01(n: u64) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    (x % 10_000) as f32 / 10_000.0
}

/// How long a blink keeps the eyes shut.
const BLINK: f32 = 0.18;
/// How long a hop takes when a card comes.
const HOP: f32 = 0.5;

/// Whether the eyes are shut `t` seconds into the cat's clock: one blink
/// somewhere in each 4 s, and now and then a second right after it, each
/// `length` long (a tick's worth when Audra redraws slowly, so it's seen).
pub fn blinking(t: f32, length: f32) -> bool {
    let n = (t / 4.0).floor().max(0.0) as u64;
    let start = n as f32 * 4.0 + 0.4 + 3.0 * hash01(n);
    let shut = |at: f32| t >= at && t < at + length;
    shut(start) || (hash01(n ^ 0x55) < 0.25 && shut(start + 0.32))
}

/// Where the eyes look `t` seconds in: mostly at the bubble, now and then
/// at you, now and then away, a new glance every 3 s.
pub fn glance(t: f32) -> f32 {
    let r = hash01((t / 3.0).floor().max(0.0) as u64 ^ 0xA5A5);
    if r < 0.55 {
        0.6
    } else if r < 0.85 {
        0.0
    } else {
        -0.4
    }
}

/// How long the cat talks when a card comes, in seconds.
const TALK: f32 = 2.4;

/// The mouth while talking, `age` seconds after its card came: syllables
/// about eight a second, fading at the end.
pub fn talk_mouth(age: f32) -> f32 {
    if !(0.0..TALK).contains(&age) {
        return 0.0;
    }
    let syllable = (age * 13.0).sin().abs();
    let fade = ((TALK - age) / 0.4).clamp(0.0, 1.0);
    (0.2 + 0.8 * syllable) * fade
}

/// The mouth singing along with the speakers' level (0 to 1): shut under a
/// quiet level, wide at a loud one.
pub fn sing_mouth(level: f32) -> f32 {
    ((level - 0.12) * 1.8).clamp(0.0, 1.0)
}

/// The hop's height `age` seconds after a card came (points, before scale).
pub fn hop_height(age: f32) -> f32 {
    if (0.0..HOP).contains(&age) {
        3.0 * (std::f32::consts::PI * age / HOP).sin()
    } else {
        0.0
    }
}

/// The pose now: still with Animations off (looking at its bubble).
fn pose_now(state: &TuxMix, now: Instant) -> Pose {
    // A milestone's card: the big smile; a trick just found: a wide one.
    let milestone = state.celebration.as_ref().filter(|_| state.milestone_cards);
    let joy = if milestone.is_some() {
        1.0
    } else if matches!(state.trick_card, Some((crate::tricks::Card::Found(_), _))) {
        0.7
    } else {
        0.35
    };
    let pin = pinned_clock();
    let held = held_mood(state, now);
    let mood = mood(state, now);
    if pin.is_none() && (!state.animations || state.capture_burst_t.is_some() || crate::app::CAPTURE_RUN.load(std::sync::atomic::Ordering::Relaxed)) {
        return moods_on(Pose { look: 0.6, joy, ..Pose::default() }, held, mood, false);
    }
    // In f64, wrapped, so the schedule keeps its precision over days.
    let t = pin.unwrap_or_else(|| (now.saturating_duration_since(epoch()).as_secs_f64() % 100_000.0) as f32);
    // The age of the card shown, for the hop: a milestone's ahead of a
    // trick's, which waits behind it re-stamped (Fable's review).
    let came = milestone.map(|c| c.at).or(state.trick_card.map(|(_, at)| at));
    let hop = came.map_or(0.0, |at| hop_height(now.saturating_duration_since(at).as_secs_f32()));
    let blink_len = BLINK.max(crate::app::tick_interval(state).as_secs_f32());
    let level = speakers_level(state);
    // Lip sync: talking while its card's words are new, else singing along
    // with what the speakers play.
    let age = came.map(|at| now.saturating_duration_since(at).as_secs_f32());
    let talking = age.is_some_and(|a| a < TALK);
    let mouth = match age {
        Some(a) if a < TALK => talk_mouth(a),
        _ => sing_mouth(level),
    };
    // Its tail swishes slowly, with a quicker flick now and then.
    let tail = 0.7 * (t * 1.1).sin() + 0.3 * (t * 3.7).sin() * (t * 0.23).sin().max(0.0);
    // It breathes (about every 3.5 s), and now and then an ear twitches
    // (the owner, 2026-11-29: "Animations feels stiff").
    let breath = (std::f32::consts::TAU * t / 3.5).sin();
    let twitch = ear_twitch(t);
    let pose = Pose { blink: if blinking(t, blink_len) { 1.0 } else { 0.0 }, look: glance(t), joy, hop, pulse: level, mouth, tail, breath, twitch, ..Pose::default() };
    moods_on(pose, held, mood, talking)
}

/// The speakers' level now, 0 to 1: the louder side of Main.
fn speakers_level(state: &TuxMix) -> f32 {
    let main = state.control_room.assign.main;
    let ch = if state.device.outputs_one_per_pair() { main } else { main * 2 };
    let side = |i: usize| state.output_meters.get(i).map_or(0.0, |m| m.frame().value);
    let level = if state.device.outputs_one_per_pair() { side(ch) } else { side(ch).max(side(ch + 1)) };
    level.clamp(0.0, 1.0)
}

/// The sticker rim behind the cat's outline: light on every theme, so its
/// dark outline reads on a dark ground and the rim on a light one (the
/// owner, 2026-11-27: "the contrast is hard to see on all themes").
fn rim() -> Stroke<'static> {
    Stroke::default().with_color(Color { r: 0.98, g: 0.97, b: 0.95, a: 0.95 })
}

/// How the cat's edge is drawn: a capture's pick (`AUDRA_CAT_RIM`:
/// sticker, soft or none), else soft (the owner, 2026-11-28: the white
/// rim "looks a little bit too much like a sticker").
#[derive(Clone, Copy, PartialEq, Debug)]
enum Rim {
    /// A solid light band all round (2026-11-27 to 11-28).
    Sticker,
    /// A faint glow on a dark theme, a faint shadow on a light one,
    /// fading outward, and a shadow on the ground under it.
    Soft,
    /// Its outline alone, and the shadow under it.
    Bare,
}

fn rim_kind() -> Rim {
    static PIN: OnceLock<Rim> = OnceLock::new();
    *PIN.get_or_init(|| match std::env::var("AUDRA_CAT_RIM").ok().as_deref().map(str::trim) {
        Some("sticker") => Rim::Sticker,
        Some("none") => Rim::Bare,
        _ => Rim::Soft,
    })
}

/// The cat's edge round `path` (`base`: the sticker rim's width, joins
/// and caps), drawn before its fill: see `Rim`.
fn halo(f: &mut Pen<'_>, path: &Path, base: Stroke<'static>) {
    halo_by(f, path, base, 1.0);
}

/// `halo`, the soft edge `more` times as strong (the speaker's dark box
/// merged with dark headings at the cat's strength: Fable's review).
fn halo_by(f: &mut Pen<'_>, path: &Path, base: Stroke<'static>, more: f32) {
    match rim_kind() {
        Rim::Sticker => f.stroke(path, base),
        Rim::Soft => {
            // Lit from the ground on a dark theme, shaded on a light one.
            let tint = if theme::is_dark() { Color { r: 0.92, g: 0.90, b: 0.86, a: 1.0 } } else { Color { r: 0.10, g: 0.09, b: 0.12, a: 1.0 } };
            // Light just outside the outline, as light catches fur (only
            // the outer half of each stroke shows): a narrow brighter edge
            // and a wider fainter glow fading out, never a hard band. One
            // faint edge alone left it hard to see on a dark page (the
            // owner, 2026-11-29: "the cat is hard to see and it still looks
            // like a sticker"; the sticker was the 0.1.3 package).
            let a = more * if theme::is_dark() { 0.30 } else { 0.10 };
            f.stroke(path, base.with_width(base.width * 1.5).with_color(Color { a: a * 0.25, ..tint }));
            f.stroke(path, base.with_width(base.width * 0.9).with_color(Color { a: a * 0.45, ..tint }));
            // The narrow pass softer, so no even keyline (Fable's review).
            f.stroke(path, base.with_width(base.width * 0.5).with_color(Color { a: a * 0.6, ..tint }));
        }
        Rim::Bare => {}
    }
}

/// A soft shadow on the ground under the cat, `w` wide at `feet` (not
/// with the sticker rim, which stood it apart from the page).
fn ground_shadow(f: &mut Pen<'_>, feet: Point, w: f32, s: f32) {
    if rim_kind() == Rim::Sticker {
        return;
    }
    let a = if theme::is_dark() { 0.30 } else { 0.16 };
    for (k, step) in [(1.0f32, 0.35f32), (0.75, 0.35), (0.5, 0.3)] {
        f.fill(&ellipse(Point::new(feet.x, feet.y - 0.5 * s), w * 0.5 * k, 2.6 * s * k), Color { r: 0.0, g: 0.0, b: 0.0, a: a * step });
    }
}

fn ink() -> Color {
    // The outline: dark on every theme, over the light sticker rim
    // (`rim`), so the cat reads on any ground.
    Color { r: 0.13, g: 0.12, b: 0.14, a: 0.95 }
}

/// How wide the sticker rim is, all told (it shows outside the outline).
fn rim_w(s: f32) -> f32 {
    5.5 * s
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    Color { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: a.a + (b.a - a.a) * t }
}

const METAL: Color = Color { r: 0.24, g: 0.25, b: 0.28, a: 1.0 };
const SILVER: Color = Color { r: 0.78, g: 0.80, b: 0.83, a: 1.0 };
const PUPIL: Color = Color { r: 0.10, g: 0.09, b: 0.11, a: 1.0 };


/// Two round eyes with a light in each, looking `look`, shut by `blink`.
fn eyes(f: &mut Pen<'_>, left: Point, right: Point, r: f32, pose: Pose, s: f32) {
    for at in [left, right] {
        if pose.happy {
            // Squeezed shut with pleasure: little arches.
            let arch = Path::new(|b| {
                b.move_to(Point::new(at.x - r * 0.9, at.y + r * 0.25));
                b.quadratic_curve_to(Point::new(at.x, at.y - r * 0.85), Point::new(at.x + r * 0.9, at.y + r * 0.25));
            });
            f.stroke(&arch, Stroke::default().with_color(PUPIL).with_width(1.9 * s).with_line_cap(canvas::LineCap::Round));
            continue;
        }
        if pose.blink > 0.6 {
            let shut = Path::new(|b| {
                b.move_to(Point::new(at.x - r, at.y));
                b.quadratic_curve_to(Point::new(at.x, at.y + r * 0.7), Point::new(at.x + r, at.y));
            });
            f.stroke(&shut, Stroke::default().with_color(PUPIL).with_width(1.8 * s));
            continue;
        }
        // Startled: the whites a little bigger, the pupils smaller.
        let white = r * (1.0 + 0.15 * pose.startle);
        f.fill(&Path::circle(at, white), Color::WHITE);
        f.stroke(&Path::circle(at, white), Stroke::default().with_color(ink()).with_width(1.2 * s));
        let p = match pose.gaze {
            // Both eyes the same way, aimed from between them: never
            // cross-eyed with the pointer on the cat (Fable's review).
            Some(g) => at + pupil_shift(g - Point::new((left.x + right.x) / 2.0, (left.y + right.y) / 2.0), r, s),
            None => Point::new(at.x + pose.look * r * 0.35, at.y + r * 0.1),
        };
        f.fill(&Path::circle(p, r * 0.58 * (1.0 - 0.45 * pose.startle)), PUPIL);
        // A small shine: a big one reads as the pupil looking the other way
        // when it turns (checked in the eyes sheet).
        f.fill(&Path::circle(Point::new(p.x - r * 0.22, p.y - r * 0.24), r * 0.14), Color::WHITE);
        // Eyelids down: resting (half), or narrowed when cross.
        let lids = if pose.angry { pose.lids.max(0.42) } else { pose.lids };
        if lids > 0.02 {
            let white = r * (1.0 + 0.15 * pose.startle);
            let y0 = at.y - white + 2.0 * white * lids.min(0.95);
            let t = ((y0 - at.y) / white).clamp(-1.0, 1.0).asin();
            let lid = Path::new(|b| {
                b.arc(path::Arc { center: at, radius: white + 1.2 * s, start_angle: Radians(std::f32::consts::PI - t), end_angle: Radians(2.0 * std::f32::consts::PI + t) });
                b.close();
            });
            f.fill(&lid, COAT);
            let half = (white * white - (y0 - at.y).powi(2)).max(0.0).sqrt();
            f.stroke(&Path::line(Point::new(at.x - half, y0), Point::new(at.x + half, y0)), Stroke::default().with_color(PUPIL).with_width(1.4 * s).with_line_cap(canvas::LineCap::Round));
        }
        if pose.angry {
            // Frowning brows, low at the middle.
            let inner = if at.x < (left.x + right.x) / 2.0 { 1.0 } else { -1.0 };
            let brow = Path::line(Point::new(at.x - inner * r * 1.0, at.y - r * 1.35), Point::new(at.x + inner * r * 0.9, at.y - r * 0.75));
            f.stroke(&brow, Stroke::default().with_color(PUPIL).with_width(1.8 * s).with_line_cap(canvas::LineCap::Round));
        }
    }
}

/// How far a pupil moves in an eye of radius `r` towards a pointer `d`
/// away: up to 0.38 r, so the pupil (0.58 r) stays inside the white's
/// outline; nearly all of it once the pointer is a few points off.
fn pupil_shift(d: Vector, r: f32, s: f32) -> Vector {
    let n = (d.x * d.x + d.y * d.y).sqrt();
    if n < 0.01 {
        return Vector::new(0.0, 0.0);
    }
    let reach = 0.38 * r * n / (n + 12.0 * s);
    Vector::new(d.x / n * reach, d.y / n * reach)
}

/// The look a pointer at `p` gives a cat standing at `feet`, in quarter
/// points: the face's lean and the pupils' shift. Its head is taken a
/// little above its body (near enough to tell when the look changes).
fn look_key(feet: Point, p: Point, s: f32) -> [i32; 4] {
    let u = s * SIZE * 0.78;
    let head = Point::new(feet.x, feet.y - 40.0 * s * SIZE);
    let lean = face_lean(p - head, u, s);
    let eye = pupil_shift(p - (head + lean), 5.0 * u, s);
    [lean.x, lean.y, eye.x, eye.y].map(|v| (v * 4.0).round() as i32)
}

/// How far the face leans towards a pointer `d` away from the head's
/// middle: up to 2.6 points across and 1.6 up or down; about half of it
/// a head's width away, nearly all of it across the window.
fn face_lean(d: Vector, u: f32, s: f32) -> Vector {
    let n = (d.x * d.x + d.y * d.y).sqrt();
    let k = 1.0 / (n + 40.0 * s);
    Vector::new(d.x * k * 2.6 * u, d.y * k * 1.6 * u)
}

fn cheeks(f: &mut Pen<'_>, left: Point, right: Point, s: f32) {
    let blush = Color { a: 0.45, ..theme::accent() };
    for at in [left, right] {
        f.fill(&Path::new(|b| b.ellipse(path::arc::Elliptical { center: at, radii: Vector::new(3.6 * s, 2.2 * s), rotation: Radians(0.0), start_angle: Radians(0.0), end_angle: Radians(std::f32::consts::TAU) })), blush);
    }
}

fn ellipse(at: Point, rx: f32, ry: f32) -> Path {
    Path::new(|b| b.ellipse(path::arc::Elliptical { center: at, radii: Vector::new(rx, ry), rotation: Radians(0.0), start_angle: Radians(0.0), end_angle: Radians(std::f32::consts::TAU) }))
}

const PINK: Color = Color { r: 0.95, g: 0.62, b: 0.66, a: 1.0 };
const WHITE_FUR: Color = Color { r: 0.97, g: 0.96, b: 0.94, a: 1.0 };

/// A cat's colours.
struct Fur {
    coat: Color,
    /// A white bib and muzzle (the tuxedo), if any.
    bib: bool,
    /// Tabby stripes on the head, if any.
    stripes: Option<Color>,
    /// A collar and bell (a boy), a bow (a girl), or nothing.
    kind: CatKind,
}

/// One cat: ears, head, body, paws and face, sitting with its centre at
/// `c`; `scale_by` shrinks it (the speaker's cat sits on its speaker). Its
/// tail is each cat's own, drawn before this.
fn cat(f: &mut Pen<'_>, c: Point, s: f32, k: f32, pose: Pose, line: Stroke, fur: &Fur, body: bool) {
    let u = s * k;
    // Mirrored when it faces left (its look follows).
    let dir = if pose.mirror { -1.0 } else { 1.0 };
    // `(x, y)` turned by `a` radians about `(px, py)`, in the cat's units.
    let rot = |x: f32, y: f32, px: f32, py: f32, a: f32| {
        let (sn, cs) = a.sin_cos();
        let (dx, dy) = (x - px, y - py);
        (px + dx * cs + dy * sn, py - dx * sn + dy * cs)
    };
    // Leaning (rubbing against the panel beside it): the whole cat turns
    // about its feet, toward the strips on the left whichever way it faces.
    let lean = pose.lean * dir;
    let at = |x: f32, y: f32| {
        let (x, y) = rot(x, y, 0.0, 24.0, lean);
        Point::new(c.x + dir * x * u, c.y + y * u)
    };
    let pose = Pose { look: pose.look * dir, ..pose };
    // Looking at the pointer, the whole face leans a little its way (the
    // pupils alone travel under 2 px).
    let lean = pose.gaze.map_or(Vector::new(0.0, 0.0), |g| face_lean(g - at(0.0, -6.0), u, s));
    // A nod dips the head (ears, face and all), not the body; a stretch
    // lifts it as the body draws up.
    // Breathing lifts it a touch; lying down lowers it.
    let dip = Vector::new(0.0, 2.6 * u * pose.nod + 2.5 * u * pose.stretch - 0.5 * u * pose.breath + 5.0 * u * pose.loaf);
    // A tilt (curious) turns the head about its neck.
    let hat = |x: f32, y: f32| {
        let (x, y) = rot(x, y, 0.0, 6.0, pose.tilt);
        at(x, y) + dip
    };
    let face = |x: f32, y: f32| hat(x, y) + lean;
    // The sticker rim first, round the whole silhouette: body, paws, ears,
    // head.
    let lift_of = |i: usize| if pose.step != 0.0 { 2.2 * (pose.step + i as f32 * std::f32::consts::PI).sin().max(0.0) } else { 0.0 };
    // The ears' tips: up as usual, flat back out to the side, or pricked
    // a little taller (`Pose::ears`).
    let lerp = |a: (f32, f32), b: (f32, f32), k: f32| (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
    let tip_of = |up: (f32, f32), flat: (f32, f32), pricked: (f32, f32)| if pose.ears >= 0.0 { lerp(up, flat, pose.ears.min(1.0)) } else { lerp(up, pricked, (-pose.ears).min(1.0)) };
    let tip = tip_of((13.0, -27.0), (24.5, -18.0), (12.0, -30.0));
    let inner_tip = tip_of((12.3, -23.5), (21.0, -17.0), (11.6, -26.0));
    // An ear twitching flicks its tip out and down.
    let twitched = |side: f32, p: (f32, f32)| {
        let k = if pose.twitch * side > 0.0 { pose.twitch.abs() } else { 0.0 };
        (p.0 + 3.0 * k, p.1 + 2.5 * k)
    };
    let ear_of = |side: f32| {
        let tip = twitched(side, tip);
        Path::new(|b| {
            b.move_to(hat(side * 15.5, -11.0));
            b.line_to(hat(side * tip.0, tip.1));
            b.line_to(hat(side * 3.5, -18.5));
            b.close();
        })
    };
    let edge = rim().with_width(rim_w(s)).with_line_join(canvas::LineJoin::Round);
    // Stretching, it bows forward: chest down, front paws out wide on the
    // speaker (the owner: arms raised "appear strange"). Lying down, low and
    // wide.
    let bow = pose.stretch * pose.stretch * (3.0 - 2.0 * pose.stretch);
    let tall = (1.0 + 0.03 * pose.breath) * (1.0 - 0.18 * pose.loaf) * (1.0 - 0.25 * bow);
    let wide = (1.0 + 0.16 * pose.loaf) * (1.0 + 0.12 * bow);
    let low = 4.0 * pose.loaf + 5.0 * bow;
    let paw_at = |x: f32, lift: f32| (x + x.signum() * 8.0 * bow, 23.0 - lift + 1.5 * bow);
    let paw_big = 1.0 + 0.25 * bow;
    if body {
        halo(f, &ellipse(at(0.0, 12.0 + low), 15.0 * u * wide, 12.5 * u * tall), edge);
        if pose.loaf < 0.6 {
            for (i, x) in [-6.5f32, 6.5].into_iter().enumerate() {
                let (px, py) = paw_at(x, lift_of(i));
                halo(f, &ellipse(at(px, py), 4.6 * u * paw_big, 3.0 * u * paw_big), edge);
            }
        }
    }
    for side in [-1.0f32, 1.0] {
        halo(f, &ear_of(side), edge);
    }
    halo(f, &ellipse(hat(0.0, -6.0), 17.5 * u, 14.0 * u), edge);
    // The body, a sitting loaf, and the bib on it.
    if body {
        let loaf = ellipse(at(0.0, 12.0 + low), 15.0 * u * wide, 12.5 * u * tall);
        f.fill(&loaf, fur.coat);
        f.stroke(&loaf, line);
        if fur.bib {
            f.fill(&ellipse(at(0.0, 14.0), 8.0 * u, 9.0 * u), WHITE_FUR);
        }
        // The front paws, tucked under it lying down; the one it grooms
        // with is up at its face (drawn after the head).
        for (i, x) in [-6.5f32, 6.5].into_iter().enumerate().filter(|_| pose.loaf < 0.6) {
            if (x > 0.0 && (pose.groom > 0.05 || pose.tap > 0.05)) || pose.claw > 0.05 {
                continue;
            }
            // Walking, the paws step in turn.
            let lift = if pose.step != 0.0 { 2.2 * (pose.step + i as f32 * std::f32::consts::PI).sin().max(0.0) } else { 0.0 };
            let (px, py) = paw_at(x, lift);
            let paw = ellipse(at(px, py), 4.6 * u * paw_big, 3.0 * u * paw_big);
            f.fill(&paw, if fur.bib { WHITE_FUR } else { fur.coat });
            f.stroke(&paw, line);
        }
    }
    // The ears, outer then inner, behind the head.
    for side in [-1.0f32, 1.0] {
        let ear = ear_of(side);
        f.fill(&ear, fur.coat);
        f.stroke(&ear, line);
        let inner = Path::new(|b| {
            let inner_tip = twitched(side, inner_tip);
            b.move_to(hat(side * 13.5, -14.0));
            b.line_to(hat(side * inner_tip.0, inner_tip.1));
            b.line_to(hat(side * 6.5, -18.0));
            b.close();
        });
        f.fill(&inner, PINK);
    }
    // The head.
    let head = ellipse(hat(0.0, -6.0), 17.5 * u, 14.0 * u);
    f.fill(&head, fur.coat);
    f.stroke(&head, line);
    if let Some(stripe) = fur.stripes {
        for (x, len) in [(-4.5, 5.0), (0.0, 6.5), (4.5, 5.0)] {
            f.stroke(&Path::line(hat(x, -19.5), hat(x * 0.8, -19.5 + len)), Stroke::default().with_color(stripe).with_width(2.0 * u).with_line_cap(canvas::LineCap::Round));
        }
    }
    if fur.bib {
        // The white muzzle.
        f.fill(&ellipse(face(0.0, 2.5), 8.5 * u, 5.5 * u), WHITE_FUR);
    }
    eyes(f, face(-7.0, -5.5), face(7.0, -5.5), 5.0 * u, pose, s);
    // The cheeks lean half as far: they sit at the head's edge already.
    cheeks(f, hat(-12.0, 1.5) + lean * 0.5, hat(12.0, 1.5) + lean * 0.5, s);
    // The nose and the little "w" mouth.
    let nose = Path::new(|b| {
        b.move_to(face(-2.0, -0.5));
        b.line_to(face(2.0, -0.5));
        b.line_to(face(0.0, 1.6));
        b.close();
    });
    f.fill(&nose, PINK);
    if pose.mouth > 0.12 {
        // Open: talking or singing, a round mouth with a little tongue.
        let m = pose.mouth;
        // A hiss is wide and flat, its fangs showing, no tongue (Fable's
        // review: at 100% the round mouth read as a blob).
        let open = if pose.angry { ellipse(face(0.0, 4.4), 4.6 * u, 1.9 * u) } else { ellipse(face(0.0, 4.2 + 1.0 * m), (2.0 + 1.4 * m) * u, (1.2 + 2.6 * m) * u) };
        f.fill(&open, PUPIL);
        if !pose.angry {
            f.fill(&ellipse(face(0.0, 5.4 + 2.0 * m), (1.4 + 0.8 * m) * u, (0.7 + 0.9 * m) * u), PINK);
        }
        if pose.angry {
            // A hiss: two little fangs.
            for side in [-1.0f32, 1.0] {
                let fang = Path::new(|b| {
                    b.move_to(face(side * 3.2, 2.8));
                    b.line_to(face(side * 1.6, 2.8));
                    b.line_to(face(side * 2.4, 5.6));
                    b.close();
                });
                f.fill(&fang, Color::WHITE);
            }
        }
    } else if pose.hush.is_some() {
        // Keeping quiet: a small flat line.
        f.stroke(&Path::line(face(-2.4, 3.0), face(2.4, 3.0)), Stroke::default().with_color(PUPIL).with_width(1.3 * s).with_line_cap(canvas::LineCap::Round));
    } else {
        // A smile, wider with joy; a frown below 0 (worried).
        let curve = if pose.joy >= 0.0 { 2.2 * (1.0 + 0.8 * pose.joy) } else { 2.2 + 4.8 * pose.joy };
        let mouth = Path::new(|b| {
            b.move_to(face(-3.6, 2.4));
            b.quadratic_curve_to(face(-1.8, 2.4 + curve), face(0.0, 2.0));
            b.quadratic_curve_to(face(1.8, 2.4 + curve), face(3.6, 2.4));
        });
        f.stroke(&mouth, Stroke::default().with_color(PUPIL).with_width(1.3 * s).with_line_cap(canvas::LineCap::Round));
    }
    if pose.doze {
        zzz(f, hat, s);
    }
    // The whiskers.
    let whisker = Stroke::default().with_color(Color { a: 0.55, ..ink() }).with_width(0.9 * s);
    for side in [-1.0f32, 1.0] {
        for dy in [-1.0, 1.6] {
            f.stroke(&Path::line(face(side * 9.5, 1.0 + dy * 0.6), face(side * 21.0, dy * 2.2)), whisker);
        }
    }
    wear(f, fur.kind, at, hat, u, s, line);
    if body && pose.tap > 0.05 {
        // Its front paw reaching out and up to the control beside it, on a
        // short, soft forearm, jabbing to tap it. Pointing, the forearm
        // goes the way of the target, forward of the body, from straight
        // up to a little down (Fable's review: it waved beside its cheek
        // whatever the target), with a short dotted trail on toward it.
        let rest = at(6.5, 23.0);
        let elbow = at(10.0, 12.0);
        let reach = match pose.aim {
            Some(t) => {
                let (dx, dy) = (t.x - elbow.x, t.y - elbow.y);
                let ahead = (dx * dir).max(0.05 * dy.abs()).max(1.0);
                let a = dy.atan2(ahead).clamp(-1.5, 0.65);
                let len = (17.0 + 2.5 * pose.jab) * u;
                Point::new(elbow.x + dir * a.cos() * len, elbow.y + a.sin() * len)
            }
            None => hat(17.0 + 2.5 * pose.jab, -2.0),
        };
        let k = pose.tap;
        let paw = Point::new(rest.x + (reach.x - rest.x) * k, rest.y + (reach.y - rest.y) * k);
        let arm = Path::line(elbow, paw);
        f.stroke(&arm, Stroke::default().with_color(ink()).with_width(8.0 * u).with_line_cap(canvas::LineCap::Round));
        f.stroke(&arm, Stroke::default().with_color(fur.coat).with_width(6.0 * u).with_line_cap(canvas::LineCap::Round));
        f.fill(&Path::circle(elbow, 4.2 * u), fur.coat);
        let mitt = ellipse(paw, 4.4 * u, 3.6 * u);
        f.fill(&mitt, fur.coat);
        f.stroke(&mitt, line);
        if let Some(t) = pose.aim.filter(|_| k > 0.6) {
            let (dx, dy) = (t.x - paw.x, t.y - paw.y);
            let len = dx.hypot(dy);
            let accent = crate::theme::accent();
            // Spread toward a far target, but never so far apart they read
            // as stray marks on the controls (Fable's reviews: six dots
            // stopped short; nine spread over 400 px looked like specks on
            // keys and meters). Past twelve the ring carries it.
            let gap = ((len - 16.0 * u) / 9.0).clamp(7.0 * u, 13.0 * u);
            for i in 1..=12 {
                let along = 5.0 * u + gap * i as f32;
                if along > len - 10.0 * u {
                    break;
                }
                let a = 0.8 * (1.0 - i as f32 / 13.0) * k;
                f.fill(&Path::circle(Point::new(paw.x + dx / len * along, paw.y + dy / len * along), 1.6 * u), Color { a, ..accent });
            }
        }
    }
    if body && pose.claw > 0.05 {
        // Scratching the panel's edge beside it: claw marks on the edge,
        // both front paws up against it raking down in turn, claws out
        // (Fable's review: one raised paw read as the pointing wave).
        let k = pose.claw;
        // Light scratches down the edge where its claws rake (at a spot's
        // end the panel is 20 of its units from its middle: `feet_on`).
        // Light on a dark panel, dark on a light one (Fable's review: white
        // marks vanished in the light theme).
        let mark = if crate::theme::is_dark() { Color { a: 0.6 * k, ..WHITE_FUR } } else { Color { a: 0.45 * k, ..ink() } };
        let marks = Stroke::default().with_color(mark).with_width(1.1 * u).with_line_cap(canvas::LineCap::Round);
        for j in 0..3 {
            let x = 19.5 + 1.6 * j as f32;
            let y = 1.4 * j as f32;
            f.stroke(&Path::line(at(x, -17.0 + y), at(x + 0.7, 3.0 + y)), marks);
        }
        let claws = Stroke::default().with_color(ink()).with_width(0.9 * u).with_line_cap(canvas::LineCap::Round);
        // The far paw first, half a rake behind the near one.
        for (far, phase) in [(1.0f32, std::f32::consts::PI), (0.0, 0.0)] {
            let rake = 4.5 * (pose.rake + phase).sin();
            let rest = at(5.0 + 2.5 * far, 23.0);
            // Stretched up the edge, head high.
            let up = at(18.0 + 1.5 * far, -9.0 + 6.0 * far + rake);
            let paw = Point::new(rest.x + (up.x - rest.x) * k, rest.y + (up.y - rest.y) * k);
            let elbow = at(9.0 + 2.0 * far, 12.0 - far);
            // A forearm bent a little forward, not a bar across its chest.
            let bend = Point::new((elbow.x + paw.x) / 2.0 + dir * 2.5 * u, (elbow.y + paw.y) / 2.0 + 1.5 * u);
            let arm = Path::new(|b| {
                b.move_to(elbow);
                b.quadratic_curve_to(bend, paw);
            });
            f.stroke(&arm, Stroke::default().with_color(ink()).with_width(8.0 * u).with_line_cap(canvas::LineCap::Round));
            f.stroke(&arm, Stroke::default().with_color(fur.coat).with_width(6.0 * u).with_line_cap(canvas::LineCap::Round));
            f.fill(&Path::circle(elbow, 4.2 * u), fur.coat);
            let mitt = ellipse(paw, 4.0 * u, 3.4 * u);
            f.fill(&mitt, fur.coat);
            f.stroke(&mitt, line);
            for c in [-1.5f32, 0.0, 1.5] {
                f.stroke(&Path::line(Point::new(paw.x + dir * 3.4 * u, paw.y + c * u), Point::new(paw.x + dir * 5.6 * u, paw.y + (c + 0.9) * u)), claws);
            }
        }
    }
    // The same threshold as the paw left out of the row above (Strata's
    // second look: between them it was drawn twice).
    if body && pose.groom > 0.05 {
        // Grooming: its right front paw on a short, soft forearm, up at its
        // mouth (its tongue licking it), then wiped over its ear.
        // The wipe goes to its brow (its tilt brings the ear down to it),
        // and the elbow rises with it, so the forearm stays short and
        // bends (Fable's review: a straight tube across its cheek).
        let k = pose.groom;
        let mouth = hat(4.0, 5.5);
        let brow = hat(11.0, -4.0);
        let w = pose.wipe;
        let up_at = Point::new(mouth.x + (brow.x - mouth.x) * w, mouth.y + (brow.y - mouth.y) * w);
        let rest = at(6.5, 23.0);
        let paw = Point::new(rest.x + (up_at.x - rest.x) * k, rest.y + (up_at.y - rest.y) * k);
        let elbow = at(10.0 + 2.0 * w, 13.0 - 8.0 * w);
        let bend = at(14.0 + 2.0 * w, 8.0 - 6.0 * w);
        let arm = Path::new(|b| {
            b.move_to(elbow);
            b.quadratic_curve_to(bend, paw);
        });
        f.stroke(&arm, Stroke::default().with_color(ink()).with_width(8.0 * u).with_line_cap(canvas::LineCap::Round));
        f.stroke(&arm, Stroke::default().with_color(fur.coat).with_width(6.0 * u).with_line_cap(canvas::LineCap::Round));
        // The elbow's end joins the body: no outlined cap.
        f.fill(&Path::circle(elbow, 4.2 * u), fur.coat);
        let mitt = ellipse(paw, 4.4 * u, 3.6 * u);
        f.fill(&mitt, fur.coat);
        f.stroke(&mitt, line);
        // Its little toes.
        for dx in [-1.4f32, 1.4] {
            f.stroke(&Path::line(Point::new(paw.x + dx * u, paw.y - 2.6 * u), Point::new(paw.x + dx * u, paw.y - 1.2 * u)), Stroke::default().with_color(Color { a: 0.6, ..ink() }).with_width(0.8 * s));
        }
        if pose.lick && pose.wipe < 0.2 {
            f.fill(&ellipse(face(2.2, 4.4), 1.5 * u, 1.3 * u), PINK);
        }
    }
}

/// A boy's collar and bell under his chin; a girl's bow at the foot of her
/// right ear (the owner, 2026-11-29: "give the cat different genders").
fn wear(f: &mut Pen<'_>, kind: CatKind, at: impl Fn(f32, f32) -> Point, hat: impl Fn(f32, f32) -> Point, u: f32, s: f32, line: Stroke) {
    match kind {
        CatKind::Neither => {}
        CatKind::Boy => {
            // The collar: a band along the chin's curve.
            // Low enough that an open mouth and tongue stay clear of it
            // (Fable's review: the tongue landed on the bell).
            let band = Path::new(|b| {
                b.move_to(at(-10.5, 8.6));
                b.quadratic_curve_to(at(0.0, 13.2), at(10.5, 8.6));
            });
            f.stroke(&band, Stroke::default().with_color(ink()).with_width(4.2 * u).with_line_cap(canvas::LineCap::Round));
            f.stroke(&band, Stroke::default().with_color(COLLAR).with_width(2.8 * u).with_line_cap(canvas::LineCap::Round));
            // The bell, with its slot and a shine.
            let bell = Path::circle(at(0.0, 13.6), 2.5 * u);
            f.fill(&bell, BELL);
            f.stroke(&bell, line);
            f.stroke(&Path::line(at(-1.0, 14.6), at(1.0, 14.6)), Stroke::default().with_color(ink()).with_width(0.8 * s));
            f.fill(&Path::circle(at(-0.8, 12.8), 0.7 * u), Color { a: 0.8, ..Color::WHITE });
        }
        CatKind::Girl => {
            // Two loops and a knot.
            // Loops a third bigger with a thinner edge, so it reads as a
            // bow at 100%, not a dark blob (Fable's review).
            let knot = hat(9.5, -15.5);
            let thin = Stroke { width: line.width * 0.7, ..line };
            for side in [-1.0f32, 1.0] {
                let lp = Path::new(|b| {
                    b.move_to(knot);
                    b.line_to(Point::new(knot.x + side * 6.8 * u, knot.y - 4.4 * u));
                    b.line_to(Point::new(knot.x + side * 6.8 * u, knot.y + 4.4 * u));
                    b.close();
                });
                f.fill(&lp, BOW);
                f.stroke(&lp, thin);
            }
            let k = Path::circle(knot, 2.0 * u);
            f.fill(&k, mix(BOW, Color::BLACK, 0.15));
            f.stroke(&k, thin);
        }
    }
}

/// A heart at `c`, `r` across each lobe, `alpha` faint to full.
fn heart(f: &mut Pen<'_>, c: Point, r: f32, alpha: f32) {
    let h = Path::new(|b| {
        b.move_to(Point::new(c.x, c.y + 1.6 * r));
        b.bezier_curve_to(Point::new(c.x - 2.2 * r, c.y + 0.2 * r), Point::new(c.x - 1.4 * r, c.y - 1.5 * r), Point::new(c.x, c.y - 0.6 * r));
        b.bezier_curve_to(Point::new(c.x + 1.4 * r, c.y - 1.5 * r), Point::new(c.x + 2.2 * r, c.y + 0.2 * r), Point::new(c.x, c.y + 1.6 * r));
        b.close();
    });
    f.fill(&h, Color { a: alpha, ..HEART });
    f.stroke(&h, Stroke::default().with_color(Color { a: 0.8 * alpha, ..ink() }).with_width(1.0));
}

/// The boy's collar, a deep teal; the bell gold; the girl's bow a warm
/// coral: colours of their own, not the app's signal colours.
const COLLAR: Color = Color { r: 0.16, g: 0.52, b: 0.56, a: 1.0 };
const BELL: Color = Color { r: 0.93, g: 0.74, b: 0.25, a: 1.0 };
const BOW: Color = Color { r: 0.90, g: 0.42, b: 0.48, a: 1.0 };
/// The pet's heart: a deeper red than the bow, so the two don't merge.
const HEART: Color = Color { r: 0.88, g: 0.22, b: 0.32, a: 1.0 };

/// Two little z's over a dozing cat's head, a small one and a bigger one
/// up and out, drawn like the cat: with its edge (`halo`), ink, or light
/// on a dark theme.
fn zzz(f: &mut Pen<'_>, at: impl Fn(f32, f32) -> Point, s: f32) {
    for (x, y, h) in [(14.0f32, -27.0f32, 4.5f32), (20.0, -35.0, 6.0)] {
        let z = Path::new(|b| {
            b.move_to(at(x, y));
            b.line_to(at(x + h, y));
            b.line_to(at(x, y + h));
            b.line_to(at(x + h, y + h));
        });
        halo(f, &z, rim().with_width(4.2 * s).with_line_join(canvas::LineJoin::Round).with_line_cap(canvas::LineCap::Round));
        // Without the sticker rim, dark z's vanish on a dark theme: light
        // ones there.
        let color = if rim_kind() != Rim::Sticker && theme::is_dark() { WHITE_FUR } else { ink() };
        f.stroke(&z, Stroke::default().with_color(color).with_width(1.6 * s).with_line_join(canvas::LineJoin::Round).with_line_cap(canvas::LineCap::Round));
    }
}

// A light grey tabby: the 0.62 grey sank into dark pages once the sticker
// rim went (the owner, 2026-11-29: "hard to see").
const COAT: Color = Color { r: 0.74, g: 0.77, b: 0.81, a: 1.0 };

fn grey_fur(kind: CatKind) -> Fur {
    Fur { coat: COAT, bib: false, stripes: Some(mix(COAT, Color::BLACK, 0.30)), kind }
}

/// The cat's tail when it's out walking: up behind it, curled, on the side
/// it walks away from.
fn cat_walking_tail(f: &mut Pen<'_>, at: Point, s: f32, pose: Pose) {
    let dir = if pose.mirror { 1.0 } else { -1.0 };
    let u = s * 0.78;
    let sway = 2.0 * (pose.step * 0.5).sin();
    let tail = Path::new(|b| {
        b.move_to(Point::new(at.x + dir * 10.0 * u, at.y + 18.0 * u));
        b.bezier_curve_to(
            Point::new(at.x + dir * 24.0 * u, at.y + 16.0 * u),
            Point::new(at.x + dir * (24.0 + sway) * u, at.y - 4.0 * u),
            Point::new(at.x + dir * (18.0 + sway) * u, at.y - 8.0 * u),
        );
    });
    let puff = 1.0 + 0.9 * pose.puff;
    halo(f, &tail, rim().with_width(6.6 * s * puff + rim_w(1.0) * 0.8).with_line_cap(canvas::LineCap::Round));
    f.stroke(&tail, Stroke::default().with_color(ink()).with_width(6.6 * s * puff).with_line_cap(canvas::LineCap::Round));
    f.stroke(&tail, Stroke::default().with_color(COAT).with_width(4.2 * s * puff).with_line_cap(canvas::LineCap::Round));
}

/// Its tail sitting on its speaker: out beside the speaker and up, in
/// sight, swishing (the owner, 2026-11-29: "the tail is too hidden, it
/// should be moving around and doing things"). Held high and curled when
/// it's happy, low when it's sad, puffed when it's cross. `c` is the cat's
/// centre, `u` its unit.
fn sitting_tail(f: &mut Pen<'_>, c: Point, u: f32, pose: Pose) {
    let p = |x: f32, y: f32| Point::new(c.x + x * u, c.y + y * u);
    // Scratching a panel on its left (the tail's side), the tail lies low
    // along the floor behind it, to its right, out from under its raised
    // paws (Fable's review: it raked over its own tail; flipped to the
    // right as it is, it curled over its cheek).
    let low = if pose.mirror { pose.claw.clamp(0.0, 1.0) } else { 0.0 };
    let at = |a: (f32, f32), b: (f32, f32)| p(a.0 + (b.0 - a.0) * low, a.1 + (b.1 - a.1) * low);
    let sw = 3.5 * pose.tail * (1.0 - low);
    let up = pose.tail_up * (1.0 - low);
    let tail = Path::new(|b| {
        b.move_to(at((-8.0, 20.0), (8.0, 20.0)));
        b.bezier_curve_to(at((-24.0, 25.0), (22.0, 26.0)), at((-31.0 + sw * 0.5, 12.0 - up * 5.0), (32.0, 25.5)), at((-28.0 + sw, 1.0 - up * 14.0), (38.0, 21.0)));
        // The tip curls over; held high it stands well up (Fable's
        // review: high barely differed from easy).
        b.quadratic_curve_to(at((-26.0 + sw * 1.4, -6.0 - up * 15.0), (42.0, 18.0)), at((-20.0 + sw * 1.5, -4.0 - up * 14.0), (40.0, 13.5)));
    });
    let puff = 1.0 + 0.9 * pose.puff;
    let w = 7.6 * u * puff;
    halo_by(f, &tail, rim().with_width(w + rim_w(1.0) * 0.8).with_line_cap(canvas::LineCap::Round), 0.6);
    f.stroke(&tail, Stroke::default().with_color(ink()).with_width(w).with_line_cap(canvas::LineCap::Round));
    f.stroke(&tail, Stroke::default().with_color(COAT).with_width(w - 2.6 * u).with_line_cap(canvas::LineCap::Round));
    // Its stripes, two rings near the tip.
    for ((a, b2), (la, lb)) in [(((-29.0, 4.0), (-25.5, 6.0)), ((34.5, 25.0), (33.5, 21.0))), (((-28.5, -1.0), (-25.0, 0.5)), ((38.0, 23.5), (36.5, 19.5)))] {
        let lift = |q: (f32, f32), k: f32| (q.0 + sw * k, q.1 - up * 14.0 * k);
        f.stroke(&Path::line(at(lift(a, 0.9), la), at(lift(b2, 0.9), lb)), Stroke::default().with_color(mix(COAT, Color::BLACK, 0.3)).with_width(1.6 * u).with_line_cap(canvas::LineCap::Round));
    }
}

/// The cat walking, three-quarter on (the owner's picture, 2026-11-29: a big
/// face forward, a round body behind it, its tail curled up at the back),
/// on real legs (2026-11-30: "The legs look like stubs"; Fable's review of
/// round 3). Each leg one smooth stroke, hip to joint to paw, long enough to
/// reach at the ends of its step; a back leg's hock bends back, a front
/// leg's wrist forward, mostly as it lifts. It walks as cats do: near hind,
/// near fore, far hind, far fore, a quarter step apart, each foot planted
/// still while it bears weight, the shoulders and hips riding up as a leg
/// passes under them. Standing (`walking` false), all four feet are down.
/// `feet` on the ground, `sm` its scale; faces right unless mirrored.
fn cat_side(f: &mut Pen<'_>, feet: Point, sm: f32, pose: Pose, line: Stroke, fur: &Fur, walking: bool) {
    let u = sm * 0.78;
    let dir = if pose.mirror { -1.0 } else { 1.0 };
    let pi = std::f32::consts::PI;
    let ph = pose.step;
    // In the air the whole body tilts along the arc about its middle.
    let (sn, cs) = (-pose.pitch * dir).sin_cos();
    let mid = Point::new(feet.x, feet.y - 18.0 * u);
    let turn = |q: Point| Point::new(mid.x + (q.x - mid.x) * cs - (q.y - mid.y) * sn, mid.y + (q.x - mid.x) * sn + (q.y - mid.y) * cs);
    let p = |x: f32, y: f32| turn(Point::new(feet.x + dir * x * u, feet.y + y * u));
    let ground = |x: f32, y: f32| turn(Point::new(feet.x + dir * x * u, feet.y + y * u));
    // A foot on the ground for half its step goes back under the body as
    // fast as the body goes on (`STRIDE`), so it stays put; the other half
    // it swings forward in a low arc. Standing, it's under its hip.
    let reach = pi / 2.0 * STRIDE / (0.78 * SIZE);
    let foot = |hip_x: f32, phase: f32| -> (Point, f32) {
        if pose.leap > 0.0 {
            // In the air: going up, stretched out (front legs forward,
            // back legs back); coming down, the front legs reach down for
            // the landing and the back ones tuck under.
            let up = (pose.pitch / 0.45).clamp(-1.0, 1.0);
            let (down, rise) = ((-up).max(0.0), up.max(0.0));
            let l = pose.leap;
            let (x, y) = if hip_x > 0.0 { (7.0 + 2.0 * rise - 1.0 * down, -3.0 + 2.5 * down) } else { (-8.0 - 3.0 * rise + 5.0 * down, -3.0 - 3.0 * down) };
            return (ground(hip_x + x * l, y * l), 3.0 * l);
        }
        if !walking || pose.crouch > 0.0 {
            return (ground(hip_x, 0.0), 0.0);
        }
        let t = (phase + pi).rem_euclid(2.0 * pi) - pi;
        let (off, lift) = if t.abs() <= pi / 2.0 {
            (-reach * t / (pi / 2.0), 0.0)
        } else {
            let k = if t > 0.0 { (t - pi / 2.0) / pi } else { (t + 1.5 * pi) / pi };
            (-reach + 2.0 * reach * (0.5 - 0.5 * (pi * k).cos()), 4.0 * (pi * k).sin())
        };
        (ground(hip_x + off, -lift), lift)
    };
    // The shoulders and the hips ride up as a leg passes under them (highest
    // at each mid-stance, twice a step), so the leg bearing weight is near
    // straight then.
    // Crouched for a jump or landing, low on bent legs.
    let ride = |phase: f32| (if walking && pose.leap == 0.0 && pose.crouch == 0.0 { 1.3 * (1.0 + (2.0 * phase).cos()) * 0.5 } else { 1.3 }) - 4.5 * pose.crouch;
    let (front, back) = (9.0, -12.0);
    let near_fore = ph - 0.5 * pi;
    let shoulder_y = -20.5 - ride(near_fore);
    let hip_y = -20.5 - ride(ph);
    // One smooth leg (no beads where its parts overlap when see-through).
    let draw_leg = |f: &mut Pen<'_>, hip: Point, paw: Point, upper: f32, lower: f32, bend: f32, w: f32, coat: Color| {
        let paw_top = Point::new(paw.x, paw.y - 1.8 * u);
        let joint = leg_joint(hip, paw_top, upper * u, lower * u, bend);
        let leg = Path::new(|b| {
            b.move_to(hip);
            b.line_to(joint);
            b.line_to(paw_top);
        });
        let round = |st: Stroke<'static>| st.with_line_cap(canvas::LineCap::Round).with_line_join(canvas::LineJoin::Round);
        f.stroke(&leg, round(Stroke::default().with_color(ink()).with_width((w + 2.0) * u)));
        f.stroke(&leg, round(Stroke::default().with_color(coat).with_width(w * u)));
        let pw = ellipse(Point::new(paw.x + dir * 0.9 * u, paw.y - 1.5 * u), 3.7 * u, 2.3 * u);
        f.fill(&pw, coat);
        f.stroke(&pw, line);
    };
    // A front leg's wrist bends forward, more as it lifts; a back leg's
    // hock bends back.
    let fore_bend = |lift: f32| if lift > 0.3 { dir } else { -dir };
    let hind_bend = -dir;
    let far = mix(fur.coat, Color::BLACK, 0.28);
    // The far side first, behind the body, set a little up and over.
    let far_dy = -1.2;
    // Standing, the far pair a little further over, so four feet show
    // (Fable's review: they hid behind the near ones).
    let far_dx = if walking { 1.5 } else { 4.5 };
    let (fp, _) = foot(back + far_dx, ph + pi);
    draw_leg(f, p(back + far_dx, hip_y + far_dy), Point::new(fp.x, fp.y + far_dy * u), 10.6, 10.2, hind_bend, 5.8, far);
    let (fp, fl) = foot(front + far_dx, near_fore + pi);
    draw_leg(f, p(front + far_dx, shoulder_y + far_dy), Point::new(fp.x, fp.y + far_dy * u), 10.2, 10.4, fore_bend(fl), 5.2, far);
    // The tail from its rump, up and curled over at the tip, swaying.
    let sw = 2.5 * (ph * 0.5).sin() + 2.0 * pose.tail;
    let up = pose.tail_up;
    // The torso rides with the hips and shoulders (Fable's review: it
    // never moved).
    let rump = (hip_y + shoulder_y) / 2.0 - if walking { 0.6 * (2.0 * ph).cos() } else { 0.0 };
    let tail = Path::new(|b| {
        b.move_to(p(-19.0, rump - 6.0));
        b.bezier_curve_to(p(-27.0, rump - 7.0 - up * 2.0), p(-30.0 + sw * 0.4, rump - 18.0 - up * 4.0), p(-26.0 + sw, rump - 26.0 - up * 4.0));
        b.quadratic_curve_to(p(-22.0 + sw * 1.2, rump - 31.0 - up * 4.0), p(-18.5 + sw * 1.2, rump - 27.0 - up * 3.0));
    });
    let puff = 1.0 + 0.9 * pose.puff;
    let w = 7.0 * u * puff;
    f.stroke(&tail, Stroke::default().with_color(ink()).with_width(w).with_line_cap(canvas::LineCap::Round));
    f.stroke(&tail, Stroke::default().with_color(fur.coat).with_width(w - 2.6 * u).with_line_cap(canvas::LineCap::Round));
    // The body: longer than tall, behind the face, a haunch over the back
    // leg and a shoulder over the front, riding with them.
    let body = Path::new(|b| {
        b.ellipse(path::arc::Elliptical { center: p(-4.0, rump - 3.5), radii: Vector::new(17.5 * u, 9.6 * u), rotation: Radians(0.0), start_angle: Radians(0.0), end_angle: Radians(2.0 * pi) });
    });
    halo(f, &body, rim().with_width(rim_w(sm / SIZE)).with_line_join(canvas::LineJoin::Round));
    f.fill(&body, fur.coat);
    f.stroke(&body, line);
    // The near side over it, with its haunch and shoulder.
    let (np, _) = foot(back, ph);
    let haunch = ellipse(p(back + 1.0, hip_y - 1.5), 7.2 * u, 8.0 * u);
    draw_leg(f, p(back, hip_y), np, 10.6, 10.2, hind_bend, 6.4, fur.coat);
    f.fill(&haunch, fur.coat);
    f.stroke(&Path::new(|b| {
        // Its lower back edge, outside the body: bottom round to the back.
        let (a0, a1) = if dir > 0.0 { (0.45 * pi, 1.0 * pi) } else { (0.0, 0.55 * pi) };
        b.arc(path::Arc { center: p(back + 1.0, hip_y - 1.5), radius: 7.6 * u, start_angle: Radians(a0), end_angle: Radians(a1) });
    }), Stroke { width: line.width * 0.8, ..line });
    let (np, nl) = foot(front, near_fore);
    draw_leg(f, p(front, shoulder_y), np, 10.2, 10.4, fore_bend(nl), 5.8, fur.coat);
    f.fill(&ellipse(p(front, shoulder_y - 1.0), 4.6 * u, 5.0 * u), fur.coat);
    // Its face on the front, forward of the body so the body shows behind
    // it, as big as when it sits (head only).
    let hk = 0.78;
    let head_c = turn(Point::new(feet.x + dir * 14.0 * u, feet.y + (shoulder_y - 14.0) * u));
    // `cat` puts the head's middle 6 of its units over its own centre.
    let c = Point::new(head_c.x, head_c.y + 6.0 * sm * hk);
    cat(f, c, sm, hk, Pose { mirror: false, step: 0.0, ..pose }, line, fur, false);
}

/// The joint of a two-part leg from `hip` to `paw`, `upper` and `lower`
/// long, bent to the side `bend` (-1 or 1, in screen x): where the two
/// circles meet; straight when the leg can't reach, folded when it's short.
fn leg_joint(hip: Point, paw: Point, upper: f32, lower: f32, bend: f32) -> Point {
    let (dx, dy) = (paw.x - hip.x, paw.y - hip.y);
    let d = (dx * dx + dy * dy).sqrt().clamp((upper - lower).abs() + 0.01, upper + lower - 0.01);
    let a = (upper * upper - lower * lower + d * d) / (2.0 * d);
    let h = (upper * upper - a * a).max(0.0).sqrt();
    let (ux, uy) = if d > 0.0 { (dx / d, dy / d) } else { (0.0, 1.0) };
    let mid = Point::new(hip.x + ux * a, hip.y + uy * a);
    // Perpendicular to the leg: the side whose x has `bend`'s sign.
    let (px, py) = (-uy, ux);
    let s = if px * bend >= 0.0 { 1.0 } else { -1.0 };
    Point::new(mid.x + s * px * h, mid.y + s * py * h)
}

/// The little speaker: the box, the woofer (pulsing with the level) and
/// the tweeter; with the cat's tail down its front when the cat's on it.
fn speaker_box(f: &mut Pen<'_>, c: Point, s: f32, pose: Pose, line: Stroke, tail_down: bool) {
    // Up a little: the speaker under the cat makes it the tallest.
    let c = Point::new(c.x, c.y - 7.0 * s);
    let coat = COAT;
    // The speaker, under the cat: the box, the woofer and the tweeter.
    let box_top = c.y + 16.0 * s;
    let cab = Path::rounded_rectangle(Point::new(c.x - 17.0 * s, box_top), Size::new(34.0 * s, 17.0 * s), (3.0 * s).into());
    // 1.0, not 1.6: at 1.6 its glow outshone the dark box itself and read
    // as a band (Fable's review, 2026-11-29).
    halo_by(f, &cab, rim().with_width(rim_w(s / SIZE * 0.9)), 1.0);
    f.fill(&cab, METAL);
    f.stroke(&cab, line);
    // Light along its top edge, so the dark box reads on a dark theme
    // without the sticker rim.
    if rim_kind() != Rim::Sticker {
        let lip = Path::line(Point::new(c.x - 14.0 * s, box_top + 1.3 * s), Point::new(c.x + 14.0 * s, box_top + 1.3 * s));
        f.stroke(&lip, Stroke::default().with_color(Color { a: 0.55, ..SILVER }).with_width(1.0 * s).with_line_cap(canvas::LineCap::Round));
    }
    let woofer = Point::new(c.x + 5.0 * s, box_top + 8.5 * s);
    // The cone pushes out with the speakers' level.
    // Visible at 100% (Fable's review: under half a pixel before).
    f.fill(&Path::circle(woofer, 6.0 * s), mix(METAL, Color::BLACK, 0.4));
    f.stroke(&Path::circle(woofer, (6.0 + 0.9 * pose.pulse) * s), Stroke::default().with_color(SILVER).with_width(1.0 * s));
    // Its middle lit while on air, in the colour of Audra's own sign
    // for it (beside it, never instead of it; the tweeter is under the
    // tail).
    if let Some(light) = pose.hush {
        f.fill(&Path::circle(woofer, 3.6 * s), Color { a: 0.35, ..light });
        f.fill(&Path::circle(woofer, 2.4 * s), light);
    } else {
        f.fill(&Path::circle(woofer, 2.0 * s * (1.0 + 0.7 * pose.pulse)), SILVER);
    }
    f.fill(&Path::circle(Point::new(c.x - 9.0 * s, box_top + 8.5 * s), 2.4 * s), SILVER);
    if !tail_down {
        return;
    }
    // The tail, down the speaker's front.
    let tail = Path::new(|b| {
        b.move_to(Point::new(c.x - 9.0 * s, c.y + 14.0 * s));
        b.bezier_curve_to(Point::new(c.x - 16.0 * s, c.y + 16.0 * s), Point::new(c.x - 18.0 * s, c.y + 24.0 * s), Point::new(c.x - 13.0 * s, c.y + 29.0 * s));
    });
    // Half strength: its wide passes spilled a light fringe onto the box
    // face (Fable's review).
    // Puffed up when it's cross.
    let puff = 1.0 + 0.9 * pose.puff;
    halo_by(f, &tail, rim().with_width(6.6 * s * puff + rim_w(1.0) * 0.8).with_line_cap(canvas::LineCap::Round), 0.5);
    f.stroke(&tail, Stroke::default().with_color(ink()).with_width(6.6 * s * puff).with_line_cap(canvas::LineCap::Round));
    f.stroke(&tail, Stroke::default().with_color(coat).with_width(4.2 * s * puff).with_line_cap(canvas::LineCap::Round));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pounce_rocks_whatever_side_the_last_rub_was() {
        // Its rock used to be multiplied by the last rub's panel side: gone
        // after a rub in place (0), mirrored after one to the right (-1).
        for dir in [0.0, 1.0, -1.0] {
            assert_eq!(lean_on_side(0.0, Some(0.03), dir), 0.03, "side {dir}");
        }
        // A rub still leans toward its panel, and not at all without one.
        assert_eq!(lean_on_side(0.2, None, -1.0), -0.2);
        assert_eq!(lean_on_side(0.2, None, 0.0), 0.0);
    }

    #[test]
    fn it_blinks_about_once_every_four_seconds_and_briefly() {
        // In 400 s at 10 ms steps: a blink per 4 s window, a few doubled.
        let steps = 40_000;
        let shut = (0..steps).filter(|&i| blinking(i as f32 * 0.01, BLINK)).count() as f32 * 0.01;
        let blinks = 100.0;
        assert!(shut >= blinks * BLINK * 0.9 && shut <= blinks * BLINK * 1.4, "shut {shut} s in 400 s");
    }

    #[test]
    fn it_mostly_looks_at_its_bubble() {
        let at_bubble = (0..1000).filter(|&i| glance(i as f32 * 3.0) > 0.5).count();
        assert!((450..650).contains(&at_bubble), "{at_bubble} of 1000 glances at the bubble");
    }

    #[test]
    fn it_talks_then_stops_and_sings_only_with_sound() {
        assert!(talk_mouth(0.1) > 0.2 && talk_mouth(TALK + 0.1) == 0.0);
        assert!((0..24).any(|i| talk_mouth(i as f32 * 0.1) > 0.8), "it opens wide while talking");
        assert_eq!(sing_mouth(0.05), 0.0, "quiet: shut");
        assert!(sing_mouth(0.7) > 0.9, "loud: wide");
    }

    #[test]
    fn a_resting_cat_leaves_the_tick_slow() {
        let state = crate::app::new(true, None, None);
        assert!(!moving(&state), "no walk, no fast tick");
    }

    #[test]
    fn a_poke_says_a_tip_then_the_badges() {
        let mut state = crate::app::new(true, None, None);
        on_pointer(&mut state, &Message::CatPick(CatPick::Talk));
        assert!(state.cat.bubble.as_ref().is_some_and(|(w, _)| w.starts_with("Tip: ")));
        on_pointer(&mut state, &Message::CatPick(CatPick::Talk));
        assert!(state.cat.bubble.as_ref().is_some_and(|(w, _)| w.starts_with("Your badges:")));
    }

    #[test]
    fn a_drop_away_from_perches_stays_then_goes_back() {
        let mut state = crate::app::new(true, None, None);
        on_pointer(&mut state, &Message::CatDrag(400.0, 300.0));
        assert!(state.cat.held.is_some());
        on_pointer(&mut state, &Message::CatDrop(400.0, 300.0));
        assert!(state.cat.held.is_none() && state.cat.dropped.is_some(), "no perch drawn in a test: it stays where dropped");
    }

    #[test]
    fn only_a_press_on_the_cat_is_caught() {
        // Everything else passes through to the mixer under the layer (a
        // mute beside the cat still mutes: checked with the probe too).
        let roamer = Roamer { spot: Spot::At(Point::new(300.0, 200.0)), held_at: None, pose: Pose::default(), pop: 1.0, bubble: None, scale: 1.0, follow: true, glance: None, kind: CatKind::Neither, heart: None, menu_open: false, ring: None, pointing: None, claw_side: None, leap_ends: None, figure: None };
        let bounds = Rectangle { x: 0.0, y: 0.0, width: 1280.0, height: 725.0 };
        let press = canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let mut hold = Hold::default();
        let beside = canvas::Program::<Message>::update(&roamer, &mut hold, &press, bounds, mouse::Cursor::Available(Point::new(360.0, 190.0)));
        assert!(beside.is_none(), "a press beside the cat isn't caught");
        let on = canvas::Program::<Message>::update(&roamer, &mut hold, &press, bounds, mouse::Cursor::Available(Point::new(300.0, 180.0)));
        assert!(on.is_some(), "a press on the cat is");
        let wheel = canvas::Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x: 0.0, y: 1.0 } });
        let mut idle = Hold::default();
        assert!(canvas::Program::<Message>::update(&roamer, &mut idle, &wheel, bounds, mouse::Cursor::Available(Point::new(300.0, 180.0))).is_none(), "a wheel is never caught");
    }

    #[test]
    fn the_eyes_follow_the_pointer_without_catching_it() {
        let roamer = Roamer { spot: Spot::At(Point::new(300.0, 200.0)), held_at: None, pose: Pose::default(), pop: 1.0, bubble: None, scale: 1.0, follow: true, glance: None, kind: CatKind::Neither, heart: None, menu_open: false, ring: None, pointing: None, claw_side: None, leap_ends: None, figure: None };
        let bounds = Rectangle { x: 0.0, y: 0.0, width: 1280.0, height: 725.0 };
        let moved = canvas::Event::Mouse(mouse::Event::CursorMoved { position: Point::ORIGIN });
        let mut hold = Hold::default();
        let at = |x: f32, y: f32, hold: &mut Hold| {
            canvas::Program::<Message>::update(&roamer, hold, &moved, bounds, mouse::Cursor::Available(Point::new(x, y))).map(|a| {
                let (message, _, status) = a.into_inner();
                assert!(message.is_none() && status == iced::event::Status::Ignored, "a look never catches the move");
            })
        };
        assert!(at(310.0, 100.0, &mut hold).is_some(), "a new look asks for a redraw");
        assert!(at(311.0, 100.0, &mut hold).is_none(), "a nudge that doesn't change the look doesn't");
        assert!(at(380.0, 100.0, &mut hold).is_some(), "a move that turns the look does");
        // Far off, a long sweep changes the look little: few redraws.
        let mut far = Hold::default();
        let redraws = (0..200).filter(|i| at(900.0 + *i as f32 * 1.5, 600.0, &mut far).is_some()).count();
        assert!(redraws <= 8, "{redraws} redraws for a 300 px sweep far from the cat");
        let left = canvas::Event::Mouse(mouse::Event::CursorLeft);
        assert!(canvas::Program::<Message>::update(&roamer, &mut hold, &left, bounds, mouse::Cursor::Unavailable).is_some(), "leaving the window redraws (the eyes go back to its own glances)");
        assert!(canvas::Program::<Message>::update(&roamer, &mut hold, &left, bounds, mouse::Cursor::Unavailable).is_none(), "once");
        // A held cat still catches its drag past the new arm.
        let press = canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let mut held = Hold::default();
        canvas::Program::<Message>::update(&roamer, &mut held, &press, bounds, mouse::Cursor::Available(Point::new(300.0, 180.0))).expect("pressed on the cat");
        let (message, _, status) = canvas::Program::<Message>::update(&roamer, &mut held, &moved, bounds, mouse::Cursor::Available(Point::new(340.0, 180.0))).expect("dragged").into_inner();
        assert!(matches!(message, Some(Message::CatDrag(..))) && status == iced::event::Status::Captured);
        let still = Roamer { follow: false, ..roamer };
        let mut idle = Hold::default();
        assert!(canvas::Program::<Message>::update(&still, &mut idle, &moved, bounds, mouse::Cursor::Available(Point::new(10.0, 10.0))).is_none(), "with Animations off and no bubble it never redraws for the pointer");
    }

    #[test]
    fn the_face_leans_only_a_little() {
        for d in [Vector::new(2000.0, 0.0), Vector::new(-2000.0, 0.0), Vector::new(0.0, 900.0), Vector::new(5.0, -3.0)] {
            let lean = face_lean(d, 1.0, 1.0);
            assert!(lean.x.abs() <= 2.6 && lean.y.abs() <= 1.6, "{lean:?}");
            assert!(lean.x * d.x >= 0.0 && lean.y * d.y >= 0.0, "it leans the pointer's way");
        }
        assert!(face_lean(Vector::new(400.0, 0.0), 1.0, 1.0).x > 2.2, "nearly all of it across the window");
    }

    #[test]
    fn the_pupils_point_at_the_pointer_and_stay_in_the_white() {
        for s in [1.0, 1.75] {
            let r = 5.0 * s;
            for d in [Vector::new(500.0, 0.0), Vector::new(-3.0, 4.0), Vector::new(0.0, -900.0), Vector::new(-200.0, 150.0), Vector::new(0.0, 0.0)] {
                let p = pupil_shift(d, r, s);
                let reach = (p.x * p.x + p.y * p.y).sqrt();
                assert!(reach + 0.58 * r < r, "the pupil stays inside the white's outline at {d:?}, scale {s}");
                assert!(p.x * d.x >= 0.0 && p.y * d.y >= 0.0 && (p.x * d.y - p.y * d.x).abs() < 1e-3, "it points at the pointer");
            }
            assert!(pupil_shift(Vector::new(300.0 * s, 0.0), r, s).x > 0.35 * r, "turned well over a few points off");
        }
    }

    #[test]
    fn the_bubble_stays_as_long_as_its_words_take() {
        assert_eq!(bubble_for("Hi"), 3.0);
        assert_eq!(bubble_for(&"x".repeat(200)), 7.0);
        let tip = "Tip: Double-click a fader to put it back at 0 dB";
        assert!((4.0..6.0).contains(&bubble_for(tip)), "{}", bubble_for(tip));
        // Every real line gets a first-time reader's time: no faster than
        // 15 letters a second after the moment to notice it.
        let lines = crate::tricks::TRICKS.iter().map(|t| format!("Tip: {}", t.words)).chain(["Your badges: 12 of 12 milestones, 22 of 22 tricks found".to_string()]);
        for l in lines {
            let n = l.chars().count() as f32;
            assert!(n / (bubble_for(&l) - 1.5) <= 15.0 || bubble_for(&l) == 7.0, "{l}: {} s", bubble_for(&l));
        }
    }

    #[test]
    fn the_bubble_steps_aside_under_the_pointer() {
        let words = "Tip: Double-click a fader to put it back at 0 dB".to_string();
        // Animations off: no following, but the bubble still steps aside.
        let roamer = Roamer { spot: Spot::At(Point::new(300.0, 400.0)), held_at: None, pose: Pose::default(), pop: 1.0, bubble: Some((words.clone(), 0.5)), scale: 1.0, follow: false, glance: None, kind: CatKind::Neither, heart: None, menu_open: false, ring: None, pointing: None, claw_side: None, leap_ends: None, figure: None };
        let size = Size::new(1280.0, 725.0);
        let (r, below, _) = bubble_layout(Point::new(300.0, 400.0), &words, 1.0, 1.0, size);
        assert!(!below && r.y + r.height < 400.0, "above the cat");
        let feet = Point::new(300.0, 400.0);
        assert!(roamer.over_bubble(feet, r.center(), size, false));
        assert!(!roamer.over_bubble(feet, Point::new(r.x - 40.0, r.y), size, false));
        let edge = Point::new(r.x - 11.0, r.center().y);
        assert!(!roamer.over_bubble(feet, edge, size, false) && roamer.over_bubble(feet, edge, size, true), "comes over at 8, stays to 14");
        let bounds = Rectangle { x: 0.0, y: 0.0, width: size.width, height: size.height };
        let moved = canvas::Event::Mouse(mouse::Event::CursorMoved { position: Point::ORIGIN });
        let mut hold = Hold::default();
        let mut go = |p: Point| {
            canvas::Program::<Message>::update(&roamer, &mut hold, &moved, bounds, mouse::Cursor::Available(p)).map(|a| {
                let (message, _, status) = a.into_inner();
                assert!(message.is_none() && status == iced::event::Status::Ignored, "the bubble never catches the move");
            }).is_some()
        };
        assert!(go(Point::new(900.0, 700.0)), "first sight");
        assert!(!go(Point::new(950.0, 650.0)), "nothing changes far off with Animations off");
        assert!(go(r.center()), "onto the bubble: redraw it faint");
        assert!(!go(Point::new(r.center().x + 3.0, r.center().y)), "still on it");
        assert!(go(Point::new(900.0, 700.0)), "off it: redraw it full");
    }

    // Drafted by Strata (Qwen), checked by Claude.
    #[test]
    fn its_acts_vary_and_never_repeat() {
        let all = [(Act::LookAround, 0.28), (Act::Stretch, 0.18), (Act::Groom, 0.18), (Act::Loaf, 0.18), (Act::Pounce, 0.18)];
        // Never the same act twice in a row, for any roll (and rolls out
        // of range don't panic).
        for last in std::iter::once(None).chain(all.iter().map(|(a, _)| Some(*a))) {
            for i in -5..=105 {
                let got = pick_act(last, i as f32 / 100.0);
                assert!(Some(got) != last, "{got:?} again after {last:?}");
            }
        }
        // Fresh: each act about as often as its weight.
        let share = |last: Option<Act>, act: Act| (0..1000).filter(|i| pick_act(last, *i as f32 / 1000.0) == act).count() as f32 / 1000.0;
        for (act, w) in all {
            assert!((share(None, act) - w).abs() < 0.02, "{act:?}");
        }
        // After a look around, the other four share it out by weight.
        for (act, w) in all.iter().skip(1) {
            assert!((share(Some(Act::LookAround), *act) - w / 0.72).abs() < 0.02, "{act:?}");
        }
    }

    #[test]
    fn its_ears_twitch_now_and_then() {
        // On Strata's plan (its draft rewrote itself halfway; Claude's).
        let (mut on, mut total) = (0usize, 0usize);
        let mut slots: std::collections::HashMap<i64, (f32, f32, f32)> = std::collections::HashMap::new();
        for i in 0..=60_000 {
            let t = i as f32 * 0.01;
            let v = ear_twitch(t);
            total += 1;
            assert!((-1.0..=1.0).contains(&v), "{v} at {t}");
            if v != 0.0 {
                on += 1;
                let e = slots.entry((t / 6.5).floor() as i64).or_insert((t, t, v.signum()));
                e.1 = t;
                assert_eq!(e.2, v.signum(), "one ear a slot, at {t}");
            }
        }
        let share = on as f32 / total as f32;
        assert!((0.01..0.06).contains(&share), "twitching {share}");
        assert!(slots.values().all(|(a, b, _)| b - a <= 0.2 + 1e-3), "one short twitch a slot");
        assert!(slots.values().any(|s| s.2 < 0.0) && slots.values().any(|s| s.2 > 0.0), "both ears");
        // Slot 0 by hand.
        let at = 1.0 + 4.0 * hash01(3);
        let side = if hash01(5) < 0.5 { -1.0 } else { 1.0 };
        assert!((ear_twitch(at + 0.1) - side).abs() < 1e-3);
        assert_eq!(ear_twitch(at - 0.01), 0.0);
        assert_eq!(ear_twitch(at + 0.21), 0.0);
    }

    #[test]
    fn it_walks_to_the_panel_to_rub_and_ignores_many_flips() {
        use crate::motion::Bloom;
        crate::widgets::overhang::test_perch(PERCH_FLOOR_OUTPUTS, Rectangle { x: 870.0, y: 520.0, width: 400.0, height: 350.0 });
        let now = Instant::now();
        let mut st = crate::app::new(true, None, None);
        st.ui_sounds = false;
        st.connected = true;
        st.last_activity = now;
        st.cat.perch = Some(PERCH_FLOOR_OUTPUTS);
        st.cat.x = 0.3;
        // One unmute: it strolls to the nearer end, by the strips, then
        // rubs leaning that way.
        st.cools.insert(Bloom::Mute(ChannelId::Input(0)), now);
        notice(&mut st, now);
        assert!(matches!(st.cat.walk, Some((_, to, _, Pace::Stroll)) if to == 0.0), "{:?}", st.cat.walk);
        assert_eq!(st.cat.rub_dir, 1.0, "leaning left, toward the strips");
        assert!(!matches!(mood(&st, now), Mood::Rub(_)), "not while it walks there");
        let start = st.cat.rub_at.expect("a rub planned");
        assert!(matches!(mood(&st, start + Duration::from_millis(100)), Mood::Rub(_)));
        // A press that flips many mutes at once: nothing.
        let mut m = crate::app::new(true, None, None);
        m.connected = true;
        let later = now + Duration::from_millis(50);
        for i in 0..3 {
            m.blooms.insert(Bloom::Mute(ChannelId::Input(i)), later);
        }
        notice(&mut m, later);
        assert!(m.cat.aww.is_none() && m.cat.rub_at.is_none(), "the M master isn't one thing");
    }

    #[test]
    fn the_walkway_is_never_a_place_it_goes() {
        // The owner, again and again: "the cat shouldnt be transparent". It
        // isn't among its spots on any page: with an empty spot it rests
        // there; with none it's smaller, on the top bar.
        WINDOW.with(|c| c.set(Some(Size::new(1264.0, 745.0))));
        let s = 1.74;
        let room = |s: f32| !usable(s, 1.0).is_empty();
        assert!(usable(s, 1.0).iter().all(|(id, _)| *id != PERCH_GROUND));
        assert_eq!(scale_for(1.0, 1.74, room), 1.0, "small where there's no room for the big cat");
        crate::widgets::overhang::test_perch(PERCH_FLOOR_SIDE, Rectangle { x: 820.0, y: 127.0, width: 140.0, height: 600.0 });
        let ids: Vec<u8> = usable(s, 1.0).into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids, vec![PERCH_FLOOR_SIDE], "only the empty spot");
        assert_eq!(scale_for(1.0, 1.74, room), 1.74, "big where there's room");
        // Still smaller where even the window's zoom has no room.
        assert_eq!(scale_for(1.5, 1.74, |s| s <= 1.0), 1.0);
        assert_eq!(scale_for(1.5, 1.74, |s| s <= 0.76), 0.75);
        WINDOW.with(|c| c.set(None));
        crate::widgets::overhang::test_perch(PERCH_FLOOR_SIDE, Rectangle { x: -900.0, y: -900.0, width: 1.0, height: 1.0 });
    }

    #[test]
    fn a_tip_about_a_strip_walks_over_and_taps_it() {
        crate::widgets::overhang::test_perch(PERCH_FLOOR_INPUTS, Rectangle { x: 800.0, y: 86.0, width: 300.0, height: 540.0 });
        crate::widgets::overhang::test_spot(1, Rectangle { x: 680.0, y: 86.0, width: 104.0, height: 540.0 });
        let t0 = Instant::now();
        let mut st = crate::app::new(true, None, None);
        st.ui_sounds = false;
        st.animations = true;
        st.cat.perch = Some(PERCH_FLOOR_INPUTS);
        st.cat.x = 0.5;
        let s = cat_scale(st.ui_scale);
        let v = plan_visit(&st, t0, s, TipSpot::Fader, "Tip: a fader").expect("a visit");
        // To the strip's fader, from the left of it it comes from the right:
        // its paw reaches the middle of the strip, halfway down.
        assert!((v.target.x - 732.0).abs() < 0.5 && (v.target.y - 356.0).abs() < 0.5, "{:?}", v.target);
        assert!(v.to.x > v.target.x, "it stands on the side it came from");
        // On the way: walking, see-through, no clicks; there: tapping,
        // then talking; then back where it was.
        let (p, walking, left, _, tap) = v.at(v.go / 2.0, s);
        assert!(walking && left && tap.is_none() && p.x < v.from.x);
        let (p, walking, _, _, tap) = v.at(v.go + 0.1, s);
        assert!(!walking && tap.is_some() && p == v.to);
        let (p, ..) = v.at(v.secs(), s);
        assert!(p.distance(v.from) < 0.5, "home again");
        // In the tick: the words come once the tap is done; it ends.
        st.cat.visit = Some(v.clone());
        tick(&mut st, t0 + Duration::from_secs_f32(v.go + 0.1));
        assert!(st.cat.bubble.is_none(), "not while tapping");
        tick(&mut st, t0 + Duration::from_secs_f32(v.go + TAP + 0.05));
        assert!(st.cat.bubble.as_ref().is_some_and(|(w, _)| w == "Tip: a fader"));
        tick(&mut st, t0 + Duration::from_secs_f32(v.secs() + 0.05));
        assert!(st.cat.visit.is_none());
        // Told to stay, or Animations off: it just says it.
        st.cat.staying = true;
        assert!(plan_visit(&st, t0, s, TipSpot::Fader, "x").is_none());
        // Only strip tips have a spot.
        assert!(tip_spot("reset") == Some(TipSpot::Fader) && tip_spot("rename") == Some(TipSpot::Name) && tip_spot("ms-keys").is_none() && tip_spot("views").is_none());
    }

    #[test]
    fn switching_pages_takes_it_off_the_walkway() {
        // On the walkway, mid-walk, when a page with an empty spot comes up:
        // straight up to the spot, solid (the owner: "the cat shouldnt be
        // transparent when switching between screens").
        WINDOW.with(|c| c.set(Some(Size::new(1264.0, 745.0))));
        crate::widgets::overhang::test_perch(PERCH_FLOOR_SIDE, Rectangle { x: 820.0, y: 127.0, width: 160.0, height: 600.0 });
        let t0 = Instant::now();
        let mut st = crate::app::new(true, None, None);
        st.ui_sounds = false;
        st.animations = true;
        st.connected = true;
        st.last_activity = t0;
        st.cat.perch = Some(PERCH_GROUND);
        st.cat.walk = Some((0.2, 0.8, t0, Pace::Stroll));
        tick(&mut st, t0 + Duration::from_millis(30));
        assert_eq!(st.cat.perch, Some(PERCH_FLOOR_SIDE), "off the walkway at once");
        assert!(st.cat.walk.is_none());
        WINDOW.with(|c| c.set(None));
        crate::widgets::overhang::test_perch(PERCH_FLOOR_SIDE, Rectangle { x: -900.0, y: -900.0, width: 1.0, height: 1.0 });
    }

    #[test]
    fn it_jumps_between_spots_and_points_at_tips() {
        // A jump: crouched, then up in an arc, then down on the new spot.
        let t0 = Instant::now();
        let l = Leap { from: Point::new(100.0, 500.0), to: Point::new(500.0, 500.0), perch: PERCH_FLOOR_SIDE, x: 0.4, start: t0, fly: 0.6 };
        let (p, crouch, air) = l.at(0.1, 1.74);
        assert!(p == l.from && crouch > 0.5 && air == 0.0, "crouching");
        let (p, crouch, air) = l.at(CROUCH + 0.3, 1.74);
        assert!(p.y < 500.0 - 60.0 && (p.x - 300.0).abs() < 1.0 && crouch == 0.0 && air > 0.9, "mid-air {p:?}");
        let (p, ..) = l.at(l.secs(), 1.74);
        assert_eq!(p, l.to, "landed");
        // In the tick: it lands on its new spot, nothing else meanwhile.
        crate::widgets::overhang::test_perch(PERCH_FLOOR_SIDE, Rectangle { x: 820.0, y: 127.0, width: 160.0, height: 600.0 });
        let mut st = crate::app::new(true, None, None);
        st.ui_sounds = false;
        st.cat.perch = Some(2);
        st.cat.leap = Some(l);
        tick(&mut st, t0 + Duration::from_secs_f32(0.3));
        assert!(st.cat.leap.is_some() && st.cat.perch == Some(2));
        tick(&mut st, t0 + Duration::from_secs_f32(l.secs() + 0.01));
        assert!(st.cat.leap.is_none() && st.cat.perch == Some(PERCH_FLOOR_SIDE) && st.cat.x == 0.4);
        // A strip tip: it points from where it is and says it at once.
        crate::widgets::overhang::test_perch(PERCH_FLOOR_INPUTS, Rectangle { x: 800.0, y: 86.0, width: 300.0, height: 540.0 });
        crate::widgets::overhang::test_spot(1, Rectangle { x: 680.0, y: 86.0, width: 104.0, height: 540.0 });
        let mut tip = crate::app::new(true, None, None);
        tip.ui_sounds = false;
        tip.animations = true;
        tip.cat.perch = Some(PERCH_FLOOR_INPUTS);
        // Pick until a strip tip comes up (tips go in turn).
        for _ in 0..40 {
            on_pointer(&mut tip, &Message::CatPick(CatPick::Tip));
            if tip.cat.point.is_some() {
                break;
            }
        }
        assert!(tip.cat.point.is_some_and(|(p, _)| (p.x - 732.0).abs() < 0.5), "it points at the strip");
        assert!(tip.cat.visit.is_none() && tip.cat.bubble.is_some(), "from where it is, saying it now");
    }

    /// What Audra plays for each action the cat video shows, and when:
    /// the real messages through `update` (its click sounds) and the
    /// cat's tick (its purr, meow, chirp, talk), into
    /// target/video-cat/heard.json for tools/checks/totalMix-video-cat.sh
    /// (the owner's rule: every app sound in the video). Nothing plays.
    /// Run with `cargo test -p audra --bin audra -- --ignored video_cat_sounds`.
    #[test]
    #[ignore]
    fn video_cat_sounds() {
        use crate::sounds::{Sound, TEST_HEARD};
        fn name(s: &Sound) -> String {
            match s {
                Sound::Babble(n) => format!("babble{}", n % 5),
                Sound::Chime(k) => format!("chime{k}"),
                Sound::Rise(k) => format!("rise{k}"),
                Sound::Fold(true) => "fold".into(),
                Sound::Fold(false) => "unfold".into(),
                other => format!("{other:?}").to_lowercase(),
            }
        }
        fn take(t: f32, out: &mut Vec<(f32, String)>) {
            TEST_HEARD.with(|h| out.extend(h.borrow_mut().drain(..).map(|s| (t, name(&s)))));
        }
        // `go` at 0 s, then the tick 30 times a second for `secs`.
        fn run(st: &mut TuxMix, go: &mut dyn FnMut(&mut TuxMix), secs: f32) -> Vec<(f32, String)> {
            // Not on air (the open-mic warning, a recording): there the
            // purr, meow and talk hold back, so the video's state is this one.
            assert!(!crate::app::on_air(st), "on air: the cat's sounds wouldn't play");
            TEST_HEARD.with(|h| h.borrow_mut().clear());
            let t0 = Instant::now();
            let mut out = Vec::new();
            go(st);
            take(0.0, &mut out);
            for k in 1..=((secs * 30.0) as u32) {
                let t = k as f32 / 30.0;
                tick(st, t0 + Duration::from_secs_f32(t));
                take(t, &mut out);
            }
            out
        }
        // At its big size, as on screen (its walks take as long).
        TEST_SIZE.with(|c| c.set(BIG));
        // The video's layout (the Mixer at 1600x900): its spot right of the
        // inputs, the floor under the outputs, ADAT7/8 beside it.
        crate::widgets::overhang::test_perch(PERCH_FLOOR_INPUTS, Rectangle { x: 792.0, y: 86.0, width: 496.0, height: 347.0 });
        crate::widgets::overhang::test_perch(PERCH_FLOOR_OUTPUTS, Rectangle { x: 874.0, y: 517.0, width: 414.0, height: 354.0 });
        crate::widgets::overhang::test_spot(spot_key(ChannelId::Input(10)), Rectangle { x: 689.0, y: 87.0, width: 103.0, height: 338.0 });
        let fresh = || {
            let mut st = crate::app::new(true, None, None);
            st.animations = true;
            st.ui_sounds = true;
            st.connected = true;
            st.helper_cat = true;
            st.cat.perch = Some(PERCH_FLOOR_INPUTS);
            // A little left of the middle (1019 px in the video), so the
            // nearer end is ADAT7/8's.
            st.cat.x = 0.45;
            st.cat.next_walk = Some(Instant::now() + Duration::from_secs(600));
            st
        };
        let send = |st: &mut TuxMix, m: Message| {
            let _ = crate::app::update(st, m);
        };
        let cid = ChannelId::Input(10);
        let mut all: Vec<(&str, Vec<(f32, String)>)> = Vec::new();
        all.push(("walk", run(&mut fresh(), &mut |st| st.cat.walk = Some((0.2, 0.8, Instant::now(), Pace::Stroll)), 2.0)));
        all.push(("jump", run(&mut fresh(), &mut |st| jump_now(st).unwrap(), 1.5)));
        all.push(("pet", run(&mut fresh(), &mut |st| send(st, Message::CatPoke), 2.0)));
        // Five pets a quarter of a second apart, as the video shows them.
        let mut angry = fresh();
        let mut heard = Vec::new();
        TEST_HEARD.with(|h| h.borrow_mut().clear());
        for i in 0..5 {
            send(&mut angry, Message::CatPoke);
            take(i as f32 * 0.25, &mut heard);
            std::thread::sleep(Duration::from_millis(250));
        }
        all.push(("angry", heard));
        all.push(("menu", run(&mut fresh(), &mut |st| { let m = action(st, "menu").unwrap(); send(st, m) }, 1.0)));
        // A strip tip (tips go in turn: the earlier picks' sounds dropped);
        // its words go in too, so the video shows the tip it heard.
        let words = std::cell::RefCell::new(String::new());
        all.push((
            "tip",
            run(
                &mut fresh(),
                &mut |st| {
                    for _ in 0..40 {
                        TEST_HEARD.with(|h| h.borrow_mut().clear());
                        (st.cat.point, st.cat.bubble) = (None, None);
                        send(st, Message::CatPick(CatPick::Tip));
                        if st.cat.point.is_some() {
                            break;
                        }
                    }
                    *words.borrow_mut() = st.cat.bubble.as_ref().map(|b| b.0.clone()).unwrap_or_default();
                },
                4.0,
            ),
        ));
        all.push(("talk", run(&mut fresh(), &mut |st| send(st, Message::CatPick(CatPick::Talk)), 3.0)));
        all.push(("girl", run(&mut fresh(), &mut |st| send(st, Message::CatPick(CatPick::Kind(CatKind::Girl))), 1.0)));
        all.push(("mute", run(&mut fresh(), &mut |st| send(st, Message::Mute(cid, true)), 1.5)));
        let mut muted = fresh();
        send(&mut muted, Message::Mute(cid, true));
        all.push(("unmute", run(&mut muted, &mut |st| send(st, Message::Mute(cid, false)), 6.0)));
        let mut undo = fresh();
        send(&mut undo, Message::Mute(cid, true));
        all.push(("undo", run(&mut undo, &mut |st| send(st, Message::Undo), 1.5)));
        all.push((
            "claw",
            run(
                &mut fresh(),
                &mut |st| {
                    st.cat.clawing = true;
                    plan_rub_to(st, Instant::now(), Some(0.0));
                },
                1.5,
            ),
        ));
        all.push(("stretch", run(&mut fresh(), &mut |st| st.cat.act = Some((Act::Stretch, Instant::now())), 2.0)));
        all.push(("groom", run(&mut fresh(), &mut |st| st.cat.act = Some((Act::Groom, Instant::now())), 2.5)));
        let mut json: serde_json::Map<String, serde_json::Value> = all.iter().map(|(k, v)| (k.to_string(), serde_json::json!(v.iter().map(|(t, n)| serde_json::json!([((t * 1000.0).round() / 1000.0) as f64, n])).collect::<Vec<_>>()))).collect();
        json.insert("_tip_words".into(), serde_json::json!(words.borrow().clone()));
        let json = serde_json::Value::Object(json);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/video-cat");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("heard.json"), serde_json::to_string_pretty(&json).unwrap()).unwrap();
        crate::widgets::overhang::test_perch(PERCH_FLOOR_OUTPUTS, Rectangle { x: -900.0, y: -900.0, width: 1.0, height: 1.0 });
        TEST_SIZE.with(|c| c.set(SIZE));
    }

    #[test]
    fn a_hand_on_any_strip_in_its_row_can_set_it_rubbing() {
        // The owner's window, 1264x745: its spot right of the inputs, AN1
        // at the far left of the row (Fable's review: only the last two
        // strips counted, never AN1 or AN2).
        crate::widgets::overhang::test_perch(PERCH_FLOOR_INPUTS, Rectangle { x: 792.0, y: 86.0, width: 160.0, height: 552.0 });
        crate::widgets::overhang::test_spot(spot_key(ChannelId::Input(0)), Rectangle { x: 12.0, y: 86.0, width: 104.0, height: 520.0 });
        let fresh = || {
            let mut st = crate::app::new(true, None, None);
            st.ui_sounds = false;
            st.animations = true;
            st.cat.perch = Some(PERCH_FLOOR_INPUTS);
            st.cat.x = 0.6;
            st
        };
        // A fader moved by hand is noticed; one from a remote surface isn't.
        let mut st = fresh();
        strip_touched(&mut st, ChannelId::Input(0));
        assert!(st.cat.touched.is_some_and(|(c, _)| c == ChannelId::Input(0)));
        let mut remote = fresh();
        remote.from_remote = true;
        strip_touched(&mut remote, ChannelId::Input(0));
        assert!(remote.cat.touched.is_none());
        // Most of the time it goes to the left end and rubs or scratches.
        let t0 = Instant::now();
        let mut went = 0;
        for i in 0..40u64 {
            let mut st = fresh();
            fuss_near(&mut st, ChannelId::Input(0), t0 + Duration::from_millis(37 * i));
            if st.cat.fussed.is_some() {
                went += 1;
                assert!(st.cat.rub_dir == 1.0 && st.cat.walk.is_some_and(|w| w.1 == 0.0), "to the left end, the panel on its left");
            }
        }
        assert!((14..=38).contains(&went), "most times, not every time: {went} of 40");
        // A strip in another row doesn't count.
        crate::widgets::overhang::test_spot(spot_key(ChannelId::Output(0)), Rectangle { x: 12.0, y: 660.0, width: 104.0, height: 300.0 });
        let mut st = fresh();
        for i in 0..40u64 {
            fuss_near(&mut st, ChannelId::Output(0), t0 + Duration::from_millis(37 * i));
        }
        assert!(st.cat.fussed.is_none());
    }

    #[test]
    fn a_page_change_drops_an_old_point_and_lands_a_jump() {
        let mut st = crate::app::new(true, None, None);
        st.ui_sounds = false;
        st.cat.perch = Some(PERCH_FLOOR_INPUTS);
        let t0 = Instant::now();
        tick(&mut st, t0);
        st.cat.point = Some((Point::new(500.0, 100.0), t0));
        st.cat.leap = Some(Leap { from: Point::new(800.0, 400.0), to: Point::new(900.0, 700.0), perch: PERCH_FLOOR_OUTPUTS, x: 0.3, start: t0, fly: 0.6 });
        crate::widgets::overhang::forget_marks();
        tick(&mut st, t0 + Duration::from_millis(30));
        assert!(st.cat.point.is_none() && st.cat.leap.is_none(), "the tick re-homes it on the new page");
        // And pointing ends with its words.
        st.cat.point = Some((Point::new(500.0, 100.0), t0));
        st.cat.bubble = None;
        tick(&mut st, t0 + Duration::from_secs(4));
        assert!(st.cat.point.is_none());
    }

    #[test]
    fn with_its_menu_open_it_stays_and_animations_off_lands_a_jump() {
        crate::widgets::overhang::test_perch(PERCH_FLOOR_INPUTS, Rectangle { x: 792.0, y: 86.0, width: 300.0, height: 540.0 });
        crate::widgets::overhang::test_perch(PERCH_FLOOR_SIDE, Rectangle { x: 820.0, y: 640.0, width: 300.0, height: 100.0 });
        let t0 = Instant::now();
        let fresh = || {
            let mut st = crate::app::new(true, None, None);
            st.ui_sounds = false;
            st.animations = true;
            st.connected = true;
            st.cat.perch = Some(PERCH_FLOOR_INPUTS);
            st.cat.x = 0.4;
            st.cat.next_walk = Some(t0);
            st.cat.next_act = Some(t0 + Duration::from_secs(600));
            st
        };
        // The control: with no menu its walk, due, does start.
        let mut free = fresh();
        let mut started = false;
        // (Its first look at these spots counts as a new page and resets
        // its walk timer, 8 to 20 s: 35 s covers it.)
        for i in 1..=140u64 {
            tick(&mut free, t0 + Duration::from_millis(250 * i));
            started |= free.cat.leap.is_some() || free.cat.walk.is_some();
        }
        assert!(started, "control: nothing started; next_walk {:?} mood {:?} held {:?}", free.cat.next_walk.map(|w| w.saturating_duration_since(t0)), mood(&free, t0), held_mood(&free, t0));
        let mut st = fresh();
        st.cat.menu = Some(Rectangle { x: 900.0, y: 300.0, width: 60.0, height: 80.0 });
        // Its walk is due, many times over: nothing starts while the menu
        // is open, and no rub either.
        for i in 1..=140u64 {
            tick(&mut st, t0 + Duration::from_millis(250 * i));
        }
        assert!(st.cat.leap.is_none() && st.cat.walk.is_none(), "it stayed with its menu open");
        plan_rub_to(&mut st, t0, Some(0.0));
        assert!(st.cat.walk.is_none(), "no walk over to rub with its menu open");
        // Pointing at a strip that scrolls away: the point goes.
        crate::widgets::overhang::test_spot(3, Rectangle { x: 400.0, y: 86.0, width: 104.0, height: 520.0 });
        st.cat.point = Some((Point::new(452.0, 98.0), t0 + Duration::from_secs(10)));
        tick(&mut st, t0 + Duration::from_secs_f32(10.1));
        assert!(st.cat.point.is_some(), "the strip is there: it points");
        crate::widgets::overhang::test_spot(3, Rectangle { x: -900.0, y: -900.0, width: 1.0, height: 1.0 });
        tick(&mut st, t0 + Duration::from_secs_f32(10.2));
        assert!(st.cat.point.is_none(), "scrolled away: the point goes");
        // A jump under way when Animations go off: it's there at once.
        st.cat.menu = None;
        st.cat.leap = Some(Leap { from: Point::new(900.0, 600.0), to: Point::new(950.0, 720.0), perch: PERCH_FLOOR_SIDE, x: 0.6, start: t0 + Duration::from_secs(20), fly: 0.6 });
        st.animations = false;
        tick(&mut st, t0 + Duration::from_secs_f32(20.1));
        assert!(st.cat.leap.is_none() && st.cat.perch == Some(PERCH_FLOOR_SIDE));
        crate::widgets::overhang::test_perch(PERCH_FLOOR_SIDE, Rectangle { x: -900.0, y: -900.0, width: 1.0, height: 1.0 });
    }

    #[test]
    fn in_the_air_it_tilts_with_the_arc() {
        let t0 = Instant::now();
        let flat = Leap { from: Point::new(100.0, 500.0), to: Point::new(400.0, 500.0), perch: PERCH_FLOOR_SIDE, x: 0.5, start: t0, fly: 0.6 };
        // On the ground: level. Going up: nose up; coming down: nose down;
        // the top of the arc: level.
        assert_eq!(flat.pitch(0.05, 1.0), 0.0);
        assert!(flat.pitch(CROUCH + 0.1, 1.0) > 0.1);
        assert!(flat.pitch(CROUCH + 0.5, 1.0) < -0.1);
        assert!(flat.pitch(CROUCH + 0.3, 1.0).abs() < 0.02);
        assert_eq!(flat.pitch(flat.secs(), 1.0), 0.0);
        // A jump down: nose down most of the way, never past the cap.
        let down = Leap { to: Point::new(150.0, 900.0), ..flat };
        assert!(down.pitch(CROUCH + 0.35, 1.0) < -0.2);
        for i in 0..40 {
            assert!(down.pitch(i as f32 * 0.03, 1.0).abs() <= 0.45);
        }
    }

    #[test]
    fn the_control_socket_can_drive_and_read_it() {
        // `audra_cat` / `audra_cat_state` (the owner, 2026-11-30: "a mcp
        // layer added to test the cat different interactions").
        crate::widgets::overhang::test_perch(PERCH_FLOOR_INPUTS, Rectangle { x: 800.0, y: 86.0, width: 300.0, height: 540.0 });
        crate::widgets::overhang::test_perch(PERCH_FLOOR_SIDE, Rectangle { x: 820.0, y: 640.0, width: 300.0, height: 100.0 });
        let mut st = crate::app::new(true, None, None);
        st.ui_sounds = false;
        st.cat.perch = Some(PERCH_FLOOR_INPUTS);
        st.cat.x = 0.3;
        let r = report(&st);
        assert_eq!(r["perch"], PERCH_FLOOR_INPUTS);
        assert!(r["feet"].is_array() && r["spots"].as_array().is_some_and(|a| a.len() >= 2));
        assert_eq!(r["jumping"], false);
        // Every named action gives its message; a wrong name says what's there.
        for name in ["pet", "menu", "close", "talk", "tip", "badges", "nap", "wake", "stay", "wander", "hide", "boy", "girl", "neither", "show"] {
            assert!(action(&st, name).is_ok(), "{name}");
        }
        assert!(action(&st, "fly").is_err_and(|e| e.contains("jump")));
        assert!(matches!(action(&st, "menu"), Ok(Message::CatMenu(_))));
        // A jump: to the other spot, shown in the report.
        assert!(jump_now(&mut st).is_ok());
        assert!(st.cat.leap.is_some_and(|l| l.perch == PERCH_FLOOR_SIDE));
        assert_eq!(report(&st)["jumping"], true);
        // Nowhere to jump from when it isn't on a spot.
        let mut off = crate::app::new(true, None, None);
        off.cat.perch = None;
        assert!(jump_now(&mut off).is_err());
        crate::widgets::overhang::test_perch(PERCH_FLOOR_SIDE, Rectangle { x: -900.0, y: -900.0, width: 1.0, height: 1.0 });
    }

    #[test]
    fn the_cat_is_never_a_mix_change() {
        // Fable's review: a pet, a drag or a menu pick took an undo step,
        // marked the snapshot changed and was refused under the lock.
        let mut st = crate::app::new(true, None, None);
        st.ui_sounds = false;
        st.snapshot_dirty = false;
        let undo = st.undo_stack.len();
        for m in [Message::CatPoke, Message::CatDrag(300.0, 300.0), Message::CatDrag(320.0, 300.0), Message::CatDrop(320.0, 300.0), Message::CatHead(true), Message::CatMenu(Rectangle { x: 300.0, y: 230.0, width: 44.0, height: 76.0 }), Message::CatPick(CatPick::Stay), Message::CatMenuClose] {
            let _ = crate::app::update(&mut st, m);
        }
        assert_eq!(st.undo_stack.len(), undo, "no undo step");
        assert!(!st.snapshot_dirty, "the snapshot isn't changed");
        // Under Lock UI it still works.
        st.ui_locked = true;
        st.cat.petted = None;
        st.cat.pets.clear();
        let _ = crate::app::update(&mut st, Message::CatPoke);
        assert!(st.cat.petted.is_some(), "petted while locked");
        let _ = crate::app::update(&mut st, Message::CatPick(CatPick::Kind(CatKind::Boy)));
        assert_eq!(st.cat_kind, CatKind::Boy);
    }

    #[test]
    fn it_reacts_differently_to_different_things() {
        let t0 = Instant::now();
        let mut st = crate::app::new(true, None, None);
        st.ui_sounds = false;
        st.connected = true;
        st.last_activity = t0;
        // Too many pets in a row: cross, and no more purring for a while.
        for _ in 0..ANGRY_PETS {
            on_pointer(&mut st, &Message::CatPoke);
        }
        assert!(matches!(mood(&st, Instant::now()), Mood::Angry(_)));
        assert!(Mood::Angry(0.1).settled(), "it stays put while cross");
        st.cat.angry = None;
        // A mute going on: aww; let go: it likes that and rubs.
        use crate::motion::Bloom;
        let cid = ChannelId::Input(0);
        st.blooms.insert(Bloom::Mute(cid), Instant::now());
        notice(&mut st, Instant::now());
        assert!(matches!(mood(&st, Instant::now()), Mood::Aww(_)));
        st.cools.insert(Bloom::Mute(cid), Instant::now() + Duration::from_millis(5));
        notice(&mut st, Instant::now() + Duration::from_millis(10));
        assert!(matches!(mood(&st, Instant::now() + Duration::from_millis(20)), Mood::Rub(_)));
        let rub = with_mood(Pose::default(), Mood::Rub(RUB / 6.0), false);
        assert!(rub.lean > 0.05 && rub.happy, "leaning into the panel, eyes happy");
        // Undo: a tilt.
        st.cat.likes = None;
        st.cat.aww = None;
        undo_seen(&mut st);
        assert!(matches!(mood(&st, Instant::now()), Mood::Tilt(_)));
        assert!(with_mood(Pose::default(), Mood::Tilt(TILT / 2.0), false).tilt > 0.2);
        // A quiet minute: resting, eyes half shut; three: asleep.
        st.cat.tilt = None;
        st.last_activity = t0 - REST_AFTER;
        assert!(matches!(held_mood(&st, Instant::now()), Mood::Resting));
        assert!(with_mood(Pose::default(), Mood::Resting, false).lids > 0.4);
        st.last_activity = t0 - DOZE_AFTER;
        assert!(matches!(held_mood(&st, Instant::now()), Mood::Dozing));
        // Cross: ears flat, eyes narrowed, tail puffed, a hiss.
        let cross = with_mood(Pose::default(), Mood::Angry(0.2), false);
        assert!(cross.angry && cross.puff > 0.5 && cross.ears >= 1.0 && cross.mouth > 0.3);
    }

    #[test]
    fn its_menu_turns_pages_and_plays_every_trick() {
        let mut st = crate::app::new(true, None, None);
        st.ui_sounds = false;
        st.animations = true;
        let at = Rectangle { x: 380.0, y: 230.0, width: 44.0, height: 76.0 };
        on_pointer(&mut st, &Message::CatMenu(at));
        // A page turn keeps the menu open; opening it again starts on its
        // first page.
        on_pointer(&mut st, &Message::CatPick(CatPick::Page(MenuPage::Tricks)));
        assert!(menu_open(&st) && st.cat.page == MenuPage::Tricks);
        on_pointer(&mut st, &Message::CatMenuClose);
        on_pointer(&mut st, &Message::CatMenu(at));
        assert_eq!(st.cat.page, MenuPage::Main);
        // Every trick plays its own animation, and the menu stays for the
        // next one.
        on_pointer(&mut st, &Message::CatPick(CatPick::Page(MenuPage::Tricks)));
        for show in Show::ALL {
            on_pointer(&mut st, &Message::CatPick(CatPick::Show(show)));
            assert!(menu_open(&st), "{show:?} closed the menu");
            let now = Instant::now();
            let playing = match show {
                Show::Stretch => matches!(st.cat.act, Some((Act::Stretch, _))),
                Show::Groom => matches!(st.cat.act, Some((Act::Groom, _))),
                Show::LookAround => matches!(st.cat.act, Some((Act::LookAround, _))),
                Show::Loaf => matches!(st.cat.act, Some((Act::Loaf, _))),
                Show::Pounce => matches!(st.cat.act, Some((Act::Pounce, _))),
                Show::Pet => st.cat.petted.is_some(),
                Show::Flinch => matches!(mood(&st, now), Mood::Flinch(_)),
                Show::Cheer => matches!(mood(&st, now), Mood::Cheer(_)),
                Show::Angry => matches!(mood(&st, now), Mood::Angry(_)),
                Show::Nod => matches!(mood(&st, now), Mood::Nod(_)),
                Show::Rub => matches!(mood(&st, now), Mood::Rub(_)),
                Show::Aww => matches!(mood(&st, now), Mood::Aww(_)),
                Show::Tilt => matches!(mood(&st, now), Mood::Tilt(_)),
            };
            assert!(playing, "{show:?} didn't play");
        }
        // The helpers page lists the cat first, lit.
        on_pointer(&mut st, &Message::CatPick(CatPick::Page(MenuPage::Helpers)));
        assert!(menu_open(&st) && st.cat.page == MenuPage::Helpers);
    }

    #[test]
    fn a_click_pets_it_and_a_right_click_opens_its_menu() {
        let mut st = crate::app::new(true, None, None);
        st.ui_sounds = false;
        // A click: petted, no words (they're in the menu now).
        on_pointer(&mut st, &Message::CatPoke);
        assert!(st.cat.petted.is_some() && st.cat.bubble.is_none());
        // Asleep because you said so, a click wakes it.
        on_pointer(&mut st, &Message::CatPick(CatPick::Nap));
        assert!(matches!(held_mood(&st, Instant::now()), Mood::Dozing));
        on_pointer(&mut st, &Message::CatPoke);
        assert!(!st.cat.napping && !matches!(held_mood(&st, Instant::now()), Mood::Dozing), "woken");
        // The menu opens where it was right-clicked; a pick closes it.
        on_pointer(&mut st, &Message::CatMenu(Rectangle { x: 380.0, y: 230.0, width: 44.0, height: 76.0 }));
        assert!(menu_open(&st));
        on_pointer(&mut st, &Message::CatPick(CatPick::Tip));
        assert!(!menu_open(&st) && st.cat.bubble.as_ref().is_some_and(|(w, _)| w.starts_with("Tip: ") || w.starts_with("You've found")));
        on_pointer(&mut st, &Message::CatPick(CatPick::Badges));
        assert!(st.cat.bubble.as_ref().is_some_and(|(w, _)| w.starts_with("Your badges")));
        // Stay here: no walk is set off; Wander about sets one off soon.
        on_pointer(&mut st, &Message::CatPick(CatPick::Stay));
        assert!(st.cat.staying);
        on_pointer(&mut st, &Message::CatPick(CatPick::Wander));
        assert!(!st.cat.staying && st.cat.next_walk.is_some());
        // Which cat: kept, and saved.
        st.prefs_dirty = false;
        on_pointer(&mut st, &Message::CatPick(CatPick::Kind(CatKind::Girl)));
        assert_eq!(st.cat_kind, CatKind::Girl);
        assert!(st.prefs_dirty);
        assert_eq!(CatKind::from_key(CatKind::Boy.key()), CatKind::Boy);
        assert_eq!(CatKind::from_key("anything else"), CatKind::Neither);
        // Hide: off, with a word on where it comes back.
        on_pointer(&mut st, &Message::CatMenuClose);
        on_pointer(&mut st, &Message::CatPick(CatPick::Hide));
        assert!(!st.helper_cat && st.notice.as_ref().is_some_and(|(n, _)| n.contains("View page")));
        // A right-click on it publishes the menu; elsewhere it doesn't.
        let at = Point::new(300.0, 300.0);
        let roamer = Roamer { spot: Spot::At(at), held_at: None, pose: Pose::default(), pop: 1.0, bubble: None, scale: 1.0, follow: false, glance: None, kind: CatKind::Boy, heart: None, menu_open: false, ring: None, pointing: None, claw_side: None, leap_ends: None, figure: None };
        let bounds = Rectangle { x: 0.0, y: 0.0, width: 1280.0, height: 725.0 };
        let right = canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right));
        let go = |p: Point| canvas::Program::<Message>::update(&roamer, &mut Hold::default(), &right, bounds, mouse::Cursor::Available(p)).map(|a| a.into_inner());
        assert!(matches!(go(Point::new(300.0, 290.0)), Some((Some(Message::CatMenu(r)), _, iced::event::Status::Captured)) if r.contains(Point::new(300.0, 290.0))), "its menu opens beside its own box");
        assert!(go(Point::new(500.0, 290.0)).is_none(), "beside it, the mixer gets it");
    }

    #[test]
    fn the_big_cat_stands_on_open_floor_and_shrinks_back_without_it() {
        // At twice the size (s 1.74 at 100%), a heading with strips right
        // over it has no room for its ears; the open floor past the
        // Control Room has.
        let s = 1.74;
        let heading = Rectangle { x: 100.0, y: 400.0, width: 400.0, height: 18.0 };
        let floor = Rectangle { x: 780.0, y: 160.0, width: 174.0, height: 560.0 };
        let above = Above { ui: 1.0, strips: vec![Rectangle { x: 120.0, y: 100.0, width: 100.0, height: 300.0 + UNDER_KEYS }], rows: Vec::new(), bar_foot: Some(48.0) };
        let all = vec![(2, heading), (PERCH_FLOOR_OUTPUTS, floor)];
        let ids: Vec<u8> = pick_perches(all.clone(), s, &above).into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids, vec![PERCH_FLOOR_OUTPUTS], "big: the floor only");
        // At the first size the heading's keys are clear of its ears too.
        let small: Vec<u8> = pick_perches(vec![(2, Rectangle { y: 500.0, ..heading })], 1.0, &above).into_iter().map(|(id, _)| id).collect();
        assert_eq!(small, vec![2]);
        // A floor too short for it standing isn't room.
        assert!(!room_above(PERCH_FLOOR_INPUTS, Rectangle { height: 100.0, ..floor }, s, &above));
        // On the floor it stands inside, just above the strips' feet.
        let feet = feet_on(PERCH_FLOOR_OUTPUTS, floor, 0.5, s);
        assert!(feet.y < floor.y + floor.height && feet.y > floor.y + floor.height - 20.0, "{feet:?}");
        // The big cat can't squeeze onto the 48 px top bar.
        let bar = vec![(PERCH_TOP_BAR, Rectangle { x: 367.0, y: 0.0, width: 95.0, height: 48.0 })];
        assert!(pick_perches(bar.clone(), s, &above).is_empty());
        assert_eq!(pick_perches(bar, 1.0, &above).len(), 1);
        // Big only with room; else its first size, never gone for want of it.
        assert_eq!(scale_for(1.0, 1.74, |_| true), 1.74);
        assert_eq!(scale_for(1.0, 1.74, |_| false), 1.0);
        assert_eq!(scale_for(1.5, 1.74, |s| s < 2.0), 1.5, "at 150% the big cat has no room");
        // In a small window's fallback the cat's scale is the zoom, and the
        // strips' measures are the zoom's too (Fable's review: they shrank).
        let at_zoom = Above { ui: 1.0, ..above };
        let fallback: Vec<u8> = pick_perches(vec![(2, Rectangle { y: 500.0, ..heading })], 1.0, &at_zoom).into_iter().map(|(id, _)| id).collect();
        assert_eq!(fallback, vec![2]);
        // The bubble's words at the window's zoom whatever the cat's size.
        let words = "Tip: a word or two".to_string();
        let (small_r, ..) = bubble_layout(Point::new(600.0, 600.0), &words, 1.0, 1.0, Size::new(1280.0, 725.0));
        let (big_r, ..) = bubble_layout(Point::new(600.0, 600.0), &words, s, 1.0, Size::new(1280.0, 725.0));
        assert_eq!((small_r.width, small_r.height), (big_r.width, big_r.height));
        assert!(big_r.y + big_r.height <= 600.0 - EARS * s, "clear of the big cat's ears");
        // What catches it grows with it.
        let at = Point::new(300.0, 300.0);
        let big = Roamer { spot: Spot::At(at), held_at: None, pose: Pose::default(), pop: 1.0, bubble: None, scale: s, follow: false, glance: None, kind: CatKind::Neither, heart: None, menu_open: false, ring: None, pointing: None, claw_side: None, leap_ends: None, figure: None };
        let b = big.catch_box(at);
        assert!((b.height - 74.0 * s).abs() < 0.5 && (b.width - 44.0 * s).abs() < 0.5, "{b:?}");
    }

    #[test]
    fn resting_on_its_head_over_keys_shoos_it_along() {
        // A cat sitting on a heading (perch 2), another perch (3) to go to.
        let wide = Rectangle { x: 100.0, y: 400.0, width: 400.0, height: 18.0 };
        crate::widgets::overhang::test_perch(2, wide);
        crate::widgets::overhang::test_perch(3, Rectangle { x: 100.0, y: 600.0, width: 400.0, height: 18.0 });
        let roamer = Roamer { spot: Spot::Perch { id: Some(2), x: 0.3, walk: None, edge: None }, held_at: None, pose: Pose::default(), pop: 1.0, bubble: None, scale: 1.0, follow: false, glance: None, kind: CatKind::Neither, heart: None, menu_open: false, ring: None, pointing: None, claw_side: None, leap_ends: None, figure: None };
        let feet = roamer.spot.feet(1.0, 1.0).expect("on its heading").0;
        // A strip above the heading: its keys end above the cat's ears (or
        // it couldn't sit here), but its card's foot, the Main 1/2
        // selector, reaches down over its head.
        let keys = Rectangle { x: feet.x - 60.0, y: feet.y - 140.0, width: 120.0, height: 79.0 };
        // The heading it sits in is busy across its width, but low: its
        // head stays clear of it (a row about 24 px tall, its feet 4 under
        // the middle's foot).
        crate::widgets::overhang::test_perch(BUSY_HEADINGS + 2, Rectangle { x: 100.0, y: feet.y - 25.0, width: 400.0, height: 24.0 });
        crate::widgets::overhang::test_spot(7001, keys);
        assert!(roamer.head_over_keys(feet) && !keys.intersects(&cat_box(feet, 1.0)));
        assert_eq!(roamer.spot.feet(1.0, 1.0).map(|f| f.0), Some(feet), "still on its heading");
        let bounds = Rectangle { x: 0.0, y: 0.0, width: 1280.0, height: 725.0 };
        let moved = canvas::Event::Mouse(mouse::Event::CursorMoved { position: Point::ORIGIN });
        let mut hold = Hold::default();
        let go = |p: Point, hold: &mut Hold| canvas::Program::<Message>::update(&roamer, hold, &moved, bounds, mouse::Cursor::Available(p)).map(|a| a.into_inner());
        let head = head_box(feet, 1.0).center();
        let (message, _, status) = go(head, &mut hold).expect("told");
        assert!(matches!(message, Some(Message::CatHead(true))) && status == iced::event::Status::Ignored, "the key under it still gets the move");
        assert!(go(Point::new(head.x + 3.0, head.y), &mut hold).is_none(), "told once");
        assert!(matches!(go(Point::new(head.x, head.y - 200.0), &mut hold), Some((Some(Message::CatHead(false)), _, _))));
        go(head, &mut hold);
        let left = canvas::Event::Mouse(mouse::Event::CursorLeft);
        let out = canvas::Program::<Message>::update(&roamer, &mut hold, &left, bounds, mouse::Cursor::Unavailable).map(|a| a.into_inner().0);
        assert!(matches!(out, Some(Some(Message::CatHead(false)))), "leaving the window from its head");
        // Under a panel (the cursor levitated) it isn't on its head.
        let mut under = Hold::default();
        assert!(canvas::Program::<Message>::update(&roamer, &mut under, &moved, bounds, mouse::Cursor::Levitating(head)).is_none());
        // A dropped or pinned cat is never shooed.
        let dropped = Roamer { spot: Spot::At(feet), bubble: None, figure: None, ..roamer };
        let mut d = Hold::default();
        assert!(canvas::Program::<Message>::update(&dropped, &mut d, &moved, bounds, mouse::Cursor::Available(head)).is_none());
        assert!(!head_box(feet, 1.0).intersects(&Rectangle { y: feet.y - 33.0, height: 35.0, ..cat_box(feet, 1.0) }), "the head never takes a poke's place");
        // On the heading a press on its head goes through to the keys;
        // dropped in open space the head catches like the body.
        let press = canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let at = |r: &Roamer, p: Point| canvas::Program::<Message>::update(r, &mut Hold::default(), &press, bounds, mouse::Cursor::Available(p)).map(|a| a.into_inner().2);
        assert!(at(&roamer, head).is_none(), "on a perch the head lets the press through");
        let ears = Point::new(feet.x, feet.y - 68.0);
        for p in [head, ears, Point::new(feet.x, feet.y - 10.0)] {
            assert_eq!(at(&dropped, p), Some(iced::event::Status::Captured), "a dropped cat catches at {p:?}");
            assert_eq!(canvas::Program::<Message>::mouse_interaction(&dropped, &Hold::default(), bounds, mouse::Cursor::Available(p)), mouse::Interaction::Grab);
        }
        // On a perch with nothing under its head, the whole cat catches,
        // and resting on its head doesn't shoo it (the owner, 2026-12-09:
        // "helper click box isnt the whole cat").
        crate::widgets::overhang::test_spot(7001, Rectangle { x: -900.0, y: -900.0, width: 1.0, height: 1.0 });
        assert!(!roamer.head_over_keys(feet));
        for p in [head, ears] {
            assert_eq!(at(&roamer, p), Some(iced::event::Status::Captured), "a perched cat catches at {p:?} with no keys above");
            assert_eq!(canvas::Program::<Message>::mouse_interaction(&roamer, &Hold::default(), bounds, mouse::Cursor::Available(p)), mouse::Interaction::Grab);
        }
        assert!(go(head, &mut Hold::default()).is_none_or(|(m, ..)| !matches!(m, Some(Message::CatHead(true)))), "no shoo with nothing under its head");

        // In the state: passing over does nothing; resting there does.
        let t0 = Instant::now();
        let mut state = crate::app::new(true, None, None);
        state.cat.perch = Some(2);
        state.cat.x = 0.3;
        state.cat.next_walk = Some(t0 + Duration::from_secs(60));
        head_hover(&mut state, true, t0);
        tick(&mut state, t0 + Duration::from_millis(100));
        assert!(state.cat.walk.is_none(), "not on the way past");
        tick(&mut state, t0 + Duration::from_millis(400));
        assert!(state.cat.walk.is_some_and(|(from, to, _, pace)| from == 0.3 && to == 0.85 && pace == Pace::Stroll), "resting: off to the far side");
        assert_eq!(crate::app::tick_interval(&state), Duration::from_millis(33), "just used: the fast tick");
        state.last_activity = Instant::now().checked_sub(Duration::from_secs(60)).unwrap_or(state.last_activity);
        state.boot_sweep = None;
        assert_eq!(crate::app::tick_interval(&state), Duration::from_millis(33), "walking: the full rate, even on an idle mixer (its legs flickered at 50 ms)");
        // Not while it speaks or just after a poke.
        let mut state = crate::app::new(true, None, None);
        state.cat.perch = Some(2);
        state.cat.bubble = Some(("Tip: hello there".into(), t0));
        assert!(!shoo(&mut state, t0 + Duration::from_millis(500)), "not mid-sentence");
        state.cat.bubble = None;
        state.cat.poked = Some(t0);
        assert!(!shoo(&mut state, t0 + Duration::from_millis(500)), "not right after a poke");
        // Never from the top bar.
        state.cat.poked = None;
        state.cat.perch = Some(PERCH_TOP_BAR);
        assert!(!shoo(&mut state, t0));
    }

    #[test]
    fn a_short_heading_sends_it_elsewhere_or_keeps_it() {
        crate::widgets::overhang::test_perch(2, Rectangle { x: 100.0, y: 400.0, width: 100.0, height: 18.0 });
        let t0 = Instant::now();
        let mut state = crate::app::new(true, None, None);
        state.cat.perch = Some(2);
        state.cat.x = 0.3;
        assert!(!shoo(&mut state, t0), "too short and nowhere else: it stays (no ping-pong)");
        crate::widgets::overhang::test_perch(3, Rectangle { x: 100.0, y: 600.0, width: 400.0, height: 18.0 });
        assert!(shoo(&mut state, t0));
        assert!(state.cat.leap.is_some_and(|l| l.perch == 3) && state.cat.leaving_for.is_none(), "it jumps to the other perch, no door");
        // With Animations off it's simply there.
        let mut still = crate::app::new(true, None, None);
        still.animations = false;
        still.cat.perch = Some(2);
        still.cat.x = 0.3;
        assert!(shoo(&mut still, t0) && still.cat.perch == Some(3) && still.cat.walk.is_none());
    }

    #[test]
    fn it_walks_off_the_end_and_sinks_before_popping_up_elsewhere() {
        let short = Rectangle { x: 100.0, y: 400.0, width: 100.0, height: 18.0 };
        crate::widgets::overhang::test_perch(2, short);
        crate::widgets::overhang::test_perch(3, Rectangle { x: 100.0, y: 600.0, width: 400.0, height: 18.0 });
        let t0 = Instant::now();
        let mut state = crate::app::new(true, None, None);
        state.cat.perch = Some(2);
        state.cat.x = 0.3;
        state.cat.leaving_for = Some(3);
        state.cat.walk = Some((0.3, 0.0, t0, Pace::Off));
        // The walk to the end doesn't slow to a stop: it reaches the end at
        // 70 px a second, the pace it walks off at, even on a short heading
        // (60 px of ground across this one), where an ordinary walk eases
        // to a stop.
        let pace_at_end = |off: bool| {
            let pace = if off { Pace::Off } else { Pace::Stroll };
            let whole = walk_secs(1.0, 100.0, 1.0, pace);
            let at = |secs: f32| Spot::Perch { id: Some(2), x: 1.0, walk: Some((0.0, secs, pace)), edge: None }.feet(1.0, 1.0).unwrap();
            let (a, walking, left, _, _) = at(0.99 * whole);
            assert!(walking && left);
            (a.x - at(whole).0.x) / (0.01 * whole)
        };
        assert!((pace_at_end(true) - 70.0).abs() < 3.0 && pace_at_end(false) < 5.0, "{} {}", pace_at_end(true), pace_at_end(false));
        assert!((20.0 / EXIT - 70.0).abs() < 1e-3, "it walks off at the same pace");
        // At the end it walks on over it, still on its perch, in step, and
        // the tick stays fast.
        let walk = walk_secs(-0.3, 100.0, 1.0, Pace::Off);
        let end = t0 + Duration::from_secs_f32(walk + 0.01);
        tick(&mut state, end);
        assert_eq!((state.cat.perch, state.cat.x, state.cat.walk), (Some(2), 0.0, None));
        assert!(state.cat.gone.is_some_and(|(at, step)| at == end && (step - walk * STEP_RATE).abs() < 1e-3), "{:?}", state.cat.gone);
        assert!(moving(&state), "the tick stays fast while it goes");
        assert!(!shoo(&mut state, end), "no shoo while it goes");
        let half_way = edge_now(&state.cat, end + Duration::from_secs_f32(EXIT / 2.0)).unwrap();
        assert!((half_way.past - 0.5).abs() < 0.01 && !half_way.inward);
        assert!((half_way.step - (walk * STEP_RATE + EXIT * STEP_RATE / 2.0)).abs() < 0.05, "in step: {half_way:?}");
        // Half gone: 10 px over the left end, facing left, walking, its
        // step going on from where the walk left it.
        let half = Spot::Perch { id: Some(2), x: 0.0, walk: None, edge: Some(Edge { past: 0.5, inward: false, step: 3.0 }) };
        let (at, walking, left, step, speaker) = half.feet(1.0, 1.0).unwrap();
        assert!(walking && left && !speaker && step == 3.0);
        assert!((at.x - (120.0 - 10.0)).abs() < 1e-3, "{at:?}");
        // Nothing can catch it while it goes: its box would slide past the
        // end onto the next control (the Rec key, a heading's fold press).
        let bounds = Rectangle { x: 0.0, y: 0.0, width: 1280.0, height: 725.0 };
        let press = canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let going = Roamer { spot: half, held_at: None, pose: Pose::default(), pop: 0.75, bubble: None, scale: 1.0, follow: false, glance: None, kind: CatKind::Neither, heart: None, menu_open: false, ring: None, pointing: None, claw_side: None, leap_ends: None, figure: None };
        let on_it = mouse::Cursor::Available(Point::new(at.x, at.y - 10.0));
        assert!(canvas::Program::<Message>::update(&going, &mut Hold::default(), &press, bounds, on_it).is_none());
        assert_eq!(canvas::Program::<Message>::mouse_interaction(&going, &Hold::default(), bounds, on_it), mouse::Interaction::None);
        // A press made just before it went over the end, let go after: no
        // poke.
        let release = canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
        let mut pressed = Hold { from: Some(Point::new(at.x, at.y - 10.0)), ..Hold::default() };
        let (message, _, _) = canvas::Program::<Message>::update(&going, &mut pressed, &release, bounds, on_it).expect("the press ends").into_inner();
        assert!(message.is_none() && pressed.from.is_none(), "{message:?}");
        tick(&mut state, end + Duration::from_secs_f32(EXIT / 2.0));
        assert_eq!(state.cat.perch, Some(2), "not yet up elsewhere");
        // Then up on the other perch at the end it comes in from (it left
        // by the left end, so the right), popping and walking in.
        let up = end + Duration::from_secs_f32(EXIT + 0.01);
        tick(&mut state, up);
        assert_eq!((state.cat.perch, state.cat.x, state.cat.gone, state.cat.leaving_for), (Some(3), 1.0, None, None));
        assert_eq!(state.cat.popped, Some(up));
        // In 60 to 300 px (of the 360 there are), by pixels.
        assert!(state.cat.walk.is_some_and(|(from, to, start, pace)| from == 1.0 && (60.0 / 360.0 - 1e-3..=300.0 / 360.0 + 1e-3).contains(&(1.0 - to)) && pace == Pace::In && start == up + Duration::from_secs_f32(EXIT)), "{:?}", state.cat.walk);
        // It comes in over the right end as it grows, facing in (left),
        // nothing catching it, then walks on in at the same pace, in step.
        let coming = edge_now(&state.cat, up + Duration::from_secs_f32(EXIT / 2.0)).unwrap();
        assert!(coming.inward && (coming.past - 0.5).abs() < 0.01, "{coming:?}");
        let wide = Rectangle { x: 100.0, y: 600.0, width: 400.0, height: 18.0 };
        let (at, walking, left, _, _) = Spot::Perch { id: Some(3), x: 1.0, walk: None, edge: Some(coming) }.feet(1.0, 1.0).unwrap();
        assert!(walking && left && (at.x - (feet_on(2, wide, 1.0, 1.0).x + 10.0)).abs() < 0.5, "{at:?}");
        assert!(edge_now(&state.cat, up + Duration::from_secs_f32(EXIT + 0.01)).is_none(), "then it's on its perch");
        let (_, to, _, _) = state.cat.walk.unwrap();
        let whole = walk_secs(to - 1.0, 400.0, 1.0, Pace::In);
        let in_at = |secs: f32| Spot::Perch { id: Some(3), x: 1.0, walk: Some((to, secs, Pace::In)), edge: None }.feet(1.0, 1.0).unwrap();
        let start_pace = (in_at(0.0).0.x - in_at(0.01 * whole).0.x) / (0.01 * whole);
        assert!((start_pace - 70.0).abs() < 3.0, "{start_pace}");
        assert!((in_at(0.0).3 - EXIT * STEP_RATE).abs() < 1e-3, "in step from coming in");
        // Off the right end: in from the left.
        let mut right = crate::app::new(true, None, None);
        right.cat.perch = Some(3);
        right.cat.x = 1.0;
        right.cat.leaving_for = Some(2);
        right.cat.gone = Some((t0, 0.0));
        tick(&mut right, t0 + Duration::from_secs_f32(EXIT + 0.01));
        assert_eq!((right.cat.perch, right.cat.x), (Some(2), 0.0));
        // The perch it was going to went meanwhile (a row folded): another.
        let mut lost = crate::app::new(true, None, None);
        lost.cat.perch = Some(2);
        lost.cat.x = 0.0;
        lost.cat.leaving_for = Some(9);
        lost.cat.gone = Some((t0, 0.0));
        tick(&mut lost, t0 + Duration::from_secs_f32(EXIT + 0.01));
        assert_eq!(lost.cat.perch, Some(3));
        // Already at the end when it decides to leave: straight on over it,
        // no march in place.
        let mut at_end = crate::app::new(true, None, None);
        at_end.cat.perch = Some(2);
        at_end.cat.x = 1.0;
        at_end.cat.next_walk = Some(t0);
        for i in 0..400u64 {
            // Some clock reading picks leaving over a stroll (35%).
            let t = t0 + Duration::from_millis(i * 7);
            at_end.cat.next_walk = Some(t);
            at_end.cat.walk = None;
            at_end.cat.gone = None;
            at_end.cat.leaving_for = None;
            at_end.cat.leap = None;
            tick(&mut at_end, t);
            if at_end.cat.leap.is_some() {
                break;
            }
        }
        // It jumps from where it is now (the owner: no doors, "Maybe just
        // jumps around"), no walk to the end first.
        assert!(at_end.cat.leap.is_some_and(|l| l.perch == 3) && at_end.cat.walk.is_none() && at_end.cat.gone.is_none(), "{:?}", at_end.cat);
        // A wide heading: no time cap, so a long walk off still meets the
        // end at 70 px a second.
        assert!((walk_secs(1.0, 1040.0, 1.0, Pace::Off) - 1000.0 / 70.0).abs() < 1e-3);
        // Animations turned off as it comes in: it sits at the end, no
        // walk, nothing over the end.
        let mut arriving = crate::app::new(true, None, None);
        arriving.cat.perch = Some(3);
        arriving.cat.x = 1.0;
        arriving.cat.popped = Some(t0);
        arriving.cat.walk = Some((1.0, 0.7, t0 + Duration::from_secs_f32(EXIT), Pace::In));
        assert!(edge_now(&arriving.cat, t0 + Duration::from_millis(100)).is_some_and(|e| e.inward));
        arriving.animations = false;
        tick(&mut arriving, t0 + Duration::from_millis(100));
        assert!(arriving.cat.walk.is_none() && edge_now(&arriving.cat, t0 + Duration::from_millis(100)).is_none());
        // Picked up, or Animations turned off, as it goes: it stays put.
        for stop in [0, 1] {
            let mut s2 = crate::app::new(true, None, None);
            s2.cat.perch = Some(2);
            s2.cat.x = 0.0;
            s2.cat.leaving_for = Some(3);
            s2.cat.gone = Some((t0, 0.0));
            if stop == 0 {
                on_pointer(&mut s2, &Message::CatDrag(300.0, 300.0));
            } else {
                s2.animations = false;
                tick(&mut s2, t0 + Duration::from_secs_f32(EXIT + 0.01));
            }
            assert_eq!((s2.cat.gone, s2.cat.leaving_for), (None, None), "stop {stop}");
        }
    }

    #[test]
    fn a_trip_to_another_perch_has_no_jump() {
        // The whole trip at 60 frames a second, through the real tick:
        // the walk to the end, off over it, up on the other perch, in over
        // its end and on in. On a perch, frame to frame, the feet move at
        // most a walking step, the size changes at most its pop's steepest,
        // the step goes on, it never flips the way it faces mid-walk, and
        // the speaker shows only when it stops. The one change of perch
        // happens with the cat at size 0.
        crate::widgets::overhang::test_perch(2, Rectangle { x: 100.0, y: 400.0, width: 300.0, height: 18.0 });
        crate::widgets::overhang::test_perch(3, Rectangle { x: 100.0, y: 600.0, width: 500.0, height: 18.0 });
        let t0 = Instant::now();
        // At 60 frames a second, and at the app's own 30 and 20.
        for frame in [1.0 / 60.0, 1.0 / 30.0, 0.05] {
        let mut state = crate::app::new(true, None, None);
        state.cat.perch = Some(2);
        state.cat.x = 0.4;
        state.cat.leaving_for = Some(3);
        state.cat.walk = Some((0.4, 0.0, t0, Pace::Off));
        // The size it may have in the last frame before the change of
        // perch, or the first after: what a frame's time grows it to.
        let k = frame / EXIT;
        let at_switch = k * k * (3.0 - 2.0 * k) + 1e-3;
        let mut last: Option<(Option<u8>, Point, f32, f32, bool, bool)> = None;
        let (mut switched, mut sat) = (0, false);
        for i in 0..(8.0 / frame) as u32 {
            let now = t0 + Duration::from_secs_f32(i as f32 * frame);
            tick(&mut state, now);
            let (spot, pop) = spot_and_size(&state.cat, now);
            let Spot::Perch { id, .. } = spot else { panic!("on a perch") };
            let (feet, walking, left, step, speaker) = spot.feet(1.0, 1.0).unwrap();
            if let Some((was_id, was_feet, was_pop, was_step, was_walking, was_left)) = last {
                if was_id != id {
                    switched += 1;
                    assert!(was_pop <= at_switch && pop <= at_switch, "{frame}: a change of perch at size {was_pop} -> {pop}");
                } else {
                    let moved = (feet.x - was_feet.x).abs();
                    // A walk's curve peaks at 4/3 (off, in) or 3/2 (a stroll)
                    // of its average 70 px/s.
                    assert!(moved <= 70.0 * 1.5 * frame + 0.01, "frame {i}: jumped {moved} px");
                    assert!((pop - was_pop).abs() <= 1.5 / POP * frame * 1.05 + 1e-3, "frame {i}: size {was_pop} -> {pop}");
                    if walking && was_walking {
                        // Steps go with the ground covered (`STRIDE`): as fast
                        // as its walk at its quickest, never backwards.
                        assert!((step - was_step) >= -1e-3 && step - was_step <= STEP_RATE * 1.5 * frame * 1.05 + 1e-3, "frame {i}: step {was_step} -> {step}");
                        assert_eq!(left, was_left, "frame {i}: turned mid-walk");
                    }
                }
            }
            if !walking && switched == 1 {
                sat = true;
                assert!(speaker && pop > 0.99, "it stops full size, on its speaker");
                break;
            }
            last = Some((id, feet, pop, step, walking, left));
        }
        assert_eq!(switched, 1, "{frame}: one change of perch");
        assert!(sat, "{frame}: and it stops on the new one");
        }
        // At the app's slowest, that's under 9% of its size.
        const { assert!(0.05 / EXIT * (0.05 / EXIT) * (3.0 - 2.0 * 0.05 / EXIT) < 0.09) };
    }

    #[test]
    fn a_talking_cat_stays_on_its_perch() {
        crate::widgets::overhang::test_perch(2, Rectangle { x: 100.0, y: 400.0, width: 300.0, height: 18.0 });
        crate::widgets::overhang::test_perch(3, Rectangle { x: 100.0, y: 600.0, width: 500.0, height: 18.0 });
        let t0 = Instant::now();
        // Poked on its way off: it stops where it is (no jump) to talk.
        let mut state = crate::app::new(true, None, None);
        state.cat.perch = Some(2);
        state.cat.x = 0.6;
        state.cat.leaving_for = Some(3);
        state.cat.walk = Some((0.6, 1.0, t0 - Duration::from_secs_f32(0.5), Pace::Off));
        let (before, _) = spot_and_size(&state.cat, Instant::now());
        let (was, ..) = before.feet(1.0, 1.0).unwrap();
        on_pointer(&mut state, &Message::CatPick(CatPick::Talk));
        let (after, _) = spot_and_size(&state.cat, Instant::now());
        let (now_at, walking, ..) = after.feet(1.0, 1.0).unwrap();
        // (Two clock readings: room for a stall between them.)
        assert!((now_at.x - was.x).abs() < 5.0 && !walking, "{was:?} {now_at:?}");
        assert_eq!((state.cat.leaving_for, state.cat.walk.is_none()), (None, true));
        assert!(state.cat.bubble.is_some());
        // Talking when its rest ends: it never leaves, only strolls.
        let mut talky = crate::app::new(true, None, None);
        talky.cat.perch = Some(2);
        talky.cat.x = 0.5;
        for i in 0..200u64 {
            let t = t0 + Duration::from_millis(i * 7);
            talky.cat.bubble = Some(("Tip: hello there".into(), t));
            talky.cat.next_walk = Some(t);
            talky.cat.walk = None;
            tick(&mut talky, t);
            assert!(talky.cat.leaving_for.is_none() && talky.cat.gone.is_none(), "left while talking at {i}");
        }
    }

    #[test]
    fn it_reacts_to_what_goes_on_in_audra() {
        crate::widgets::overhang::test_perch(2, Rectangle { x: 100.0, y: 400.0, width: 300.0, height: 18.0 });
        let t0 = Instant::now();
        let mut st = crate::app::new(true, None, None);
        st.animations = true;
        st.helper_cat = true;
        st.last_activity = t0;
        st.cat.perch = Some(2);
        notice(&mut st, t0);
        assert_eq!(mood(&st, t0), Mood::Easy);
        // An input's clip light: a flinch (ears flat, wide eyes, a jump),
        // over after FLINCH; the tick goes slow again after it.
        st.input_meters[0].light_clip_for_capture();
        let t1 = Instant::now();
        notice(&mut st, t1);
        assert!(matches!(mood(&st, t1), Mood::Flinch(_)), "{:?}", mood(&st, t1));
        let p = pose_now(&st, t1);
        assert!(p.ears > 0.8 && p.startle > 0.8, "{p:?}");
        assert!(moving(&st), "a flinch is drawn at the fast rate");
        assert_eq!(mood(&st, t1 + Duration::from_secs_f32(FLINCH)), Mood::Easy);
        st.cat.flinch = Some(Instant::now() - Duration::from_secs(1));
        assert!(!moving(&st), "nothing moves after the flinch");
        // At most one flinch per FLINCH_EVERY: a clip 2 s after the last
        // flinch is let be, one 5 s after is not.
        st.cat.flinch = Some(t1 - Duration::from_secs(2));
        notice(&mut st, t1);
        assert_eq!(st.cat.flinch, Some(t1 - Duration::from_secs(2)));
        st.cat.flinch = Some(t1 - Duration::from_secs(5));
        notice(&mut st, t1);
        assert_eq!(st.cat.flinch, Some(t1));
        st.cat.flinch = None;
        let t2 = t1 + Duration::from_secs(2);
        st.last_activity = t2;
        // Unplugged: worried (ears down, a frown), and it stays put.
        st.connected = false;
        notice(&mut st, t2);
        assert_eq!(mood(&st, t2), Mood::Worried);
        let p = pose_now(&st, t2);
        assert!(p.ears > 0.5 && p.joy < 0.0 && p.mouth == 0.0, "{p:?}");
        st.cat.next_walk = Some(t2);
        tick(&mut st, t2);
        assert!(st.cat.walk.is_none() && st.cat.leaving_for.is_none(), "worried, it doesn't wander");
        assert!(!moving(&st), "worry is held still: the tick stays slow");
        // Poked, it says so, once; the next poke is a tip or badges.
        on_pointer(&mut st, &Message::CatPick(CatPick::Talk));
        let said = st.cat.bubble.clone().unwrap().0;
        assert!(said.contains("isn't connected") && !said.contains("(mock)"), "{said}");
        on_pointer(&mut st, &Message::CatPick(CatPick::Talk));
        let next = st.cat.bubble.clone().unwrap().0;
        assert!(next.starts_with("Tip:") || next.starts_with("Your badges"), "{next}");
        // Back: a cheer (a hop, the big smile), drawn fast, then easy.
        st.connected = true;
        notice(&mut st, t2);
        assert!(matches!(mood(&st, t2), Mood::Cheer(_)));
        assert!(moving(&st), "a cheer is drawn at the fast rate");
        let p = pose_now(&st, t2 + Duration::from_secs_f32(HOP / 2.0));
        assert!(p.hop > 2.0 && p.joy == 1.0, "{p:?}");
        assert_eq!(mood(&st, t2 + Duration::from_secs_f32(CHEER)), Mood::Easy);
        st.cat.back = Some(Instant::now() - Duration::from_secs(2));
        (st.cat.bubble, st.cat.poked) = (None, None);
        assert!(!moving(&st), "nothing moves after the cheer");
        st.cat.back = None;
        // Back after a long unplug, nothing touched: a cheer awake (eyes
        // open, no z's), and the return counts as something happening.
        st.connected = false;
        notice(&mut st, t2);
        st.last_activity = t2;
        let late = t2 + DOZE_AFTER;
        st.connected = true;
        notice(&mut st, late);
        let p = pose_now(&st, late + Duration::from_millis(100));
        assert!(!p.doze && p.joy == 1.0, "{p:?}");
        assert_eq!(held_mood(&st, late), Mood::Easy, "woken by the return");
        st.cat.back = None;
        st.last_activity = t2;
        // Unplugged again: poked, it says so again (forgotten when it ended).
        st.connected = false;
        notice(&mut st, t2);
        on_pointer(&mut st, &Message::CatPick(CatPick::Talk));
        assert!(st.cat.bubble.clone().unwrap().0.contains("isn't connected"), "said again the second time");
        st.connected = true;
        notice(&mut st, t2);
        st.cat.back = None;
        // On air (an app recording from Voice): ears up, mouth shut, the
        // woofer lit amber like the open mic's sign; held still, it stays
        // put; poked, it says why its light is on.
        st.dyn_heard = Some(true);
        assert_eq!(mood(&st, t2), Mood::OnAir(MIC_AMBER));
        let p = pose_now(&st, t2);
        assert!(p.hush == Some(MIC_AMBER) && p.ears < 0.0 && p.mouth == 0.0, "{p:?}");
        (st.cat.bubble, st.cat.poked) = (None, None);
        assert!(!moving(&st), "on air is held still: the tick stays slow");
        st.cat.walk = None;
        st.cat.next_walk = Some(t2);
        tick(&mut st, t2);
        assert!(st.cat.walk.is_none(), "on air, it doesn't wander");
        on_pointer(&mut st, &Message::CatPick(CatPick::Talk));
        assert!(st.cat.bubble.clone().unwrap().0.contains("An app is recording"));
        // A clip in a take: it flinches, but its light stays on and its
        // mouth shut.
        st.cat.flinch = Some(t2);
        let p = pose_now(&st, t2 + Duration::from_millis(100));
        assert!(p.startle > 0.5 && p.hush == Some(MIC_AMBER) && p.mouth == 0.0, "{p:?}");
        st.cat.flinch = None;
        // Dim and Talkback while on air: each said in turn, then a tip.
        crate::control_room::toggle_dim(&mut st);
        st.control_room.talkback = true;
        on_pointer(&mut st, &Message::CatPick(CatPick::Talk));
        assert!(st.cat.bubble.clone().unwrap().0.contains("Main is dimmed"));
        on_pointer(&mut st, &Message::CatPick(CatPick::Talk));
        assert!(st.cat.bubble.clone().unwrap().0.starts_with("Talkback is on"));
        on_pointer(&mut st, &Message::CatPick(CatPick::Talk));
        let next = st.cat.bubble.clone().unwrap().0;
        assert!(next.starts_with("Tip:") || next.starts_with("Your badges"), "{next}");
        st.dyn_heard = None;
        st.control_room.talkback = false;
        // Nothing played or touched for 3 minutes: it dozes (eyes shut,
        // "z z", no hop), held still, and doesn't wander; anything that
        // happens wakes it. Not mid-walk: it finishes the walk first.
        let t3 = t2 + DOZE_AFTER;
        st.last_activity = t2;
        assert_eq!(mood(&st, t3), Mood::Dozing);
        let p = pose_now(&st, t3);
        assert!(p.doze && p.blink == 1.0 && p.hop == 0.0, "{p:?}");
        (st.cat.bubble, st.cat.poked) = (None, None);
        assert!(!moving(&st), "a doze is held still: the tick stays slow");
        st.cat.walk = Some((0.2, 0.8, t3, Pace::Stroll));
        assert_eq!(mood(&st, t3), Mood::Easy, "no sleepwalking");
        st.cat.walk = None;
        st.cat.next_walk = Some(t3);
        tick(&mut st, t3);
        assert!(st.cat.walk.is_none(), "asleep, it doesn't wander");
        st.last_activity = t3;
        assert_eq!(mood(&st, t3), Mood::Easy, "woken");
        // With Animations off: the held moods still show, the moments don't.
        st.animations = false;
        st.last_activity = t2;
        st.cat.flinch = Some(t3);
        assert_eq!(mood(&st, t3), Mood::Dozing);
        st.connected = false;
        assert!(pose_now(&st, t3).joy < 0.0, "worried with Animations off too");
    }

    #[test]
    fn it_glances_at_a_strip_that_changed_and_nods_at_a_snapshot() {
        use crate::motion::Bloom;
        let t0 = Instant::now();
        let mut st = crate::app::new(true, None, None);
        st.animations = true;
        st.helper_cat = true;
        st.last_activity = t0;
        notice(&mut st, t0);
        assert!(st.cat.glance.is_none() && st.cat.nod.is_none());
        // A mute going on: it glances at that strip; one going off later
        // too; an older one doesn't take its eyes back.
        st.blooms.insert(Bloom::Mute(ChannelId::Input(2)), t0);
        notice(&mut st, t0);
        assert_eq!(st.cat.glance, Some((ChannelId::Input(2), t0)));
        let t1 = t0 + Duration::from_millis(300);
        st.cools.insert(Bloom::Solo(ChannelId::Playback(1)), t1);
        notice(&mut st, t1);
        assert_eq!(st.cat.glance, Some((ChannelId::Playback(1), t1)));
        // A gain from the unit's wheel.
        let t2 = t1 + Duration::from_millis(300);
        st.gain_flash.insert(0, t2);
        notice(&mut st, t2);
        assert_eq!(st.cat.glance, Some((ChannelId::Input(0), t2)));
        // Something else blooming (a Control Room key) is no strip.
        st.blooms.insert(Bloom::Key("DIM"), t2 + Duration::from_millis(100));
        notice(&mut st, t2 + Duration::from_millis(100));
        assert_eq!(st.cat.glance, Some((ChannelId::Input(0), t2)));
        // Stale changes (over a second old) are let be.
        let mut late = crate::app::new(true, None, None);
        late.blooms.insert(Bloom::Mute(ChannelId::Input(1)), t0);
        notice(&mut late, t0 + Duration::from_secs(2));
        assert!(late.cat.glance.is_none());
        // A snapshot landed: a nod (head down, eyes shut at the bottom,
        // drawn fast), once, then easy and slow again.
        st.slot_landed = Some((3, t2));
        notice(&mut st, t2);
        assert_eq!(st.cat.nod, Some(t2));
        assert!(matches!(mood(&st, t2), Mood::Nod(_)));
        let p = pose_now(&st, t2 + Duration::from_secs_f32(NOD / 2.0));
        assert!(p.nod > 0.9 && p.blink == 1.0, "{p:?}");
        assert_eq!(mood(&st, t2 + Duration::from_secs_f32(NOD)), Mood::Easy);
        st.cat.nod = Some(Instant::now());
        assert!(moving(&st), "a nod is drawn at the fast rate");
        st.cat.nod = Some(Instant::now() - Duration::from_secs(1));
        // (The mute above set off an "aww", itself drawn fast now.)
        (st.cat.aww, st.cat.tilt, st.cat.angry) = (None, None, None);
        assert!(!moving(&st));
        st.cat.nod = Some(t2);
        notice(&mut st, t2 + Duration::from_millis(500));
        assert_eq!(st.cat.nod, Some(t2), "the same landing doesn't nod twice");
        // Not while a snapshot lands (many strips change at once).
        st.cat.glance = None;
        let t3 = t2 + Duration::from_millis(200);
        st.slot_landed = Some((4, t3));
        st.blooms.insert(Bloom::Mute(ChannelId::Input(5)), t3);
        notice(&mut st, t3);
        assert!(st.cat.glance.is_none(), "a snapshot landing: a nod, no glance");
        // The glance shows only with its eyes free (Animations on) and
        // within GLANCE.
        st.cat.glance = Some((ChannelId::Input(3), t3));
        assert_eq!(glance_at(&st.cat, true, t3), Some(ChannelId::Input(3)));
        assert_eq!(glance_at(&st.cat, false, t3), None, "Animations off");
        assert_eq!(glance_at(&st.cat, true, t3 + Duration::from_secs_f32(GLANCE)), None);
        // A linked pair's right channel: the pair's strip, under its first.
        let drawn = [spot_key(ChannelId::Input(2)), spot_key(ChannelId::Input(5))];
        let at = |k: u32| drawn.contains(&k).then_some(k);
        assert_eq!(shown_in(ChannelId::Input(3), at), Some(spot_key(ChannelId::Input(2))), "linked: the pair's strip");
        assert_eq!(shown_in(ChannelId::Input(5), at), Some(spot_key(ChannelId::Input(5))), "unlinked: its own");
        assert_eq!(shown_in(ChannelId::Input(7), at), None);
        // A heading has room over it only with its ears clear of the
        // strips' keys: the owner's window (strips end at 618, heading's
        // words at 659), and a short one whose strips run down to it.
        let heading = Rectangle { x: 190.0, y: 659.0, width: 450.0, height: 18.0 };
        let strip = |y: f32, h: f32| Rectangle { x: 138.0, y, width: 104.0, height: h };
        let bar = Rectangle { x: 367.0, y: 0.0, width: 111.0, height: 48.0 };
        let with = |strips: Vec<Rectangle>, rows: Vec<Rectangle>| Above { ui: 1.0, strips, rows, bar_foot: Some(48.0) };
        assert!(room_above(2, heading, 1.0, &with(vec![strip(86.0, 532.0)], vec![])), "the owner's window");
        assert!(!room_above(2, heading, 1.0, &with(vec![strip(86.0, 563.0)], vec![])), "strips down to the heading");
        assert!(room_above(2, heading, 1.0, &with(vec![Rectangle { x: 700.0, ..strip(86.0, 563.0) }], vec![])), "beside it, not over it");
        assert!(room_above(PERCH_TOP_BAR, bar, 1.0, &with(vec![strip(0.0, 700.0)], vec![])), "the top bar");
        // A row scrolling sideways: its scrollbar is in the strips' foot,
        // so all of the row counts (Fable: the ears were on it).
        let row = Rectangle { x: 12.0, y: 86.0, width: 740.0, height: 532.0 };
        assert!(!room_above(2, heading, 1.0, &with(vec![strip(86.0, 532.0)], vec![row])), "its scrollbar");
        // The wide layout: the playback heading right under the top bar.
        let high = Rectangle { y: 40.0, ..heading };
        assert!(!room_above(2, high, 1.0, &with(vec![], vec![])), "over the top bar's keys");
        assert!(!room_above(1, Rectangle { y: 58.0, ..heading }, 1.0, &Above { ui: 1.0, strips: vec![], rows: vec![], bar_foot: None }), "the inputs' heading without the bar known");
        // No roomy perch: the top bar's gap if it fits a sitting cat
        // (Fable: at 150% the cat was gone); else none.
        let narrow = Rectangle { width: 81.0, ..bar };
        let picks = pick_perches(vec![(PERCH_TOP_BAR, narrow), (2, heading)], 1.0, &with(vec![strip(86.0, 563.0)], vec![]));
        assert_eq!(picks.iter().map(|(id, _)| *id).collect::<Vec<_>>(), vec![PERCH_TOP_BAR], "sits on the narrow top bar");
        assert!(pick_perches(vec![(PERCH_TOP_BAR, Rectangle { width: 40.0, ..bar })], 1.0, &with(vec![], vec![])).is_empty());
        let both = pick_perches(vec![(PERCH_TOP_BAR, bar), (2, heading)], 1.0, &with(vec![strip(86.0, 532.0)], vec![]));
        assert_eq!(both.len(), 2, "roomy: both");
        // A nod over on air keeps the light and shuts the mouth.
        let p = moods_on(Pose { mouth: 0.8, ..Pose::default() }, Mood::OnAir(MIC_AMBER), Mood::Nod(NOD / 2.0), false);
        assert!(p.hush == Some(MIC_AMBER) && p.mouth == 0.0 && p.nod > 0.9, "{p:?}");
        // Spot keys don't collide between rows.
        assert_ne!(spot_key(ChannelId::Input(3)), spot_key(ChannelId::Playback(3)));
        assert_ne!(spot_key(ChannelId::Playback(3)), spot_key(ChannelId::Output(3)));
    }

    #[test]
    fn every_thing_going_on_has_words() {
        let st = crate::app::new(true, None, None);
        for k in [Going::Unplugged, Going::Recording, Going::OpenMic, Going::AppRecording, Going::Dim, Going::Talkback] {
            assert!(!words_for(&st, k).is_empty(), "{k:?}");
        }
        assert!(words_for(&st, Going::Recording).contains("recording"));
        assert!(words_for(&st, Going::OpenMic).contains("Open mic"));
    }

    #[test]
    fn no_cheer_for_the_first_connection() {
        let t0 = Instant::now();
        let mut st = crate::app::new(true, None, None);
        st.animations = true;
        st.helper_cat = false;
        st.cat = CatState::default();
        // Unplugged at start, then plugged in: no cheer (nothing came back).
        st.connected = false;
        tick(&mut st, t0);
        st.connected = true;
        tick(&mut st, t0);
        assert!(st.cat.back.is_none(), "no cheer for the first connection");
        // Unplugged with the cat off, then back with it on: a cheer.
        st.connected = false;
        tick(&mut st, t0);
        st.helper_cat = true;
        st.connected = true;
        tick(&mut st, t0);
        assert!(st.cat.back.is_some(), "it noticed with the cat off");
        st.cat.back = None;
        assert!(air_light(&st).is_none(), "the simulation isn't on air");
        st.last_activity = t0;
        assert_eq!(held_mood(&st, t0), Mood::Easy);
    }

    #[test]
    fn walks_take_their_time() {
        assert!((walk_secs(1.0, 140.0, 1.0, Pace::Stroll) - 2.0).abs() < 1e-6);
        assert!((walk_secs(0.01, 140.0, 1.0, Pace::Stroll) - 0.8).abs() < 1e-6);
        assert_eq!(walk_secs(0.0, 140.0, 1.0, Pace::Off), 0.0, "a walk off from the end is no walk");
        // A walk off sets off at 40% of its pace and meets the end at it.
        let slope = |f: &dyn Fn(f32) -> f32, k: f32| (f(k + 1e-3) - f(k)) / 1e-3;
        assert!((slope(&off_ease, 0.0) - SET_OFF).abs() < 0.01 && (slope(&off_ease, 0.999) - 1.0).abs() < 0.01);
        assert!((0..100).all(|i| slope(&off_ease, i as f32 / 100.0) > 0.0 && slope(&off_ease, i as f32 / 100.0) < 1.25), "always on, never past 1.25x");
        for pace in [Pace::Stroll, Pace::Off, Pace::In] {
            assert!(pace.ease(0.0).abs() < 1e-6 && (pace.ease(1.0) - 1.0).abs() < 1e-6, "{pace:?}");
        }
    }

    #[test]
    fn a_hop_lands() {
        assert_eq!(hop_height(-0.1), 0.0);
        assert!(hop_height(HOP / 2.0) > 2.9);
        assert_eq!(hop_height(HOP), 0.0);
    }
}
