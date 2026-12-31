//! The picture on the home page: the drawn one, or a file the user chose. Decoded by Windows.
use anyhow::{Context, Result, ensure};
use larp_ui::raster::Image;
use std::{fs, path::Path};
use windows::Win32::{Graphics::Imaging::*, System::Com::*};

const MAX_BYTES: u64 = 40 << 20;

pub fn load(path: &Path) -> Result<Image> {
    let size = fs::metadata(path).with_context(|| format!("{} não pôde ser lido", path.display()))?.len();
    ensure!(size <= MAX_BYTES, "A imagem passa de 40 MB");
    decode(&fs::read(path)?).with_context(|| format!("{} não é uma imagem que o Windows consiga abrir", path.display()))
}

/// A capa.jpg left beside the program, or a scene drawn by code. No picture of any game or person is shipped.
pub fn bundled() -> Image {
    std::env::current_exe().ok().and_then(|e| load(&e.parent()?.join("capa.jpg")).ok()).unwrap_or_else(drawn)
}

/// An original evening by the sea: sky, sun, a skyline and its light on the water.
fn drawn() -> Image {
    const HORIZON: f32 = 0.56;
    let (w, h) = (1280u32, 720u32);
    let mut out = Image::new(w, h);
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| {
        let t = t.clamp(0.0, 1.0);
        [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
    };
    // A fixed scatter, so the picture is the same every time.
    let noise = |n: u32| (n.wrapping_mul(2_654_435_761) >> 16) as f32 / 65_535.0;
    for (i, pixel) in out.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (px, py) = (i as u32 % w, i as u32 / w);
        let (x, y) = (px as f32 / w as f32, py as f32 / h as f32);
        let sky = |y: f32| {
            let t = y / HORIZON;
            if t < 0.55 { mix([14.0, 18.0, 52.0], [92.0, 40.0, 110.0], t / 0.55) } else { mix([92.0, 40.0, 110.0], [255.0, 128.0, 92.0], (t - 0.55) / 0.45) }
        };
        let (dx, dy) = ((x - 0.68) * w as f32, (y - 0.40) * h as f32);
        let far = (dx * dx + dy * dy).sqrt();
        let mut color = sky(y.min(HORIZON));
        if y < HORIZON {
            color = mix(color, [255.0, 176.0, 110.0], (1.0 - far / 420.0).max(0.0).powi(2));
            // The sun, cut by thin bands in its lower half.
            if far < 120.0 && !(dy > 0.0 && (dy as u32) % 22 < 3 + (dy as u32) / 22) {
                color = mix([255.0, 236.0, 150.0], [255.0, 82.0, 130.0], (dy + 120.0) / 240.0);
            }
            // Buildings, with a few lit windows.
            let block = px / 38;
            let tall = 0.04 + noise(block) * 0.13 + if block % 7 == 3 { 0.07 } else { 0.0 };
            if y > HORIZON - tall && px % 38 > 2 {
                let lit = px % 9 < 3 && py % 13 < 4 && noise(px / 9 + py / 13 * 977) > 0.78;
                color = if lit { [255.0, 204.0, 128.0] } else { [18.0, 14.0, 38.0] };
            }
        } else {
            let depth = (y - HORIZON) / (1.0 - HORIZON);
            color = mix(sky(HORIZON - depth * HORIZON * 0.9), [6.0, 10.0, 24.0], 0.45 + depth * 0.55);
            // The sun's path on the water, broken into ripples.
            let ripple = noise(py / 4 * 131 + px / (24 + (depth * 60.0) as u32));
            if dx.abs() < 70.0 + depth * 190.0 && py % 8 < 3 && ripple > 0.38 {
                color = mix(color, [255.0, 150.0, 110.0], (1.0 - depth) * 0.85);
            }
        }
        pixel.copy_from_slice(&[color[0] as u8, color[1] as u8, color[2] as u8, 255]);
    }
    out
}

fn decode(bytes: &[u8]) -> Result<Image> {
    unsafe {
        // Harmless when the thread already uses COM.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromMemory(bytes)?;
        let decoder = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let rgba = factory.CreateFormatConverter()?;
        rgba.Initialize(&decoder.GetFrame(0)?, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let (mut w, mut h) = (0, 0);
        rgba.GetSize(&mut w, &mut h)?;
        ensure!((64..=8192).contains(&w) && (64..=8192).contains(&h), "Tamanho fora de 64 a 8192 pixels");
        let mut out = Image::new(w, h);
        rgba.CopyPixels(std::ptr::null(), w * 4, &mut out.rgba)?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_picture_opens_and_a_wrong_file_is_refused() {
        let cover = bundled();
        assert!(cover.width >= 1200 && cover.height >= 500);
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("nota.png");
        fs::write(&file, "texto").unwrap();
        assert!(load(&file).is_err());
    }
}
