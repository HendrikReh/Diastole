//! The core can only be hurt while its lids are open.

use super::*;

pub(super) fn direct(b: &mut Boss, motion: Motion, volley: Volley, pieces: &mut Pieces, props: &mut Props, commands: &mut Commands) {
    let Motion { across, big, scale, deep, live, ready, .. } = motion;
    let age = b.age;
    let c = vec2(across, 6.3);
    b.pos = c;
    let cycle = if b.bare.is_some() { 5.0 } else { 6.5 };
    let ph = (age / cycle).fract();
    let open = smooth(ph / 0.08) - smooth((ph - 0.55) / 0.08);
    for (p, mut e, mut t) in pieces {
        t.scale = scale;
        if p.core {
            e.armored = open < 0.5 || !live;
            t.translation = c.extend(deep + 0.35 * big);
            // Together with the body around it.
            t.rotation = Quat::from_rotation_z(-age * 0.05);
            continue;
        }
        let a = -age * 0.75 + p.index as f32 / 4.0 * TAU;
        let r = (5.0 + 0.9 * (age * 1.3).sin()) * scale.x;
        let at = c + Vec2::from_angle(a) * vec2(r, r * 0.86);
        t.translation = at.extend(deep + 0.4 * big);
        if ready && (b.beat as usize) % 4 == p.index {
            volley.fan(commands, at, at, (-1..=1).map(|i| i as f32 * 0.2));
        }
    }
    for (p, mut t) in props {
        t.scale = scale;
        if p.0 == 0 {
            t.translation = c.extend(deep - 0.4 * big);
            t.rotation = Quat::from_rotation_z(-age * 0.05);
        } else {
            let side = if p.0 == 1 { -1.0 } else { 1.0 };
            t.translation = (c + vec2(side * (2.4 * open - 1.45) * scale.x, 0.0)).extend(deep + (1.75 - 1.7 * open) * big);
            t.rotation = Quat::from_rotation_z(if side < 0.0 { 0.0 } else { PI });
        }
    }
    if ready {
        b.beat += 1;
        // Shut: a slow spiral. Open: aimed fans from the core itself.
        if open < 0.5 {
            let arms = if b.bare.is_some() { 6 } else { 4 };
            for i in 0..arms {
                let a = b.beat as f32 * 0.23 + i as f32 / arms as f32 * TAU;
                foe_shot(commands, c + Vec2::from_angle(a) * 2.3 * big, Vec2::from_angle(a) * 4.8, volley.ammo);
            }
            b.cd = 0.24;
        } else {
            volley.fan(commands, c, c, (-2..=2).map(|i| i as f32 * 0.24));
            b.cd = 0.95;
        }
    }
}
