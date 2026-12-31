//! DIASTOLE: an original vertical shooter across the regions of a living world, and of its bionic twin.

mod about;
mod arms;
mod art;
mod audio;
mod bindings;
mod boss;
mod burst;
mod catalogue;
mod controls;
mod design;
#[cfg(test)]
mod documentation;
mod ending;
mod fx;
mod gift;
mod handover;
mod headless;
mod input;
mod heat;
mod measure;
mod nerve;
mod nursery;
mod platform;
mod play;
mod progress;
mod regions;
mod replay;
mod scene;
mod scores;
mod sea;
mod seed;
mod serum;
mod settings;
mod setup;
mod shield;
mod shop;
mod simulation;
#[cfg(target_os = "ios")]
mod stage;
mod storage;
mod touch;
mod ui;
mod unison;
mod voice;
mod world;

use std::{path::PathBuf, time::Duration};

use bevy::{
    camera::{ImageRenderTarget, RenderTarget, ShadowLodOrigin, visibility::RenderLayers},
    log::{DEFAULT_FILTER, LogPlugin},
    prelude::*,
    render::{
        render_resource::TextureFormat,
        view::screenshot::{Screenshot, save_to_disk},
    },
    time::TimeUpdateStrategy,
    window::{PresentMode, ScreenEdge, WindowOccluded},
};

#[derive(States, Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Screen {
    #[default]
    Loading,
    Title,
    /// All regions of a world, to start a flight in any of them.
    Regions,
    /// Where the player chooses what to fly.
    Ships,
    Playing,
    Paused,
    /// Reached from the title or from the pause menu, and goes back there.
    Settings,
    About,
    /// The high score table, where a good flight is named.
    Scores,
    /// Healed land offers something, before the shop.
    Gift,
    Shop,
    GameOver,
    Victory,
}

/// Two clocks: the world's, which slows while you hold your breath, and the player's.
#[derive(Resource, Default)]
pub struct Clock {
    pub dt: f32,
    pub real: f32,
    pub scale: f32,
    pub t: f32,
    pub t_real: f32,
    pub want_slow: bool,
    /// Seconds for which the world itself holds its breath, because something large has died.
    pub hush: f32,
}

/// Command-line options, mostly for unattended test runs.
#[derive(Resource, Clone, Default)]
pub struct Options {
    pub headless: bool,
    pub record: Option<PathBuf>,
    pub replay: Option<PathBuf>,
    pub seed: Option<u64>,
    /// Let the autopilot play.
    pub demo: bool,
    /// The autopilot takes risks: it flies close past shots, without the shield.
    pub bold: bool,
    pub god: bool,
    pub mute: bool,
    /// The world to start in, instead of the one the player chose last.
    pub world: Option<world::World>,
    /// The same for the ship. It need not have grown yet.
    pub ship: Option<seed::Seed>,
    pub level: usize,
    pub shots: Option<PathBuf>,
    pub every: f32,
    pub quit_after: Option<f32>,
    pub warp: f32,
    /// Start with every graft at this level.
    pub kit: u8,
    /// Show everything that can burst on the title screen.
    pub bursts: bool,
    /// Gifts to start with.
    pub gifts: Vec<design::Gift>,
    /// Nectar to start with.
    pub nectar: u32,
    /// Skip ahead to this cue of the first level.
    pub at: Option<design::Cue>,
    /// Skip the flight altogether: it was won, or lost in the first level.
    pub over: Option<bool>,
    pub size: Option<(u32, u32)>,
    pub uncapped: bool,
    /// No interface, for pictures.
    pub bare: bool,
    /// The mouse is a finger, to try out on a Mac what an iPhone does.
    pub touch: bool,
    /// Draw as a phone does that gets hot after so many seconds.
    pub hot: Option<f32>,
    /// Presses to make at set times, for walking through menus unattended.
    pub press: Vec<(f32, String)>,
}

/// Inside a .app bundle the assets live in Contents/Resources, otherwise in the project, a few folders above the program.
/// Looked up while running, so that no path of the Mac that built it ends up in the program.
fn asset_dir() -> String {
    let exe = std::env::current_exe().unwrap_or_default();
    let project = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let places = exe.ancestors().skip(1).take(4).flat_map(|d| [d.join("Resources/assets"), d.join("assets")]);
    places.into_iter().find(|p| p.is_dir()).unwrap_or(std::path::Path::new(&project).join("assets")).to_string_lossy().into()
}

