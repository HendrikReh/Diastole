//! What the player has set: display, sound, difficulty and controls. Kept between starts.

use bevy::{
    prelude::*,
    window::{Monitor, MonitorSelection, PrimaryMonitor, WindowMode, WindowPosition, WindowResolution},
};

use crate::{
    Options, Screen,
    bindings::{self, ACTIONS, Bind, FIRE, Keys, LAYOUTS, Pad},
    progress::Progress,
    seed::Seed,
    storage::{self, Quality, Save, Source},
    touch::Fingers,
    world::World,
};

pub const LOUDEST: u8 = 10;
/// Game speeds in percent. Points are multiplied by the speed they are earned at.
pub const SPEEDS: [u8; 6] = [75, 100, 125, 150, 175, 200];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Display {
    #[default]
    Wide,
    Full,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Graphics {
    /// Fast on a phone. On a Mac, high until frames arrive late.
    #[default]
    Auto,
    High,
    Fast,
}

#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Settings {
    /// Chosen on the title screen, and not on a line of the settings.
    pub world: World,
    /// The ship the player chose last, on a screen of its own.
    pub ship: Seed,
    pub display: Display,
    pub graphics: Graphics,
    /// Whether the frame rate stands on the screen in flight.
    pub fps: bool,
    pub music: u8,
    pub sound: u8,
    /// The announcer.
    pub voice: u8,
    /// One of `SPEEDS`.
    pub speed: u8,
    /// Nothing hurts, every graft is free, and no flight is entered in the high scores.
    pub god: bool,
    /// How far the ship goes for a move of the mouse. At 0 the mouse does not fly.
    pub mouse: u8,
    pub keys: Keys,
    pub pad: Pad,
    /// The buttons the player last chose one by one. They stay on offer next to the ready-made layouts.
    pub own: Option<Pad>,
    /// Whether changes go into the player's file. `--demo` never read it, and would write the defaults over it.
    keep: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { world: World::default(), ship: Seed::default(), display: Display::default(), graphics: Graphics::default(), fps: false, music: 8, sound: 8, voice: 8, speed: 100, god: false, mouse: 5, keys: bindings::default_keys(), pad: bindings::default_pad(), own: None, keep: false }
    }
}

