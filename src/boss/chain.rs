//! It swims across the field, and a light runs along it from tail to head. Whatever the light reaches, fires.

use super::*;

pub(super) fn direct(b: &mut Boss, motion: Motion, volley: Volley, pieces: &mut Pieces, props: &mut Props, commands: &mut Commands, sfx: &mut MessageWriter<Sfx>) {
    let Motion { scale, deep, live, .. } = motion;
    let age = b.age;
    let rage = b.bare.is_some();
    let round = if b.fury.is_some() { 1.5 } else if rage { 1.9 } else { 3.0 };
    let (from, to) = (b.spark, spark(age, round));
    b.spark = to;
    let quiet = !live || b.cd > 0.0;
    let body = chain(b.course, BELLS + 1, LINK);
    // It swells where the light is, and never lies quite still.
    let pose = |i: usize| {
        let (at, way) = body[i];
        let s = i as f32 * LINK;
        (at + way.perp() * 0.35 * (age * 2.2 - s * 0.35).sin(), way, (-((s - to) / 1.6).powi(2)).exp())
    };
    b.pos = body[0].0;
    let mut alive = [false; BELLS];
    for (p, mut e, mut t) in pieces {
        let i = if p.core { 0 } else { p.index + 1 };
        let (at, way, glow) = pose(i);
        t.translation = at.extend(deep + if p.core { 0.35 } else { 0.15 });
        t.rotation = Quat::from_rotation_z(way.to_angle() - PI / 2.0 + if p.core { 0.10 * (age * 3.0).sin() } else { 0.0 });
        t.scale = scale * (1.0 + if p.core { 0.10 } else { 0.24 } * glow) * if p.core { 1.0 } else { 1.0 - 0.022 * i as f32 };
        e.armored = !live || (p.core && !rage);
        if !p.core {
            alive[p.index] = true;
        }
    }
    let (head, way, _) = pose(0);
    for (_, mut t) in props {
        let near = chain(b.course, 2, to.max(0.01))[1].0;
        t.translation = near.extend(deep + 1.0);
        t.scale = scale * if to > 0.0 { 1.0 } else { 1.5 };
    }
    for i in 1..=BELLS {
        if quiet || !reached(from, to, i) {
            continue;
        }
        let (at, way, _) = pose(i);
        if alive[i - 1] {
            if i % 2 == 0 {
                foe_shot(commands, at, volley.aim(at) * volley.speed, volley.ammo);
            } else {
                for side in [-1.0, 1.0] {
                    foe_shot(commands, at, way.perp() * side * 4.4, volley.ammo);
                }
            }
        } else if rage && i % 3 == 0 {
            // Of the links that are gone, a few sparks still fall.
            foe_shot(commands, at, vec2(0.0, -4.2), volley.ammo);
        }
    }
    if !quiet && from > 0.0 && to == 0.0 {
        let n = if rage { 3 } else { 2 };
        volley.fan(commands, head + way * 1.2, head, (-n..=n).map(|i| i as f32 * 0.24));
        sfx.write(Sfx("heart"));
    }
}