impl Options {
    /// Nobody is at the keys, so leave their mouse alone and carry on in the background.
    pub fn unattended(&self) -> bool {
        self.demo || !self.press.is_empty() || self.quit_after.is_some()
    }
}

const HELP: &str = "DIASTOLE
  --record <file>     record a headless flight to a new .flight file. Use --press 1:pause,2:pause to pause and resume
  --replay <file>     check a .flight file with this same binary, without other options
  --seed <number>     use a repeatable flight seed with --demo or --headless
  --headless          fly one automated campaign without a display, sound, assets or player files
  --demo              let the autopilot play
  --bold              the autopilot flies close past shots and without the shield, for points
  --world <name>      living or bionic, instead of the last one chosen
  --ship <name>       samara, dandelion, burr or coconut, instead of the last one chosen
  --level <1-7>       start on a level
  --god               take no hull damage
  --mute              start silent
  --shots <dir>       save screenshots
  --every <seconds>   screenshot interval (default 5); 0 films every frame at 30 a second
  --bare              hide the interface
  --bursts            show every kind of hit and explosion, on the title screen
  --quit-after <s>    exit after this many seconds
  --warp <x>          run the simulation x times faster
  --kit <0-4>         start with every graft at this level
  --gifts <list>      start with these gifts, such as bark,nerves
  --nectar <n>        start with this much nectar
  --at <cue>          skip to the guardian, shop or boss
  --over <end>        skip to the screen after a flight that was lost or won
  --size <w>x<h>      window size, instead of the display setting
  --press <list>      press these at these seconds, such as 2:down,3:accept
  --touch             the mouse is a finger, as on an iPhone. Goes with --size 1748x804, the iPhone lying on its side.
                      In --press, tap@437x200 taps there, and down@, move@ and up@ move a finger that stays
  --hot <seconds>     draw as an iPhone that gets hot after this many seconds. Goes with --touch
  --uncapped          do not wait for the display, to measure speed";

fn options() -> Result<Options, String> {
    let mut o = Options { every: 5.0, warp: 1.0, ..default() };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(format!("{a} needs a value"));
        let number = |v: String| v.parse::<f32>().map_err(|_| format!("not a number: {v}"));
        match a.as_str() {
            "--record" | "--replay" => {
                (o.headless, o.demo) = (true, true);
                let path = Some(value()?.into());
                if a == "--record" {
                    o.record = path;
                } else {
                    o.replay = path;
                }
            }
            "--headless" => (o.headless, o.demo) = (true, true),
            "--seed" => o.seed = Some(value()?.parse().map_err(|_| "expected an unsigned 64-bit seed")?),
            "--demo" => o.demo = true,
            "--bold" => (o.demo, o.bold) = (true, true),
            "--god" => o.god = true,
            "--mute" => o.mute = true,
            "--world" => {
                let v = value()?;
                o.world = Some(world::World::parse(&v).ok_or(format!("unknown world {v}"))?);
            }
            "--ship" => {
                let v = value()?;
                o.ship = Some(seed::Seed::parse(&v).ok_or(format!("unknown ship {v}"))?);
            }
            "--level" => o.level = (number(value()?)? as usize).saturating_sub(1),
            "--shots" => o.shots = Some(value()?.into()),
            "--every" => o.every = number(value()?)?,
            "--quit-after" => o.quit_after = Some(number(value()?)?),
            "--warp" => o.warp = number(value()?)?.clamp(0.1, 8.0),
            "--uncapped" => o.uncapped = true,
            "--bare" => o.bare = true,
            "--touch" => o.touch = true,
            "--hot" => o.hot = Some(number(value()?)?),
            "--bursts" => o.bursts = true,
            "--size" => {
                let v = value()?;
                o.size = Some(v.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).ok_or(format!("not a size: {v}"))?);
            }
            "--press" => {
                for step in value()?.split(',') {
                    let (at, what) = step.split_once(':').ok_or(format!("not a press: {step}"))?;
                    o.press.push((number(at.into())?, what.into()));
                }
            }
            "--kit" => o.kit = number(value()?)? as u8,
            "--gifts" => {
                for name in value()?.split(',') {
                    o.gifts.push(design::GIFTS.into_iter().find(|g| g.key() == name).ok_or(format!("unknown gift {name}"))?);
                }
            }
            "--nectar" => o.nectar = number(value()?)? as u32,
            "--at" => {
                o.at = Some(match value()?.as_str() {
                    "guardian" => design::Cue::Guardian,
                    "shop" => design::Cue::Shop,
                    "boss" => design::Cue::Boss,
                    v => return Err(format!("unknown cue {v}")),
                })
            }
            "--over" => {
                o.over = Some(match value()?.as_str() {
                    "won" => true,
                    "lost" => false,
                    v => return Err(format!("unknown end {v}")),
                })
            }
            _ => return Err(HELP.into()),
        }
    }
    if o.replay.is_some() && std::env::args().len() != 3 {
        return Err("Use --replay with a file and no other options.".into());
    }
    if o.seed.is_some() && !o.demo {
        return Err("--seed needs --demo or --headless".into());
    }
    Ok(o)
}

