use super::*;

fn small(kind: GeneratorKind) -> Noise {
    Noise {
        size: 32,
        ..Noise::new(kind)
    }
}

fn gray(image: &Image, x: u32, y: u32) -> u8 {
    image.pixels[((y * image.width + x) * 4) as usize]
}

#[test]
fn splitmix_reference() {
    // The first output of SplitMix64 seeded with 0.
    assert_eq!(splitmix64(0), 0xE220A8397B1DCDAF);
    assert_ne!(hash(1, 0, 0), hash(0, 1, 0));
    assert_ne!(hash4(1, 0, 0, 0, 0), hash4(0, 1, 0, 0, 0));
}

#[test]
fn grad4_table() {
    assert_eq!(grad4(0), [0.0, 1.0, 1.0, 1.0]);
    assert_eq!(grad4(1), [0.0, 1.0, 1.0, -1.0]);
    assert_eq!(grad4(4), [0.0, -1.0, 1.0, 1.0]);
    assert_eq!(grad4(8), [1.0, 0.0, 1.0, 1.0]);
    assert_eq!(grad4(31), [-1.0, -1.0, -1.0, 0.0]);
}

#[test]
fn every_generator_is_deterministic_and_varied() {
    for kind in GeneratorKind::ALL {
        let a = small(kind).generate();
        assert_eq!(a, small(kind).generate(), "{kind:?}");
        assert_eq!(a.pixels.len(), 32 * 32 * 4);
        let distinct: std::collections::HashSet<_> = a.pixels.as_chunks::<4>().0.iter().collect();
        assert!(distinct.len() >= 2, "{kind:?} is flat");
        let is_gray = a
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[0] == p[1] && p[1] == p[2]);
        assert_eq!(is_gray, kind != GeneratorKind::Curl, "{kind:?}");
        assert_eq!(small(kind).has_color(), kind == GeneratorKind::Curl);
    }
}

#[test]
fn noises_tile_seamlessly() {
    for kind in GeneratorKind::ALL.into_iter().filter(|k| {
        !matches!(
            k,
            GeneratorKind::Checkerboard | GeneratorKind::Uniform | GeneratorKind::Curl
        )
    }) {
        let image = Noise {
            size: 128,
            ..Noise::new(kind)
        }
        .generate();
        for y in (0..128).step_by(9) {
            let (left, right) = (gray(&image, 0, y), gray(&image, 127, y));
            assert!(
                left.abs_diff(right) < 40,
                "{kind:?} y={y}: {left} vs {right}"
            );
        }
    }
}

#[test]
fn simplex_stays_in_range() {
    let image = Noise {
        size: 64,
        ..Noise::new(GeneratorKind::Simplex)
    }
    .generate();
    let values: Vec<u8> = image.pixels.iter().step_by(4).copied().collect();
    let (lo, hi) = (values.iter().min().unwrap(), values.iter().max().unwrap());
    assert!(*lo < 90 && *hi > 165, "{lo}..{hi}");
}

fn with(kind: GeneratorKind, size: u32, set: &[(&str, Value)]) -> Image {
    let mut noise = Noise {
        size,
        ..Noise::new(kind)
    };
    for (key, value) in set {
        let i = kind.specs().iter().position(|s| s.key == *key).unwrap();
        noise.params.0[i] = value.clone();
    }
    noise.generate()
}

#[test]
fn every_setting_keeps_tiling() {
    let settings: &[(GeneratorKind, &[(&str, Value)])] = &[
        (
            GeneratorKind::Perlin,
            &[
                ("frequency_x", Value::Int(3)),
                ("frequency_y", Value::Int(7)),
            ],
        ),
        (
            GeneratorKind::Simplex,
            &[
                ("frequency_x", Value::Int(2)),
                ("frequency_y", Value::Int(9)),
            ],
        ),
        (
            GeneratorKind::Value,
            &[
                ("octaves", Value::Int(4)),
                ("translate_x", Value::Float(0.37)),
            ],
        ),
        (GeneratorKind::Fbm, &[("warp", Value::Float(2.0))]),
        (
            GeneratorKind::Voronoi,
            &[("frequency_y", Value::Int(3)), ("warp", Value::Float(1.0))],
        ),
        (
            GeneratorKind::Ridged,
            &[
                ("basis", Value::Choice(2)),
                ("octaves", Value::Int(3)),
                ("translate_y", Value::Float(0.5)),
            ],
        ),
    ];
    for (kind, set) in settings {
        let image = with(*kind, 128, set);
        for i in (0..128).step_by(9) {
            let (left, right) = (gray(&image, 0, i), gray(&image, 127, i));
            assert!(left.abs_diff(right) < 40, "{kind:?} {set:?} y={i}");
            let (top, bottom) = (gray(&image, i, 0), gray(&image, i, 127));
            assert!(top.abs_diff(bottom) < 40, "{kind:?} {set:?} x={i}");
        }
    }
}

