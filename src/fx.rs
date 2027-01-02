//! Hits, explosions, exhaust and on-screen callouts. What bursts how is written down in `burst.rs`.
//!
//! A burst has three layers: drawings of light on flat squares (`fx.wesl`), pieces that fly off and fall into the land, and
//! a lamp that lights up what is near. The squares lie below the enemies' shots and the ship, so that they hide neither. Only on
//! walls and bosses they lie above both, or those would hide them: there they are fainter, short, and never in the colour of the shots.

use bevy::{asset::embedded_asset, light::NotShadowCaster, mesh::MeshTag, prelude::*, render::{batching::NoAutomaticBatching, render_resource::{AsBindGroup, ShaderType}}, shader::ShaderRef};

use crate::{
    Clock, Options, Screen,
    art::{Art, Flap, Glow, Pulse, Spin, Sway},
    audio::Sfx,
    burst::{self, BOSS_END, Deck, Flight, GUARDIAN_END, Make, Shape, TINTS, Tint, Weapon, force, lasts, pieces, reach},
    chance,
    design::{BOMB_REACH, HALF_H, HALF_W, Kind},
    play::{LevelThing, Player, Run},
    scene::Theme,
    seed::Seed,
    world::World,
};

/// Below the ship and everything that flies, for whatever is large.
const UNDER: f32 = -0.5;
/// Just below the enemies' shots, for whatever is small and quick.
const LEVEL: f32 = 0.05;

/// Something is struck or bursts. Nothing here changes the game, only the picture and the sound.
#[derive(Message, Clone, Copy)]
pub struct Boom {
    pub at: Vec3,
    /// Of an explosion. See [`burst::size`].
    pub size: f32,
    pub what: What,
}

