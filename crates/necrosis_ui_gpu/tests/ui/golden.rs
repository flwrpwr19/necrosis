use std::{fs::File, io::BufWriter, path::Path};

/// Allow small rounding differences between Metal and Vulkan.
const CHANNEL_TOLERANCE: u8 = 3;

pub fn check(name: &str, width: u32, height: u32, actual: &[u8]) {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ui");
    let path = directory.join(format!("{name}.png"));
    if std::env::var_os("NECROSIS_UPDATE_UI_GOLDENS").is_some() {
        let mut encoder =
            png::Encoder::new(BufWriter::new(File::create(&path).unwrap()), width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(actual)
            .unwrap();
        return;
    }

    let file = File::open(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut bytes = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut bytes).unwrap();
    assert_eq!(
        (info.width, info.height),
        (width, height),
        "{name}: dimensions"
    );
    assert_eq!(
        info.color_type,
        png::ColorType::Rgba,
        "{name}: pixel format"
    );
    assert_eq!(
        info.bit_depth,
        png::BitDepth::Eight,
        "{name}: bits per channel"
    );
    let expected = &bytes[..info.buffer_size()];
    assert_eq!(actual.len(), expected.len(), "{name}: byte count");
    if let Some((offset, (&observed, &reference))) = actual
        .iter()
        .zip(expected)
        .enumerate()
        .find(|(_, (observed, reference))| observed.abs_diff(**reference) > CHANNEL_TOLERANCE)
    {
        let width = width as usize;
        let x = offset / 4 % width;
        let y = offset / 4 / width;
        let channel = ['R', 'G', 'B', 'A'][offset % 4];
        panic!("{name}: pixel ({x}, {y}) channel {channel} was {observed}, expected {reference} ± {CHANNEL_TOLERANCE}");
    }
}