fn main() -> AppExit {
    let started = std::time::Instant::now();
    let opts = match options() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            return AppExit::from_code(2);
        }
    };
    if opts.headless {
        return headless::run(opts);
    }
    // Unattended runs look the same on every machine.
    let mut settings = if opts.demo { settings::Settings::default() } else { settings::Settings::load() };
    settings.world = opts.world.unwrap_or(settings.world);
    settings.ship = opts.ship.unwrap_or(settings.ship);
    if cfg!(target_os = "ios") {
        settings.display = settings::Display::Full;
    }
    let size = opts.size.unwrap_or(settings::Display::size(1000.0));
    let film = opts.shots.is_some() && opts.every == 0.0;
    let mut app = App::new();
    measure::install(&mut app, started);
    if film {
        settings.graphics = settings::Graphics::High;
        // Every frame counts as a thirtieth of a second, however long saving it takes.
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 30.0)));
    }
    if cfg!(target_os = "macos") {
        app.add_observer(platform::keep_window);
    }
    let mut resolution = settings::resolution(size);
    if opts.touch {
        // Two pixels a point, whatever this display does, so that `--size 1748x804` has the points of an iPhone.
        resolution = resolution.with_scale_factor_override(2.0);
    }
    #[cfg(target_os = "ios")]
    app.add_plugins(stage::plugin);
    app.add_plugins(DefaultPlugins.set(AssetPlugin { file_path: asset_dir(), ..default() }).set(WindowPlugin {
            primary_window: Some(Window {
                title: "DIASTOLE".into(),
                resolution,
                mode: if opts.size.is_some() { default() } else { settings.display.mode() },
                present_mode: if opts.uncapped { PresentMode::AutoNoVsync } else { PresentMode::AutoVsync },
                // On an iPhone nothing but the game shows, and a thumb near the edge does not call the system at once.
                prefers_home_indicator_hidden: true,
                prefers_status_bar_hidden: true,
                preferred_screen_edges_deferring_system_gestures: ScreenEdge::All,
                ..default()
            }),
            ..default()
        }).set(LogPlugin {
            // On iOS winit reports a mistake of its own with every frame.
            filter: if cfg!(target_os = "ios") { format!("{DEFAULT_FILTER}winit=off") } else { DEFAULT_FILTER.into() },
            ..default()
        }))
        .insert_resource(opts)
        .insert_resource(settings)
        .init_state::<Screen>()
        .init_resource::<Clock>()
        .add_plugins((art::plugin, scene::plugin, audio::plugin, controls::plugin, simulation::plugin, play::presentation::plugin, fx::plugin, (nerve::plugin, sea::plugin, serum::plugin), ui::plugin, regions::plugin, gift::plugin, shop::plugin, scores::plugin, (settings::plugin, setup::plugin, progress::plugin)))
        .add_plugins((shield::plugin, voice::plugin, nursery::plugin, ending::plugin, touch::plugin, handover::plugin, heat::plugin))
        .add_systems(PreUpdate, (tick.after(simulation::Phase::Input), darkroom, storage::report))
        .add_systems(Update, camera_roll.run_if(not(in_state(Screen::Loading))))
        .run()
}