#[derive(Clone, Copy)]
pub enum What {
    /// The ground or a wall.
    Land,
    /// Anything else that bursts, by what it is made of.
    Made(&'static Make),
    /// The same, but one of many in a row while something large falls apart. White light each time would flicker.
    Crumble(&'static Make),
    /// The last of a guardian or a boss.
    End(&'static Make, bool),
    /// A shot of the player's: the way it flew, how strong it looks and what it struck. `None` for a wall.
    Hit(Weapon, Vec2, f32, Option<&'static Make>),
    /// The same, but the armour held.
    Glance(Vec2),
    /// A hornet's sting, as wide as it hurts.
    Sting,
    /// A small light: a near miss, or a shot that is stopped.
    Spark(Glow),
    /// An enemy's shot that turns into a flower, because whoever threw it is gone.
    Flower,
    /// The shield is struck from this side, being that hot.
    Shield(Vec2, f32),
    /// It is too hot, and gone.
    Torn,
    /// The ship itself is struck from this side.
    Hurt(Vec2),
    /// The ship is lost.
    Lost,
    Bomb,
}

impl Boom {
    /// The ground breaks open.
    pub fn new(at: Vec2, size: f32) -> Self {
        Boom { at: at.extend(UNDER), size, what: What::Land }
    }

    pub fn spark(at: Vec2, glow: Glow) -> Self {
        Boom::small(at, What::Spark(glow))
    }

    pub fn small(at: Vec2, what: What) -> Self {
        Boom { at: at.extend(LEVEL), size: 0.0, what }
    }

    pub fn large(at: Vec2, size: f32, what: What) -> Self {
        Boom { at: at.extend(UNDER), size, what }
    }

    /// What is left of an enemy.
    pub fn dead(at: Vec3, kind: Kind, world: World, region: usize) -> Self {
        Boom::large(at.truncate(), burst::size(kind), What::Made(burst::of(kind, world, region))).over(at.z)
    }

    pub fn hit(at: Vec2, by: Weapon, way: Vec2, damage: f32, on: Option<&'static Make>) -> Self {
        Boom::small(at, What::Hit(by, way, force(damage), on))
    }

    /// On top of something that lies higher than the fight, such as a wall or a boss, or it would be hidden.
    pub fn over(mut self, z: f32) -> Self {
        if z > 0.3 {
            self.at.z = z + 0.9;
        }
        self
    }
}

#[derive(Message, Clone)]
pub struct Toast {
    pub text: String,
    pub big: bool,
}

impl Toast {
    pub fn big(text: impl Into<String>) -> Self {
        Toast { text: text.into(), big: true }
    }
    pub fn small(text: impl Into<String>) -> Self {
        Toast { text: text.into(), big: false }
    }
}

/// What `fx.wesl` draws with.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct Paint {
    #[uniform(0)]
    dyes: Dyes,
}

/// The same as in `fx.wesl`.
#[derive(ShaderType, Clone)]
struct Dyes {
    rows: [Dye; TINTS],
}

#[derive(ShaderType, Clone, Copy)]
struct Dye {
    hot: Vec4,
    main: Vec4,
    deep: Vec4,
}

impl Default for Paint {
    fn default() -> Self {
        Paint { dyes: Dyes { rows: Tint::all().map(|t| {
            let [hot, main, deep] = t.rgb().map(|c| c.extend(1.0));
            Dye { hot, main, deep }
        }) } }
    }
}

impl Material for Paint {
    fn fragment_shader() -> ShaderRef {
        "embedded://diastole/fx.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// A drawing of light. It waits while its age is below zero.
#[derive(Component)]
struct Flare {
    age: f32,
    life: f32,
    shape: Shape,
    tint: Tint,
    seed: u32,
    /// From 0 to 1, how strong a hit or how large a burst is.
    force: f32,
    size: f32,
    /// It lives by the ship's time, not by the world's.
    own: bool,
}

impl Flare {
    /// What the shader needs to know, in 32 bits: shape 5, colour 5, seed 7, age 9 and strength 6.
    fn tag(&self) -> MeshTag {
        let part = |v: f32, max: f32| (v.clamp(0.0, 1.0) * max) as u32;
        MeshTag::new(self.shape as u32 | (self.tint.row() as u32) << 5 | (self.seed & 127) << 10 | part(self.age / self.life, 511.0) << 17 | part(self.force, 63.0) << 26)
    }
}

/// A piece of something. It waits while its age is below zero.
#[derive(Component)]
struct Bit {
    vel: Vec3,
    spin: Vec3,
    age: f32,
    life: f32,
    size: f32,
    drag: f32,
    /// How hard the land pulls at it.
    weight: f32,
    /// Light pieces rock from side to side on their way down.
    sway: f32,
    /// It may fly up towards the camera. All others stay below the shots.
    free: bool,
}

/// The whole body of a small enemy, on its way down.
#[derive(Component)]
pub struct Fallen {
    vel: Vec3,
    spin: Vec3,
}

impl Fallen {
    /// `way` is where it was heading.
    pub fn new(way: Vec2) -> Self {
        let turn = || (chance::f32() - 0.5) * 9.0;
        Fallen { vel: (way.clamp_length_max(5.0) + any(1.5)).extend(-4.0), spin: vec3(turn(), turn(), turn() * 0.6) }
    }
}

#[derive(Component)]
struct Glare {
    age: f32,
    life: f32,
    peak: f32,
}

/// Keep frame times flat however many things explode at once.
const MAX_BITS: usize = 620;
const MAX_FLARES: usize = 260;
const MAX_LAMPS: usize = 9;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "fx.wesl");
    app.add_plugins(MaterialPlugin::<Paint>::default()).add_systems(
        Update,
        (exhaust.run_if(in_state(Screen::Playing)), sampler.run_if(in_state(Screen::Title)), explode, flares, bits, wither, fallen, glares)
            .chain()
            .run_if(not(in_state(Screen::Loading).or_else(in_state(Screen::Paused)).or_else(in_state(Screen::Settings)).or_else(in_state(Screen::About)))),
    );
}

/// Somewhere within this distance.
fn any(r: f32) -> Vec2 {
    Vec2::from_angle(chance::f32() * std::f32::consts::TAU) * r * chance::f32().sqrt()
}

/// About 1, give or take.
fn vary(by: f32) -> f32 {
    1.0 + by * (2.0 * chance::f32() - 1.0)
}

/// Which way the pieces go, and how many of them.
struct Throw {
    n: usize,
    speed: f32,
    size: f32,
    flight: Flight,
    /// Back towards whoever shot, or to one side.
    way: Option<Vec2>,
    free: bool,
    delay: f32,
}

/// Puts a burst together from its layers, as long as there is room.
struct Brush<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    art: &'a Art,
    decks: &'a mut Decks,
    bits: usize,
    flares: usize,
    lamps: usize,
    own: bool,
    /// World and palette slot for the land below.
    place: (World, usize),
    ship: Seed,
}

/// Which look and which colour came last.
#[derive(Default)]
struct Decks {
    looks: Deck,
    tints: Deck,
    layer: u32,
}

impl Brush<'_, '_, '_> {
    /// `up` is where the top of the drawing points.
    fn flare(&mut self, shape: Shape, tint: Tint, at: Vec3, size: f32, life: f32, delay: f32, up: Option<Vec2>, force: f32) {
        if self.flares == 0 {
            return;
        }
        self.flares -= 1;
        // Each on a sheet of its own, so that they do not flicker through each other.
        self.decks.layer = (self.decks.layer + 1) % 40;
        let at = at + Vec3::Z * 0.001 * self.decks.layer as f32;
        let turn = up.map_or(chance::f32() * std::f32::consts::TAU, |u| u.to_angle() - std::f32::consts::FRAC_PI_2);
        let f = Flare { age: -delay, life, shape, tint, seed: chance::u32(..128), force, size, own: self.own };
        self.commands.spawn((
            LevelThing,
            NotShadowCaster,
            // Bevy 0.20 sorts them by distance, but the graphics chip then fills a batch in the order in which its threads arrive. Those that
            // overlap would change places for single frames.
            NoAutomaticBatching,
            Mesh3d(self.art.square.clone()),
            MeshMaterial3d(self.art.paint.clone()),
            f.tag(),
            Transform::from_translation(at).with_rotation(Quat::from_rotation_z(turn)).with_scale(Vec3::splat(if delay > 0.0 { 0.0 } else { size })),
            f,
        ));
    }

    fn bit(&mut self, mesh: Handle<Mesh>, mat: Handle<StandardMaterial>, at: Vec3, b: Bit) {
        if self.bits == 0 {
            return;
        }
        self.bits -= 1;
        let turn = Quat::from_euler(EulerRot::XYZ, chance::f32() * 6.0, chance::f32() * 6.0, chance::f32() * 6.0);
        self.commands.spawn((LevelThing, NotShadowCaster, Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::ZERO), b));
    }

