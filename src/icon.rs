use std::f32::consts::PI;

// Precomputed constants for the 6 rivets (r = 0.805) and 2 equilateral triangles (r = 0.615)
// sqrt(3)/2 = 0.8660254037844386
const SQRT3_2: f32 = 0.866_025_4;
const RIVET_R: f32 = 0.805;
const RIVETS: [(f32, f32); 6] = [
    (0.0, -RIVET_R),
    (RIVET_R * SQRT3_2, -RIVET_R * 0.5),
    (RIVET_R * SQRT3_2, RIVET_R * 0.5),
    (0.0, RIVET_R),
    (-RIVET_R * SQRT3_2, RIVET_R * 0.5),
    (-RIVET_R * SQRT3_2, -RIVET_R * 0.5),
];

const STAR_R: f32 = 0.615;
const UP_PTS: [(f32, f32); 3] = [
    (0.0, -STAR_R),
    (STAR_R * SQRT3_2, STAR_R * 0.5),
    (-STAR_R * SQRT3_2, STAR_R * 0.5),
];
const DN_PTS: [(f32, f32); 3] = [
    (0.0, STAR_R),
    (-STAR_R * SQRT3_2, -STAR_R * 0.5),
    (STAR_R * SQRT3_2, -STAR_R * 0.5),
];

/// Signed distance to a line segment from `a` to `b`.
fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay)).clamp(0.0, 1.0);
    (pax - bax * h).hypot(pay - bay * h)
}

