//! DIASTOLE: an original vertical shooter across the regions of a living world, and of its bionic twin.

mod about;
mod arms;
mod art;
mod audio;
mod bindings;
mod boss;
mod burst;
mod controls;
mod design;
mod ending;
mod fx;
mod gift;
mod nerve;
mod nursery;
mod play;
mod progress;
mod regions;
mod scene;
mod scores;
mod seed;
mod settings;
mod setup;
mod shield;
mod shop;
mod ui;
mod unison;
mod voice;
mod world;

use std::{path::PathBuf, time::Duration};

use bevy::{
    camera::{ImageRenderTarget, RenderTarget, ShadowLodOrigin},
    prelude::*,
    render::{
        render_resource::TextureFormat,
        view::screenshot::{Screenshot, save_to_disk},
    },
    time::TimeUpdateStrategy,
    window::{PresentMode, WindowOccluded},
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
  --uncapped          do not wait for the display, to measure speed";

fn options() -> Result<Options, String> {
    let mut o = Options { every: 5.0, warp: 1.0, ..default() };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(format!("{a} needs a value"));
        let number = |v: String| v.parse::<f32>().map_err(|_| format!("not a number: {v}"));
        match a.as_str() {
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
    Ok(o)
}

fn main() -> AppExit {
    let opts = match options() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            return AppExit::from_code(2);
        }
    };
    // Unattended runs look the same on every machine.
    let mut settings = if opts.demo { settings::Settings::default() } else { settings::Settings::load() };
    settings.world = opts.world.unwrap_or(settings.world);
    settings.ship = opts.ship.unwrap_or(settings.ship);
    let size = opts.size.unwrap_or(settings::Display::size(1000.0));
    let film = opts.shots.is_some() && opts.every == 0.0;
    let mut app = App::new();
    if film {
        settings.graphics = settings::Graphics::High;
        // Every frame counts as a thirtieth of a second, however long saving it takes.
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 30.0)));
    }
    app.add_plugins(DefaultPlugins.set(AssetPlugin { file_path: asset_dir(), ..default() }).set(WindowPlugin {
            primary_window: Some(Window {
                title: "DIASTOLE".into(),
                resolution: settings::resolution(size),
                mode: if opts.size.is_some() { default() } else { settings.display.mode() },
                present_mode: if opts.uncapped { PresentMode::AutoNoVsync } else { PresentMode::AutoVsync },
                ..default()
            }),
            ..default()
        }))
        .insert_resource(opts)
        .insert_resource(settings)
        .init_state::<Screen>()
        .init_resource::<Clock>()
        .add_plugins((art::plugin, scene::plugin, audio::plugin, controls::plugin, play::plugin, boss::plugin, fx::plugin, nerve::plugin, ui::plugin, regions::plugin, gift::plugin, shop::plugin, scores::plugin, (settings::plugin, setup::plugin, progress::plugin)))
        .add_plugins((shield::plugin, voice::plugin, unison::plugin, nursery::plugin, ending::plugin))
        .add_systems(PreUpdate, (tick, darkroom))
        .add_systems(Update, camera_roll.run_if(not(in_state(Screen::Loading))))
        .run()
}

fn tick(time: Res<Time>, opts: Res<Options>, settings: Res<settings::Settings>, screen: Res<State<Screen>>, halted: Res<shop::Halted>, mut c: ResMut<Clock>) {
    // Clamp long frames so nothing tunnels through a wall after a hitch.
    let dt = (time.delta_secs() * opts.warp * settings.pace()).min(0.05);
    let playing = *screen.get() == Screen::Playing;
    c.hush = (c.hush - dt).max(0.0);
    let want = if playing && (c.want_slow || c.hush > 0.0) { design::SLOW } else { 1.0 };
    c.scale += (want - c.scale) * (1.0 - (-10.0 * dt).exp());
    if matches!(screen.get(), Screen::Paused | Screen::Settings | Screen::About) || halted.0 {
        (c.dt, c.real) = (0.0, 0.0);
        return;
    }
    c.real = dt;
    c.dt = dt * c.scale;
    c.t += c.dt;
    c.t_real += dt;
}

/// Whoever wants pictures gets them drawn into an image of the window's size. macOS leaves the window itself black
/// while the screen is locked. A second camera hangs the image in the window, for whoever is watching.
fn darkroom(mut commands: Commands, opts: Res<Options>, window: Single<&Window, Changed<Window>>, cam: Single<(Entity, &RenderTarget), With<Camera3d>>, hung: Query<Entity, Or<(With<Camera2d>, With<Sprite>)>>, mut images: ResMut<Assets<Image>>) {
    let (cam, target) = *cam;
    let size = window.physical_size();
    if opts.shots.is_none() || size.min_element() == 0 || target.as_image().and_then(|i| images.get(i)).is_some_and(|i| i.size() == size) {
        return;
    }
    let handle = images.add(Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None));
    hung.iter().for_each(|e| commands.entity(e).despawn());
    commands.spawn((Camera2d, Msaa::Off));
    commands.spawn(Sprite { image: handle.clone(), custom_size: Some(window.size()), ..default() });
    commands.entity(cam).insert((RenderTarget::Image(ImageRenderTarget { handle, scale_factor: window.scale_factor() }), IsDefaultUiCamera, ShadowLodOrigin));
}

/// Unattended screenshots, timing and exit for test runs.
fn camera_roll(mut commands: Commands, time: Res<Time>, opts: Res<Options>, mut since: Local<f32>, mut n: Local<u32>, mut age: Local<f32>, mut frames: Local<Vec<f32>>, mut covered: MessageReader<WindowOccluded>, target: Single<&RenderTarget, With<Camera3d>>, mut exit: MessageWriter<AppExit>) {
    for c in covered.read() {
        info!("window {}", if c.occluded { "covered: the system stops drawing it" } else { "visible" });
    }
    *since += time.delta_secs();
    *age += time.delta_secs();
    if let Some(dir) = &opts.shots
        && *since >= opts.every
    {
        *since = 0.0;
        *n += 1;
        if std::fs::create_dir_all(dir).is_ok() {
            commands.spawn(Screenshot(target.clone())).observe(save_to_disk(dir.join(format!("shot-{:04}.png", *n))));
        }
    }
    // The first seconds are spent loading and compiling shaders.
    if *age > 5.0 {
        frames.push(time.delta_secs() * 1000.0);
    }
    if opts.quit_after.is_some_and(|q| *age > q) {
        frames.sort_by(f32::total_cmp);
        let at = |q: f32| frames.get((frames.len() as f32 * q) as usize).copied().unwrap_or(0.0);
        info!("frame times: median {:.1} ms, 99th percentile {:.1} ms, worst {:.1} ms", at(0.5), at(0.99), at(0.9999));
        exit.write(AppExit::Success);
    }
}