    fn throw(&mut self, m: &Make, tint: Tint, at: Vec3, t: Throw) {
        let first = chance::f32() * std::f32::consts::TAU;
        for i in 0..t.n {
            let name = m.bits[chance::usize(..m.bits.len())];
            let (mesh, mat) = self.art.bit(name, tint);
            // Evenly round, or most of them one way.
            let out = match t.way {
                Some(w) => Vec2::from_angle(w.to_angle() + (chance::f32() - 0.5) * 2.0),
                None => Vec2::from_angle(first + (i as f32 + 0.8 * chance::f32()) / t.n as f32 * std::f32::consts::TAU),
            };
            let (speed, side, life, drag) = match t.flight {
                Flight::Spray => (t.speed * (0.35 + 0.75 * chance::f32()), 0.0, 0.85, 2.6),
                Flight::Twirl => (t.speed * (0.45 + 0.45 * chance::f32()), t.speed * 0.75, 0.95, 2.4),
                Flight::Drift => (t.speed * (0.20 + 0.35 * chance::f32()), t.speed * 0.15 * vary(1.0), 1.45, 1.6),
                Flight::Gush => (t.speed * (0.35 + 0.95 * chance::f32()), 0.0, 0.95, 2.4),
            };
            let up = if t.free { 3.0 + 13.0 * chance::f32() } else { -1.4 * chance::f32() };
            let tumble = 4.0 + 9.0 * chance::f32();
            let light = m.weight < 5.0;
            let b = Bit {
                vel: (out * speed + out.perp() * side).extend(up),
                spin: (any(1.0) * tumble).extend(tumble * (chance::f32() - 0.5)),
                age: -t.delay * chance::f32(),
                life: life * vary(0.35) * if t.free { 1.9 } else { 1.0 },
                size: t.size * vary(0.35),
                drag,
                weight: m.weight * if t.free { 1.3 } else { 1.0 },
                sway: if light { 2.4 } else { 0.0 },
                free: t.free,
            };
            self.bit(mesh, mat, at + (out * 0.25).extend(0.15), b);
        }
    }

    /// Glowing dust.
    fn motes(&mut self, tint: Tint, at: Vec3, n: usize, speed: f32, size: f32) {
        for _ in 0..n {
            let b = Bit {
                vel: (any(1.0) * speed).extend(-0.8 * chance::f32()), spin: Vec3::ZERO, age: -0.06 * chance::f32(), life: 0.75 * vary(0.55), size: size * vary(0.5),
                drag: 2.2, weight: 0.6, sway: 1.6, free: false,
            };
            self.bit(self.art.orb.clone(), self.art.mote(tint), at + Vec3::Z * 0.12, b);
        }
    }

    fn lamp(&mut self, tint: Tint, at: Vec3, size: f32) {
        if self.lamps == 0 {
            return;
        }
        self.lamps -= 1;
        let c = tint.rgb()[1].lerp(Vec3::ONE, 0.12);
        self.commands.spawn((
            LevelThing,
            PointLight { color: Color::linear_rgb(c.x, c.y, c.z), intensity: 0.0, range: 9.0 + 6.0 * size, ..default() },
            Glare { age: 0.0, life: 0.30 + 0.16 * size, peak: 1_250_000.0 * size },
            Transform::from_translation(at.with_z(at.z.max(0.0) + 2.6)),
        ));
    }

