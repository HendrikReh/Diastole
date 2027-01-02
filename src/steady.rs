//! Test runs that repeat to the pixel, so that `tools/scenes.py` can compare pictures of the same moment from two builds.
//! Beside every picture they leave a note with what only the game knows: which texts are cut off, and where the shots of the enemies are.

use std::{path::PathBuf, time::Duration};

use bevy::{
    app::PluginGroupBuilder,
    ecs::schedule::{Schedules, SingleThreadedExecutor},
    gilrs::GilrsPlugin,
    light::cluster::GlobalClusterSettings,
    prelude::*,
    render::{RenderPlugin, view::NoIndirectDrawing},
    text::TextLayoutInfo,
    time::TimeUpdateStrategy,
    ui::UiGlobalTransform,
    winit::WinitSettings,
};
use serde::Serialize;

use crate::{Options, Screen, audio::Heard, chance, heat::{Heat, Quality}, play::{Player, Shot, Unlit}};

/// Without `--seed`.
pub const SEED: u64 = 44;
/// What every frame counts as, however long it takes.
const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);
/// Half the width of a ship.
const HULL: f32 = 1.0;
/// For so many seconds before a picture everything is drawn. Between two pictures nobody looks, and the chip may rest.
const WARM: f32 = 0.5;

/// For so many frames the world stands still for a picture, so that whatever Bevy hands to the graphics chip a frame late has arrived.
const STILL: u32 = 12;

/// How the world stands still for its next picture.
#[derive(Resource, Default)]
pub struct Pose {
    frames: u32,
    taken: usize,
    /// Now is the moment.
    pub held: bool,
}

/// A picture on its way to this file.
#[derive(Component)]
pub struct Exposed(pub PathBuf);

/// What has to be settled before Bevy starts.
pub fn plugins(all: PluginGroupBuilder) -> PluginGroupBuilder {
    // Shaders are there when they are first needed, and no controller changes the names of the buttons.
    all.set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() }).disable::<GilrsPlugin>()
}

/// Call this last: schedules that come later keep their threads.
pub fn install(app: &mut App) {
    // How many frames the models take to load is never the same. So time stands still until they are there.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
        // A hidden window has no focus, and a game without it only gets sixty turns a second.
        .insert_resource(WinitSettings::continuous())
        .init_resource::<Pose>()
        // Which lights reach what would be counted on the graphics chip otherwise, and comes back from there some frames late. Until then a
        // light can be missing.
        .add_systems(PreStartup, |mut clusters: ResMut<GlobalClusterSettings>| clusters.gpu_clustering = None)
        .add_systems(OnExit(Screen::Loading), begin)
        .add_systems(PreUpdate, (rest, hold).run_if(not(in_state(Screen::Loading))))
        .add_systems(Update, hum)
        .add_systems(Last, note);
    // With indirect drawing the graphics chip fills each batch in the order in which its threads arrive, whatever Bevy 0.20 has sorted
    // before. Bursts stay out of batches for that reason, but edges where solid models touch would still differ every time.
    app.register_required_components::<Camera3d, NoIndirectDrawing>();
    // Every thread has chances of its own, and which one a system runs on is chance, too.
    for (_, schedule) in app.world_mut().resource_mut::<Schedules>().iter_mut() {
        schedule.set_executor(SingleThreadedExecutor::new());
    }
}

/// The sound card has a clock of its own, so the bars on the music page move to a tune that nobody hears.
fn hum(time: Res<Time>, mut heard: ResMut<Heard>) {
    let now = time.elapsed_secs();
    heard.way = (now / 60.0).fract();
    heard.bands = std::array::from_fn(|i| 0.5 + 0.4 * (now * 3.0 + i as f32 * 0.7).sin());
}

fn begin(opts: Res<Options>, mut time: ResMut<TimeUpdateStrategy>) {
    *time = TimeUpdateStrategy::ManualDuration(FRAME);
    chance::seed(opts.seed.unwrap_or(SEED));
}

fn rest(time: Res<Time>, opts: Res<Options>, mut cam: Single<&mut Camera, With<Camera3d>>) {
    let now = time.elapsed_secs();
    let active = opts.steady.iter().any(|at| (now - 0.1..now + WARM).contains(at));
    if cam.is_active != active {
        cam.is_active = active;
    }
}

