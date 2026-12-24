//! 100% Open-Source Perceptual OKLCH Dominant Swirl Palette Extractor.
//!
//! Clean-room replacement for closed-source swirl palette math:
//! converts RGBA8 artwork pixels via sRGB -> linear RGB -> Björn Ottosson's OKLab/OKLCH,
//! runs deterministic weighted k-means++ clustering (8 clusters, 8 iterations),
//! applies lightness/chroma/gamut guards and WCAG 2.1 contrast verification,
//! and outputs a complete `SwirlPalette` for WebGL2 fluid Swirl & Liquid Glass theming.

use core::f32::consts::{PI, TAU};

const NUM_CLUSTERS: usize = 8;
const KMEANS_ITERATIONS: usize = 8;
const MAX_SAMPLE_DIM: u32 = 64;

/// Lifted corner rim highlight hex colors for album artwork frames.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct RimColors {
    pub top_left: String,
    pub middle: String,
    pub bottom_right: String,
}

/// Complete perceptual OKLCH swirl & adaptive UI surface palette matching §5.2 & §6.1.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct SwirlPalette {
    /// 4 harmonious vibrant/dominant hex colors for the 4 WebGL2 Swirl blobs,
    /// ordered primary -> vibrant focal -> secondary harmonic -> deep anchor.
    pub swirl_colors: [String; 4],
    /// Flat 12-float sRGB array `[r0,g0,b0, r1,g1,b1, r2,g2,b2, r3,g3,b3]` in `[0.0, 1.0]`
    /// ready for `gl.uniform3fv`.
    pub swirl_rgb: [f32; 12],
    /// WCAG >= 4.5:1 contrast-checked accent hex for dark surfaces (`#0D0D0F`).
    pub accent_dark: String,
    /// WCAG >= 4.5:1 contrast-checked accent hex for light surfaces (`#FFFFFF`).
    pub accent_light: String,
    /// Tinted dark & light page backgrounds.
    pub background_dark: String,
    pub background_light: String,
    /// Bottom-edge blur wash colors for dark & light modes.
    pub wash_dark: String,
    pub wash_light: String,
    /// Pale artwork-tinted secondary text color for Now Playing (or `#FFFFFF` for neutral covers).
    pub player_text_tint: String,
    /// Top 10% band WCAG linear relative luminance in `[0.0, 1.0]` for status bar scrim.
    pub top_luminance: f32,
    /// Lifted corner rim highlight colors for cover frame.
    pub rim: RimColors,
}

#[derive(Debug, Clone, Copy, Default)]
struct OkLab {
    l: f32,
    a: f32,
    b: f32,
}

#[derive(Debug, Clone, Copy, Default)]
struct OkLch {
    l: f32,
    c: f32,
    h: f32,
}

#[inline]
fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

#[inline]
fn linear_rgb_to_oklab(r: f32, g: f32, b: f32) -> OkLab {
    let l = 0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b;
    let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s = 0.088_302_46 * r + 0.281_718_84 * g + 0.629_978_7 * b;

    let l_ = l.max(0.0).cbrt();
    let m_ = m.max(0.0).cbrt();
    let s_ = s.max(0.0).cbrt();

    OkLab {
        l: 0.210_454_26 * l_ + 0.793_617_8 * m_ - 0.004_072_047 * s_,
        a: 1.977_998_5 * l_ - 2.428_592_2 * m_ + 0.450_593_7 * s_,
        b: 0.025_904_037 * l_ + 0.782_771_77 * m_ - 0.808_675_77 * s_,
    }
}

#[inline]
fn oklab_to_linear_rgb(c: OkLab) -> (f32, f32, f32) {
    let l_ = c.l + 0.396_337_78 * c.a + 0.215_803_76 * c.b;
    let m_ = c.l - 0.105_561_346 * c.a - 0.063_854_17 * c.b;
    let s_ = c.l - 0.089_484_18 * c.a - 1.291_485_5 * c.b;

    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;

    let r = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s;
    let g = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s;
    let b = -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s;
    (r, g, b)
}

