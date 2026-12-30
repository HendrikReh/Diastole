//! A great flower that turns with each heartbeat under a rocking stinger.

use super::*;

pub(super) fn direct(b: &mut Boss, motion: Motion, volley: Volley, pieces: &mut Pieces, props: &mut Props, commands: &mut Commands, sfx: &mut MessageWriter<Sfx>) {
    let Motion { across, arrive, big, scale, deep, live, ready } = motion;
    let age = b.age;
    let beat_len = if b.bare.is_some() { 0.62 } else { 0.95 };
    let phase = age / beat_len;
    let beat = phase.floor() as i32;
    let snap = tick_ease(phase.fract() * 3.2);
    let dive = b.bare.map_or(0.0, |t| -4.6 * smooth(((t * 0.45).sin() - 0.55) / 0.45));
    let c = vec2(across, 6.4 + dive);
    b.pos = c;
    // It unfolds as it rises.
    let turn = (beat as f32 + snap) * TAU / 30.0 * 2.0 + 5.0 * (1.0 - arrive);
    let rock = 0.13 * if beat % 2 == 0 { 2.0 * snap - 1.0 } else { 1.0 - 2.0 * snap };
    for (p, mut e, mut t) in pieces {
        t.scale = scale;
        if p.core {
            e.armored = b.bare.is_none() || !live;
            t.translation = c.extend(deep + 0.6 * big);
            // What it is hidden in turns, and something at rest in there would show.
            t.rotation = Quat::from_rotation_z(turn);
            continue;
        }
        let a = turn + p.index as f32 / 6.0 * TAU;
        t.translation = (c + Vec2::from_angle(a) * 2.45 * scale.x).extend(deep + 0.7 * big);
        t.rotation = Quat::from_rotation_z(turn);
    }
    for (p, mut t) in props {
        t.scale = scale;
        if p.0 == 0 {
            t.translation = c.extend(deep);
            t.rotation = Quat::from_rotation_z(turn);
        } else {
            t.translation = (c + vec2(0.0, 5.0 * scale.x)).extend(deep + 0.4 * big);
            t.rotation = Quat::from_rotation_z(rock);
        }
    }
    if live && beat != b.beat && !b.tame {
        b.beat = beat;
        sfx.write(Sfx("thud"));
        let side = if beat % 2 == 0 { -1.0 } else { 1.0 };
        let pallet = c + vec2(side * 4.1, 2.2) * big;
        if ready {
            // Extra petals extend the positive side of this fan.
            volley.fan(commands, pallet, pallet, (0..3 + b.level / 2).map(|i| (i as f32 - 1.0) * 0.22));
        }
        if beat % 4 == 0 && ready {
            // Seeds thrown off the rim, with gaps to thread.
            volley.broken_ring(commands, c, 4.4, big, 4.6, turn, 15, 5);
        }
    }
}
