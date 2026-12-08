use std::f32::consts::TAU;

use crate::signals::Light;

pub const SIZE: u32 = 44;
const CENTER: f32 = (SIZE as f32 - 1.0) * 0.5;
const RING: f32 = 15.0;
const STROKE: f32 = 3.0;
const ALERT: [u8; 3] = [235, 87, 68];
const DASHES: f32 = 8.0;
const DASH_ON: f32 = 0.55;

pub struct Glyph {
    pub rgba: Vec<u8>,
    pub template: bool,
}

pub fn glyph(light: Light) -> Glyph {
    let (rgb, template) = match light {
        Light::Problem => (ALERT, false),
        _ => ([0, 0, 0], true),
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
