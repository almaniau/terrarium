//! Seeded terrain generation.
//!
//! Determinism: floats are used only for noise sampling and are quantized to
//! u8 immediately. Only IEEE add/mul/div and Perlin's arithmetic are used (no
//! sin/cos/exp/powf), which are bit-identical across platforms. Everything
//! after quantization is integer-only.

use noise::{NoiseFn, Perlin};

use crate::config::{NoiseLayer, WorldGenConfig};
use crate::rivers;
use crate::rng::SplitMix64;
use crate::terrain::{Resource, Terrain};
use crate::world::{Layers, World, WorldError};

pub fn generate(seed: u64, cfg: &WorldGenConfig) -> Result<World, WorldError> {
    let mut rng = SplitMix64::new(seed);
    let elev_noise = Perlin::new(rng.next_u32());
    let moist_noise = Perlin::new(rng.next_u32());
    let mut river_rng = rng.fork();
    let mut resource_rng = rng.fork();

    let (w, h) = (cfg.width, cfg.height);
    let n = (w as usize) * (h as usize);
    let mut elev_raw = Vec::with_capacity(n);
    let mut moist_raw = Vec::with_capacity(n);

    for y in 0..h {
        for x in 0..w {
            let mut e = fbm01(&elev_noise, x, y, &cfg.elevation);
            // Squared radial falloff toward the edges (no sqrt needed).
            let dx = 2.0 * (f64::from(x) + 0.5) / f64::from(w) - 1.0;
            let dy = 2.0 * (f64::from(y) + 0.5) / f64::from(h) - 1.0;
            e -= cfg.island_falloff * (dx * dx + dy * dy) * 0.5;
            elev_raw.push(quantize16(e));
            moist_raw.push(quantize16(fbm01(&moist_noise, x, y, &cfg.moisture)));
        }
    }
    // Rank-equalize so config thresholds are percentiles and every seed gets
    // the same land/water/mountain proportions.
    let elevation = equalize(&elev_raw);
    let moisture = equalize(&moist_raw);

    let mut terrain: Vec<Terrain> = elevation
        .iter()
        .zip(&moisture)
        .map(|(&e, &m)| classify(e, m, cfg))
        .collect();

    carve_rivers(&mut terrain, &elevation, w, h, cfg, &mut river_rng);
    for i in rivers::fords(&terrain, w) {
        terrain[i] = rivers::ford_ground(elevation[i], moisture[i], cfg);
    }
    let (resource, amount) = place_resources(&terrain, w, h, cfg, &mut resource_rng);
    let wood = terrain
        .iter()
        .map(|&t| {
            if t == Terrain::Forest {
                cfg.forest_wood
            } else {
                0
            }
        })
        .collect();

    let mut world = World::new(
        w,
        h,
        Layers {
            elevation,
            moisture,
            terrain,
            resource,
            amount,
            wood,
        },
    )?;
    world.clear_the_way();
    Ok(world)
}

/// Fractal Brownian motion normalized to 0.0..=1.0.
fn fbm01(noise: &Perlin, x: u32, y: u32, layer: &NoiseLayer) -> f64 {
    let mut freq = 1.0 / layer.scale;
    let mut amp = 1.0;
    let mut sum = 0.0;
    let mut norm = 0.0;
    for _ in 0..layer.octaves {
        sum += amp * noise.get([f64::from(x) * freq, f64::from(y) * freq]);
        norm += amp;
        amp *= layer.persistence;
        freq *= layer.lacunarity;
    }
    (sum / norm + 1.0) * 0.5
}

fn quantize16(v: f64) -> u16 {
    (v.clamp(0.0, 1.0) * 65535.0) as u16
}

