use super::*;

pub fn game_frame(frame_id: u64, width: u32, height: u32) -> PresentFrame {
    let (w, h) = (width as usize, height as usize);
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    let mut y = vec![0u8; w * h];
    let mut u = vec![0u8; cw * ch];
    let mut v = vec![0u8; cw * ch];
    let pixel = |px: usize, py: usize| -> (f32, f32, f32) {
        let fx = px as f32 / w as f32;
        let fy = py as f32 / h as f32;
        let hill = 0.62 + 0.06 * (fx * 9.0).sin() + 0.03 * (fx * 23.0 + 1.3).sin();
        let far = 0.55 + 0.05 * (fx * 5.0 + 2.0).sin();
        let (sx, sy) = (fx - 0.72, (fy - 0.28) * h as f32 / w as f32);
        let sun = (sx * sx + sy * sy).sqrt();
        if fy > hill {
            let shade = 1.0 - (fy - hill) * 0.9;
            (0.20 * shade, 0.52 * shade, 0.24 * shade)
        } else if fy > far {
            (0.33, 0.47, 0.55)
        } else if sun < 0.06 {
            (1.0, 0.86, 0.45)
        } else {
            let t = fy / far;
            let glow = (0.25 - sun).max(0.0) * 1.6;
            (
                0.32 + 0.45 * t + glow,
                0.52 + 0.30 * t + glow * 0.7,
                0.86 - 0.10 * t + glow * 0.2,
            )
        }
    };
    let luma = |(r, g, b): (f32, f32, f32)| 16.0 + 46.559 * r + 156.629 * g + 15.812 * b;
    for py in 0..h {
        for px in 0..w {
            y[py * w + px] = luma(pixel(px, py)).clamp(16.0, 235.0) as u8;
        }
    }
    for cy in 0..ch {
        for cx in 0..cw {
            let (r, g, b) = pixel((cx * 2).min(w - 1), (cy * 2).min(h - 1));
            let (r, g, b) = (r.min(1.0), g.min(1.0), b.min(1.0));
            u[cy * cw + cx] =
                (128.0 - 25.664 * r - 86.336 * g + 112.0 * b).clamp(16.0, 240.0) as u8;
            v[cy * cw + cx] =
                (128.0 + 112.0 * r - 101.730 * g - 10.270 * b).clamp(16.0, 240.0) as u8;
        }
    }
    PresentFrame {
        frame_id,
        width,
        height,
        image: PresentImage::I420 {
            y,
            u,
            v,
            y_stride: width,
            uv_stride: cw as u32,
        },
        color: coroom_render::ColorInfo::SDR,
    }
}

pub(crate) fn cursor() -> CursorOverlay {
    CursorOverlay {
        x: 820,
        y: 430,
        visible: true,
    }
}

pub(crate) fn cursor_image() -> Arc<CursorImage> {
    let (width, height) = (12u32, 18u32);
    let mut rgba = vec![0u8; (width * height * 4) as usize];
    for py in 0..height {
        for px in 0..width {
            let inside = px <= py && px + py / 2 < 13;
            if !inside {
                continue;
            }
            let edge = px == 0 || px == py || px + py / 2 >= 12 || py == height - 1;
            let value = if edge { 0 } else { 255 };
            let at = ((py * width + px) * 4) as usize;
            rgba[at..at + 4].copy_from_slice(&[value, value, value, 255]);
        }
    }
    Arc::new(CursorImage {
        id: 1,
        width,
        height,
        hotspot_x: 0,
        hotspot_y: 0,
        rgba,
    })
}
