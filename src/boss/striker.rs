//! Two great limbs strike in turn; each blow rings out as a wave of shots.

use super::*;

pub(super) fn direct(b: &mut Boss, motion: Motion, volley: Volley, pieces: &mut Pieces, props: &mut Props, commands: &mut Commands, sfx: &mut MessageWriter<Sfx>,
    ship: Option<Vec2>, dt: f32, hits: &mut Pending<HitPlayer>, shake: &mut Shake, boom: &mut MessageWriter<Boom>) {
    let Motion { across, big, scale, deep, live, ready, .. } = motion;
    let age = b.age;
    let rage = b.bare.is_some();
    // The skull is long: held lower, its crown stays clear of the health bar.
    let rest = if b.bones() { 5.7 } else { 6.8 };
    let mut c = vec2(across, rest);
    if let Some((t, to)) = &mut b.lunge {
        *t += dt;
        let t = *t;
        // Rears up and follows the ship, then comes down where it was, stays a moment, and goes home.
        if t < 0.9 {
            *to = volley.target.x.clamp(-17.0, 17.0);
        }
        let (near, down) = (smooth(t / 0.9) - smooth((t - 1.9) / 1.0), smooth((t - 0.95) / 0.30) - smooth((t - 1.75) / 1.1));
        let shiver = if t < 0.95 { 0.18 * (t * 70.0).sin() } else { 0.0 };
        c = vec2(across + (*to - across) * near + shiver, rest + 2.4 * smooth(t / 0.8) * (1.0 - smooth((t - 0.95) / 0.2)) - (rest + 5.8) * down);
        let struck = t >= 1.25 && t - dt < 1.25;
        if down > 0.3 && t < 1.9 && ship.is_some_and(|s| s.distance(c + vec2(0.0, -2.0)) < 3.3) {
            hits.write(HitPlayer(30.0, c));
        }
        if t > 2.9 {
            b.lunge = None;
        }
        if struck {
            shake.0 = 1.0;
            sfx.write(Sfx(burst::sounds(b.world)[1]));
            boom.write(Boom::new(c - Vec2::Y * 4.0, 2.6));
            ring(commands, c, 22, 5.6, 0.0, volley.ammo);
            b.pos = c;
            return;
        }
    }
    b.pos = c;
    let len = 2.3;
    let phase = age / len;
    let beat = phase.floor() as i32;
    let f = phase.fract();
    // Slow wind-up, violent release, small rebound.
    let swing = if f < 0.72 { smooth(f / 0.72) } else { 1.0 - smooth((f - 0.72) / 0.10) };
    let angle = |i: usize| {
        let active = (beat % 2 == 0) == (i == 0);
        limb_angle(i, if active { swing } else { 0.0 }, age)
    };
    let pivot = |i: usize| c + limb_pivot(i) * scale.x;
    let head = |i: usize| pivot(i) + Vec2::from_angle(angle(i)).rotate(vec2(0.0, -FIST * scale.x));
    // Old Bones carries its core in the crown of its skull. The skull lies low, so that the core is level with the fight.
    let bones = b.bones();
    let (heart, low) = if bones { (c + CROWN * scale.x, -1.35 * big) } else { (c, 0.0) };
    let mut alive = [false; 2];
    for (p, mut e, mut t) in pieces {
        t.scale = scale;
        if p.core {
            e.armored = !rage || !live;
            t.translation = heart.extend(deep + low + if bones { 1.86 } else { 1.1 } * big);
        } else {
            alive[p.index] = true;
            t.translation = head(p.index).extend(deep + if bones { 0.0 } else { 0.9 * big });
            if bones {
                t.rotation = Quat::from_rotation_z(angle(p.index));
            }
        }
    }
    for (p, mut t) in props {
        t.scale = scale;
        if p.0 == 0 {
            t.translation = c.extend(deep + low);
            t.rotation = Quat::from_rotation_x(0.05 * (age * 9.0).sin() * (1.0 - f));
        } else if p.0 == 3 {
            // The crown holds until both arms are gone, and bursts.
            t.translation = heart.extend(deep + low + 1.98 * big - if rage { 40.0 } else { 0.0 });
        } else if p.0 > 3 {
            let (from, to) = (c + limb_shoulder(p.0 - 4) * scale.x, pivot(p.0 - 4));
            t.translation = ((from + to) / 2.0).extend(deep - 0.9 * big);
            t.rotation = Quat::from_rotation_z((from - to).to_angle() - PI / 2.0);
        } else {
            let i = p.0 - 1;
            // A broken limb drops out of the frame.
            let gone = if alive[i] { 0.0 } else { 30.0 };
            t.translation = pivot(i).extend(deep + 0.2 - gone);
            t.rotation = Quat::from_rotation_z(angle(i));
        }
    }
    if live && f > 0.81 && beat != b.beat && b.lunge.is_none() && !b.tame {
        b.beat = beat;
        let i = if beat % 2 == 0 { 0 } else { 1 };
        if alive[i] || rage {
            shake.0 = (shake.0 + 0.5).min(1.0);
            sfx.write(Sfx("heart"));
            let from = if rage { c } else { c + vec2(if i == 0 { -3.2 } else { 3.2 }, 0.0) * big };
            boom.write(Boom::spark(from, Glow::Amber));
            ring(commands, from, if rage { 26 } else { 20 }, 5.4, beat as f32 * 0.7, volley.ammo);
            b.cd = 0.5;
            return;
        }
    }
    if ready {
        b.cd = if rage { 0.5 } else { 1.1 };
        let from = c - Vec2::Y * 1.0;
        let spread: &[f32] = if rage { &[-0.5, -0.25, 0.0, 0.25, 0.5] } else { &[-0.15, 0.15] };
        volley.fan(commands, from, from, spread.iter().copied());
    }
}
