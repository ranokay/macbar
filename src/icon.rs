use std::f32::consts::TAU;

use crate::settings::IconStyle;
use crate::signals::Light;

pub const SIZE: u32 = 44;
const CENTER: f32 = (SIZE as f32 - 1.0) * 0.5;
const RING: f32 = 15.0;
const STROKE: f32 = 3.0;
const ALERT: [u8; 3] = [235, 87, 68];
const GREEN: [u8; 3] = [48, 161, 78];
const YELLOW: [u8; 3] = [201, 138, 0];
const GREY: [u8; 3] = [142, 142, 147];
const DASHES: f32 = 8.0;
const DASH_ON: f32 = 0.55;

pub struct Glyph {
    pub rgba: Vec<u8>,
    pub template: bool,
}

/// The status item's glyph in `style`: a template glyph follows the menu bar's
/// colour (with the red alert on a problem), while colour tints every state.
pub fn glyph(light: Light, style: IconStyle) -> Glyph {
    let (rgb, template) = match style {
        IconStyle::Template => match light {
            Light::Problem => (ALERT, false),
            _ => ([0, 0, 0], true),
        },
        IconStyle::Colour => match light {
            Light::AllClear => (GREEN, false),
            Light::SomethingToDo => (YELLOW, false),
            Light::CantTell => (GREY, false),
            Light::Problem => (ALERT, false),
        },
    };
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let p = (x as f32 - CENTER, y as f32 - CENTER);
            let alpha = match light {
                Light::Problem => cover(problem(p)),
                Light::SomethingToDo => cover(ring(p).min(circle(p, (0.0, 0.0), 6.0))),
                Light::CantTell => cover(ring(p)) * dash(p),
                Light::AllClear => cover(ring(p).min(check(p))),
            };
            rgba.extend_from_slice(&rgb);
            rgba.push((alpha * 255.0).round() as u8);
        }
    }
    Glyph { rgba, template }
}

fn cover(distance: f32) -> f32 {
    (0.5 - distance).clamp(0.0, 1.0)
}

fn circle(p: (f32, f32), center: (f32, f32), radius: f32) -> f32 {
    (p.0 - center.0).hypot(p.1 - center.1) - radius
}

fn ring(p: (f32, f32)) -> f32 {
    circle(p, (0.0, 0.0), RING).abs() - STROKE * 0.5
}

fn segment(p: (f32, f32), a: (f32, f32), b: (f32, f32), width: f32) -> f32 {
    let (ax, ay) = (p.0 - a.0, p.1 - a.1);
    let (bx, by) = (b.0 - a.0, b.1 - a.1);
    let t = ((ax * bx + ay * by) / (bx * bx + by * by)).clamp(0.0, 1.0);
    (ax - bx * t).hypot(ay - by * t) - width * 0.5
}

fn check(p: (f32, f32)) -> f32 {
    let corner = (-2.0, 5.5);
    segment(p, (-7.5, 0.0), corner, STROKE).min(segment(p, corner, (7.5, -6.0), STROKE))
}

fn problem(p: (f32, f32)) -> f32 {
    let mark = segment(p, (0.0, -9.0), (0.0, 2.0), 3.5).min(circle(p, (0.0, 8.0), 2.2));
    circle(p, (0.0, 0.0), RING + STROKE * 0.5).max(-mark)
}

fn dash(p: (f32, f32)) -> f32 {
    let turn = (p.1.atan2(p.0) / TAU).rem_euclid(1.0) * DASHES;
    let phase = turn.fract();
    let arc = TAU * RING / DASHES;
    let outside = if phase < DASH_ON {
        -phase.min(DASH_ON - phase)
    } else {
        (phase - DASH_ON).min(1.0 - phase)
    };
    cover(outside * arc)
}

/// The app icon at `size` pixels square, as RGBA: the all-clear ring and
/// check in white on a rounded square, on Apple's icon grid (the shape fills
/// 824 of 1024 points, centred). Finder, the Dock while the Map is open, and
/// notifications show it.
pub fn app_icon(size: u32) -> Vec<u8> {
    const TOP: [f32; 3] = [52.0, 120.0, 98.0];
    const BOTTOM: [f32; 3] = [22.0, 62.0, 52.0];
    let scale = size as f32 / 1024.0;
    let half = 412.0 * scale;
    let corner = 185.0 * scale;
    // The glyph's 44-pixel geometry, grown to fill most of the shape.
    let glyph = 15.0 * scale;
    let center = (size as f32 - 1.0) * 0.5;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        let t = y as f32 / size as f32;
        let background: Vec<f32> = TOP
            .iter()
            .zip(BOTTOM)
            .map(|(top, bottom)| top + (bottom - top) * t)
            .collect();
        for x in 0..size {
            let p = (x as f32 - center, y as f32 - center);
            let shape = cover(rounded_square(p, half, corner));
            let g = (p.0 / glyph, p.1 / glyph);
            let mark = cover(ring(g).min(check(g)) * glyph);
            for channel in &background {
                let value = channel + (255.0 - channel) * mark;
                rgba.push(value.round() as u8);
            }
            rgba.push((shape * 255.0).round() as u8);
        }
    }
    rgba
}

fn rounded_square(p: (f32, f32), half: f32, corner: f32) -> f32 {
    let (qx, qy) = (p.0.abs() - half + corner, p.1.abs() - half + corner);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner
}