    /// The next look, and two of the three colours.
    fn next(&mut self, m: &'static Make) -> (&'static burst::Look, Tint, Tint) {
        let look = &m.looks[self.decks.looks.draw(m.name, m.looks.len(), chance::usize(..1000))];
        let i = self.decks.tints.draw(m.name, 3, chance::usize(..1000));
        (look, m.tints[i], m.tints[(i + 1 + chance::usize(..2)) % 3])
    }

    /// Something bursts. What is larger reaches further, lasts longer and goes off in more places.
    fn burst(&mut self, at: Vec3, size: f32, m: &'static Make, flash: bool) {
        let (look, a, b) = self.next(m);
        let (far, life) = (reach(size) * vary(0.14), lasts(size) * vary(0.18));
        let grand = size / BOSS_END.0;
        if flash {
            self.flare(Shape::Flash, a, at, far * 0.60, 0.11 + 0.035 * size, 0.0, None, grand);
        }
        self.flare(look.0, a, at, far, life, 0.0, None, grand);
        self.flare(look.1, b, at + (any(far * 0.20)).extend(0.01), far * (0.52 + 0.26 * chance::f32()), life * vary(0.15), 0.03 + 0.05 * chance::f32(), None, grand);
        // Not always, or every burst would look like a bubble.
        if chance::f32() < if size > 1.0 { 0.6 } else { 0.3 } {
            self.flare(Shape::Ring, if chance::bool() { a } else { b }, at, far * vary(0.12), life * 0.72, 0.0, None, grand);
        }
        for i in 0..(size * 2.0 - 1.2).max(0.0) as usize {
            let shape = if i % 2 == 0 { look.1 } else { look.0 };
            let out = Vec2::from_angle(i as f32 * 2.4 + 5.0 * chance::f32()) * far * (0.30 + 0.30 * chance::f32());
            self.flare(shape, if i % 3 == 0 { b } else { a }, at + out.extend(0.02), far * (0.24 + 0.18 * chance::f32()), life * 0.8, 0.05 + 0.055 * i as f32, None, grand);
        }
        let way = (look.2 == Flight::Gush).then(|| Vec2::from_angle(chance::f32() * std::f32::consts::TAU));
        let n = (pieces(size) as f32 * vary(0.30)) as usize;
        self.throw(m, b, at, Throw { n, speed: 5.0 + 4.5 * size.sqrt(), size: 0.80 + 0.16 * size, flight: look.2, way, free: false, delay: 0.03 * size });
        self.motes(a, at, 2 + (3.0 * size) as usize, 3.0 + 3.0 * size, 0.42);
        self.lamp(a, at, size);
    }

    /// A shot arrives. The weapon gives the flash, what it struck gives the splinters.
    fn hit(&mut self, at: Vec3, by: Weapon, way: Vec2, force: f32, on: &'static Make) {
        let back = Vec2::from_angle((-way).to_angle() + (chance::f32() - 0.5) * 0.7);
        let shapes = by.shapes();
        let shape = shapes[self.decks.looks.draw(by.name(), shapes.len(), chance::usize(..1000))];
        let size = (0.62 + 1.15 * force) * vary(0.22);
        self.flare(shape, by.tint(), at, size, (0.15 + 0.10 * force) * vary(0.25), 0.0, Some(back), force);
        if !matches!(shape, Shape::Prick | Shape::Burr | Shape::Sizzle) {
            self.flare(Shape::Flash, by.tint(), at, size * 0.7, 0.08, 0.0, None, force);
        }
        if chance::f32() < 0.25 + 0.65 * force {
            let look = &on.looks[chance::usize(..on.looks.len())];
            self.flare(look.1, on.tints[chance::usize(..3)], at + (way * 0.15 + any(0.15)).extend(0.0), size * (0.50 + 0.30 * chance::f32()), 0.28 * vary(0.3), 0.02, None, 0.0);
        }
        let n = (force * 2.6 + chance::f32()) as usize;
        self.throw(on, on.tints[chance::usize(..3)], at, Throw { n, speed: 5.5 + 4.0 * force, size: 0.36 + 0.26 * force, flight: Flight::Spray, way: Some(back), free: false, delay: 0.0 });
    }