/// Histogram equalization from u16 to u8: output value = 255 * (fraction of
/// samples strictly below this one). Integer-only.
fn equalize(raw: &[u16]) -> Vec<u8> {
    let mut hist = vec![0u32; 65536];
    for &v in raw {
        hist[v as usize] += 1;
    }
    let n = raw.len() as u64;
    let mut below = 0u64;
    let mut map = vec![0u8; 65536];
    for (v, &count) in hist.iter().enumerate() {
        map[v] = ((below * 256) / n).min(255) as u8;
        below += u64::from(count);
    }
    raw.iter().map(|&v| map[v as usize]).collect()
}

pub fn classify(e: u8, m: u8, cfg: &WorldGenConfig) -> Terrain {
    let sea = cfg.sea_level;
    if e < sea.saturating_sub(cfg.deep_water_band) {
        Terrain::DeepWater
    } else if e < sea {
        Terrain::ShallowWater
    } else if e < sea.saturating_add(cfg.beach_band) {
        Terrain::Sand
    } else if e >= cfg.mountain_level {
        Terrain::Mountain
    } else if e >= cfg.hill_level {
        Terrain::Hills
    } else if m >= cfg.forest_moisture {
        Terrain::Forest
    } else {
        Terrain::Grass
    }
}

/// 4-neighbors in fixed N, E, S, W order (deterministic tie-breaking).
fn neighbors4(idx: usize, w: u32, h: u32) -> impl Iterator<Item = usize> {
    let width = w as usize;
    let (x, y) = ((idx % width) as u32, (idx / width) as u32);
    [
        (y > 0).then(|| idx - width),
        (x + 1 < w).then(|| idx + 1),
        (y + 1 < h).then(|| idx + width),
        (x > 0).then(|| idx - 1),
    ]
    .into_iter()
    .flatten()
}

/// Trace rivers by steepest descent from high sources. A river is kept only
/// if it reaches water (sea, lake, or another river) within `max_length`, so
/// there are no rivers dead-ending in a pit.
fn carve_rivers(
    terrain: &mut [Terrain],
    elevation: &[u8],
    w: u32,
    h: u32,
    cfg: &WorldGenConfig,
    rng: &mut SplitMix64,
) {
    let rc = &cfg.rivers;
    let n = terrain.len();
    let mut on_path = vec![false; n];
    let mut path = Vec::with_capacity(rc.max_length as usize);
    let mut placed = 0;

    for _ in 0..rc.count.saturating_mul(50) {
        if placed >= rc.count {
            break;
        }
        let src = rng.below(n as u32) as usize;
        if elevation[src] < rc.min_source_elevation || terrain[src].is_water() {
            continue;
        }

        path.clear();
        let mut cur = src;
        let mut reached_water = false;
        while (path.len() as u32) < rc.max_length {
            path.push(cur);
            on_path[cur] = true;
            let mut best: Option<usize> = None;
            for nb in neighbors4(cur, w, h) {
                if !on_path[nb] && best.is_none_or(|b| elevation[nb] < elevation[b]) {
                    best = Some(nb);
                }
            }
            let Some(next) = best else { break };
            if terrain[next].is_water() {
                reached_water = true;
                break;
            }
            if elevation[next] > elevation[cur] {
                break; // pit
            }
            cur = next;
        }
        for &p in &path {
            on_path[p] = false;
        }
        if reached_water && path.len() as u32 >= rc.min_length {
            for &p in &path {
                terrain[p] = Terrain::River;
            }
            placed += 1;
        }
    }
}