fn hold(now: Res<Time>, opts: Res<Options>, mut pose: ResMut<Pose>, mut time: ResMut<TimeUpdateStrategy>) {
    pose.held = false;
    if opts.steady.get(pose.taken).is_some_and(|at| now.elapsed_secs() >= *at) {
        pose.frames += 1;
        *time = TimeUpdateStrategy::ManualDuration(Duration::ZERO);
        if pose.frames == STILL {
            *pose = Pose { taken: pose.taken + 1, held: true, ..default() };
            *time = TimeUpdateStrategy::ManualDuration(FRAME);
        }
    }
}

/// What stands beside a picture. Everything is in pixels of the picture, from its top left corner.
#[derive(Serialize)]
struct Note {
    screen: String,
    seconds: f32,
    size: UVec2,
    scale: f32,
    graphics: String,
    hot: bool,
    /// What is wrong with the texts.
    faults: Vec<String>,
    /// The middle and the radius of the ship, if it is there, and of every shot of an enemy.
    ship: Option<[f32; 3]>,
    shots: Vec<[f32; 3]>,
}

/// A text on the screen, and every frame or panel it stands in.
struct Line {
    text: String,
    at: Rect,
    boxes: Vec<Rect>,
}

/// Letters have soft edges.
const SLACK: f32 = 2.0;

fn faults(size: Vec2, lines: &[Line]) -> Vec<String> {
    let mut out = Vec::new();
    let leaves = |inner: Rect, outer: Rect| {
        let over = (outer.min - inner.min).max(inner.max - outer.max);
        over.max_element().ceil() as i32
    };
    for (i, l) in lines.iter().enumerate() {
        let cut = leaves(l.at, Rect::from_corners(Vec2::ZERO, size));
        if cut as f32 > SLACK {
            out.push(format!("{:?} leaves the picture by {cut} pixels", l.text));
        }
        let worst = l.boxes.iter().map(|b| leaves(l.at, *b)).max().unwrap_or(0);
        if worst as f32 > SLACK {
            out.push(format!("{:?} leaves its box by {worst} pixels", l.text));
        }
        for other in &lines[i + 1..] {
            let both = l.at.intersect(other.at).size();
            if both.min_element() > SLACK {
                out.push(format!("{:?} and {:?} overlap by {}x{} pixels", l.text, other.text, both.x.ceil(), both.y.ceil()));
            }
        }
    }
    out
}

type Texts<'w, 's> = Query<'w, 's, (Entity, &'static Text, &'static TextColor, &'static TextLayoutInfo, &'static ComputedNode, &'static UiGlobalTransform, &'static InheritedVisibility)>;
type Panels<'w, 's> = Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform, Option<&'static BackgroundColor>, Option<&'static BorderColor>)>;

fn place(node: &ComputedNode, at: &UiGlobalTransform) -> Rect {
    Rect::from_center_size(at.translation, node.size() * at.to_scale_angle_translation().0.abs())
}

/// Where the letters of a text are, which is not where its node is: that may be as wide as the window, or too small for them.
fn letters(node: &ComputedNode, at: &UiGlobalTransform, layout: &TextLayoutInfo) -> Option<Rect> {
    let all = layout.glyphs.iter().map(|g| Rect::from_center_size(g.position, g.atlas_info.rect.size())).filter(|r| !r.is_empty()).reduce(|a, b| a.union(b))?;
    let corner = |x, y| at.transform_point2(node.content_box().min + vec2(x, y));
    let corners = [corner(all.min.x, all.min.y), corner(all.max.x, all.min.y), corner(all.min.x, all.max.y), corner(all.max.x, all.max.y)];
    Some(Rect::from_corners(corners.into_iter().reduce(Vec2::min)?, corners.into_iter().reduce(Vec2::max)?))
}