/// Evaluates a single sample of the Rust-styled Star of David icon at normalized coords (-1..1).
/// Returns premultiplied-ready RGBA in [0.0, 1.0].
fn sample_rust_star_of_david(nx: f32, ny: f32) -> [f32; 4] {
    let r = nx.hypot(ny);
    let angle = ny.atan2(nx);

    // 1. Rust Gear silhouette (12 industrial teeth around a heavy forged ring)
    let teeth = 12.0_f32;
    let tooth_wave = ((angle * teeth).cos()).clamp(-1.0, 1.0);
    // Crisp trapezoidal gear teeth profile
    let tooth_shape = ((tooth_wave + 0.15) * 3.2).clamp(0.0, 1.0);
    let outer_gear_r = 0.855 + tooth_shape * 0.125;

    if r > outer_gear_r + 0.025 {
        return [0.0, 0.0, 0.0, 0.0];
    }

    // Soft outer anti-aliased alpha
    let outer_alpha = ((outer_gear_r - r) / 0.025 + 0.5).clamp(0.0, 1.0);

    // Light direction (top-left industrial specular highlight)
    let light = ((-nx * 0.55 - ny * 0.75) * 0.5 + 0.5).clamp(0.0, 1.0);

    // Base dark forged iron plate inside the gear
    let mut col = [
        0.075 + light * 0.055,
        0.055 + light * 0.035,
        0.058 + light * 0.032,
    ];

    // Forged ember glow radiating from center
    let center_glow = (1.0 - (r / 0.72)).clamp(0.0, 1.0).powi(2);
    col[0] += center_glow * 0.24;
    col[1] += center_glow * 0.065;
    col[2] += center_glow * 0.015;

    // Outer metallic Rust gear rim (from r = 0.73 to outer_gear_r)
    let rim_inner = 0.735_f32;
    if r >= rim_inner - 0.02 {
        let rim_t = ((r - (rim_inner - 0.02)) / 0.035).clamp(0.0, 1.0);
        // Subtle brushed oxidized rust texture variation
        let rust_var = ((nx * 19.0).sin() * (ny * 23.0).cos()) * 0.04;
        // Classic Rust crab/iron oxidized orange-copper metal
        let rim_r = (0.58 + light * 0.34 + rust_var).clamp(0.0, 1.0);
        let rim_g = (0.19 + light * 0.22 + rust_var * 0.5).clamp(0.0, 1.0);
        let rim_b = (0.08 + light * 0.08).clamp(0.0, 1.0);

        // Bevel highlight on inner edge of gear ring
        let bevel = (1.0 - ((r - 0.765).abs() / 0.035).clamp(0.0, 1.0)) * 0.22;
        let mr = (rim_r + bevel).clamp(0.0, 1.0);
        let mg = (rim_g + bevel * 0.7).clamp(0.0, 1.0);
        let mb = (rim_b + bevel * 0.3).clamp(0.0, 1.0);

        col[0] = col[0] * (1.0 - rim_t) + mr * rim_t;
        col[1] = col[1] * (1.0 - rim_t) + mg * rim_t;
        col[2] = col[2] * (1.0 - rim_t) + mb * rim_t;

        // Dark recessed rivets on the gear ring (6 rivets aligned with star vertices)
        for &(rx, ry) in &RIVETS {
            let rd = (nx - rx).hypot(ny - ry);
            if rd < 0.040 {
                let rv = ((0.040 - rd) / 0.015).clamp(0.0, 1.0);
                col[0] = col[0] * (1.0 - rv * 0.65) + 0.06 * rv;
                col[1] = col[1] * (1.0 - rv * 0.65) + 0.04 * rv;
                col[2] = col[2] * (1.0 - rv * 0.65) + 0.04 * rv;
            }
        }
    }

    // 2. Star of David (Hexagram): two equilateral triangles (Up and Down)
    let stroke_half = 0.058_f32;

    let mut d_up = f32::MAX;
    let mut d_dn = f32::MAX;
    for i in 0..3 {
        let j = (i + 1) % 3;
        d_up = d_up.min(sd_segment(
            nx,
            ny,
            UP_PTS[i].0,
            UP_PTS[i].1,
            UP_PTS[j].0,
            UP_PTS[j].1,
        ));
        d_dn = d_dn.min(sd_segment(
            nx,
            ny,
            DN_PTS[i].0,
            DN_PTS[i].1,
            DN_PTS[j].0,
            DN_PTS[j].1,
        ));
    }

    // Alternating over/under weave based on 60-degree sector around origin!
    // Each of the 6 intersection points lies in a distinct 60-deg sector (shifted by 30 deg).
    let sector = (((angle + PI + PI / 6.0) / (PI / 3.0)).floor() as i32).rem_euclid(6);
    let up_on_top = sector % 2 == 0;

    // Soft fiery drop-glow around both triangles
    let d_star = d_up.min(d_dn);
    let halo = (1.0 - ((d_star - stroke_half) / 0.14).clamp(0.0, 1.0)).powi(2);
    col[0] = (col[0] + halo * 0.42).clamp(0.0, 1.0);
    col[1] = (col[1] + halo * 0.13).clamp(0.0, 1.0);
    col[2] = (col[2] + halo * 0.02).clamp(0.0, 1.0);

    // Helper closure to shade a metallic forged star bar
    let shade_bar = |base: &mut [f32; 3], dist: f32, is_top_bar: bool| {
        // Subtle dark drop shadow under the top weaving bar
        if is_top_bar && dist < stroke_half + 0.038 {
            let sh = (1.0 - ((dist - stroke_half).max(0.0) / 0.038)).clamp(0.0, 1.0);
            base[0] *= 1.0 - sh * 0.58;
            base[1] *= 1.0 - sh * 0.58;
            base[2] *= 1.0 - sh * 0.58;
        }

        let mask = ((stroke_half - dist) / 0.014 + 0.5).clamp(0.0, 1.0);
        if mask <= 0.0 {
            return;
        }

        // Ridge highlight down the center of each forged metallic bar
        let ridge = (1.0 - (dist / stroke_half).clamp(0.0, 1.0)).powf(1.4);
        // Vertical molten-metal gradient: hot gold/amber at top -> fiery Rust orange -> deep crimson-rust at bottom
        let v_grad = ((-ny + 0.65) / 1.3).clamp(0.0, 1.0);

        let bar_r = (0.86 + v_grad * 0.14 + ridge * 0.12).clamp(0.0, 1.0);
        let bar_g = (0.28 + v_grad * 0.44 + ridge * 0.28).clamp(0.0, 1.0);
        let bar_b = (0.07 + v_grad * 0.14 + ridge * 0.22).clamp(0.0, 1.0);

        base[0] = base[0] * (1.0 - mask) + bar_r * mask;
        base[1] = base[1] * (1.0 - mask) + bar_g * mask;
        base[2] = base[2] * (1.0 - mask) + bar_b * mask;
    };

    if up_on_top {
        shade_bar(&mut col, d_dn, false);
        shade_bar(&mut col, d_up, true);
    } else {
        shade_bar(&mut col, d_up, false);
        shade_bar(&mut col, d_dn, true);
    }

    // Tiny bright ember core dot in the exact center for extra crispness
    if r < 0.085 {
        let c_mask = ((0.085 - r) / 0.035).clamp(0.0, 1.0);
        col[0] = (col[0] + c_mask * 0.25).clamp(0.0, 1.0);
        col[1] = (col[1] + c_mask * 0.14).clamp(0.0, 1.0);
        col[2] = (col[2] + c_mask * 0.04).clamp(0.0, 1.0);
    }

    [col[0], col[1], col[2], outer_alpha]
}

