//! Verify the exported scene descriptions without constructing a renderer or decoding mesh buffers.

use super::*;
use std::{fs::File, io::Read, path::Path};

fn scene(path: &Path) -> serde_json::Value {
    let mut file = File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut header = [0; 20];
    file.read_exact(&mut header).unwrap();
    assert_eq!(&header[..8], b"glTF\x02\0\0\0", "{}", path.display());
    assert_eq!(&header[16..], b"JSON");
    let len = u32::from_le_bytes(header[12..16].try_into().unwrap());
    assert_eq!(file.metadata().unwrap().len(), u32::from_le_bytes(header[8..12].try_into().unwrap()) as u64);
    assert!(len <= 8 * 1024 * 1024);
    let mut data = vec![0; len as usize];
    file.read_exact(&mut data).unwrap();
    serde_json::from_slice(&data).unwrap()
}

fn material(name: &str) -> bool {
    SURFACES.iter().chain(&MACHINED).any(|s| s.0 == name) || DEPTHS.iter().any(|d| d.1 == name || d.2 == name)
        || GLANDS.iter().any(|g| g.0 == name)
}

fn valid_motion(name: &str) -> bool {
    let mut fields = name.split('_');
    match fields.next() {
        Some("flap" | "spin" | "pulse" | "sway") => fields.next().and_then(|n| n.parse::<f32>().ok()).is_some_and(f32::is_finite),
        _ => true,
    }
}

#[test]
fn exported_materials_motion_and_region_counts() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let small = BITS.iter().map(|b| format!("bit_{}", b.0)).chain(Ammo::MODELS.iter().chain(&Ammo::MACHINES).map(|m| format!("shot_{m}")));
    for model in models().map(str::to_owned).chain(small) {
        let glb = scene(&assets.join(format!("models/{model}.glb")));
        let names = |field: &str| glb[field].as_array().unwrap().iter().map(|v| v["name"].as_str().unwrap());
        for name in names("materials") {
            assert!(material(name), "{model} has unknown material {name}");
        }
        for node in names("nodes") {
            assert!(valid_motion(node), "{model} has invalid movement {node}");
        }
        let (world, prefixes): (_, &[&str]) = match model.as_str() {
            "bough" => (World::Living, &["hook_"]),
            "gantry" => (World::Bionic, &["hook_"]),
            "regrowth" => (World::Living, &["stem_", "berry_"]),
            "mast" => (World::Bionic, &["cog_", "lamp_"]),
            _ => continue,
        };
        for prefix in prefixes {
            let mut found: Vec<_> = names("nodes").filter_map(|n| n.strip_prefix(prefix)).map(|n| n.parse::<usize>().unwrap()).collect();
            found.sort_unstable();
            assert_eq!(found, (0..world.regions()).collect::<Vec<_>>(), "{model} {prefix}");
        }
    }
    assert!(!material("absent") && !valid_motion("flap_NaN_wing") && !valid_motion("spin_fast"));
}

#[test]
fn surfaces_and_textures() {
    for key in crate::design::ITEMS.map(crate::shop::picture).into_iter().chain(crate::design::GIFTS.map(crate::design::Gift::key)) {
        assert!(pictures().any(|name| name == key), "{key} has no picture");
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/textures");
    for (name, ..) in SURFACES.into_iter().chain(MACHINED) {
        for layer in ["c", "n", "orm"] {
            assert!(dir.join(format!("{name}_{layer}.png")).is_file(), "{name} {layer}");
        }
    }
    for name in ["lava_e", "lumen_e", "caustic", "mist"] {
        assert!(dir.join(format!("{name}.png")).is_file(), "{name}");
    }
    assert!(BITS.iter().all(|b| b.1.is_empty() || material(b.1)));
}