/// Scatter clustered deposits: pick a valid center, then fill a disc around
/// it at `density_pct`, only on allowed terrain and free tiles.
fn place_resources(
    terrain: &[Terrain],
    w: u32,
    h: u32,
    cfg: &WorldGenConfig,
    rng: &mut SplitMix64,
) -> (Vec<Resource>, Vec<u8>) {
    let n = terrain.len();
    let mut resource = vec![Resource::None; n];
    let mut amount = vec![0u8; n];
    for dep in &cfg.resources {
        if dep.terrains.is_empty() {
            continue;
        }
        for _ in 0..dep.deposits {
            let center = (0..64)
                .map(|_| rng.below(n as u32) as usize)
                .find(|&i| dep.terrains.contains(&terrain[i]));
            let Some(c) = center else { continue };
            let (cx, cy) = ((c % w as usize) as i64, (c / w as usize) as i64);
            let r = i64::from(dep.radius);
            for dy in -r..=r {
                for dx in -r..=r {
                    let (x, y) = (cx + dx, cy + dy);
                    if dx * dx + dy * dy > r * r
                        || x < 0
                        || y < 0
                        || x >= i64::from(w)
                        || y >= i64::from(h)
                    {
                        continue;
                    }
                    let i = (y as usize) * (w as usize) + x as usize;
                    if resource[i] == Resource::None
                        && dep.terrains.contains(&terrain[i])
                        && rng.below(100) < dep.density_pct
                    {
                        resource[i] = dep.kind;
                        amount[i] = dep.amount;
                    }
                }
            }
        }
    }
    (resource, amount)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> WorldGenConfig {
        WorldGenConfig::embedded().unwrap()
    }

    #[test]
    fn same_seed_same_world() {
        let c = cfg();
        assert_eq!(
            generate(1, &c).unwrap().hash(),
            generate(1, &c).unwrap().hash()
        );
    }

    #[test]
    fn different_seed_different_world() {
        let c = cfg();
        assert_ne!(
            generate(1, &c).unwrap().hash(),
            generate(2, &c).unwrap().hash()
        );
    }

    #[test]
    fn produces_every_major_biome() {
        let c = cfg();
        let w = generate(12345, &c).unwrap();
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..w.len() {
            seen.insert(w.terrain_at(i) as u8);
        }
        for t in [
            Terrain::DeepWater,
            Terrain::ShallowWater,
            Terrain::Sand,
            Terrain::Grass,
            Terrain::Forest,
            Terrain::Hills,
        ] {
            assert!(seen.contains(&(t as u8)), "missing {t:?}; seen {seen:?}");
        }
    }

    #[test]
    fn rivers_end_in_water() {
        let c = cfg();
        let w = generate(777, &c).unwrap();
        // Every river tile has a water or river neighbor (rivers are
        // contiguous and terminate in water).
        for i in 0..w.len() {
            if w.terrain_at(i) == Terrain::River {
                assert!(w.neighbors4(i).any(|nb| w.terrain_at(nb).is_water()));
            }
        }
    }

    #[test]
    fn land_ratio_is_stable_across_seeds() {
        let c = cfg();
        for seed in [1, 42, 999, 31337] {
            let w = generate(seed, &c).unwrap();
            let water = (0..w.len()).filter(|&i| w.terrain_at(i).is_water()).count();
            let pct = water * 100 / w.len();
            assert!((35..=50).contains(&pct), "seed {seed}: {pct}% water");
        }
    }

    #[test]
    fn equalize_spreads_values() {
        let raw: Vec<u16> = (0..256).map(|i| 30000 + i).collect();
        let eq = equalize(&raw);
        assert_eq!(eq[0], 0);
        assert_eq!(eq[255], 255);
        assert!(eq.windows(2).all(|p| p[0] <= p[1]));
    }

    #[test]
    fn classify_thresholds() {
        let c = cfg();
        assert_eq!(classify(0, 0, &c), Terrain::DeepWater);
        assert_eq!(classify(c.sea_level - 1, 0, &c), Terrain::ShallowWater);
        assert_eq!(classify(c.sea_level, 0, &c), Terrain::Sand);
        assert_eq!(classify(c.mountain_level, 0, &c), Terrain::Mountain);
        assert_eq!(classify(c.hill_level, 0, &c), Terrain::Hills);
        assert_eq!(classify(c.hill_level - 1, 255, &c), Terrain::Forest);
        assert_eq!(classify(c.hill_level - 1, 0, &c), Terrain::Grass);
    }
}