#[test]
fn settings_change_the_image() {
    let plain = with(GeneratorKind::Perlin, 32, &[]);
    for set in [
        ("frequency_x", Value::Int(3)),
        ("translate_x", Value::Float(0.25)),
        ("octaves", Value::Int(3)),
        ("warp", Value::Float(1.0)),
    ] {
        assert_ne!(
            with(GeneratorKind::Perlin, 32, std::slice::from_ref(&set)),
            plain,
            "{set:?}"
        );
    }
    // Gain only matters with more than one octave.
    let detail = [("octaves", Value::Int(3))];
    assert_ne!(
        with(
            GeneratorKind::Perlin,
            32,
            &[detail[0].clone(), ("gain", Value::Float(0.9))]
        ),
        with(GeneratorKind::Perlin, 32, &detail),
    );
    let value = with(GeneratorKind::Value, 32, &[]);
    assert_ne!(
        with(
            GeneratorKind::Value,
            32,
            &[("interpolation", Value::Choice(0))]
        ),
        value
    );
    // Translating by a whole image is no translation.
    let shifted = with(
        GeneratorKind::Value,
        32,
        &[("translate_x", Value::Float(1.0))],
    );
    for (a, b) in shifted.pixels.iter().zip(&value.pixels) {
        assert!(a.abs_diff(*b) <= 1);
    }
    // Voronoi F2 is never below F1.
    let f1 = with(GeneratorKind::Voronoi, 32, &[]);
    let f2 = with(GeneratorKind::Voronoi, 32, &[("output", Value::Choice(1))]);
    assert!(f1.pixels.iter().zip(&f2.pixels).all(|(a, b)| a <= b));
    assert_ne!(f1, f2);
}

#[test]
fn disabled_modifiers_are_skipped() {
    let mut noise = small(GeneratorKind::Value);
    let plain = noise.generate();
    let mut invert = Modifier::new(ModifierKind::Invert);
    invert.enabled = false;
    noise.modifiers.push(invert);
    assert_eq!(noise.generate(), plain);
    noise.modifiers[0].enabled = true;
    assert_ne!(noise.generate(), plain);
}

#[test]
fn switching_generators_keeps_their_parameters() {
    let mut noise = Noise::new(GeneratorKind::Fbm);
    noise.params.0[0] = Value::Int(7);
    noise.set_kind(GeneratorKind::Checkerboard);
    noise.set_kind(GeneratorKind::Voronoi);
    // Checkerboard's untouched defaults are not kept.
    assert_eq!(
        noise.kept,
        vec![(GeneratorKind::Fbm, noise.kept[0].1.clone())]
    );
    noise.set_kind(GeneratorKind::Fbm);
    assert_eq!(noise.params.0[0], Value::Int(7));
    assert!(noise.kept.is_empty());
    for kind in GeneratorKind::ALL {
        assert_eq!(GeneratorKind::from_key(kind.key()), Some(kind));
        assert_eq!(GeneratorKind::ALL[kind.index()], kind);
    }
    assert_eq!(GeneratorKind::Fbm.section(), "noise.fbm");
    assert_eq!(GeneratorKind::PerlinWorley.file_stem(), "perlin-worley");
}

#[test]
fn red16_is_the_image_in_16_bits() {
    let noise = Noise {
        size: 16,
        ..Noise::new(GeneratorKind::Perlin)
    };
    let image = noise.generate();
    let (side, values) = noise.generate_red16();
    assert_eq!((side, values.len()), (16, 256));
    for (v, p) in values.iter().zip(image.pixels.as_chunks::<4>().0) {
        assert_eq!(((u32::from(*v) + 128) / 257) as u8, p[0]);
    }
    // More than 256 levels: not 8 bits widened.
    assert!(values.iter().any(|v| v % 257 != 0));
}

#[test]
fn values_out_of_range_are_clamped() {
    let image = with(GeneratorKind::Perlin, 16, &[("frequency_x", Value::Int(0))]);
    assert_eq!(
        image,
        with(GeneratorKind::Perlin, 16, &[("frequency_x", Value::Int(1))])
    );
    let wrong = with(
        GeneratorKind::Voronoi,
        16,
        &[
            ("output", Value::Choice(9)),
            ("jitter", Value::Float(f64::NAN)),
        ],
    );
    assert_eq!(
        wrong,
        with(GeneratorKind::Voronoi, 16, &[("output", Value::Choice(3))])
    );
    let mut noise = small(GeneratorKind::Fbm);
    noise.params = Params(Vec::new());
    assert_eq!(noise.generate(), small(GeneratorKind::Fbm).generate());
    noise.size = 0;
    assert_eq!(noise.generate().pixels.len(), 4);
}

fn fnv64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325_u64, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}

fn param(kind: ModifierKind, key: &str, value: f64) -> Modifier {
    let mut modifier = Modifier::new(kind);
    let index = kind.specs().iter().position(|s| s.key == key).unwrap();
    modifier.params.0[index] = Value::Float(value);
    modifier
}

/// Pins the generated bytes of every generator and two color modifiers, so a change of
/// platform math (std vs libm) shows as a changed hash.
#[test]
fn generated_rgba_is_pinned() {
    let golden = include_str!("../tests/noise_default_rgba_fnv64.txt");
    let levels = param(ModifierKind::Levels, "gamma", 2.2);
    let colorize = param(ModifierKind::Colorize, "hue", 185.0);
    let generators = GeneratorKind::ALL
        .into_iter()
        .map(|kind| (format!("{kind:?}"), Noise::new(kind)));
    let modified = [("LevelsGamma", levels), ("Colorize", colorize)].map(|(name, modifier)| {
        let mut noise = Noise::new(GeneratorKind::Perlin);
        noise.modifiers.push(modifier);
        (name.to_string(), noise)
    });
    let cases: Vec<_> = generators.chain(modified).collect();
    assert_eq!(golden.lines().count(), cases.len());
    for ((name, noise), expected) in cases.iter().zip(golden.lines()) {
        assert_eq!(
            format!("{name} {:016x}", fnv64(&noise.generate().pixels)),
            expected
        );
    }
}
