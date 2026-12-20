use super::*;

fn square(size: u32, color: [u8; 4]) -> Image {
    Image::filled(size, size, color)
}

#[test]
fn grids_are_flipbooks_in_order() {
    let settings = Settings::default();
    let images = (0..5)
        .map(|i| (format!("f{i}"), square(8, [i * 40, 0, 0, 255])))
        .collect();
    let atlas = pack(&settings, images).unwrap();
    // 5 frames: 3 columns, 2 rows of 8 px cells, 2 px padding: 32 × 22, rounded to whole
    // blocks.
    assert_eq!(atlas.image.dimensions(), (32, 24));
    assert_eq!(atlas.frames[4].name, "f4");
    assert_eq!((atlas.frames[4].x, atlas.frames[4].y), (12, 12));
    assert_eq!(atlas.image.pixel(12, 12), [160, 0, 0, 255]);
    // Padding stays transparent.
    assert_eq!(atlas.image.pixel(0, 0), [0; 4]);
    assert_eq!(atlas.summary(), "grid 3 × 2");
    assert_eq!(atlas.frame("f1").map(|f| f.x), Some(12));
    assert_eq!(
        atlas.uv(0),
        Some([2.0 / 32.0, 2.0 / 24.0, 10.0 / 32.0, 10.0 / 24.0])
    );
    assert_eq!(atlas.uv(5), None);
}

#[test]
#[cfg(not(feature = "resize"))]
fn large_frames_fail_without_resize() {
    let settings = Settings {
        cell_width: 8,
        cell_height: 8,
        ..Settings::default()
    };
    let error = pack(
        &settings,
        vec![("wide".into(), Image::filled(32, 16, [9; 4]))],
    );
    assert_eq!(
        error.unwrap_err(),
        Error::FrameLargerThanCell {
            name: "wide".into(),
            width: 8,
            height: 8
        }
    );
}

#[test]
#[cfg(feature = "resize")]
fn large_frames_shrink_into_their_cells() {
    let settings = Settings {
        cell_width: 8,
        cell_height: 8,
        ..Settings::default()
    };
    let atlas = pack(
        &settings,
        vec![("wide".into(), Image::filled(32, 16, [9; 4]))],
    )
    .unwrap();
    let f = &atlas.frames[0];
    // Aspect kept, centered: 8 × 4 in an 8 × 8 cell.
    assert_eq!((f.x, f.y, f.width, f.height), (2, 4, 8, 4));
    assert_eq!((f.source_width, f.source_height), (32, 16));
    assert_eq!(atlas.image.pixel(5, 5), [9; 4]);
}

#[test]
#[cfg(feature = "resize")]
fn shrinking_blends_in_linear_light() {
    // Black and white columns averaged into one pixel: linear light gives sRGB 188,
    // the gamma-space average would be 128.
    let mut stripes = Image::new(2, 2);
    for y in 0..2 {
        stripes.set_pixel(0, y, [0, 0, 0, 255]);
        stripes.set_pixel(1, y, [255, 255, 255, 255]);
    }
    let settings = Settings {
        cell_width: 1,
        cell_height: 1,
        padding: 0,
        ..Settings::default()
    };
    let atlas = pack(&settings, vec![("s".into(), stripes)]).unwrap();
    let [r, g, b, a] = atlas.image.pixel(0, 0);
    assert_eq!(a, 255);
    assert!((180..=196).contains(&r) && r == g && g == b, "{r} {g} {b}");
}

#[test]
fn packing_trims_extrudes_and_fits() {
    let settings = Settings {
        packing: Packing::Pack,
        trim: true,
        extrude: 1,
        power_of_two: true,
        ..Settings::default()
    };
    // A 16 px image with an opaque 4 × 4 square at (6, 2).
    let mut sprite = Image::new(16, 16);
    for y in 2..6 {
        for x in 6..10 {
            sprite.set_pixel(x, y, [0, 255, 0, 255]);
        }
    }
    assert_eq!(trim_bounds(&sprite), (6, 2, 4, 4));
    assert_eq!(trim_bounds(&Image::new(3, 2)), (0, 0, 3, 2));
    let images = vec![
        ("a".into(), sprite),
        ("b".into(), square(8, [0, 0, 255, 255])),
    ];
    let atlas = pack(&settings, images).unwrap();
    assert_eq!(atlas.summary(), "pack");
    let a = &atlas.frames[0];
    assert_eq!((a.width, a.height, a.offset_x, a.offset_y), (4, 4, 6, 2));
    assert_eq!((a.source_width, a.source_height), (16, 16));
    let (w, h) = atlas.image.dimensions();
    assert!(w.is_power_of_two() && h.is_power_of_two());
    // Extruded: the pixel left of `b` repeats its edge.
    let b = &atlas.frames[1];
    assert_eq!(atlas.image.pixel(b.x - 1, b.y), [0, 0, 255, 255]);
    let too_big = Settings {
        max_size: 8,
        ..settings
    };
    assert_eq!(
        pack(&too_big, vec![("a".into(), square(16, [255; 4]))]).unwrap_err(),
        Error::TooLarge {
            width: 32,
            height: 32,
            max_size: 8
        }
    );
}

