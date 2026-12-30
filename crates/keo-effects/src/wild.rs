//! Filters that change the whole mood: film stocks, two-colour prints, worlds that do not exist, and one colour left alone.
use super::library::s;
use super::more::TONE;
use super::EffectDef;

/// Hue, saturation and value, plus what only film does: grain, light bleeding around bright parts, dark corners.
const FILM: &str = r#"
fn hsv(c: vec3f) -> vec3f { let k = vec4f(0.0, -1.0 / 3.0, 2.0 / 3.0, -1.0); let p = mix(vec4f(c.bg, k.wz), vec4f(c.gb, k.xy), step(c.b, c.g)); let q = mix(vec4f(p.xyw, c.r), vec4f(c.r, p.yzx), step(p.x, c.r)); let d = q.x - min(q.w, q.y); return vec3f(abs(q.z + (q.w - q.y) / (6.0 * d + 1e-5)), d / (q.x + 1e-5), q.x); }
fn rgb(h: vec3f) -> vec3f { let p = abs(fract(h.xxx + vec3f(1.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0); return h.z * mix(vec3f(1.0), clamp(p - 1.0, vec3f(0.0), vec3f(1.0)), h.y); }
fn near(h: f32, at: f32, w: f32) -> f32 { let d = abs(fract(h - at + 0.5) - 0.5); return 1.0 - smoothstep(w * 0.55, w, d); }
fn duo(c: vec3f, a: vec3f, b: vec3f, k: f32) -> vec3f { let l = con(vec3f(luma(c)), k).r; return mix(a, b, l); }
fn trio(c: vec3f, a: vec3f, m: vec3f, b: vec3f, k: f32) -> vec3f { let l = con(vec3f(luma(c)), k).r; return select(mix(m, b, l * 2.0 - 1.0), mix(a, m, l * 2.0), l < 0.5); }
fn only(c: vec3f, at: f32, w: f32) -> vec3f { let h = hsv(c); let k = near(h.x, at, w) * smoothstep(0.18, 0.4, h.y) * smoothstep(0.06, 0.2, h.z); let g = con(vec3f(luma(c)), 0.35); return mix(g, mix(vec3f(luma(c)), c, 1.35), k); }
fn turnhue(c: vec3f, at: f32, w: f32, to: f32, s: f32) -> vec3f { let h = hsv(c); let k = near(h.x, at, w) * smoothstep(0.05, 0.25, h.y); let d = fract(to - h.x + 0.5) - 0.5; return mix(c, rgb(vec3f(fract(h.x + d), clamp(h.y * s, 0.0, 1.0), h.z)), k); }
fn dust(uv: vec2f, k: f32) -> vec3f { let q = floor(uv * u.res / max(unit() * 1.6, 1.0)); let t = floor(u.time * 24.0); return vec3f(hash(q + t * 7.1) + hash(q * 1.3 + t * 3.7) - 1.0) * k; }
fn edge(uv: vec2f, k: f32) -> f32 { let d = (uv - 0.5) * vec2f(1.0, 0.86); return 1.0 - k * smoothstep(0.16, 0.62, dot(d, d) * 1.9); }
fn bleed(uv: vec2f, r: f32, from0: f32) -> f32 { var h = 0.0; for (var i = 0; i < 28; i++) { let a = f32(i) * 2.39996; h += smoothstep(from0, 1.0, luma(tex(mir(uv + vec2f(cos(a), sin(a)) * sqrt((f32(i) + 0.5) / 28.0) * px(r))).rgb)); } return h / 28.0; }
fn ramp(l: f32) -> vec3f { let x = clamp(l, 0.0, 1.0) * 6.0; var k = array<vec3f, 7>(vec3f(0.02, 0.0, 0.16), vec3f(0.16, 0.05, 0.62), vec3f(0.62, 0.05, 0.62), vec3f(0.93, 0.2, 0.2), vec3f(1.0, 0.55, 0.05), vec3f(1.0, 0.87, 0.2), vec3f(1.0)); let i = min(i32(x), 5); return mix(k[i], k[i + 1], fract(min(x, 5.999))); }
fn screen(c: vec3f, g: vec3f) -> vec3f { return 1.0 - (1.0 - clamp(c, vec3f(0.0), vec3f(1.0))) * (1.0 - clamp(g, vec3f(0.0), vec3f(1.0))); }
"#;
/// `grade` is the colour formula for `c`; `finish` works on the graded `r` and knows the place `uv`.
fn w(id: &str, name: &str, category: &str, about: &str, grade: &str, finish: &str) -> EffectDef {
    let mut d = super::library::e(&format!("filter_{id}"), name, category, about, vec![s("strength", "Strength", 0.0, 1.0, 1.0, ""), super::more::power()],
        &[&format!("{TONE}{FILM}fn fx(uv: vec2f) -> vec4f {{ let o = tex(uv); let c = clamp(o.rgb / max(o.a, 0.001), vec3f(0.0), vec3f(1.0)); var r = {grade}; r = {}; return vec4f(mix(c, clamp(r, vec3f(0.0), vec3f(1.0)), P(0)) * o.a, o.a); }}", if finish.is_empty() { "r" } else { finish })]);
    d.group = "filter".into();
    d
}

pub fn filters() -> Vec<EffectDef> {
    let film = |id: &str, name: &str, about: &str, g: &str, f: &str| w(id, name, "Film Stock", about, g, f);
    let cine = |id: &str, name: &str, about: &str, g: &str, f: &str| w(id, name, "Cinema", about, g, f);
    let two = |id: &str, name: &str, a: &str, b: &str, k: f32| w(id, name, "Two Colours", "The picture printed with two inks", &format!("duo(c, vec3f({a}), vec3f({b}), {k:.2})"), "");
    let three = |id: &str, name: &str, a: &str, m: &str, b: &str| w(id, name, "Two Colours", "Dark, middle and bright parts each get an ink", &format!("trio(c, vec3f({a}), vec3f({m}), vec3f({b}), 0.35)"), "");
    let one = |id: &str, name: &str, at: f32, wide: f32| w(id, name, "One Colour", "Only this colour stays, everything else turns grey", &format!("only(c, {at:.4}, {wide:.3})"), "");
    let odd = |id: &str, name: &str, about: &str, g: &str, f: &str| w(id, name, "Fantasy", about, g, f);
    vec![
        film("gold_negative", "Gold Negative", "Golden light, green shadows, visible grain", "lift(tone(sat(con(gam(c, 0.9), 0.24), 1.12), vec3f(-0.02, 0.03, -0.03), vec3f(0.08, 0.04, -0.08)), 0.03, 0.98)", "r + dust(uv, 0.055)"),
        film("soft_negative", "Soft Negative", "Creamy skin, low contrast, fine grain", "lift(tone(sat(gam(c, 0.76), 0.86), vec3f(0.04, 0.02, 0.0), vec3f(0.04, 0.02, -0.02)), 0.07, 0.97)", "r + dust(uv, 0.04)"),
        film("slide_pop", "Slide Pop", "Deep blues and loud colours, like a projected slide", "tone(sat(con(c, 0.5), 1.35), vec3f(-0.03, -0.01, 0.06), vec3f(0.03, 0.02, -0.03))", "r * edge(uv, 0.25)"),
        film("forest_negative", "Forest Negative", "Cool greens in the shadows, neutral light", "lift(tone(sat(con(gam(c, 0.94), 0.2), 0.95), vec3f(-0.05, 0.05, 0.01), vec3f(-0.01, 0.03, -0.01)), 0.04, 0.96)", "r + dust(uv, 0.05)"),
        film("tungsten_halo", "Tungsten Halo", "Night film: blue shadows and red light bleeding out of lamps", "tone(sat(con(c, 0.26), 1.04), vec3f(-0.05, 0.02, 0.09), vec3f(0.0, 0.03, 0.02))", "screen(r, vec3f(1.0, 0.22, 0.08) * bleed(uv, 46.0, 0.45) * 1.3) + dust(uv, 0.06)"),
        film("two_strip", "Two-strip Colour", "The 1920s: only red-orange and blue-green exist", "con(vec3f(c.r, mix(c.g, c.b, 0.5), mix(c.g, c.b, 0.55)) * vec3f(1.08, 0.94, 0.9), 0.3)", "(r + dust(uv, 0.06)) * edge(uv, 0.3)"),
        film("three_strip", "Three-strip Colour", "The 1950s: heavy reds, clean blues, painted skin", "con(clamp(c + vec3f(c.r - max(c.g, c.b), c.g - max(c.r, c.b), c.b - max(c.r, c.g)) * 0.6, vec3f(0.0), vec3f(1.0)), 0.36)", "r"),
        film("expired_roll", "Expired Roll", "Twenty years in a drawer: faded, purple, grainy", "lift(tone(sat(gam(c, 0.88), 0.62), vec3f(0.09, -0.01, 0.1), vec3f(0.05, 0.05, -0.05)), 0.12, 0.92)", "r + dust(uv, 0.085)"),
        film("instant_wash", "Instant Wash", "Pale instant picture with milky blacks", "lift(tone(sat(gam(c, 0.72), 0.7), vec3f(0.0, 0.03, 0.04), vec3f(0.05, 0.05, -0.05)), 0.16, 0.96)", "mix(r, vec3f(0.98, 0.95, 0.86), 0.16 * (1.0 - edge(uv, 1.0)))"),
        film("nineties_print", "Nineties Print", "Drugstore print: magenta skin, green shade", "lift(tone(sat(con(c, 0.3), 1.12), vec3f(-0.02, 0.05, 0.0), vec3f(0.08, -0.01, 0.0)), 0.06, 0.95)", "r + dust(uv, 0.07)"),
        film("home_movie", "Home Movie", "Small-format film: orange, soft, dark corners", "lift(tone(sat(con(gam(c, 0.9), 0.28), 0.95), vec3f(0.06, 0.0, -0.04), vec3f(0.13, 0.06, -0.12)), 0.05, 0.96)", "(screen(r, vec3f(0.9, 0.4, 0.1) * bleed(uv, 70.0, 0.6) * 0.5) + dust(uv, 0.12)) * edge(uv, 0.6)"),
        film("red_scale", "Red Scale", "Film loaded the wrong way round: red to yellow", "trio(c, vec3f(0.09, 0.0, 0.0), vec3f(0.86, 0.2, 0.02), vec3f(1.0, 0.93, 0.42), 0.3)", "r + dust(uv, 0.07)"),
        film("cross_process", "Wrong Chemicals", "Cross-processed: yellow-green light, blue shadows, wild contrast", "vec3f(con(vec3f(c.r), 0.95).r, con(vec3f(c.g), 0.7).r * 1.04, 0.2 + c.b * 0.52)", "sat(r, 1.2)"),
        film("press_photo", "Pushed Black", "Black and white film pushed hard, with big grain", "con(con(vec3f(luma(gam(c, 0.85) * vec3f(1.15, 1.0, 0.7))), 0.7), 0.4)", "(r + dust(uv, 0.2)) * edge(uv, 0.3)"),

        cine("teal_amber", "Teal and Amber", "The blockbuster look at full strength", "tone(sat(con(c, 0.4), 1.12), vec3f(-0.1, 0.03, 0.08), vec3f(0.12, 0.03, -0.12))", "r * edge(uv, 0.2)"),
        cine("dust_war", "Dust and Steel", "Almost no colour, hard light, sand in the air", "tone(sat(con(con(c, 0.5), 0.2), 0.32), vec3f(0.0, 0.01, 0.02), vec3f(0.07, 0.04, -0.03))", "r + dust(uv, 0.07)"),
        cine("code_green", "Code Green", "A green machine world", "tone(sat(con(gam(c, 1.08), 0.4), 0.42), vec3f(-0.05, 0.05, -0.03), vec3f(-0.05, 0.09, -0.04))", "r * edge(uv, 0.35)"),
        cine("orange_ruin", "Orange Ruin", "A city under an orange storm", "trio(c, vec3f(0.07, 0.03, 0.03), vec3f(0.76, 0.34, 0.1), vec3f(1.0, 0.86, 0.6), 0.2) * 0.8 + c * 0.2", "r * edge(uv, 0.35)"),
        cine("deep_sea", "Deep Sea", "Everything sinks into blue-green water", "tone(sat(con(gam(c, 1.12), 0.24), 0.5), vec3f(-0.07, 0.03, 0.09), vec3f(-0.13, 0.05, 0.07))", "r * edge(uv, 0.5)"),
        cine("crimson", "Crimson Drama", "Burgundy shadows and hot red light", "tone(sat(con(gam(c, 1.06), 0.42), 0.9), vec3f(0.09, -0.04, 0.0), vec3f(0.11, -0.01, -0.04))", "r * edge(uv, 0.4)"),
        cine("arctic", "Arctic", "Blinding white with ice in the shadows", "lift(tone(sat(gam(con(c, 0.3), 0.72), 0.45), vec3f(-0.05, 0.02, 0.09), vec3f(-0.02, 0.02, 0.05)), 0.02, 1.0)", "screen(r, vec3f(0.75, 0.9, 1.0) * bleed(uv, 80.0, 0.7) * 0.35)"),
        cine("candlelight", "Candlelight", "One warm flame, everything else in the dark", "tone(sat(con(gam(c, 1.45), 0.2), 0.85), vec3f(0.03, 0.0, -0.04), vec3f(0.17, 0.06, -0.14))", "r * edge(uv, 0.85)"),
        cine("security", "Night Watch", "A cold camera over an empty yard", "tone(sat(con(gam(c, 0.9), 0.55), 0.14), vec3f(-0.03, 0.02, 0.02), vec3f(-0.04, 0.03, 0.04))", "(r + dust(uv, 0.1)) * (0.93 + 0.07 * sin(uv.y * u.res.y / max(unit(), 0.3) * 1.6)) * edge(uv, 0.4)"),
        cine("storybook", "Storybook", "Rich, glowing colours with soft light around them", "sat(con(gam(c, 0.88), 0.24), 1.28)", "screen(r, sat(vec3f(1.0, 0.86, 0.62), 1.0) * bleed(uv, 90.0, 0.5) * 0.5)"),
        cine("day_for_night", "Day for Night", "Turns an afternoon into moonlight", "tone(sat(gam(c, 1.3), 0.42), vec3f(-0.01, 0.02, 0.07), vec3f(-0.08, -0.01, 0.07)) * vec3f(0.68, 0.85, 1.08)", "r * edge(uv, 0.6)"),
        cine("old_mystery", "Old Mystery", "Dark sepia with pools of light", "duo(c, vec3f(0.035, 0.022, 0.015), vec3f(0.98, 0.86, 0.66), 0.75)", "(r + dust(uv, 0.08)) * edge(uv, 0.75)"),
        cine("pale_drama", "Pale Drama", "Washed-out light and quiet colours", "lift(tone(sat(gam(c, 0.66), 0.42), vec3f(0.01, 0.02, 0.03), vec3f(0.02, 0.01, -0.01)), 0.09, 0.99)", ""),

        two("ink_navy_cream", "Navy and Cream", "0.05, 0.1, 0.27", "0.99, 0.94, 0.82", 0.45),
        two("ink_red_black", "Black and Red", "0.03, 0.0, 0.01", "0.98, 0.1, 0.13", 0.5),
        two("ink_violet_gold", "Violet and Gold", "0.2, 0.04, 0.4", "1.0, 0.83, 0.25", 0.4),
        two("ink_teal_peach", "Teal and Peach", "0.0, 0.27, 0.32", "1.0, 0.8, 0.66", 0.4),
        two("ink_pink_blue", "Blue and Pink", "0.06, 0.09, 0.6", "1.0, 0.6, 0.78", 0.45),
        two("ink_green_lime", "Forest and Lime", "0.0, 0.15, 0.1", "0.8, 1.0, 0.3", 0.45),
        two("ink_acid", "Acid Yellow", "0.05, 0.05, 0.06", "0.98, 0.95, 0.08", 0.6),
        two("ink_blueprint", "Blueprint", "0.02, 0.17, 0.52", "0.86, 0.95, 1.0", 0.7),
        three("ink_sunset", "Sunset Print", "0.12, 0.04, 0.3", "0.94, 0.29, 0.38", "1.0, 0.88, 0.45"),
        three("ink_aurora", "Aurora Print", "0.03, 0.05, 0.22", "0.05, 0.62, 0.62", "0.82, 1.0, 0.72"),
        three("ink_candy", "Candy Print", "0.36, 0.1, 0.62", "1.0, 0.42, 0.68", "1.0, 0.95, 0.84"),
        three("ink_copper", "Copper Print", "0.04, 0.07, 0.1", "0.62, 0.33, 0.19", "1.0, 0.87, 0.72"),

        one("only_red", "Only Red", 0.99, 0.085), one("only_orange", "Only Orange", 0.075, 0.08), one("only_yellow", "Only Yellow", 0.145, 0.085),
        one("only_green", "Only Green", 0.31, 0.16), one("only_blue", "Only Blue", 0.58, 0.14), one("only_pink", "Only Pink and Purple", 0.84, 0.15),

        odd("pink_forest", "Pink Forest", "Leaves and grass turn pink, like colour infrared film", "con(sat(turnhue(turnhue(c, 0.27, 0.2, 0.92, 1.9), 0.13, 0.08, 0.95, 1.7), 1.12), 0.3)", ""),
        odd("infrared_white", "Infrared White", "Leaves glow white under a black sky", "con(vec3f(clamp(dot(c, vec3f(1.35, 1.25, -1.65)) + 0.04, 0.0, 1.0)), 0.3)", "screen(r, vec3f(0.5) * bleed(uv, 60.0, 0.6)) + dust(uv, 0.07)"),
        odd("frozen", "Frozen Planet", "Every colour is a shade of ice", "trio(c, vec3f(0.01, 0.05, 0.16), vec3f(0.22, 0.58, 0.82), vec3f(0.97, 1.0, 1.0), 0.5)", ""),
        odd("red_planet", "Red Planet", "Rust ground and a butterscotch sky", "tone(sat(con(vec3f(luma(c) * 0.55 + c.r * 0.55, luma(c) * 0.62 + c.g * 0.05, luma(c) * 0.36), 0.35), 1.15), vec3f(0.05, 0.0, 0.0), vec3f(0.04, 0.03, 0.0))", ""),
        odd("toxic_glow", "Toxic Glow", "Shadows glow green, light turns violet", "tone(sat(con(c, 0.4), 0.7), vec3f(-0.05, 0.14, -0.03), vec3f(0.08, -0.07, 0.14))", ""),
        odd("heat", "Heat Camera", "Dark is cold blue, bright is burning white", "ramp(luma(c))", ""),
        odd("negative_film", "Negative", "Colours and light turned inside out", "vec3f(1.0) - c", ""),
        odd("solar_flip", "Solar Flip", "Bright parts fold back into the dark, like a print hit by light", "sat(1.0 - abs(c * 2.0 - 1.0), 1.25)", ""),
        odd("candy_sky", "Candy Sky", "Blue turns to pink and lilac", "sat(gam(turnhue(c, 0.58, 0.16, 0.87, 1.15), 0.86), 1.15)", "screen(r, vec3f(1.0, 0.6, 0.8) * bleed(uv, 80.0, 0.6) * 0.3)"),
        odd("golden_world", "Golden World", "Everything dipped in gold", "trio(c, vec3f(0.08, 0.03, 0.0), vec3f(0.79, 0.52, 0.12), vec3f(1.0, 0.95, 0.68), 0.5)", "screen(r, vec3f(1.0, 0.75, 0.3) * bleed(uv, 50.0, 0.7) * 0.5)"),
        odd("swapped", "Swapped World", "Red becomes blue and blue becomes red", "sat(con(c.bgr, 0.25), 1.1)", ""),
        odd("neon_shadow", "Neon Shadow", "Black glows violet, light turns cyan", "tone(sat(con(gam(c, 0.95), 0.4), 1.15), vec3f(0.13, -0.03, 0.24), vec3f(-0.1, 0.06, 0.09))", ""),
    ]
}