    /// The last of something large. After a boss, flowers open all over the healed land.
    fn end(&mut self, at: Vec3, m: &'static Make, guardian: bool) {
        let size = if guardian { GUARDIAN_END.0 } else { BOSS_END.0 };
        let (look, a, b) = self.next(m);
        let (far, life) = (reach(size), 1.0 + 0.13 * size);
        let grand = size / BOSS_END.0;
        self.flare(Shape::Flash, a, at, far * 0.95, 0.42, 0.0, None, 1.0);
        self.flare(look.0, a, at, far, life, 0.0, None, grand);
        self.flare(look.1, b, at + Vec3::Z * 0.05, far * 0.72, life, 0.14, None, grand);
        let machine = self.place.0 == World::Bionic;
        // A machine stops counting.
        self.flare(if machine { Shape::Dial } else { Shape::Seeds }, m.tints[0], at + Vec3::Z * 0.10, far * 0.85, life * 1.1, 0.28, None, grand);
        // No more than two: each makes everything it passes flicker once.
        for (i, wide) in [1.0, if guardian { 1.22 } else { 1.55 }].into_iter().enumerate() {
            self.flare(Shape::Ring, [a, b][i], at, far * wide, 0.8 + 0.45 * (wide - 1.0), 0.32 * i as f32, None, 1.0);
        }
        for i in 0..if guardian { 5 } else { 11 } {
            let shape = [look.0, look.1, if machine { Shape::Weld } else { Shape::Burr }][i % 3];
            let out = Vec2::from_angle(i as f32 * 2.4) * far * (0.25 + 0.45 * chance::f32());
            self.flare(shape, m.tints[i % 3], at + out.extend(0.12), far * (0.20 + 0.14 * chance::f32()), life * 0.7, 0.08 + 0.07 * i as f32, None, 0.3);
        }
        // Nothing shoots any more, so the pieces may fly right past the camera.
        self.throw(m, b, at, Throw { n: pieces(size) * 3 / 2, speed: 9.0 + 2.2 * size, size: 1.3, flight: look.2, way: None, free: true, delay: 0.10 });
        self.throw(m, a, at, Throw { n: pieces(size), speed: 7.0 + 1.6 * size, size: 1.1, flight: Flight::Twirl, way: None, free: false, delay: 0.35 });
        self.motes(a, at, 12 * size as usize, 4.5 * size, 0.6);
        self.lamp(a, at, size);
        if !guardian && machine {
            // All over the land the lights go out, and what was caught below them comes into flower.
            for _ in 0..14 {
                let spot = vec3((chance::f32() * 2.0 - 1.0) * HALF_W, (chance::f32() * 2.0 - 1.0) * HALF_H, -4.0 - 4.0 * chance::f32());
                let shape = [Shape::Cells, Shape::Arc][chance::usize(..2)];
                self.flare(shape, Tint::Signal(self.place.1 as u8), spot, 1.8 + 1.8 * chance::f32(), 1.1 * vary(0.3), 0.2 + 1.0 * chance::f32(), None, 0.3);
            }
        }
        if !guardian {
            for i in 0..if machine { 18 } else { 30 } {
                let spot = vec3((chance::f32() * 2.0 - 1.0) * HALF_W, (chance::f32() * 2.0 - 1.0) * HALF_H, -4.0 - 4.0 * chance::f32());
                let shape = [Shape::Bloom, Shape::Seeds, Shape::Bloom, Shape::Gills][i % 4];
                let tint = [m.tints[i % 3], Tint::Lime, Tint::Gold, Tint::Rose][i % 4];
                self.flare(shape, tint, spot, 1.0 + 1.5 * chance::f32(), 1.5 * vary(0.3), if machine { 1.0 } else { 0.35 } + 2.2 * chance::f32(), None, 0.0);
            }
        }
    }

    /// The ship breaks up. Its wings sail down in circles, as those of a samara do. It may have been crushed under a wall, so
    /// this is drawn above everything. Nobody has to dodge until the next ship arrives.
    fn lost(&mut self, at: Vec3, size: f32) {
        let at = at.with_z(1.7);
        self.burst(at, size, burst::ship(self.ship, self.place.0), true);
        self.flare(Shape::Roots, Tint::Blood, at, reach(size) * 0.8, 1.0, 0.06, None, 0.5);
        self.flare(Shape::Ring, Tint::Teal, at, reach(size) * 1.5, 0.9, 0.12, None, 1.0);
        for (s, wing) in [-1.0, 1.0].into_iter().zip(burst::wings(self.ship, self.place.0)) {
            let (mesh, mat) = self.art.bit(wing, Tint::Gold);
            let b = Bit { vel: vec3(s * 5.0 * vary(0.3), 3.0 * vary(0.8), 1.0), spin: vec3(0.6, 0.4, s * 11.0), age: 0.0, life: 2.6, size: 1.25, drag: 1.0, weight: 4.0, sway: 3.0, free: false };
            self.bit(mesh, mat, at + vec3(s * 0.7, 0.0, 0.2), b);
        }
    }