#[test]
fn slicing_inverts_grid_packing() {
    let settings = Settings {
        cell_width: 8,
        cell_height: 8,
        columns: 2,
        ..Settings::default()
    };
    let images = vec![
        ("a".into(), square(8, [255, 0, 0, 255])),
        ("b".into(), square(8, [0, 255, 0, 255])),
        ("empty".into(), Image::new(8, 8)),
        ("d".into(), square(8, [0, 0, 255, 255])),
    ];
    let packed = pack(&settings, images).unwrap();
    let sliced = slice(&settings, packed.image.clone()).unwrap();
    let names: Vec<&str> = sliced.frames.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["0", "1", "3"]);
    for (s, p) in sliced
        .frames
        .iter()
        .zip([0, 1, 3].map(|i| &packed.frames[i]))
    {
        assert_eq!((s.x, s.y, s.width, s.height), (p.x, p.y, p.width, p.height));
    }
    assert_eq!(sliced.frame_image(2), Some(square(8, [0, 0, 255, 255])));
    assert_eq!((sliced.columns, sliced.cell), (2, (8, 8)));
    assert_eq!(sliced.summary(), "grid 2 × 2");
}

#[test]
fn slicing_a_block_rounded_sheet_needs_the_packed_columns() {
    // Three 1 px cells pack into 2 columns, and the 2 × 2 sheet rounds up to 4 × 4.
    let settings = Settings {
        cell_width: 1,
        cell_height: 1,
        padding: 0,
        ..Settings::default()
    };
    let colors = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]];
    let images = colors
        .iter()
        .enumerate()
        .map(|(i, c)| (i.to_string(), Image::filled(1, 1, *c)))
        .collect();
    let packed = pack(&settings, images).unwrap();
    assert_eq!((packed.columns, packed.image.dimensions()), (2, (4, 4)));
    let settings = Settings {
        columns: packed.columns,
        ..settings
    };
    let sliced = slice(&settings, packed.image).unwrap();
    let names: Vec<&str> = sliced.frames.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["0", "1", "2"]);
    for (i, c) in colors.iter().enumerate() {
        assert_eq!(sliced.frame_image(i), Some(Image::filled(1, 1, *c)));
    }
}

#[test]
fn slicing_trims_within_cells() {
    // Two 4 px cells, no padding; a 1 × 2 dot at (1, 1) of the second.
    let mut sheet = Image::new(8, 4);
    sheet.set_pixel(5, 1, [9; 4]);
    sheet.set_pixel(5, 2, [9; 4]);
    let settings = Settings {
        cell_width: 4,
        cell_height: 4,
        padding: 0,
        trim: true,
        ..Settings::default()
    };
    let atlas = slice(&settings, sheet).unwrap();
    assert_eq!(atlas.frames.len(), 1);
    let f = &atlas.frames[0];
    assert_eq!(f.name, "1");
    assert_eq!((f.x, f.y, f.width, f.height), (5, 1, 1, 2));
    assert_eq!((f.offset_x, f.offset_y), (1, 1));
    assert_eq!((f.source_width, f.source_height), (4, 4));
    assert_eq!(atlas.frame_image(0), Some(Image::filled(1, 2, [9; 4])));
}

#[test]
fn slicing_needs_a_cell_and_a_frame() {
    let sheet = Image::filled(8, 8, [1; 4]);
    assert_eq!(
        slice(&Settings::default(), sheet.clone()).unwrap_err(),
        Error::CellSizeRequired
    );
    let settings = Settings {
        cell_width: 4,
        cell_height: 4,
        padding: 0,
        ..Settings::default()
    };
    assert_eq!(
        slice(&settings, Image::new(8, 8)).unwrap_err(),
        Error::NoFrames
    );
    assert_eq!(slice(&settings, sheet).unwrap().frames.len(), 4);
}

#[test]
fn blits_clip_at_the_edges() {
    let mut atlas = Image::new(4, 4);
    blit(&mut atlas, &square(2, [7; 4]), 0, 0, 2);
    assert_eq!(atlas.pixel(3, 3), [7; 4]);
    blit(&mut atlas, &Image::new(0, 0), 1, 1, 1);
}

#[test]
fn settings_are_checked() {
    assert_eq!(
        pack(&Settings::default(), Vec::new()).unwrap_err(),
        Error::NoFrames
    );
    let bad = |s: Settings| s.validate().unwrap_err().to_string();
    assert_eq!(
        bad(Settings {
            extrude: 3,
            ..Settings::default()
        }),
        "extrude must not exceed padding"
    );
    assert_eq!(
        bad(Settings {
            padding: 65,
            ..Settings::default()
        }),
        "padding must be 0–64"
    );
    assert_eq!(
        bad(Settings {
            max_size: 0,
            ..Settings::default()
        }),
        "max_size must be 1–16384"
    );
    assert_eq!(
        String::from(Error::TooLarge {
            width: 600,
            height: 300,
            max_size: 512
        }),
        "the atlas would be 600 × 300 px, larger than max_size 512"
    );
    assert_eq!(Packing::from_key("pack"), Some(Packing::Pack));
    assert_eq!(Packing::from_key("shelf"), None);
}

#[test]
fn atlases_are_whole_blocks() {
    // One 867 × 5 frame with 1 px padding: 869 × 7, rounded to 872 × 8.
    let settings = Settings {
        padding: 1,
        ..Settings::default()
    };
    let atlas = pack(
        &settings,
        vec![("f".into(), Image::filled(867, 5, [255; 4]))],
    )
    .unwrap();
    assert_eq!(atlas.image.dimensions(), (872, 8));
    let f = &atlas.frames[0];
    // The UVs are made for the stored size, so they hold on the GPU too.
    assert_eq!(
        f.uv(872, 8),
        [1.0 / 872.0, 1.0 / 8.0, 868.0 / 872.0, 6.0 / 8.0]
    );
    // The extra columns and rows stay transparent.
    assert_eq!(atlas.image.pixel(871, 7), [0; 4]);
    // The rounded size counts against max_size.
    let small = Settings {
        max_size: 870,
        ..settings
    };
    assert!(pack(&small, vec![("f".into(), Image::filled(867, 5, [255; 4]))]).is_err());
}
