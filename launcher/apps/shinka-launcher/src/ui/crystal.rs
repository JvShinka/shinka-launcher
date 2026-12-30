// The Shinka mark: a faceted crystal cut by the two slashes of the name, its middle shard rising.
// Plain functions with no imports: `build.rs` draws the program icon from this same file.

fn hex(r: f32, k: i32) -> [f32; 2] {
    let a = (-90.0 + 60.0 * k as f32).to_radians();
    [r * a.cos(), r * a.sin()]
}

fn side(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

fn to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (d, v) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let t = ((v[0] * d[0] + v[1] * d[1]) / (d[0] * d[0] + d[1] * d[1])).clamp(0.0, 1.0);
    ((v[0] - d[0] * t).powi(2) + (v[1] - d[1] * t).powi(2)).sqrt()
}

/// The dark side, the lit side and the edges of the original crystal.
pub const EMERALD: [[f32; 3]; 3] = [[0.03, 0.27, 0.29], [0.36, 0.95, 0.66], [0.80, 1.0, 0.91]];

/// Color at (`x`, `y`) in a unit square, straight alpha. `fine` is the size of one pixel.
pub fn crystal(x: f32, y: f32, fine: f32, [deep, high, spark]: [[f32; 3]; 3]) -> [f32; 4] {
    let (x, y) = (x - 0.5, y - 0.5);
    // `cross` runs across the slashes, `along` runs up them.
    let (nx, ny) = (0.883, 0.469);
    let cross = x * nx + y * ny;
    let (cut, gap) = (0.125, (0.018f32).max(fine * 0.7));
    if (cross.abs() - cut).abs() < gap {
        return [0.0; 4];
    }
    let rise = if cross.abs() < cut { 0.045 } else { 0.0 };
    let p = [x - ny * rise, y + nx * rise];
    let outer: [[f32; 2]; 6] = std::array::from_fn(|k| hex(0.45, k as i32));
    let inner: [[f32; 2]; 3] = std::array::from_fn(|k| hex(0.25, k as i32 * 2));
    if (0..6).any(|k| side(p, outer[k], outer[(k + 1) % 6]) < 0.0) {
        return [0.0; 4];
    }
    // Ten visible faces of an icosahedron, lit from the upper left.
    let mut light = 0.95;
    let mut edge = f32::MAX;
    for k in 0..3 {
        let (a, b) = (inner[k], inner[(k + 1) % 3]);
        let (from, tip, to) = (outer[k * 2], outer[k * 2 + 1], outer[(k * 2 + 2) % 6]);
        if side(p, a, b) < 0.0 {
            light = if side(p, a, tip) < 0.0 {
                [0.70, 0.30, 0.86][k]
            } else if side(p, tip, b) < 0.0 {
                [0.42, 0.22, 1.0][k]
            } else {
                [0.58, 0.36, 0.74][k]
            };
        }
        for (s, e) in [(a, b), (a, tip), (tip, b), (a, from), (from, tip), (tip, to)] {
            edge = edge.min(to_segment(p, s, e));
        }
    }
    light = (light * (1.0 - 0.35 * (p[0] + p[1])) + 0.08).clamp(0.0, 1.1);
    let line = (1.0 - edge / (0.011f32).max(fine * 0.8)).clamp(0.0, 1.0) * 0.8;
    let c = |i: usize| {
        let base = deep[i] + (high[i] - deep[i]) * light;
        base + (spark[i] - base) * line
    };
    [c(0).clamp(0.0, 1.0), c(1).clamp(0.0, 1.0), c(2).clamp(0.0, 1.0), 1.0]
}