    /// A pod flowers all at once, exactly as far as it hurts.
    fn bomb(&mut self, at: Vec3) {
        let m = &burst::POD;
        let (look, a, b) = self.next(m);
        self.own = true;
        self.flare(Shape::Flash, Tint::Gold, at, BOMB_REACH * 0.8, 0.26, 0.0, None, 1.0);
        // The wave keeps step with the blast, which takes 0.45 seconds.
        self.flare(Shape::Ring, Tint::Gold, at, BOMB_REACH / 0.93, 0.72, 0.0, None, 1.0);
        self.flare(look.0, a, at, BOMB_REACH, 1.15, 0.0, None, 0.8);
        self.flare(look.1, b, at + Vec3::Z * 0.05, BOMB_REACH * 0.66, 1.05, 0.09, None, 0.5);
        for i in 0..12 {
            let out = Vec2::from_angle(i as f32 * 2.4) * BOMB_REACH * ((i as f32 + 0.5) / 12.0).sqrt() * 0.9;
            let shape = [Shape::Bloom, Shape::Burr, Shape::Seeds][chance::usize(..3)];
            self.flare(shape, m.tints[i % 3], at + out.extend(0.10), 1.5 * vary(0.4), 0.75 * vary(0.2), 0.45 * out.length() / BOMB_REACH, None, 0.0);
        }
        self.throw(m, b, at, Throw { n: 44, speed: 21.0, size: 1.15, flight: look.2, way: None, free: false, delay: 0.05 });
        self.motes(a, at, 24, 17.0, 0.6);
        self.lamp(a, at, 4.5);
        self.own = false;
    }
}