/// Renders the Rust-style Star of David icon at `size x size` RGBA with 4x4 supersampling.
pub fn generate_icon_rgba_sized(size: u32) -> (Vec<u8>, u32, u32) {
    let mut data = vec![0u8; (size * size * 4) as usize];
    let inv_size = 1.0 / (size as f32);
    const SS: usize = 4;
    let inv_ss = 1.0 / (SS as f32);
    let inv_total = 1.0 / ((SS * SS) as f32);

    for y in 0..size {
        for x in 0..size {
            let mut acc_r = 0.0_f32;
            let mut acc_g = 0.0_f32;
            let mut acc_b = 0.0_f32;
            let mut acc_a = 0.0_f32;

            for sy in 0..SS {
                for sx in 0..SS {
                    let u = ((x as f32) + ((sx as f32) + 0.5) * inv_ss) * inv_size;
                    let v = ((y as f32) + ((sy as f32) + 0.5) * inv_ss) * inv_size;
                    let nx = u * 2.0 - 1.0;
                    let ny = v * 2.0 - 1.0;
                    let s = sample_rust_star_of_david(nx, ny);
                    // Premultiply before averaging for crisp edges
                    acc_r += s[0] * s[3];
                    acc_g += s[1] * s[3];
                    acc_b += s[2] * s[3];
                    acc_a += s[3];
                }
            }

            let a = (acc_a * inv_total).clamp(0.0, 1.0);
            let idx = ((y * size + x) * 4) as usize;
            if a > 0.0001 {
                let r = (acc_r * inv_total / a).clamp(0.0, 1.0);
                let g = (acc_g * inv_total / a).clamp(0.0, 1.0);
                let b = (acc_b * inv_total / a).clamp(0.0, 1.0);
                data[idx] = (r * 255.0).round() as u8;
                data[idx + 1] = (g * 255.0).round() as u8;
                data[idx + 2] = (b * 255.0).round() as u8;
                data[idx + 3] = (a * 255.0).round() as u8;
            }
        }
    }

    (data, size, size)
}