/// Runs last, when this frame's texts have their places, which are those the picture will show.
fn note(
    exposed: Query<&Exposed, Added<Exposed>>,
    texts: Texts,
    parents: Query<&ChildOf>,
    panels: Panels,
    ship: Query<(&GlobalTransform, &InheritedVisibility), With<Player>>,
    shots: Query<(&GlobalTransform, &Shot), Without<Unlit>>,
    cam: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    window: Single<&Window>,
    (screen, time, quality, heat): (Res<State<Screen>>, Res<Time>, Res<Quality>, Res<Heat>),
) {
    for Exposed(path) in &exposed {
        let (size, scale) = (window.physical_size(), window.scale_factor());
        let shown = texts.iter().filter(|(_, t, c, _, n, _, v)| v.get() && !t.trim().is_empty() && c.alpha() > 0.05 && !n.is_empty());
        let lines: Vec<_> = shown.filter_map(|(e, t, _, layout, n, at, _)| Some(Line {
            text: t.0.clone(),
            at: letters(n, at, layout)?,
            boxes: parents.iter_ancestors(e).filter_map(|p| panels.get(p).ok()).filter(|(n, _, back, border)| {
                back.is_some_and(|b| b.0.alpha() > 0.05) || border.is_some_and(|b| b.top.alpha() > 0.05) && n.border != default()
            }).map(|(n, at, ..)| place(n, at)).collect(),
        })).collect();
        let (camera, eye) = *cam;
        let on_screen = |p: Vec3| camera.world_to_viewport(eye, p).ok().map(|p| p * scale);
        let round = |t: &GlobalTransform, radius: f32| {
            let at = on_screen(t.translation())?;
            let r = on_screen(t.translation() + Vec3::X * radius)?.distance(at);
            Rect::from_corners(Vec2::ZERO, size.as_vec2()).contains(at).then_some([at.x, at.y, r])
        };
        let note = Note {
            screen: format!("{:?}", screen.get()),
            seconds: time.elapsed_secs(),
            size,
            scale,
            graphics: format!("{:?}", *quality),
            hot: heat.hot,
            faults: faults(size.as_vec2(), &lines),
            ship: ship.iter().filter(|(_, seen)| seen.get()).find_map(|(t, _)| round(t, HULL)),
            shots: shots.iter().filter(|(_, s)| s.foe).filter_map(|(t, s)| round(t, s.radius)).collect(),
        };
        let written = serde_json::to_vec_pretty(&note).map_err(std::io::Error::from).and_then(|n| std::fs::write(path.with_extension("json"), n));
        if let Err(e) = written {
            error!("no note beside {}: {e}", path.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::text::{GlyphAtlasInfo, PositionedGlyph};

    use super::*;

    fn line(text: &str, [x, y, w, h]: [f32; 4]) -> Line {
        Line { text: text.into(), at: Rect::new(x, y, x + w, y + h), boxes: vec![] }
    }

    #[test]
    fn a_text_has_to_stay_in_the_picture_and_in_its_box() {
        let size = vec2(800.0, 600.0);
        let card = Rect::new(100.0, 100.0, 300.0, 200.0);
        let inside = Line { boxes: vec![card], ..line("FLY", [110.0, 110.0, 80.0, 20.0]) };
        assert!(faults(size, &[inside, line("edge", [0.0, 0.0, 90.0, 20.0]), line("corner", [700.0, 581.0, 101.5, 20.0])]).is_empty());
        assert_eq!(faults(size, &[line("QUIT", [760.0, 10.0, 52.0, 20.0])]), ["\"QUIT\" leaves the picture by 12 pixels"]);
        assert_eq!(faults(size, &[Line { boxes: vec![card, Rect::new(0.0, 0.0, 800.0, 600.0)], ..line("900 NECTAR", [250.0, 150.0, 90.0, 20.0]) }]), ["\"900 NECTAR\" leaves its box by 40 pixels"]);
    }

    #[test]
    fn letters_count_and_not_their_node() {
        let glyph = |x, y| PositionedGlyph { position: vec2(x, y), atlas_info: GlyphAtlasInfo { texture: default(), rect: Rect::new(30.0, 0.0, 40.0, 12.0), offset: Vec2::ZERO, is_alpha_mask: true }, section_index: 0, line_index: 0 };
        let node = ComputedNode { size: vec2(200.0, 20.0), ..default() };
        let at = |glyphs| letters(&node, &UiGlobalTransform::from_xy(150.0, 60.0), &TextLayoutInfo { glyphs, ..default() });
        assert_eq!(at(vec![]), None);
        assert_eq!(at(vec![glyph(95.0, 10.0), glyph(105.0, 10.0)]), Some(Rect::new(140.0, 54.0, 160.0, 66.0)));
        assert_eq!(at(vec![glyph(5.0, 10.0), glyph(215.0, 30.0)]), Some(Rect::new(50.0, 54.0, 270.0, 86.0)));
    }

    #[test]
    fn lines_may_touch_but_not_cross() {
        let size = vec2(800.0, 600.0);
        assert!(faults(size, &[line("LIVES", [10.0, 10.0, 60.0, 20.0]), line("BOMBS", [70.0, 10.0, 60.0, 20.0]), line("LIFE", [10.0, 29.0, 60.0, 20.0])]).is_empty());
        assert_eq!(faults(size, &[line("504", [10.0, 10.0, 60.0, 20.0]), line("72", [40.0, 15.0, 60.0, 20.0])]), ["\"504\" and \"72\" overlap by 30x15 pixels"]);
    }
}
