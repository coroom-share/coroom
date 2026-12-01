use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, HBITMAP, HDC, ReleaseDC,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CURSOR_SHOWING, CURSORINFO, GetCursorInfo, GetIconInfo, HCURSOR, HICON, ICONINFO,
};

use crate::{CURSOR_MAX_SIDE, CursorShape, CursorState};

pub(super) fn cursor_state(origin: (i32, i32)) -> Option<(CursorState, HCURSOR)> {
    let mut info = CURSORINFO {
        cbSize: std::mem::size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetCursorInfo(&mut info) }.ok()?;
    let state = CursorState {
        x: info.ptScreenPos.x - origin.0,
        y: info.ptScreenPos.y - origin.1,
        visible: info.flags.0 & CURSOR_SHOWING.0 != 0,
        shape_id: info.hCursor.0 as usize as u64,
    };
    Some((state, info.hCursor))
}

fn bitmap_size(bitmap: HBITMAP) -> Option<(u32, u32)> {
    let mut info = BITMAP::default();
    let written = unsafe {
        GetObjectW(
            bitmap.into(),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut info as *mut BITMAP as *mut std::ffi::c_void),
        )
    };
    let width = u32::try_from(info.bmWidth).ok()?;
    let height = u32::try_from(info.bmHeight).ok()?;
    (written > 0 && width > 0 && height > 0).then_some((width, height))
}

fn read_bits(hdc: HDC, bitmap: HBITMAP, width: u32, height: u32) -> Option<Vec<u8>> {
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: i32::try_from(width).ok()?,
            biHeight: -i32::try_from(height).ok()?,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    let lines = unsafe {
        GetDIBits(
            hdc,
            bitmap,
            0,
            height,
            Some(pixels.as_mut_ptr() as *mut std::ffi::c_void),
            &mut info,
            DIB_RGB_COLORS,
        )
    };
    (lines == i32::try_from(height).ok()?).then_some(pixels)
}

fn monochrome(hdc: HDC, icon: &ICONINFO, mask_w: u32, mask_h: u32) -> Option<(u32, u32, Vec<u8>)> {
    let height = mask_h / 2;
    let masks = read_bits(hdc, icon.hbmMask, mask_w, mask_h)?;
    let (and, xor) = masks.split_at(mask_w as usize * height as usize * 4);
    let mut out = vec![0u8; and.len()];
    let pairs = and.as_chunks::<4>().0.iter().zip(xor.as_chunks::<4>().0);
    for (px, (a, x)) in out.as_chunks_mut::<4>().0.iter_mut().zip(pairs) {
        *px = match (a[0] != 0, x[0] != 0) {
            (false, false) => [0, 0, 0, 255],
            (false, true) => [255, 255, 255, 255],
            (true, false) => [0, 0, 0, 0],
            (true, true) => [128, 128, 128, 255],
        };
    }
    Some((mask_w, height, out))
}

fn color(hdc: HDC, icon: &ICONINFO, mask_w: u32, mask_h: u32) -> Option<(u32, u32, Vec<u8>)> {
    let (width, height) = bitmap_size(icon.hbmColor)?;
    let mut color = read_bits(hdc, icon.hbmColor, width, height)?;
    if color.as_chunks::<4>().0.iter().all(|px| px[3] == 0) {
        let mask = read_bits(hdc, icon.hbmMask, mask_w, mask_h)?;
        for (px, m) in color
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(mask.as_chunks::<4>().0)
        {
            px[3] = if m[0] != 0 { 0 } else { 255 };
        }
    }
    Some((width, height, color))
}

fn shape(hdc: HDC, icon: &ICONINFO, shape_id: u64) -> Option<CursorShape> {
    let (mask_w, mask_h) = bitmap_size(icon.hbmMask)?;
    let (width, height, mut bgra) = if icon.hbmColor.is_invalid() {
        monochrome(hdc, icon, mask_w, mask_h)?
    } else {
        color(hdc, icon, mask_w, mask_h)?
    };
    for px in bgra.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    let (w, h) = (width.min(CURSOR_MAX_SIDE), height.min(CURSOR_MAX_SIDE));
    let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
    for row in bgra.chunks_exact(width as usize * 4).take(h as usize) {
        rgba.extend_from_slice(&row[..w as usize * 4]);
    }
    Some(CursorShape {
        shape_id,
        width: w,
        height: h,
        hotspot_x: icon.xHotspot.min(w - 1),
        hotspot_y: icon.yHotspot.min(h - 1),
        rgba,
    })
}

pub(super) fn cursor_shape(cursor: HCURSOR, shape_id: u64) -> Option<CursorShape> {
    let mut icon = ICONINFO::default();
    unsafe { GetIconInfo(HICON::from(cursor), &mut icon) }.ok()?;
    let hdc = unsafe { GetDC(None) };
    let shape = shape(hdc, &icon, shape_id);
    unsafe {
        ReleaseDC(None, hdc);
        if !icon.hbmColor.is_invalid() {
            let _ = DeleteObject(icon.hbmColor.into());
        }
        if !icon.hbmMask.is_invalid() {
            let _ = DeleteObject(icon.hbmMask.into());
        }
    }
    shape.filter(CursorShape::is_valid)
}
