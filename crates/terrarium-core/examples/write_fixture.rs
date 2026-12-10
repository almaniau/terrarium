//! Writes tests/fixtures/v<FORMAT>_seed42.sav with the current format and
//! prints the checksums its migration test pins. Run once per format bump,
//! before changing the format.
use terrarium_core::hash::Fnv64;
use terrarium_core::save::{self, FORMAT_VERSION};
use terrarium_core::{SimConfig, SimState};

fn main() {
    let cfg = SimConfig::embedded().unwrap();
    let mut s = SimState::new(42, &cfg).unwrap();
    for _ in 0..2_000 {
        s.step(&cfg);
    }
    let bytes = save::encode(&s, 1_765_000_000).unwrap();
    let path = format!(
        "{}/tests/fixtures/v{FORMAT_VERSION}_seed42.sav",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::write(&path, &bytes).unwrap();
    let mut v = Fnv64::new();
    for x in &s.villagers {
        v.u32(x.id);
        v.u32(x.tile);
        for n in x.needs {
            v.u32(n);
        }
    }
    println!("wrote {path} ({} bytes)", bytes.len());
    println!(
        "tick {}  villagers {}  buildings {}",
        s.tick,
        s.villagers.len(),
        s.buildings.len()
    );
    println!("world_hash 0x{:016X}", s.world.hash());
    println!("villager_hash 0x{:016X}", v.finish());
    println!(
        "camp {:?}",
        (s.camp.tile, s.camp.food, s.camp.wood, s.camp.stone)
    );
}
