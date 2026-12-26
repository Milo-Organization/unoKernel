//! All colors of the desktop, made from one.
//!
//! The seed color only says which hue and how strong it is. From that come a few
//! palettes, and every role takes one of them at a tone, which is the lightness
//! as people see it (CIE L*, from 0 to 100). Hue and strength are worked out in
//! OKLab, where the same numbers look alike for all hues.
//!
//! This uses floats, which are slow here. That is fine, because a scheme only
//! gets made when someone picks another look. Keep it, and do not make it anew
//! for every frame.

/// What someone picked: one color, and dark or light.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub seed: u32,
    pub is_dark: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            seed: 0x0067_50A4,
            is_dark: true,
        }
    }
}

/// How many pairs `Scheme::accent` has.
pub const ACCENTS: usize = 8;

/// A color for every role that something on the screen can have. Text in an
/// `on_` color can be read on the color that it is named after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scheme {
    pub is_dark: bool,
    pub primary: u32,
    pub on_primary: u32,
    pub primary_container: u32,
    pub on_primary_container: u32,
    pub secondary_container: u32,
    pub on_secondary_container: u32,
    pub tertiary: u32,
    pub on_tertiary: u32,
    pub tertiary_container: u32,
    pub on_tertiary_container: u32,
    pub error: u32,
    pub on_error: u32,
    pub surface: u32,
    pub container_low: u32,
    pub container: u32,
    pub container_high: u32,
    pub container_highest: u32,
    pub on_surface: u32,
    pub on_surface_quiet: u32,
    pub outline: u32,
    accents: [(u32, u32); ACCENTS],
}

impl Default for Scheme {
    fn default() -> Self {
        Self::new(Look::default())
    }
}

impl Scheme {
    pub fn new(look: Look) -> Self {
        let table = Table::new();
        let seed = Hue::of(&table, look.seed);
        let is_gray = seed.chroma < 0.03;
        // A gray seed makes everything gray, apart from what has to stand out.
        let strength = |chroma: f32| {
            if is_gray {
                seed.chroma.min(chroma)
            } else {
                chroma
            }
        };
        let primary = seed.with(if is_gray {
            seed.chroma
        } else {
            seed.chroma.clamp(0.12, 0.20)
        });
        let secondary = seed.with(strength(0.05));
        // 60 degrees further around the wheel.
        let tertiary = seed.turned(0.5, 0.866_025_4).with(strength(0.10));
        let neutral = seed.with(strength(0.012));
        let quiet = seed.with(strength(0.02));
        // Red, at 27 degrees.
        let error = Hue {
            a: 0.891_006_5,
            b: 0.453_990_5,
            chroma: 0.19,
        };

        let pick = |hue: Hue, dark: u8, light: u8| {
            table.color(hue, if look.is_dark { dark } else { light })
        };

        // Eight hues, 45 degrees apart. Even with a gray seed they keep some
        // color, so that things can still be told apart.
        let mut wheel = seed.with(if is_gray { 0.06 } else { 0.11 });
        let mut accents = [(0, 0); ACCENTS];
        for pair in &mut accents {
            *pair = (pick(wheel, 72, 84), pick(wheel, 14, 20));
            wheel = wheel.turned(
                core::f32::consts::FRAC_1_SQRT_2,
                core::f32::consts::FRAC_1_SQRT_2,
            );
        }

        Self {
            is_dark: look.is_dark,
            primary: pick(primary, 80, 40),
            on_primary: pick(primary, 20, 100),
            primary_container: pick(primary, 30, 90),
            on_primary_container: pick(primary, 90, 10),
            secondary_container: pick(secondary, 30, 90),
            on_secondary_container: pick(secondary, 90, 10),
            tertiary: pick(tertiary, 80, 40),
            on_tertiary: pick(tertiary, 20, 100),
            tertiary_container: pick(tertiary, 30, 90),
            on_tertiary_container: pick(tertiary, 90, 10),
            error: pick(error, 80, 40),
            on_error: pick(error, 20, 100),
            surface: pick(neutral, 7, 98),
            container_low: pick(neutral, 10, 96),
            container: pick(neutral, 13, 94),
            container_high: pick(neutral, 17, 92),
            container_highest: pick(neutral, 22, 90),
            on_surface: pick(neutral, 90, 10),
            on_surface_quiet: pick(quiet, 75, 35),
            outline: pick(quiet, 40, 75),
            accents,
        }
    }

    /// A color to fill something with, and one for what is on it, for things
    /// that only have to differ, like the icons of apps. Places that are next to
    /// each other have hues that are next to each other, and after `ACCENTS` of
    /// them they start again.
    pub fn accent(&self, place: usize) -> (u32, u32) {
        self.accents[place % ACCENTS]
    }
}

/// The color with the hue and strength of `seed`, at a tone from 0 to 100.
pub fn tone(seed: u32, tone: u8) -> u32 {
    let table = Table::new();
    let hue = Hue::of(&table, seed);
    table.color(hue, tone)
}

/// How well two colors can be told apart, as WCAG has it, times 100. Text wants
/// at least 450.
pub fn contrast(one: u32, two: u32) -> u32 {
    let table = Table::new();
    let one = luminance(table.linear(one));
    let two = luminance(table.linear(two));
    ((one.max(two) + 0.05) / (one.min(two) + 0.05) * 100.0) as u32
}

/// The direction of a color in OKLab, as a unit vector, and how far out it is.
#[derive(Clone, Copy)]
struct Hue {
    a: f32,
    b: f32,
    chroma: f32,
}

