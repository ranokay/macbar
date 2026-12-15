use macbar::icon;
use macbar::settings::IconStyle;
use macbar::signals::Light;

const PROBLEM: [u8; 3] = [235, 87, 68];
const GREEN: [u8; 3] = [48, 161, 78];
const YELLOW: [u8; 3] = [201, 138, 0];
const GREY: [u8; 3] = [142, 142, 147];

fn glyph_color(light: Light, style: IconStyle) -> ([u8; 3], bool) {
    let glyph = icon::glyph(light, style);
    assert_eq!(
        glyph.rgba.len(),
        (icon::SIZE * icon::SIZE * 4) as usize,
        "the glyph covers every pixel"
    );
    let strongest = glyph
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .max_by_key(|pixel| pixel[3])
        .expect("a glyph pixel");
    assert!(strongest[3] > 0, "{light:?} draws nothing");
    ([strongest[0], strongest[1], strongest[2]], glyph.template)
}

#[test]
fn template_keeps_monochrome_glyphs_and_the_red_alert() {
    for light in [Light::AllClear, Light::SomethingToDo, Light::CantTell] {
        let (rgb, template) = glyph_color(light, IconStyle::Template);
        assert_eq!(rgb, [0, 0, 0], "{light:?}");
        assert!(template, "{light:?}");
    }
    let (rgb, template) = glyph_color(Light::Problem, IconStyle::Template);
    assert_eq!(rgb, PROBLEM);
    assert!(!template);
}

#[test]
fn colour_tints_every_state_and_is_never_a_template() {
    for (light, expected) in [
        (Light::AllClear, GREEN),
        (Light::SomethingToDo, YELLOW),
        (Light::CantTell, GREY),
        (Light::Problem, PROBLEM),
    ] {
        let (rgb, template) = glyph_color(light, IconStyle::Colour);
        assert_eq!(rgb, expected, "{light:?}");
        assert!(!template, "{light:?}");
    }
    let colors: [[u8; 3]; 4] = [
        Light::AllClear,
        Light::SomethingToDo,
        Light::CantTell,
        Light::Problem,
    ]
    .map(|light| glyph_color(light, IconStyle::Colour).0);
    for (index, a) in colors.iter().enumerate() {
        for b in &colors[index + 1..] {
            assert_ne!(a, b, "each state has its own colour");
        }
    }
}