fn explode(mut commands: Commands, art: Res<Art>, theme: Res<Theme>, run: Option<Res<Run>>, mut booms: MessageReader<Boom>, bits: Query<(), With<Bit>>, flares: Query<(), With<Flare>>, lamps: Query<(), With<Glare>>, mut decks: Local<Decks>, mut sfx: MessageWriter<Sfx>) {
    let left = |max: usize, now: usize| max.saturating_sub(now);
    let Theme(world, region) = *theme;
    let land = burst::land(world, region);
    let slot = world.region(region).slot;
    let mut brush = Brush {
        commands: &mut commands, art: &art, decks: &mut decks, bits: left(MAX_BITS, bits.iter().count()), flares: left(MAX_FLARES, flares.iter().count()),
        lamps: left(MAX_LAMPS, lamps.iter().count()), own: false, place: (world, slot),
        ship: run.map_or(Seed::default(), |r| r.seed()),
    };
    for b in booms.read() {
        let (at, hue) = (b.at, |g: Glow| match g {
            Glow::Amber => Tint::Gold,
            Glow::Teal => Tint::Teal,
            Glow::Ruby => Tint::Blood,
            Glow::Moon => Tint::Moon,
            Glow::Violet => Tint::Violet,
            Glow::Signal => Tint::Signal(slot as u8),
        });
        match b.what {
            What::Land => brush.burst(at, b.size, land, true),
            What::Made(m) => brush.burst(at, b.size, m, true),
            What::Crumble(m) => brush.burst(at, b.size, m, false),
            What::End(m, guardian) => brush.end(at, m, guardian),
            What::Hit(by, way, force, on) => brush.hit(at, by, way, force, on.unwrap_or(land)),
            What::Glance(way) => brush.flare(Shape::Glance, Tint::Moon, at, 0.95 * vary(0.2), 0.20 * vary(0.2), 0.0, Some(-way), 1.0),
            What::Sting => {
                // On a boss it lies above the shots, and some of those are violet too: there it is over sooner.
                let brief = if at.z > LEVEL { 0.55 } else { 1.0 };
                brush.flare(Shape::Ring, Tint::Violet, at, 2.05, 0.30 * brief, 0.0, None, 1.0);
                brush.flare(if chance::bool() { Shape::Bloom } else { Shape::Burr }, Tint::Violet, at, 1.5 * vary(0.15), 0.34 * brief, 0.0, None, 0.0);
                brush.lamp(Tint::Violet, at, 0.6);
            }
            What::Spark(g) => {
                let shapes = if g == Glow::Signal { [Shape::Arc, Shape::Weld, Shape::Cells] } else { [Shape::Burr, Shape::Splash, Shape::Prick] };
                let shape = shapes[brush.decks.looks.draw("spark", 3, chance::usize(..1000))];
                brush.flare(shape, hue(g), at, 0.80 * vary(0.25), 0.24 * vary(0.2), 0.0, None, 0.4);
            }
            What::Flower => {
                let (shape, tint) = ([Shape::Bloom, Shape::Seeds, Shape::Bloom, Shape::Gills][chance::usize(..4)], [Tint::Teal, Tint::Lime, Tint::Rose, Tint::Gold][chance::usize(..4)]);
                brush.flare(shape, tint, at, 0.95 * vary(0.3), 0.95 * vary(0.25), 0.25 * chance::f32(), None, 0.0);
            }
            What::Shield(from, heat) => {
                let (out, tint) = (from.normalize_or(Vec2::Y), Tint::shield(heat));
                let edge = at + (out * 1.8).extend(0.0);
                brush.flare(if chance::bool() { Shape::Prick } else { Shape::Splash }, tint, edge, 1.5 * vary(0.2), 0.30, 0.0, Some(out), 1.0);
                brush.flare(Shape::Ring, tint, edge, 1.35 * vary(0.15), 0.32, 0.0, None, 1.0);
            }
            What::Torn => {
                for (shape, i, size, life) in [(Shape::Bubbles, 3, 4.0, 0.8), (Shape::Ring, 4, 4.6, 0.55), (Shape::Burr, 4, 3.2, 0.5), (Shape::Flash, 3, 3.0, 0.2)] {
                    brush.flare(shape, Tint::Shield(i), at.with_z(UNDER), size, life, 0.0, None, 1.0);
                }
                brush.motes(Tint::Shield(4), at.with_z(UNDER), 12, 9.0, 0.45);
                brush.lamp(Tint::Shield(4), at, 1.3);
            }
            What::Hurt(from) => {
                let out = from.normalize_or(Vec2::Y);
                brush.flare(Shape::Prick, Tint::Blood, at + (out * 0.4).extend(0.0), 2.1 * vary(0.15), 0.32, 0.0, Some(out), 1.0);
                brush.flare(if chance::bool() { Shape::Roots } else { Shape::Splash }, Tint::Blood, at.with_z(UNDER), 2.6 * vary(0.15), 0.55, 0.0, None, 1.0);
                brush.throw(burst::ship(brush.ship, world), Tint::Gold, at, Throw { n: 5, speed: 8.0, size: 0.55, flight: Flight::Spray, way: Some(out), free: false, delay: 0.0 });
                brush.lamp(Tint::Blood, at, 0.8);
            }
            What::Lost => brush.lost(at, b.size),
            What::Bomb => {
                brush.bomb(at);
                sfx.write(Sfx("boom_small"));
            }
        }
        if b.size > 0.0 {
            sfx.write(Sfx(burst::sounds(world)[(b.size > 2.4) as usize]));
        }
    }
}

fn flares(mut commands: Commands, clock: Res<Clock>, mut q: Query<(Entity, &mut Transform, &mut Flare, &mut MeshTag)>) {
    for (e, mut t, mut f, mut tag) in &mut q {
        f.age += if f.own { clock.real } else { clock.dt };
        if f.age >= f.life {
            commands.entity(e).despawn();
        } else if f.age > 0.0 {
            t.scale = Vec3::splat(f.size);
            tag.set_if_neq(f.tag());
        }
    }
}

fn bits(mut commands: Commands, clock: Res<Clock>, mut q: Query<(Entity, &mut Transform, &mut Bit)>) {
    for (e, mut t, mut b) in &mut q {
        b.age += clock.dt;
        if b.age >= b.life {
            commands.entity(e).despawn();
            continue;
        }
        if b.age <= 0.0 {
            continue;
        }
        let damp = (-b.drag * clock.dt).exp();
        b.vel = b.vel * vec3(damp, damp, 1.0) - Vec3::Z * b.weight * clock.dt;
        let rock = b.sway * (b.age * 7.0 + b.spin.x).sin();
        t.translation += (b.vel + vec3(rock, 0.4 * rock, 0.0)) * clock.dt;
        if !b.free {
            t.translation.z = t.translation.z.min(if b.vel.z > 0.0 { 0.0 } else { 3.0 });
        }
        t.rotate(Quat::from_scaled_axis(b.spin * clock.dt));
        // There at once, and gone at the end rather than smaller all the time.
        let k = b.age / b.life;
        t.scale = Vec3::splat(b.size * (b.age * 22.0).min(1.0) * (1.0 - ((k - 0.6) / 0.4).max(0.0).powi(2)));
    }
}

