//! Buds circle the matron on tethers that lengthen and shorten.

use super::*;

pub(super) fn direct(b: &mut Boss, motion: Motion, volley: Volley, pieces: &mut Pieces, props: &mut Props, commands: &mut Commands, sfx: &mut MessageWriter<Sfx>) {
    let Motion { across, arrive, big, scale, live, ready, .. } = motion;
    let age = b.age;
    let level = b.level as f32;
    let bud = b.world.ammo(Kind::Bud, b.level).expect("every bud has a shot");
    let before = b.lit;
    b.lit = if b.world.dark(b.level) && live { lantern(age) } else { 1.0 };
    let c = vec2(across, 19.0 + (6.5 - 19.0) * arrive + 1.2 * (age * 0.9).sin());
    b.pos = c;
    let reach = big * (3.2 + 1.5 * (age * 0.8).sin());
    let n = buds(b.level);
    for (p, _, mut t) in pieces {
        t.scale = scale;
        if p.core {
            t.translation = c.extend(0.0);
            t.rotation = Quat::from_rotation_y(0.25 * (age * 0.9).sin());
            continue;
        }
        let a = age * (1.5 + 0.1 * level) + p.index as f32 / n as f32 * TAU;
        let at = c + Vec2::from_angle(a) * reach;
        t.translation = at.extend(0.2);
        if ready {
            foe_shot(commands, at, Vec2::from_angle(a) * volley.speed * 0.8, bud);
            foe_shot(commands, at, Vec2::from_angle(a + 0.35) * volley.speed * 0.8, bud);
        }
    }
    for (_, mut t) in props {
        // The lantern hangs in front of its teeth.
        t.translation = (c + vec2(0.35 * (age * 1.3).sin(), -0.25)).extend(1.35 * big);
        t.scale = scale * (0.25 + 0.75 * b.lit) * (1.0 + 0.06 * (age * 7.0).sin());
    }
    if b.lit > 0.5 && before <= 0.5 {
        // It is here now.
        volley.broken_ring(commands, c, 1.8, 1.0, 5.2, age, 18, 6);
        sfx.write(Sfx("heart"));
        b.cd = b.cd.max(0.7);
    } else if ready && b.lit < 0.5 {
        b.cd = 0.1;
    } else if ready {
        volley.fan(commands, c, c, (-1..=1).map(|i| i as f32 * 0.26));
        b.cd = if b.bare.is_some() { 0.6 } else { 1.15 } - 0.05 * level;
        sfx.write(Sfx("thud"));
    }
}
