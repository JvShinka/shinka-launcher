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

/// Drawn by code, so no picture of any game or person is shipped.
pub fn bundled() -> Image {
    let (w, h) = (1280u32, 720u32);
    let mut out = Image::new(w, h);
    for (i, pixel) in out.rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i as u32 % w) as f32 / w as f32, (i as u32 / w) as f32 / h as f32);
        let glow = (1.0 - ((x - 0.72).powi(2) + (y - 0.35).powi(2)).sqrt() * 1.6).max(0.0).powi(2);
        let base = 1.0 - y * 0.6;
        pixel.copy_from_slice(&[
            (10.0 * base + 20.0 * glow) as u8,
            (22.0 * base + 120.0 * glow) as u8,
            (28.0 * base + 90.0 * glow) as u8,
            255,
        ]);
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