fn tick(time: Res<Time>, opts: Res<Options>, settings: Res<settings::Settings>, screen: Res<State<Screen>>, halted: Res<shop::Halted>, mut c: ResMut<Clock>) {
    // Clamp long frames so nothing tunnels through a wall after a hitch.
    let dt = (time.delta_secs() * opts.warp * settings.pace()).min(0.05);
    if matches!(screen.get(), Screen::Paused | Screen::Settings | Screen::About) || halted.0 {
        (c.dt, c.real) = (0.0, 0.0);
        return;
    }
    let playing = *screen.get() == Screen::Playing;
    c.hush = (c.hush - dt).max(0.0);
    let want = if playing && (c.want_slow || c.hush > 0.0) { design::SLOW } else { 1.0 };
    c.scale += (want - c.scale) * (1.0 - (-10.0 * dt).exp());
    c.real = dt;
    c.dt = dt * c.scale;
    c.t += c.dt;
    c.t_real += dt;
}

/// Whoever wants pictures gets them drawn into an image of the window's size. macOS leaves the window itself black
/// while the screen is locked. Another camera hangs the image in the window, for whoever is watching.
/// A phone paints the world into a smaller image, because every pixel of it costs time, and into a still smaller one when it is hot. The
/// camera that hangs that one also draws texts and buttons, which stay sharp.
fn darkroom(mut commands: Commands, opts: Res<Options>, policy: Res<heat::Policy>, heat: Res<heat::Heat>, window: Single<&Window>, cam: Single<Entity, With<Camera3d>>, hung: Query<Entity, Or<(With<Camera2d>, With<Sprite>)>>, mut images: ResMut<Assets<Image>>, mut was: Local<(UVec2, f32)>) {
    let (size, coarse) = (window.physical_size(), heat.coarse());
    // With uncapped Mac presentation, holding a drawable through scene preparation can turn 60 Hz into 30 Hz.
    // Keep the full-size world and borrow the drawable only for the final copy. Captures need the usual output.
    let late = opts.shots.is_none() && (policy.compact || (cfg!(target_os = "macos") && opts.uncapped));
    if (opts.shots.is_none() && !late) || size.min_element() == 0 || *was == (size, coarse) {
        return;
    }
    *was = (size, coarse);
    hung.iter().for_each(|e| commands.entity(e).despawn());
    commands.entity(*cam).insert(ShadowLodOrigin);
    // What one camera paints is all that the next one sees.
    let mut hang = |from: Entity, size: UVec2, order: usize| {
        let handle = images.add(Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None));
        let layer = RenderLayers::layer(order);
        commands.spawn((Sprite { image: handle.clone(), custom_size: Some(window.size()), ..default() }, layer.clone()));
        commands.entity(from).insert(RenderTarget::Image(ImageRenderTarget { handle, scale_factor: size.x as f32 / window.width() }));
        // The picture from the camera before fills all of this one, so this camera can skip clearing it.
        let camera = if late { handover::keeps_its_picture(order as isize) } else { Camera { order: order as isize, ..default() } };
        commands.spawn((Camera2d, camera, Msaa::Off, layer)).id()
    };
    let finished = if policy.compact {
        hang(*cam, (size.as_vec2() * coarse).as_uvec2(), 1)
    } else if late {
        hang(*cam, size, 1)
    } else {
        *cam
    };
    if opts.shots.is_some() {
        hang(finished, size, 2);
    }
    commands.entity(finished).insert(IsDefaultUiCamera);
}

/// How long the last pictures may take on their way to the disk before the game ends without them.
const DEVELOPING: Duration = Duration::from_secs(5);

/// A test run, on its way out.
#[derive(Default)]
enum Roll {
    #[default]
    Running,
    /// The time was up at this moment of real time, and the last pictures are being written.
    Closing(Duration),
    /// The game was told to end. An iPhone keeps it running all the same.
    Over,
}