impl Display {
    const ALL: [(Self, &'static str); 2] = [(Self::Wide, "window"), (Self::Full, "full screen")];

    /// Size of the window in points on a screen so many points high.
    pub fn size(screen: f32) -> (u32, u32) {
        let high = (screen * 0.78).min(1080.0);
        ((high * 16.0 / 9.0).round() as u32, high.round() as u32)
    }

    pub fn mode(self) -> WindowMode {
        if self == Self::Full { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed }
    }
}

impl Graphics {
    const ALL: [(Self, &'static str); 3] = [(Self::Auto, "auto"), (Self::High, "high"), (Self::Fast, "fast")];
}

/// How a line of the settings screen is set. Next to it goes where it stands.
#[derive(Clone, PartialEq, Debug)]
pub enum Dial {
    /// One of a few names, by number.
    Names(Vec<&'static str>),
    /// How many of so many. Some can go down to none.
    Scale { steps: usize, none: bool },
    /// 0 is off and 1 is on.
    Switch,
}

fn name<T: PartialEq>(all: &[(T, &'static str)], v: T) -> &'static str {
    all.iter().find(|(k, _)| *k == v).map_or("", |(_, n)| n)
}

fn named<T: Copy>(all: &[(T, &'static str)], s: &str) -> Option<T> {
    all.iter().find(|(_, n)| *n == s).map(|(k, _)| *k)
}

fn cycle<T: Copy + PartialEq>(all: &[(T, &'static str)], v: T, by: i32) -> T {
    let i = all.iter().position(|(k, _)| *k == v).unwrap_or(0) as i32;
    all[(i + by).rem_euclid(all.len() as i32) as usize].0
}

impl Settings {
    /// What time and points are multiplied by.
    pub fn pace(&self) -> f32 {
        self.speed as f32 / 100.0
    }

    /// Section, label, value and a word of help for each line of the settings screen.
    pub fn rows(&self) -> [(&'static str, &'static str, String, String); 9] {
        [
            ("DISPLAY", "SCREEN", name(&Display::ALL, self.display).to_uppercase(), "A wide window, or all of your display.".into()),
            ("DISPLAY", "GRAPHICS", name(&Graphics::ALL, self.graphics).to_uppercase(), "Auto drops to fast when frames arrive late.".into()),
            ("DISPLAY", "SHOW FPS", if self.fps { "ON" } else { "OFF" }.into(), "Frames per second, at the bottom right while you fly.".into()),
            ("SOUND", "MUSIC", self.music.to_string(), "M silences everything.".into()),
            ("SOUND", "EFFECTS", self.sound.to_string(), "Shots, blooms and your own heartbeat.".into()),
            ("SOUND", "VOICE", self.voice.to_string(), "Names regions, bosses and upgrades.".into()),
            ("DIFFICULTY", "GAME SPEED", format!("{}%", self.speed), match self.speed {
                100 => "Faster flight earns more points.".into(),
                _ => format!("Every point counts {} times.", self.pace()),
            }),
            ("DIFFICULTY", "GOD MODE", if self.god { "ON" } else { "OFF" }.into(), "No harm, free grafts, every ship and region. No high score.".into()),
            ("CONTROLS", "MOUSE SENSITIVITY", if self.mouse == 0 { "OFF".into() } else { self.mouse.to_string() }, "Left button fires, right holds breath, middle throws a bomb, side switches the shield.".into()),
        ]
    }

    /// Moves one line of the settings screen a step down or up.
    pub fn step(&mut self, row: usize, by: i32) {
        let volume = |v: u8| (v as i32 + by).clamp(0, LOUDEST as i32) as u8;
        match row {
            0 => self.display = cycle(&Display::ALL, self.display, by),
            1 => self.graphics = cycle(&Graphics::ALL, self.graphics, by),
            2 => self.fps = !self.fps,
            3 => self.music = volume(self.music),
            4 => self.sound = volume(self.sound),
            5 => self.voice = volume(self.voice),
            6 => {
                let i = SPEEDS.iter().position(|s| *s == self.speed).unwrap_or(1) as i32;
                self.speed = SPEEDS[(i + by).clamp(0, SPEEDS.len() as i32 - 1) as usize];
            }
            7 => self.god = !self.god,
            8 => self.mouse = volume(self.mouse),
            _ => {}
        }
    }

    /// How a line is set, and where it stands.
    pub fn dial(&self, row: usize) -> (Dial, usize) {
        fn names<T: PartialEq>(all: &[(T, &'static str)], v: T) -> (Dial, usize) {
            (Dial::Names(all.iter().map(|a| a.1).collect()), all.iter().position(|a| a.0 == v).unwrap_or(0))
        }
        let volume = |v: u8| (Dial::Scale { steps: LOUDEST as usize, none: true }, v as usize);
        match row {
            0 => names(&Display::ALL, self.display),
            1 => names(&Graphics::ALL, self.graphics),
            2 => (Dial::Switch, self.fps as usize),
            3 => volume(self.music),
            4 => volume(self.sound),
            5 => volume(self.voice),
            6 => (Dial::Scale { steps: SPEEDS.len(), none: false }, SPEEDS.iter().position(|s| *s == self.speed).unwrap_or(1) + 1),
            7 => (Dial::Switch, self.god as usize),
            _ => volume(self.mouse),
        }
    }

    /// Moves a line straight to where the mouse points.
    pub fn set(&mut self, row: usize, to: usize) {
        let by = to as i32 - self.dial(row).1 as i32;
        if by != 0 {
            self.step(row, by);
        }
    }

    /// The controller layouts on offer, and which of them is in use.
    pub fn layouts(&self) -> (Vec<&'static str>, usize) {
        let own = self.own.map(|_| "YOUR OWN");
        let at = LAYOUTS.iter().position(|l| l.1 == self.pad).unwrap_or(LAYOUTS.len());
        (LAYOUTS.iter().map(|l| l.0).chain(own).collect(), at)
    }

    /// Name of the controller layout in use, and a word about it.
    pub fn layout(&self) -> (&'static str, &'static str) {
        LAYOUTS.iter().find(|l| l.1 == self.pad).map_or(("YOUR OWN", "The buttons you chose yourself."), |l| (l.0, l.2))
    }

    pub fn step_layout(&mut self, by: i32) {
        let all: Vec<Pad> = LAYOUTS.iter().map(|l| l.1).chain(self.own).collect();
        let i = all.iter().position(|p| *p == self.pad).unwrap_or(0) as i32;
        self.pad = all[(i + by).rem_euclid(all.len() as i32) as usize];
    }

    /// Gives one action another button. Unless that happens to be a ready-made layout, it is the player's own from now on.
    pub fn set_button(&mut self, action: usize, b: GamepadButton) {
        bindings::assign(&mut self.pad, action, b, |a, b| a == b);
        self.keep_own();
    }

    fn keep_own(&mut self) {
        if LAYOUTS.iter().all(|l| l.1 != self.pad) {
            self.own = Some(self.pad);
        }
    }

    fn write(&self) -> String {
        let mut out = format!(
            "version = {}\nworld = {}\nship = {}\ndisplay = {}\ngraphics = {}\nfps = {}\nmusic = {}\nsound = {}\nvoice = {}\nspeed = {}\ngod = {}\nmouse = {}\n",
            storage::VERSION, self.world.key(),
            self.ship.key(),
            name(&Display::ALL, self.display),
            name(&Graphics::ALL, self.graphics),
            if self.fps { "on" } else { "off" },
            self.music,
            self.sound,
            self.voice,
            self.speed,
            if self.god { "on" } else { "off" },
            self.mouse
        );
        for (a, k) in ACTIONS.iter().zip(&self.keys) {
            out += &format!("key {} = {}\n", a.to_lowercase(), k.write());
        }
        for (a, b) in ACTIONS[FIRE..].iter().zip(&self.pad) {
            out += &format!("button {} = {}\n", a.to_lowercase(), bindings::write_button(*b));
        }
        if let Some(own) = self.own {
            out += &format!("own buttons = {}\n", own.map(bindings::write_button).join(" "));
        }
        out
    }

    /// Lines it does not understand keep their default.
    fn read(text: &str) -> Self {
        let mut s = Self::default();
        let volume = |v: &str| v.parse::<u8>().ok().map(|v| v.min(LOUDEST));
        for (key, v) in text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())) {
            match key {
                "world" => s.world = World::parse(v).unwrap_or(s.world),
                "ship" => s.ship = Seed::parse(v).unwrap_or(s.ship),
                "display" => s.display = named(&Display::ALL, v).unwrap_or(s.display),
                "graphics" => s.graphics = named(&Graphics::ALL, v).unwrap_or(s.graphics),
                "fps" => s.fps = v == "on",
                "music" => s.music = volume(v).unwrap_or(s.music),
                "sound" => s.sound = volume(v).unwrap_or(s.sound),
                "voice" => s.voice = volume(v).unwrap_or(s.voice),
                "speed" => s.speed = v.parse().ok().filter(|v| SPEEDS.contains(v)).unwrap_or(s.speed),
                "god" => s.god = v == "on",
                "mouse" => s.mouse = volume(v).unwrap_or(s.mouse),
                "own buttons" => {
                    let b: Vec<_> = v.split(' ').filter_map(bindings::read_button).collect();
                    s.own = Pad::try_from(b).ok().filter(|p| (1..p.len()).all(|i| !p[..i].contains(&p[i])) && LAYOUTS.iter().all(|l| l.1 != *p));
                }
                _ => {
                    let action = |name: &str| ACTIONS.iter().position(|a| a.to_lowercase() == name);
                    if let Some((i, k)) = key.strip_prefix("key ").and_then(action).zip(Bind::read(v)) {
                        bindings::assign(&mut s.keys, i, k, |a, b| a.code == b.code);
                    } else if let Some((i, b)) = key.strip_prefix("button ").and_then(action).zip(bindings::read_button(v)).filter(|(i, _)| *i >= FIRE) {
                        bindings::assign(&mut s.pad, i - FIRE, b, |a, b| a == b);
                    }
                }
            }
        }
        // Whoever changed buttons before there were layouts keeps them.
        s.keep_own();
        s
    }

    /// Whether a ship can be flown: it has grown, or everything is allowed.
    pub fn grown(&self, seed: Seed, progress: &Progress, opts: &Options) -> bool {
        progress.grown(seed) || self.god || opts.god || opts.ship == Some(seed)
    }

    /// What flies when the player says so. Without god mode, a ship that has not grown stays where it is.
    pub fn flies(&self, progress: &Progress, opts: &Options) -> Seed {
        if self.grown(self.ship, progress, opts) { self.ship } else { Seed::default() }
    }

    pub fn load() -> Self {
        let Source::Present(text) = SETTINGS.current() else { return Self { keep: true, ..Self::default() } };
        let settings = Self { keep: true, ..Self::read(&text) };
        if !text.lines().any(|l| l.split_once('=').is_some_and(|(key, _)| key.trim() == "version")) {
            settings.save();
        }
        settings
    }

    pub fn save(&self) {
        if let Some(text) = self.kept() {
            SETTINGS.write(&text);
        }
    }

    /// What goes into the player's file, if anything.
    fn kept(&self) -> Option<String> {
        self.keep.then(|| self.write())
    }
}

// Keep hand-written settings usable. Only understood lines can replace a known-good backup.
const SETTINGS: Save = Save::new("settings.txt", |text| {
    let mut version = None;
    let written = Settings::read(text).write();
    let mut valid = vec![];
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let Some((key, value)) = line.split_once('=') else {
            valid.push(false);
            continue;
        };
        if key.trim() == "version" {
            if version.is_some() || value.trim().parse::<u32>() != Ok(storage::VERSION) {
                return Quality::Unsupported;
            }
            version = Some(storage::VERSION);
            continue;
        }
        valid.push(written.lines().any(|row| row.split_once('=').is_some_and(|(k, v)| k.trim() == key.trim() && v.trim() == value.trim())));
    }
    match storage::quality(valid) {
        Quality::Good if version.is_none() => Quality::Legacy,
        q => q,
    }
});

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (shape_window, scale_interface));
}

/// Follows the display setting. The system animates its way out of full screen and
/// drops a size it gets meanwhile, so the size is asked for again afterwards.
fn shape_window(
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    opts: Res<Options>,
    monitor: Query<&Monitor, With<PrimaryMonitor>>,
    mut window: Single<&mut Window>,
    mut now: Local<Option<Display>>,
    mut again: Local<Option<f32>>,
) {
    // Screens are known only once the program runs.
    let Ok(monitor) = monitor.single() else { return };
    let before = now.replace(settings.display);
    let resize = |w: &mut Window| {
        let (x, y) = Display::size(monitor.physical_height as f32 / monitor.scale_factor as f32);
        w.resolution.set(x as f32, y as f32);
        w.position = WindowPosition::Centered(MonitorSelection::Current);
    };
    if let Some(left) = &mut *again {
        *left -= time.delta_secs();
        if *left <= 0.0 {
            *again = None;
            resize(&mut window);
        }
    }
    // An iPhone gives its whole screen and asks nobody.
    if before == Some(settings.display) || opts.size.is_some() || cfg!(target_os = "ios") {
        return;
    }
    window.mode = settings.display.mode();
    *again = None;
    if settings.display != Display::Full {
        resize(&mut window);
        *again = (before == Some(Display::Full)).then_some(1.5);
    }
}

/// The interface is laid out for a window 900 points high and grows with it. On a phone that makes the texts of a flight too
/// small to read. There are few of them, so they may be larger.
fn scale_interface(window: Single<&Window>, screen: Res<State<Screen>>, fingers: Res<Fingers>, mut scale: ResMut<UiScale>) {
    let larger = match screen.get() {
        Screen::Playing | Screen::Paused if fingers.on => 1.9,
        // As much as fits, because what it says about privacy has to be readable.
        Screen::About if fingers.on => 1.3,
        _ => 1.0,
    };
    let k = ((window.height() / 900.0).min(window.width() / 720.0) * larger).clamp(if fingers.on { 0.4 } else { 0.5 }, 3.0);
    if (scale.0 - k).abs() > 1e-3 {
        scale.0 = k;
    }
}

pub fn resolution(size: (u32, u32)) -> WindowResolution {
    WindowResolution::new(size.0, size.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::{collection::vec, prelude::{ProptestConfig, Strategy, prop_oneof}, proptest, sample::select};

    #[test]
    fn settings_and_progress_survive_a_damaged_save() {
        crate::storage::scratch_profile(|dir| {
            let mut settings = Settings::load();
            settings.world = World::Bionic;
            settings.save();
            settings.world = World::Living;
            settings.save();
            let mut game = App::new();
            game.add_plugins(crate::progress::plugin);
            let mut progress = game.world_mut().resource_mut::<Progress>();
            progress.finish(World::Bionic, 1);
            progress.finish(World::Living, 2);
            for name in ["settings.txt", "regions.json"] {
                std::fs::write(dir.join(name), [0xff]).unwrap();
            }
            assert_eq!(Settings::load().world, World::Bionic);
            let mut restart = App::new();
            restart.add_plugins(crate::progress::plugin);
            let restored = restart.world().resource::<Progress>();
            assert!(restored.open(World::Bionic, 1, false));
            assert!(!restored.open(World::Living, 2, false));
        });
    }

    #[test]
    fn settings_survive_a_restart() {
        let mut s = Settings::default();
        for row in 0..s.rows().len() {
            s.step(row, 1);
            assert_eq!(Settings::read(&s.write()), s);
        }
        assert_ne!(s, Settings::default());
        s.world = World::Bionic;
        // A full turn of the keys, which is the hardest order to read back.
        s.keys.rotate_left(1);
        s.pad.rotate_left(1);
        s.keep_own();
        assert_eq!(Settings::read(&s.write()), s);
    }

    #[test]
    fn a_demo_leaves_the_file_of_the_player_alone() {
        assert_eq!(Settings::default().kept(), None, "--demo starts from these, and F2 or a menu would write them over it");
        assert!(Settings::load().kept().is_some(), "all other changes are kept");
    }

    #[test]
    fn trying_layouts_never_loses_your_own() {
        let mut s = Settings::default();
        assert_eq!(s.layout().0, "CLASSIC");
        for l in LAYOUTS.iter().cycle().skip(1).take(LAYOUTS.len()) {
            s.step_layout(1);
            assert_eq!((s.layout().0, s.pad), (l.0, l.1));
            assert_eq!(Settings::read(&s.write()), s);
        }
        s.set_button(0, GamepadButton::RightTrigger2);
        let mine = s.pad;
        assert_eq!(s.layout().0, "YOUR OWN");
        s.step_layout(1);
        assert_eq!(s.layout().0, "CLASSIC");
        let mut s = Settings::read(&s.write());
        s.step_layout(-1);
        assert_eq!(s.pad, mine, "still there after a restart");
        // A file from before there were layouts.
        let old = Settings::read("button fire = r2\n");
        assert_eq!((old.layout().0, old.own), ("YOUR OWN", Some(old.pad)));
        assert_eq!(Settings::read("own buttons = l1 l1 r1 r2").own, None, "one button cannot do two things");
    }

    #[test]
    fn a_damaged_file_falls_back() {
        assert_eq!(Settings::read("world = flat\ndisplay = round\nmusic = loud\n???\n"), Settings::default());
        assert_eq!(Settings::read("sound = 200").sound, LOUDEST);
    }

    #[test]
    fn every_step_can_be_taken_back() {
        for row in 0..Settings::default().rows().len() {
            let mut s = Settings { music: 5, sound: 5, speed: 125, ..default() };
            let was = s;
            s.step(row, 1);
            assert_ne!(s, was);
            s.step(row, -1);
            assert_eq!(s, was);
        }
        let mut s = Settings { music: 0, ..default() };
        s.step(3, -1);
        assert_eq!(s.music, 0);
    }

    #[test]
    fn the_mouse_reaches_every_step() {
        for row in 0..Settings::default().rows().len() {
            let mut s = Settings::default();
            let (from, to) = match s.dial(row).0 {
                Dial::Names(all) => (0, all.len() - 1),
                Dial::Scale { steps, none } => (!none as usize, steps),
                Dial::Switch => (0, 1),
            };
            for at in (from..=to).chain((from..=to).rev()) {
                s.set(row, at);
                assert_eq!(s.dial(row).1, at, "line {row}");
                assert_eq!(Settings::read(&s.write()), s);
            }
        }
        let mut s = Settings::default();
        s.set_button(0, GamepadButton::LeftThumb);
        for to in [3, 0, 4, 1] {
            s.step_layout(to as i32 - s.layouts().1 as i32);
            assert_eq!((s.layouts().1, s.layouts().0[to]), (to, s.layout().0));
        }
    }

    #[test]
    fn windows_fit_the_screen() {
        for screen in [800.0, 982.0, 1080.0, 1440.0, 2160.0] {
            let (w, h) = Display::size(screen);
            assert!((h as f32) < screen * 0.9 && (w as f32) < screen * 1.5, "on {screen}: {w}x{h}");
        }
    }

    #[test]
    fn speed_is_what_points_are_worth() {
        let s = Settings { speed: 150, ..default() };
        assert_eq!(s.pace(), 1.5);
        assert!(SPEEDS.contains(&Settings::default().speed));
        assert_eq!(Settings::read("speed = 255").speed, 100, "only the offered speeds count");
    }

    /// Files that somebody has edited by hand, or that a disk has damaged: known names with known, wrong and foreign values.
    fn files() -> impl Strategy<Value = String> {
        let mut known: Vec<String> = Settings::default().write().lines().map(String::from).collect();
        known.extend(["own buttons = l1 l2 r1 r2", "own buttons = l1 l1 r1 r2", "key up = KeyA =", "key fire = KeyW", "button bomb = l3", "version = 1", "version = 2"].map(String::from));
        let names: Vec<String> = known.iter().map(|l| l.split('=').next().unwrap().trim().into()).collect();
        let values: Vec<String> = known.iter().map(|l| l.split_once('=').unwrap().1.trim().into()).collect();
        let line = prop_oneof![
            4 => select(known.clone()),
            4 => (select(names.clone()), select(values)).prop_map(|(k, v)| format!("{k} = {v}")),
            2 => (select(names.clone()), "-?[0-9]{1,12}(\\.[0-9])?").prop_map(|(k, v)| format!("{k}={v}")),
            2 => (select(names), ".{0,12}").prop_map(|(k, v)| format!(" {k} = {v} ")),
            1 => ".{0,40}",
        ];
        vec(line, 0..40).prop_map(|lines| lines.join("\n"))
    }

    proptest! {
        #[test]
        fn any_file_gives_settings_the_game_can_use(text in files()) {
            let s = Settings::read(&text);
            assert!([s.music, s.sound, s.voice, s.mouse].iter().all(|v| *v <= LOUDEST) && SPEEDS.contains(&s.speed), "{s:?}");
            assert!((1..s.keys.len()).all(|i| bindings::assignable(s.keys[i].code) && s.keys[..i].iter().all(|k| k.code != s.keys[i].code)), "one key for one action: {:?}", s.keys);
            for pad in [Some(s.pad), s.own].into_iter().flatten() {
                assert!((1..pad.len()).all(|i| !pad[..i].contains(&pad[i])), "one button for one action: {pad:?}");
            }
            assert_eq!(Settings::read(&s.write()), s, "what was read can be kept");
        }
    }

    proptest! {
        // Each case writes files.
        #![proptest_config(ProptestConfig::with_cases(48))]

        #[test]
        fn a_changed_setting_outlives_any_file_but_that_of_a_later_version(text in files(), backup in proptest::option::of(files())) {
            crate::storage::scratch_profile(|dir| {
                let file = dir.join("settings.txt");
                std::fs::write(&file, &text).unwrap();
                if let Some(backup) = &backup {
                    std::fs::write(dir.join("settings.txt.bak"), backup).unwrap();
                }
                let later = |text: &str| {
                    let versions: Vec<_> = text.lines().filter_map(|l| l.split_once('=')).filter(|(k, _)| k.trim() == "version").map(|(_, v)| v.trim().parse()).collect();
                    versions.len() > 1 || versions.iter().any(|v| *v != Ok(crate::storage::VERSION))
                };
                let mut s = Settings::load();
                s.step(4, 1);
                s.save();
                if later(&text) {
                    assert_eq!(std::fs::read_to_string(&file).unwrap(), text, "another version left this, so it stays");
                } else if !backup.as_deref().is_some_and(later) {
                    assert_eq!(Settings::load(), s);
                }
            });
        }
    }

    /// God mode lends the ships only as long as it is on.
    #[test]
    fn a_ship_is_flown_once_it_has_grown() {
        let (mut s, opts, mut p) = (Settings::default(), Options::default(), Progress::default());
        s.ship = Seed::Dandelion;
        assert_eq!((s.grown(Seed::Dandelion, &p, &opts), s.flies(&p, &opts)), (false, Seed::Samara));
        s.god = true;
        assert!(crate::seed::SEEDS.iter().all(|seed| s.grown(*seed, &p, &opts)) && s.flies(&p, &opts) == Seed::Dandelion);
        s.god = false;
        assert_eq!((s.flies(&p, &opts), Settings::read(&s.write()).ship), (Seed::Samara, Seed::Dandelion), "it is remembered until it has grown");
        p.finish(World::Living, 0);
        assert_eq!(s.flies(&p, &opts), Seed::Dandelion);
        assert_eq!(Settings::read("ship = brick\n").ship, Seed::Samara);
    }
}