/// Fast 2x2 premultiplied-alpha box downsample from `size x size` to `(size/2) x (size/2)`.
#[allow(dead_code)]
pub fn downsample_half_rgba(rgba: &[u8], size: u32) -> (Vec<u8>, u32, u32) {
    let out_size = (size / 2).max(1);
    if size < 2 || rgba.len() < (size * size * 4) as usize {
        return generate_icon_rgba_sized(out_size);
    }
    let mut out = vec![0u8; (out_size * out_size * 4) as usize];
    for y in 0..out_size {
        for x in 0..out_size {
            let mut acc_r = 0.0_f32;
            let mut acc_g = 0.0_f32;
            let mut acc_b = 0.0_f32;
            let mut acc_a = 0.0_f32;
            for dy in 0..2 {
                for dx in 0..2 {
                    let sx = x * 2 + dx;
                    let sy = y * 2 + dy;
                    let idx = ((sy * size + sx) * 4) as usize;
                    let a = rgba[idx + 3] as f32 / 255.0;
                    acc_r += (rgba[idx] as f32) * a;
                    acc_g += (rgba[idx + 1] as f32) * a;
                    acc_b += (rgba[idx + 2] as f32) * a;
                    acc_a += a;
                }
            }
            let a = (acc_a * 0.25).clamp(0.0, 1.0);
            let oidx = ((y * out_size + x) * 4) as usize;
            if a > 0.0001 {
                out[oidx] = (acc_r / acc_a).round().clamp(0.0, 255.0) as u8;
                out[oidx + 1] = (acc_g / acc_a).round().clamp(0.0, 255.0) as u8;
                out[oidx + 2] = (acc_b / acc_a).round().clamp(0.0, 255.0) as u8;
                out[oidx + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    (out, out_size, out_size)
}

/// Overlays a crisp red unread-ping indicator dot in the bottom-right corner of an existing RGBA buffer.
#[allow(dead_code)]
pub fn overlay_unread_dot(data: &mut [u8], size: u32) {
    let s = size as f32;
    let cx = s * 0.74;
    let cy = s * 0.74;
    let outer_r = s * 0.255;
    let inner_r = s * 0.195;

    for y in 0..size {
        for x in 0..size {
            let px = (x as f32) + 0.5;
            let py = (y as f32) + 0.5;
            let d = (px - cx).hypot(py - cy);
            if d > outer_r + 1.0 {
                continue;
            }
            let idx = ((y * size + x) * 4) as usize;
            let outer_a = ((outer_r - d) + 0.5).clamp(0.0, 1.0);
            let inner_a = ((inner_r - d) + 0.5).clamp(0.0, 1.0);

            let hl = (1.0 - (((px - (cx - inner_r * 0.28)).hypot(py - (cy - inner_r * 0.28))) / (inner_r * 0.85)).clamp(0.0, 1.0)).powi(2);
            let dot_r = (239.0 + hl * 16.0).min(255.0);
            let dot_g = (44.0 + hl * 95.0).min(255.0);
            let dot_b = (44.0 + hl * 80.0).min(255.0);

            let bg_r = data[idx] as f32;
            let bg_g = data[idx + 1] as f32;
            let bg_b = data[idx + 2] as f32;
            let bg_a = data[idx + 3] as f32 / 255.0;

            let ring_r = 12.0 * outer_a + bg_r * (1.0 - outer_a);
            let ring_g = 8.0 * outer_a + bg_g * (1.0 - outer_a);
            let ring_b = 7.0 * outer_a + bg_b * (1.0 - outer_a);
            let ring_a = outer_a + bg_a * (1.0 - outer_a);

            let out_r = dot_r * inner_a + ring_r * (1.0 - inner_a);
            let out_g = dot_g * inner_a + ring_g * (1.0 - inner_a);
            let out_b = dot_b * inner_a + ring_b * (1.0 - inner_a);
            let out_a = (inner_a + ring_a * (1.0 - inner_a)).clamp(0.0, 1.0);

            data[idx] = out_r.round().clamp(0.0, 255.0) as u8;
            data[idx + 1] = out_g.round().clamp(0.0, 255.0) as u8;
            data[idx + 2] = out_b.round().clamp(0.0, 255.0) as u8;
            data[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_icon_generation_and_downsample() {
        let (rgba64, w64, h64) = generate_icon_rgba_sized(64);
        assert_eq!((w64, h64), (64, 64));
        assert_eq!(rgba64.len(), 64 * 64 * 4);

        let (rgba32, w32, h32) = downsample_half_rgba(&rgba64, 64);
        assert_eq!((w32, h32), (32, 32));
        assert_eq!(rgba32.len(), 32 * 32 * 4);
        assert!(rgba32.iter().skip(3).step_by(4).any(|&a| a > 200));
    }
}
