use image::{GenericImageView, Rgba};

pub struct AsciiArtImage {
    pub frame_rows: Vec<String>
}

pub fn get_ascii_art_from_url(url: &str, height: u32) -> Result<AsciiArtImage, Box<dyn std::error::Error>> {
    let image_bytes = get_image_bytes(url)?;
    let image = image::load_from_memory(&image_bytes)?;

    let width = (image.width() as f32 / image.height() as f32 * height as f32 * 2.0) as u32;
    let image = image.resize(width, height * 2, image::imageops::FilterType::Triangle);

    let mut rows = Vec::new();

    for y in (0..image.height()).step_by(2) {
        let mut current_frame_row = String::new();

        for x in 0..image.width() {
            let top = image.get_pixel(x, y);
            let bottom = if y + 1 < image.height() { image.get_pixel(x, y + 1) } else { Rgba([0, 0, 0, 0]) };

            current_frame_row.push_str(&format!("\x1b[38;2;{};{};{}m\x1b[48;2;{};{};{}m▀", top.0[0], top.0[1], top.0[2], bottom.0[0], bottom.0[1], bottom.0[2]));
        }

        current_frame_row.push_str("\x1b[0m");
        rows.push(current_frame_row);
    }

    return Ok(AsciiArtImage { frame_rows: rows });
}

fn get_image_bytes(url: &str) -> Result<bytes::Bytes, reqwest::Error> {
    reqwest::blocking::get(url)?.bytes()
}