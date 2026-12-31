use crate::region::Region;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS,
    DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY, SelectObject, BitBlt,
};

pub struct Frame {
    pub width: i32,
    pub height: i32,
    pub bgra: Vec<u8>,
}

pub fn grab(region: Region) -> Option<Frame> {
    if !region.is_valid() {
        return None;
    }

    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }

        let mem = CreateCompatibleDC(Some(screen));
        if mem.is_invalid() {
            ReleaseDC(None, screen);
            return None;
        }

        let bitmap = CreateCompatibleBitmap(screen, region.width, region.height);
        if bitmap.is_invalid() {
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
            return None;
        }

        let old = SelectObject(mem, bitmap.into());
        let blit_ok = BitBlt(
            mem,
            0,
            0,
            region.width,
            region.height,
            Some(screen),
            region.left,
            region.top,
            SRCCOPY,
        )
        .is_ok();

        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: region.width,
                biHeight: -region.height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bgra = vec![0u8; (region.width * region.height * 4) as usize];
        let copied = if blit_ok {
            GetDIBits(
                mem,
                bitmap,
                0,
                region.height as u32,
                Some(bgra.as_mut_ptr() as *mut _),
                &mut info,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };

        SelectObject(mem, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);

        if copied == 0 {
            None
        } else {
            Some(Frame {
                width: region.width,
                height: region.height,
                bgra,
            })
        }
    }
}

pub fn gray_half(frame: &Frame) -> (usize, usize, Vec<f32>) {
    let src_w = frame.width.max(0) as usize;
    let src_h = frame.height.max(0) as usize;
    let width = src_w / 2;
    let height = src_h / 2;
    let mut gray = vec![0f32; width * height];

    for y in 0..height {
        for x in 0..width {
            let sx = x * 2;
            let sy = y * 2;
            let idx = (sy * src_w + sx) * 4;
            let b = frame.bgra[idx] as f32;
            let g = frame.bgra[idx + 1] as f32;
            let r = frame.bgra[idx + 2] as f32;
            gray[y * width + x] = 0.114 * b + 0.587 * g + 0.299 * r;
        }
    }

    (width, height, gray)
}

pub fn mean_abs_diff(prev: &[f32], current: &[f32], width: usize, height: usize, prev_w: usize, prev_h: usize) -> f32 {
    let h = height.min(prev_h);
    let w = width.min(prev_w);
    if h == 0 || w == 0 {
        return 0.0;
    }

    let mut sum = 0.0f32;
    for y in 0..h {
        for x in 0..w {
            let a = prev[y * prev_w + x];
            let b = current[y * width + x];
            sum += (a - b).abs();
        }
    }
    sum / (h * w) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gray_and_diff() {
        let frame = Frame {
            width: 2,
            height: 2,
            bgra: vec![
                0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 255,
            ],
        };
        let (w, h, gray) = gray_half(&frame);
        assert_eq!((w, h), (1, 1));
        assert!((gray[0] - 0.299 * 255.0).abs() < 0.01);

        let other = vec![gray[0] + 10.0];
        let diff = mean_abs_diff(&gray, &other, 1, 1, 1, 1);
        assert!((diff - 10.0).abs() < 0.01);
    }
}