impl Hue {
    fn of(table: &Table, color: u32) -> Self {
        let [red, green, blue] = table.linear(color);
        let long = cube_root(0.412_221_46 * red + 0.536_332_55 * green + 0.051_445_995 * blue);
        let medium = cube_root(0.211_903_5 * red + 0.680_699_5 * green + 0.107_396_96 * blue);
        let short = cube_root(0.088_302_46 * red + 0.281_718_85 * green + 0.629_978_7 * blue);
        let a = 1.977_998_5 * long - 2.428_592_2 * medium + 0.450_593_7 * short;
        let b = 0.025_904_037 * long + 0.782_771_77 * medium - 0.808_675_77 * short;
        let chroma = square_root(a * a + b * b);
        if chroma < 0.000_1 {
            return Self {
                a: 1.0,
                b: 0.0,
                chroma: 0.0,
            };
        }
        Self {
            a: a / chroma,
            b: b / chroma,
            chroma,
        }
    }

    fn with(self, chroma: f32) -> Self {
        Self { chroma, ..self }
    }

    /// Further around the wheel, by the angle with this cosine and sine.
    fn turned(self, cosine: f32, sine: f32) -> Self {
        Self {
            a: self.a * cosine - self.b * sine,
            b: self.a * sine + self.b * cosine,
            ..self
        }
    }
}

/// Red, green and blue as amounts of light, not as they are stored.
fn luminance([red, green, blue]: [f32; 3]) -> f32 {
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

fn linear_of(lightness: f32, a: f32, b: f32) -> [f32; 3] {
    let cube = |root: f32| root * root * root;
    let long = cube(lightness + 0.396_337_78 * a + 0.215_803_76 * b);
    let medium = cube(lightness - 0.105_561_346 * a - 0.063_854_17 * b);
    let short = cube(lightness - 0.089_484_18 * a - 1.291_485_5 * b);
    [
        4.076_741_7 * long - 3.307_711_6 * medium + 0.230_969_93 * short,
        -1.268_438 * long + 2.609_757_4 * medium - 0.341_319_4 * short,
        -0.004_196_086 * long - 0.703_418_6 * medium + 1.707_614_7 * short,
    ]
}

/// The amount of light of each of the 256 values that a color can have.
struct Table([f32; 256]);

impl Table {
    fn new() -> Self {
        let mut light = [0.0; 256];
        for (value, light) in light.iter_mut().enumerate() {
            let stored = value as f32 / 255.0;
            *light = if stored <= 0.040_45 {
                stored / 12.92
            } else {
                // To the power of 2.4, which is the square times its fifth root
                // two times over.
                let base = (stored + 0.055) / 1.055;
                let square = base * base;
                square * fifth_root(square)
            };
        }
        Self(light)
    }

    fn linear(&self, color: u32) -> [f32; 3] {
        [16, 8, 0].map(|shift| self.0[(color >> shift & 0xFF) as usize])
    }

    /// The stored value whose amount of light is closest.
    fn stored(&self, light: f32) -> u32 {
        let above = self.0.partition_point(|&other| other < light).min(255);
        let below = above.saturating_sub(1);
        if light - self.0[below] < self.0[above] - light {
            below as u32
        } else {
            above as u32
        }
    }

    /// The color of this hue at a tone. If there is no such color on a screen,
    /// it gets less strong, and keeps hue and tone.
    fn color(&self, hue: Hue, tone: u8) -> u32 {
        if tone >= 100 {
            return 0x00FF_FFFF;
        }
        if tone == 0 {
            return 0;
        }
        let tone = f32::from(tone);
        let wanted = if tone > 8.0 {
            let part = (tone + 16.0) / 116.0;
            part * part * part
        } else {
            tone / 903.3
        };
        // The OKLab lightness that gives the wanted light with this strength.
        let at = |chroma: f32| {
            let (mut low, mut high) = (0.0, 1.0);
            for _ in 0..18 {
                let middle = (low + high) * 0.5;
                let light = linear_of(middle, hue.a * chroma, hue.b * chroma);
                if luminance(light) < wanted {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            linear_of(high, hue.a * chroma, hue.b * chroma)
        };
        let fits = |light: &[f32; 3]| light.iter().all(|part| (-0.000_5..=1.000_5).contains(part));

        let mut light = at(hue.chroma);
        if !fits(&light) {
            let (mut low, mut high) = (0.0, hue.chroma);
            for _ in 0..10 {
                let middle = (low + high) * 0.5;
                if fits(&at(middle)) {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            light = at(low);
        }
        let [red, green, blue] = light.map(|part| self.stored(part));
        red << 16 | green << 8 | blue
    }
}

// `core` has no roots for floats. These get closer with every step.

fn square_root(of: f32) -> f32 {
    if of <= 0.0 {
        return 0.0;
    }
    let mut root = of.max(1.0);
    for _ in 0..24 {
        root = 0.5 * (root + of / root);
    }
    root
}

fn cube_root(of: f32) -> f32 {
    if of <= 0.0 {
        return 0.0;
    }
    let mut root = of.max(1.0);
    for _ in 0..24 {
        root = (2.0 * root + of / (root * root)) / 3.0;
    }
    root
}

/// For numbers up to 1.
fn fifth_root(of: f32) -> f32 {
    let mut root = 1.0f32;
    for _ in 0..12 {
        let square = root * root;
        root = (4.0 * root + of / (square * square)) / 5.0;
    }
    root
}