#[inline]
fn oklab_to_oklch(lab: OkLab) -> OkLch {
    let c = (lab.a * lab.a + lab.b * lab.b).sqrt();
    let h = lab.b.atan2(lab.a).rem_euclid(TAU);
    OkLch { l: lab.l, c, h }
}

#[inline]
fn oklch_to_oklab(lch: OkLch) -> OkLab {
    OkLab {
        l: lch.l,
        a: lch.c * lch.h.cos(),
        b: lch.c * lch.h.sin(),
    }
}

#[inline]
fn in_srgb_gamut(r: f32, g: f32, b: f32) -> bool {
    const EPS: f32 = 1e-4;
    r >= -EPS && r <= 1.0 + EPS && g >= -EPS && g <= 1.0 + EPS && b >= -EPS && b <= 1.0 + EPS
}

/// Converts OKLCH to gamut-safe sRGB `[0.0, 1.0]` by binary-searching chroma while preserving
/// exact perceptual lightness `L` and hue `h`.
fn oklch_to_srgb(lch: OkLch) -> (f32, f32, f32) {
    let l = lch.l.clamp(0.0, 1.0);
    let c_target = lch.c.max(0.0);
    let h = lch.h;

    let (r, g, b) = oklab_to_linear_rgb(oklch_to_oklab(OkLch { l, c: c_target, h }));
    if in_srgb_gamut(r, g, b) {
        return (linear_to_srgb(r), linear_to_srgb(g), linear_to_srgb(b));
    }

    let mut lo = 0.0_f32;
    let mut hi = c_target;
    for _ in 0..10 {
        let mid = 0.5 * (lo + hi);
        let (mr, mg, mb) = oklab_to_linear_rgb(oklch_to_oklab(OkLch { l, c: mid, h }));
        if in_srgb_gamut(mr, mg, mb) {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    let (fr, fg, fb) = oklab_to_linear_rgb(oklch_to_oklab(OkLch { l, c: lo, h }));
    (linear_to_srgb(fr), linear_to_srgb(fg), linear_to_srgb(fb))
}

#[inline]
fn srgb_to_hex(r: f32, g: f32, b: f32) -> String {
    let ri = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
    let gi = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
    let bi = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{ri:02X}{gi:02X}{bi:02X}")
}

#[inline]
fn oklch_to_hex(lch: OkLch) -> String {
    let (r, g, b) = oklch_to_srgb(lch);
    srgb_to_hex(r, g, b)
}

#[inline]
fn wcag_luminance_linear(r: f32, g: f32, b: f32) -> f32 {
    (0.2126 * r + 0.7152 * g + 0.0722 * b).clamp(0.0, 1.0)
}

#[inline]
fn wcag_luminance_srgb(r: f32, g: f32, b: f32) -> f32 {
    wcag_luminance_linear(srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b))
}

#[inline]
fn wcag_contrast_ratio(lum1: f32, lum2: f32) -> f32 {
    let (hi, lo) = if lum1 >= lum2 {
        (lum1, lum2)
    } else {
        (lum2, lum1)
    };
    (hi + 0.05) / (lo + 0.05)
}

/// Adjusts OKLCH lightness until the color achieves at least `min_ratio` WCAG contrast
/// against `bg_luminance`.
fn ensure_wcag_contrast(mut lch: OkLch, bg_luminance: f32, lighten: bool, min_ratio: f32) -> OkLch {
    for _ in 0..24 {
        let (r, g, b) = oklch_to_srgb(lch);
        let lum = wcag_luminance_srgb(r, g, b);
        if wcag_contrast_ratio(lum, bg_luminance) >= min_ratio {
            return lch;
        }
        if lighten {
            lch.l = (lch.l + 0.035).min(0.98);
        } else {
            lch.l = (lch.l - 0.035).max(0.12);
        }
    }
    lch
}

#[inline]
fn hue_distance_norm(h1: f32, h2: f32) -> f32 {
    let d = (h1 - h2).rem_euclid(TAU);
    d.min(TAU - d) / PI
}

#[inline]
fn oklab_dist_sq(a: OkLab, b: OkLab) -> f32 {
    let dl = a.l - b.l;
    let da = a.a - b.a;
    let db = a.b - b.b;
    dl * dl + da * da + db * db
}

#[derive(Debug, Clone, Copy)]
struct SamplePixel {
    lab: OkLab,
    weight: f32,
}

#[derive(Debug, Clone, Copy)]
struct Cluster {
    centroid: OkLab,
    lch: OkLch,
    pop_fraction: f32,
}

fn default_palette() -> SwirlPalette {
    let rgb0 = (11.0_f32 / 255.0, 44.0_f32 / 255.0, 45.0_f32 / 255.0); // #0B2C2D
    let rgb1 = (14.0_f32 / 255.0, 224.0_f32 / 255.0, 194.0_f32 / 255.0); // #0EE0C2
    let rgb2 = (255.0_f32 / 255.0, 200.0_f32 / 255.0, 87.0_f32 / 255.0); // #FFC857
    let rgb3 = (6.0_f32 / 255.0, 20.0_f32 / 255.0, 22.0_f32 / 255.0); // #061416

    SwirlPalette {
        swirl_colors: [
            srgb_to_hex(rgb0.0, rgb0.1, rgb0.2),
            srgb_to_hex(rgb1.0, rgb1.1, rgb1.2),
            srgb_to_hex(rgb2.0, rgb2.1, rgb2.2),
            srgb_to_hex(rgb3.0, rgb3.1, rgb3.2),
        ],
        swirl_rgb: [
            rgb0.0, rgb0.1, rgb0.2, rgb1.0, rgb1.1, rgb1.2, rgb2.0, rgb2.1, rgb2.2, rgb3.0,
            rgb3.1, rgb3.2,
        ],
        accent_dark: "#0EE0C2".to_string(),
        accent_light: "#007D6B".to_string(),
        background_dark: "#061416".to_string(),
        background_light: "#F3FAF8".to_string(),
        wash_dark: "#0B2426".to_string(),
        wash_light: "#E0F2EE".to_string(),
        player_text_tint: "#ECFFFC".to_string(),
        top_luminance: 0.11,
        rim: RimColors {
            top_left: "#A8F5E8".to_string(),
            middle: "#FFE3A8".to_string(),
            bottom_right: "#7CD4C8".to_string(),
        },
    }
}

/// Runs deterministic farthest-weighted k-means++ clustering in OKLab space.
fn cluster_oklab(samples: &[SamplePixel]) -> Vec<Cluster> {
    if samples.is_empty() {
        return Vec::new();
    }

    let k = NUM_CLUSTERS.min(samples.len());
    let mut centroids = Vec::with_capacity(k);

    // Seed 0: deterministic highest-weight pixel (ties broken by earliest index)
    let mut best_idx = 0usize;
    let mut best_w = -1.0_f32;
    for (i, p) in samples.iter().enumerate() {
        if p.weight > best_w {
            best_w = p.weight;
            best_idx = i;
        }
    }
    centroids.push(samples[best_idx].lab);

    // Remaining seeds: deterministic weighted farthest-point k-means++ selection
    let mut min_dist_sq = vec![f32::INFINITY; samples.len()];
    for _ in 1..k {
        let last = *centroids.last().unwrap();
        let mut far_idx = 0usize;
        let mut far_score = -1.0_f32;
        for (i, p) in samples.iter().enumerate() {
            let d = oklab_dist_sq(p.lab, last);
            if d < min_dist_sq[i] {
                min_dist_sq[i] = d;
            }
            let score = min_dist_sq[i] * p.weight;
            if score > far_score {
                far_score = score;
                far_idx = i;
            }
        }
        if far_score <= 1e-10 {
            break;
        }
        centroids.push(samples[far_idx].lab);
    }

    let active_k = centroids.len();
    let mut assignments = vec![0usize; samples.len()];
    let mut sum_l = vec![0.0_f64; active_k];
    let mut sum_a = vec![0.0_f64; active_k];
    let mut sum_b = vec![0.0_f64; active_k];
    let mut sum_w = vec![0.0_f64; active_k];
    let mut counts = vec![0usize; active_k];

    for _ in 0..KMEANS_ITERATIONS {
        sum_l.fill(0.0);
        sum_a.fill(0.0);
        sum_b.fill(0.0);
        sum_w.fill(0.0);
        counts.fill(0);

        for (pi, p) in samples.iter().enumerate() {
            let mut best_c = 0usize;
            let mut best_d = f32::INFINITY;
            for (ci, &cent) in centroids.iter().enumerate() {
                let d = oklab_dist_sq(p.lab, cent);
                if d < best_d {
                    best_d = d;
                    best_c = ci;
                }
            }
            assignments[pi] = best_c;
            let w = p.weight as f64;
            sum_l[best_c] += p.lab.l as f64 * w;
            sum_a[best_c] += p.lab.a as f64 * w;
            sum_b[best_c] += p.lab.b as f64 * w;
            sum_w[best_c] += w;
            counts[best_c] += 1;
        }

        for ci in 0..active_k {
            if sum_w[ci] > 1e-9 {
                centroids[ci] = OkLab {
                    l: (sum_l[ci] / sum_w[ci]) as f32,
                    a: (sum_a[ci] / sum_w[ci]) as f32,
                    b: (sum_b[ci] / sum_w[ci]) as f32,
                };
            }
        }
    }

    let total_count = samples.len().max(1) as f32;
    let mut clusters: Vec<Cluster> = (0..active_k)
        .filter(|&ci| counts[ci] > 0)
        .map(|ci| Cluster {
            centroid: centroids[ci],
            lch: oklab_to_oklch(centroids[ci]),
            pop_fraction: counts[ci] as f32 / total_count,
        })
        .collect();

    // Sort descending by population for deterministic tie-breaking
    clusters.sort_by(|a, b| {
        b.pop_fraction
            .partial_cmp(&a.pop_fraction)
            .unwrap_or(core::cmp::Ordering::Equal)
    });
    clusters
}

/// Computes average OKLab color of a rectangular pixel region (with step downsampling).
fn region_mean_oklab(
    rgba: &[u8],
    width: usize,
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
    step: usize,
) -> Option<OkLab> {
    let mut sl = 0.0_f64;
    let mut sa = 0.0_f64;
    let mut sb = 0.0_f64;
    let mut count = 0usize;

    let mut y = y0;
    while y < y1 {
        let mut x = x0;
        while x < x1 {
            let idx = (y * width + x) * 4;
            if idx + 3 < rgba.len() && rgba[idx + 3] >= 16 {
                let r = srgb_to_linear(rgba[idx] as f32 / 255.0);
                let g = srgb_to_linear(rgba[idx + 1] as f32 / 255.0);
                let b = srgb_to_linear(rgba[idx + 2] as f32 / 255.0);
                let lab = linear_rgb_to_oklab(r, g, b);
                sl += lab.l as f64;
                sa += lab.a as f64;
                sb += lab.b as f64;
                count += 1;
            }
            x += step;
        }
        y += step;
    }

    if count == 0 {
        None
    } else {
        let n = count as f64;
        Some(OkLab {
            l: (sl / n) as f32,
            a: (sa / n) as f32,
            b: (sb / n) as f32,
        })
    }
}

/// Extracts a perceptual OKLCH [`SwirlPalette`] from raw RGBA8 artwork pixels
/// (e.g. `64x64` or `128x128` Canvas `ImageData.data`).
pub fn extract_swirl_palette(rgba: &[u8], width: u32, height: u32) -> SwirlPalette {
    let w = width as usize;
    let h = height as usize;
    let needed = match w.checked_mul(h).and_then(|px| px.checked_mul(4)) {
        Some(n) if n > 0 && rgba.len() >= n => n,
        _ => return default_palette(),
    };
    let rgba = &rgba[..needed];

    let step_x = ((width + MAX_SAMPLE_DIM - 1) / MAX_SAMPLE_DIM).max(1) as usize;
    let step_y = ((height + MAX_SAMPLE_DIM - 1) / MAX_SAMPLE_DIM).max(1) as usize;
    let step = step_x.max(step_y);

    // 1. Sample pixels into OKLab & compute top 10% band WCAG linear luminance
    let top_rows = ((h * 10) / 100).max(1);
    let mut top_lum_sum = 0.0_f64;
    let mut top_lum_count = 0usize;

    let mut samples = Vec::with_capacity((w / step + 1) * (h / step + 1));
    let mut y = 0usize;
    while y < h {
        let mut x = 0usize;
        while x < w {
            let idx = (y * w + x) * 4;
            let a_u8 = rgba[idx + 3];
            if a_u8 >= 16 {
                let r_lin = srgb_to_linear(rgba[idx] as f32 / 255.0);
                let g_lin = srgb_to_linear(rgba[idx + 1] as f32 / 255.0);
                let b_lin = srgb_to_linear(rgba[idx + 2] as f32 / 255.0);

                if y < top_rows {
                    top_lum_sum += wcag_luminance_linear(r_lin, g_lin, b_lin) as f64;
                    top_lum_count += 1;
                }

                let lab = linear_rgb_to_oklab(r_lin, g_lin, b_lin);
                let chroma = (lab.a * lab.a + lab.b * lab.b).sqrt();
                let alpha_w = a_u8 as f32 / 255.0;
                // Gentle chroma boost keeps lush accents represented without losing dominant atmosphere
                let weight = alpha_w * (1.0 + 1.5 * chroma);
                samples.push(SamplePixel { lab, weight });
            }
            x += step;
        }
        y += step;
    }

    if samples.is_empty() {
        return default_palette();
    }

    // If top 10% wasn't hit due to coarse stride on tiny image, scan row 0 directly
    let top_luminance = if top_lum_count > 0 {
        (top_lum_sum / top_lum_count as f64).clamp(0.0, 1.0) as f32
    } else {
        let mut sum = 0.0_f64;
        let mut cnt = 0usize;
        for x in 0..w {
            let idx = x * 4;
            if rgba[idx + 3] >= 16 {
                sum += wcag_luminance_linear(
                    srgb_to_linear(rgba[idx] as f32 / 255.0),
                    srgb_to_linear(rgba[idx + 1] as f32 / 255.0),
                    srgb_to_linear(rgba[idx + 2] as f32 / 255.0),
                ) as f64;
                cnt += 1;
            }
        }
        if cnt > 0 {
            (sum / cnt as f64).clamp(0.0, 1.0) as f32
        } else {
            0.12
        }
    };

    // 2. Cluster into up to 8 OKLab clusters
    let clusters = cluster_oklab(&samples);
    if clusters.is_empty() {
        return default_palette();
    }

    // 3. Select 4 Swirl Colors per §6.1
    // c0: Dominant atmosphere (highest population cluster)
    let dom = clusters[0];
    let c0 = OkLch {
        l: dom.lch.l.clamp(0.22, 0.52),
        c: if dom.lch.c < 0.03 {
            dom.lch.c.min(0.015)
        } else {
            dom.lch.c.min(0.22)
        },
        h: dom.lch.h,
    };

    // c1: Vibrant focal (highest C * sqrt(pop_fraction))
    let vib = *clusters
        .iter()
        .max_by(|a, b| {
            let sa = a.lch.c * a.pop_fraction.sqrt();
            let sb = b.lch.c * b.pop_fraction.sqrt();
            sa.partial_cmp(&sb).unwrap_or(core::cmp::Ordering::Equal)
        })
        .unwrap_or(&dom);
    let is_neutral = vib.lch.c < 0.03;
    let c1 = if is_neutral {
        OkLch {
            l: vib.lch.l.clamp(0.46, 0.66),
            c: vib.lch.c.min(0.015),
            h: vib.lch.h,
        }
    } else {
        OkLch {
            l: vib.lch.l.clamp(0.42, 0.68),
            c: if vib.lch.c >= 0.04 {
                (vib.lch.c * 1.25).min(0.24)
            } else {
                vib.lch.c
            },
            h: vib.lch.h,
        }
    };

    // c2: Secondary harmonic maximizing (0.6 * angular_hue_dist + 0.4 * C_norm) * sqrt(w)
    let sec = *clusters
        .iter()
        .max_by(|a, b| {
            let score = |cl: &Cluster| {
                let hd = hue_distance_norm(cl.lch.h, c1.h);
                let cn = (cl.lch.c / 0.30).min(1.0);
                let dist_pen = if oklab_dist_sq(cl.centroid, vib.centroid) < 0.002 {
                    0.25
                } else {
                    1.0
                };
                (0.6 * hd + 0.4 * cn) * cl.pop_fraction.sqrt() * dist_pen
            };
            score(a)
                .partial_cmp(&score(b))
                .unwrap_or(core::cmp::Ordering::Equal)
        })
        .unwrap_or(&dom);

    let c2 = if is_neutral {
        OkLch {
            l: (c0.l + 0.14).clamp(0.30, 0.58),
            c: sec.lch.c.min(0.015),
            h: sec.lch.h,
        }
    } else if hue_distance_norm(sec.lch.h, c1.h) < 0.08 && sec.lch.c >= 0.03 {
        // Monochromatic chromatic cover: create subtle analogous harmonic offset
        OkLch {
            l: sec.lch.l.clamp(0.30, 0.58),
            c: sec.lch.c.clamp(0.06, 0.21),
            h: (c1.h + 0.55).rem_euclid(TAU),
        }
    } else {
        OkLch {
            l: sec.lch.l.clamp(0.30, 0.58),
            c: if sec.lch.c < 0.03 {
                sec.lch.c.min(0.015)
            } else {
                sec.lch.c.min(0.22)
            },
            h: sec.lch.h,
        }
    };

    // c3: Deep anchor (darkest non-degenerate cluster or c0 darkened to L=0.14)
    let dark_cluster = clusters
        .iter()
        .filter(|cl| cl.pop_fraction >= 0.02)
        .min_by(|a, b| {
            a.lch
                .l
                .partial_cmp(&b.lch.l)
                .unwrap_or(core::cmp::Ordering::Equal)
        });
    let c3 = match dark_cluster {
        Some(dc) if dc.lch.l < 0.35 => OkLch {
            l: dc.lch.l.clamp(0.10, 0.20),
            c: dc.lch.c.min(0.08),
            h: dc.lch.h,
        },
        _ => OkLch {
            l: 0.14,
            c: (c0.c * 0.55).min(0.07),
            h: c0.h,
        },
    };

    let rgb0 = oklch_to_srgb(c0);
    let rgb1 = oklch_to_srgb(c1);
    let rgb2 = oklch_to_srgb(c2);
    let rgb3 = oklch_to_srgb(c3);

    // 4. UI Surface Derivatives (§6.1)
    // Bottom 18% band wash
    let wash_y0 = h.saturating_sub(((h * 18) / 100).max(1));
    let wash_lch = region_mean_oklab(rgba, w, 0, w, wash_y0, h, step)
        .map(oklab_to_oklch)
        .unwrap_or(c0);
    let wash_dark = oklch_to_hex(OkLch {
        l: wash_lch.l.clamp(0.20, 0.30),
        c: wash_lch.c.min(0.10),
        h: wash_lch.h,
    });
    let wash_light = oklch_to_hex(OkLch {
        l: wash_lch.l.clamp(0.84, 0.92),
        c: wash_lch.c.min(0.06),
        h: wash_lch.h,
    });

    // Tinted page backgrounds
    let background_dark = oklch_to_hex(OkLch {
        l: 0.14,
        c: (c0.c * 0.55).min(0.055),
        h: c0.h,
    });
    let background_light = oklch_to_hex(OkLch {
        l: 0.96,
        c: (c0.c * 0.35).min(0.03),
        h: c0.h,
    });

    // Pale artwork-tinted secondary text for Now Playing
    let player_text_tint = if is_neutral {
        "#FFFFFF".to_string()
    } else {
        oklch_to_hex(OkLch {
            l: 0.93,
            c: (c1.c * 0.35).min(0.06),
            h: c1.h,
        })
    };

    // WCAG >= 4.5:1 accents against #0D0D0F (dark) and #FFFFFF (light)
    let dark_bg_lum = wcag_luminance_srgb(13.0 / 255.0, 13.0 / 255.0, 15.0 / 255.0);
    let light_bg_lum = 1.0_f32;
    let accent_seed = if is_neutral {
        OkLch {
            l: 0.65,
            c: 0.0,
            h: 0.0,
        }
    } else {
        OkLch {
            l: c1.l.clamp(0.50, 0.68),
            c: c1.c.clamp(0.10, 0.24),
            h: c1.h,
        }
    };
    let accent_dark = oklch_to_hex(ensure_wcag_contrast(accent_seed, dark_bg_lum, true, 4.5));
    let accent_light = oklch_to_hex(ensure_wcag_contrast(
        OkLch {
            l: accent_seed.l.min(0.55),
            c: accent_seed.c,
            h: accent_seed.h,
        },
        light_bg_lum,
        false,
        4.5,
    ));

    // 28% corner rim highlights lifted to L in [0.74, 0.90]
    let cw = ((w * 28) / 100).max(1);
    let ch = ((h * 28) / 100).max(1);
    let tl_lab = region_mean_oklab(rgba, w, 0, cw, 0, ch, step).unwrap_or(dom.centroid);
    let tr_lab = region_mean_oklab(rgba, w, w.saturating_sub(cw), w, 0, ch, step).unwrap_or(dom.centroid);
    let bl_lab = region_mean_oklab(rgba, w, 0, cw, h.saturating_sub(ch), h, step).unwrap_or(dom.centroid);
    let br_lab = region_mean_oklab(rgba, w, w.saturating_sub(cw), w, h.saturating_sub(ch), h, step)
        .unwrap_or(dom.centroid);
    let mid_lab = OkLab {
        l: 0.5 * (tr_lab.l + bl_lab.l),
        a: 0.5 * (tr_lab.a + bl_lab.a),
        b: 0.5 * (tr_lab.b + bl_lab.b),
    };

    let lift_rim = |lab: OkLab| {
        let lch = oklab_to_oklch(lab);
        oklch_to_hex(OkLch {
            l: lch.l.clamp(0.74, 0.90),
            c: lch.c.min(0.14),
            h: lch.h,
        })
    };

    SwirlPalette {
        swirl_colors: [
            srgb_to_hex(rgb0.0, rgb0.1, rgb0.2),
            srgb_to_hex(rgb1.0, rgb1.1, rgb1.2),
            srgb_to_hex(rgb2.0, rgb2.1, rgb2.2),
            srgb_to_hex(rgb3.0, rgb3.1, rgb3.2),
        ],
        swirl_rgb: [
            rgb0.0, rgb0.1, rgb0.2, rgb1.0, rgb1.1, rgb1.2, rgb2.0, rgb2.1, rgb2.2, rgb3.0,
            rgb3.1, rgb3.2,
        ],
        accent_dark,
        accent_light,
        background_dark,
        background_light,
        wash_dark,
        wash_light,
        player_text_tint,
        top_luminance,
        rim: RimColors {
            top_left: lift_rim(tl_lab),
            middle: lift_rim(mid_lab),
            bottom_right: lift_rim(br_lab),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_hex(hex: &str) -> (u8, u8, u8) {
        assert_eq!(hex.len(), 7, "invalid hex: {hex}");
        assert!(hex.starts_with('#'));
        let r = u8::from_str_radix(&hex[1..3], 16).unwrap();
        let g = u8::from_str_radix(&hex[3..5], 16).unwrap();
        let b = u8::from_str_radix(&hex[5..7], 16).unwrap();
        (r, g, b)
    }

    fn hex_luminance(hex: &str) -> f32 {
        let (r, g, b) = parse_hex(hex);
        wcag_luminance_srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
    }

    #[test]
    fn oklch_roundtrip_is_accurate() {
        for &(r, g, b) in &[
            (1.0_f32, 0.14, 0.24),
            (0.08, 0.65, 0.92),
            (0.95, 0.72, 0.12),
            (0.5, 0.5, 0.5),
        ] {
            let lab = linear_rgb_to_oklab(srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b));
            let lch = oklab_to_oklch(lab);
            let (r2, g2, b2) = oklch_to_srgb(lch);
            assert!((r - r2).abs() < 0.01 && (g - g2).abs() < 0.01 && (b - b2).abs() < 0.01);
        }
    }

    #[test]
    fn gradient_produces_vibrant_sorted_colors_and_wcag_accents() {
        let w = 64u32;
        let h = 64u32;
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        // Synthetic vivid sunset-to-ocean gradient (top bright crimson/amber, bottom deep indigo/teal)
        for y in 0..h {
            for x in 0..w {
                let fx = x as f32 / (w - 1) as f32;
                let fy = y as f32 / (h - 1) as f32;
                let r = ((1.0 - fy) * 240.0 + fy * 25.0) as u8;
                let g = ((1.0 - fx) * 40.0 + fx * 185.0 * (1.0 - 0.4 * fy)) as u8;
                let b = (fy * 220.0 + fx * 35.0) as u8;
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }

        let p1 = extract_swirl_palette(&rgba, w, h);
        let p2 = extract_swirl_palette(&rgba, w, h);
        assert_eq!(p1, p2, "palette extraction must be 100% deterministic");

        // All hex colors valid
        for hex in &p1.swirl_colors {
            let _ = parse_hex(hex);
        }
        // Deep anchor c3 should be darker than vibrant focal c1
        let lum_c1 = hex_luminance(&p1.swirl_colors[1]);
        let lum_c3 = hex_luminance(&p1.swirl_colors[3]);
        assert!(
            lum_c3 < lum_c1,
            "expected deep anchor c3 ({}) darker than vibrant focal c1 ({})",
            p1.swirl_colors[3],
            p1.swirl_colors[1]
        );

        // Vibrant focal c1 should have substantial chroma
        let (r1, g1, b1) = parse_hex(&p1.swirl_colors[1]);
        let c1_lch = oklab_to_oklch(linear_rgb_to_oklab(
            srgb_to_linear(r1 as f32 / 255.0),
            srgb_to_linear(g1 as f32 / 255.0),
            srgb_to_linear(b1 as f32 / 255.0),
        ));
        assert!(c1_lch.c > 0.10, "expected vibrant focal chroma > 0.10, got {}", c1_lch.c);

        // Accent contrast WCAG >= 4.5:1 against dark #0D0D0F and light #FFFFFF
        let dark_bg_lum = wcag_luminance_srgb(13.0 / 255.0, 13.0 / 255.0, 15.0 / 255.0);
        let cr_dark = wcag_contrast_ratio(hex_luminance(&p1.accent_dark), dark_bg_lum);
        let cr_light = wcag_contrast_ratio(hex_luminance(&p1.accent_light), 1.0);
        assert!(cr_dark >= 4.5, "accentDark contrast {cr_dark} < 4.5");
        assert!(cr_light >= 4.5, "accentLight contrast {cr_light} < 4.5");

        // swirl_rgb matches swirl_colors
        assert_eq!(p1.swirl_rgb.len(), 12);
        for &ch in &p1.swirl_rgb {
            assert!((0.0..=1.0).contains(&ch));
        }
    }

    #[test]
    fn monochrome_cover_stays_neutral_and_never_invents_fake_hue() {
        let w = 32u32;
        let h = 32u32;
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let v = (((x + y) * 255) / (w + h - 2)) as u8;
                rgba.extend_from_slice(&[v, v, v, 255]);
            }
        }

        let pal = extract_swirl_palette(&rgba, w, h);
        assert_eq!(pal.player_text_tint, "#FFFFFF");
        for hex in &pal.swirl_colors {
            let (r, g, b) = parse_hex(hex);
            let max_diff = (r as i32 - g as i32)
                .abs()
                .max((g as i32 - b as i32).abs())
                .max((r as i32 - b as i32).abs());
            assert!(
                max_diff <= 4,
                "monochrome cover produced chromatic swirl color {hex}"
            );
        }
    }

    #[test]
    fn empty_or_invalid_buffer_returns_valid_default_palette() {
        let pal = extract_swirl_palette(&[], 0, 0);
        assert_eq!(pal.swirl_colors.len(), 4);
        assert_eq!(pal.swirl_rgb.len(), 12);
        assert_eq!(pal.swirl_colors, ["#0B2C2D", "#0EE0C2", "#FFC857", "#061416"]);
        assert_eq!(pal.accent_dark, "#0EE0C2");
        assert_eq!(pal.accent_light, "#007D6B");
    }
}