/// A body must not pass for an enemy that still counts: it goes dark and limp in its first frame.
fn wither(mut commands: Commands, art: Res<Art>, bodies: Query<Entity, Added<Fallen>>, children: Query<&Children>, mut mats: Query<&mut MeshMaterial3d<StandardMaterial>>) {
    for e in bodies.iter().flat_map(|b| children.iter_descendants(b)) {
        commands.entity(e).try_remove::<(Flap, Spin, Sway, Pulse)>();
        if let Ok(mut m) = mats.get_mut(e) {
            m.0 = art.dead.clone();
        }
    }
}

fn fallen(mut commands: Commands, clock: Res<Clock>, mut q: Query<(Entity, &mut Transform, &mut Fallen)>, mut boom: MessageWriter<Boom>) {
    for (e, mut t, mut h) in &mut q {
        h.vel.z -= 22.0 * clock.dt;
        t.translation += h.vel * clock.dt;
        t.scale *= (-0.9 * clock.dt).exp();
        t.rotate(Quat::from_scaled_axis(h.spin * clock.dt));
        if t.translation.z < -14.0 {
            boom.write(Boom { at: t.translation, size: 0.0, what: What::Hit(Weapon::Burr, Vec2::NEG_Y, 0.9, None) });
            commands.entity(e).despawn();
        }
    }
}

fn glares(mut commands: Commands, clock: Res<Clock>, mut q: Query<(Entity, &mut PointLight, &mut Glare)>) {
    for (e, mut l, mut g) in &mut q {
        g.age += clock.dt;
        let k = g.age / g.life;
        if k >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        l.intensity = g.peak * (1.0 - k).powi(2);
    }
}

/// `--bursts` shows everything that can burst, over and over, for looking at it. The title screen's land lies below.
fn sampler(opts: Res<Options>, clock: Res<Clock>, theme: Res<Theme>, mut boom: MessageWriter<Boom>, mut due: Local<f32>, mut round: Local<usize>) {
    *due -= clock.dt;
    if !opts.bursts || *due > 0.0 {
        return;
    }
    *due = 1.5;
    let (world, regions) = (theme.0, theme.0.regions());
    let at = |i: usize| vec2((i % regions) as f32 * 6.2 - 18.6, 8.5 - (i / regions) as f32 * 5.7);
    use Kind::*;
    match *round % 3 {
        0 => for (i, k) in [Spore, Moth, Dangler, Dart, Puffball, Gourd, Bloom, Lure].into_iter().filter(|k| world == World::Living || *k != Lure).enumerate() {
            boom.write(Boom::dead(at(i).extend(0.0), k, world, *round / 3 % regions));
        },
        1 => for r in 0..regions {
            for (row, k) in [Spitter, Bud, Sac].into_iter().enumerate() {
                boom.write(Boom::dead(at(r + regions * row).extend(0.0), k, world, r));
            }
            boom.write(Boom { at: at(r + 3 * regions).extend(UNDER), size: 1.0, what: What::Made(burst::land(world, r)) });
        },
        _ => for r in 0..regions {
            let hits = [(Weapon::Thorn, 1.0), (Weapon::Spine, 0.9), (Weapon::Hornet, 2.2), (Weapon::Lance, 1.0)];
            for (row, (by, damage)) in hits.into_iter().enumerate() {
                boom.write(Boom::hit(at(r + regions * row), by, Vec2::Y, damage, Some(burst::of(Spitter, world, r))));
            }
        },
    }
    *round += 1;
}

fn exhaust(mut commands: Commands, clock: Res<Clock>, art: Res<Art>, player: Query<(&Transform, &Player)>, mut due: Local<f32>) {
    let Ok((t, p)) = player.single() else { return };
    *due -= clock.real;
    if *due > 0.0 {
        return;
    }
    *due = 0.022;
    let push = 1.0 + (p.vel.y / 11.0).max(-0.6) * 0.6;
    for s in [-1.0, 1.0] {
        let life = 0.13 + 0.10 * push * chance::f32();
        commands.spawn((
            LevelThing,
            NotShadowCaster,
            Mesh3d(art.orb.clone()),
            art.glow(if chance::u8(..5) == 0 { Glow::Moon } else { Glow::Amber }),
            Bit { vel: Vec3::new((chance::f32() - 0.5) * 1.6, -10.0 * push, 0.0), spin: Vec3::ZERO, age: 0.0, life, size: 0.62, drag: 2.0, weight: 0.0, sway: 0.0, free: false },
            Transform::from_translation(t.translation + Vec3::new(s * 0.40, -1.12, -0.05)).with_scale(Vec3::splat(0.62)),
        ));
    }
}