/// Unattended screenshots, timing and exit for test runs. A picture arrives some frames after it was asked for, and is lost when the game ends
/// before. So when the time is up, no more are asked for, and the game ends once all are written.
fn camera_roll(mut commands: Commands, time: Res<Time>, real: Res<Time<Real>>, opts: Res<Options>, mut since: Local<f32>, mut n: Local<u32>, mut age: Local<f32>, mut frames: Local<measure::Frames>, mut covered: MessageReader<WindowOccluded>, target: Option<Single<&RenderTarget, With<IsDefaultUiCamera>>>, undeveloped: Query<(), With<Screenshot>>, mut roll: Local<Roll>, mut exit: MessageWriter<AppExit>) {
    for c in covered.read() {
        info!("window {}", if c.occluded { "covered: the system stops drawing it" } else { "visible" });
    }
    *since += time.delta_secs();
    *age += time.delta_secs();
    if let Some(end) = opts.quit_after
        && let Some([median, p99, worst]) = frames.record(*age, end, real.delta_secs() * 1000.0)
    {
        info!("frame times: median {median:.1} ms, 99th percentile {p99:.1} ms, worst {worst:.1} ms");
        *roll = Roll::Closing(real.elapsed());
    }
    if let Roll::Closing(at) = *roll {
        let left = undeveloped.iter().count();
        if left == 0 || real.elapsed() - at > DEVELOPING {
            if left > 0 {
                warn!("{left} pictures were not finished in time");
            }
            *roll = Roll::Over;
            exit.write(AppExit::Success);
        }
    }
    if !matches!(*roll, Roll::Running) {
        return;
    }
    if let (Some(dir), Some(target)) = (&opts.shots, &target)
        && *since >= opts.every
    {
        *since = 0.0;
        *n += 1;
        if std::fs::create_dir_all(dir).is_ok() {
            commands.spawn(Screenshot((**target).clone())).observe(save_to_disk(dir.join(format!("shot-{:04}.png", *n))));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game that films every frame, with a renderer that never delivers.
    fn film(quit_after: f32) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)))
            .insert_resource(Options { shots: Some(std::env::temp_dir()), quit_after: Some(quit_after), ..default() })
            .add_message::<WindowOccluded>()
            .add_systems(Update, camera_roll);
        app.world_mut().spawn((RenderTarget::default(), IsDefaultUiCamera));
        app
    }

    fn pictures(app: &mut App) -> Vec<Entity> {
        app.world_mut().query_filtered::<Entity, With<Screenshot>>().iter(app.world()).collect()
    }

    #[test]
    fn the_game_ends_only_when_the_last_picture_is_written() {
        let mut app = film(1.0);
        while app.should_exit().is_none() && pictures(&mut app).len() < 9 {
            app.update();
        }
        (0..6).for_each(|_| app.update());
        let last = pictures(&mut app);
        assert!((9..=11).contains(&last.len()), "{} pictures in a second of ten frames", last.len());
        // The time is up. Nothing new is asked for, and the game waits.
        app.update();
        assert_eq!(pictures(&mut app), last);
        assert_eq!(app.should_exit(), None);
        for e in last {
            app.world_mut().despawn(e);
        }
        app.update();
        assert_eq!(app.should_exit(), Some(AppExit::Success));
        assert!(pictures(&mut app).is_empty());
    }

    #[test]
    fn without_pictures_the_game_ends_at_once() {
        let mut app = film(1.0);
        app.world_mut().resource_mut::<Options>().shots = None;
        let updates = (1..).find(|_| { app.update(); app.should_exit().is_some() });
        assert!((10..=12).contains(&updates.unwrap()));
    }

    #[test]
    fn a_picture_that_never_comes_does_not_keep_the_game() {
        let mut app = film(1.0);
        let updates = (1..200).find(|_| { app.update(); app.should_exit().is_some() }).expect("the game never ends");
        let waited = updates as f32 * 0.1 - 1.0;
        assert!((DEVELOPING.as_secs_f32()..DEVELOPING.as_secs_f32() + 0.5).contains(&waited), "waited {waited} seconds");
        assert_eq!(app.should_exit(), Some(AppExit::Success));
    }
}
