//! Keep the native frame for resizing, snapping and the Windows system menu.
use egui::{IconData, Vec2, vec2};
use rustlab_storage::WindowPlacement;
use rustlab_ui::Palette;

pub fn configure(options: &mut eframe::NativeOptions) {
    options.viewport.icon = Some(icon(Palette::default()).into());
}

pub fn appearance(
    ctx: &egui::Context,
    #[cfg(windows)] host: &impl raw_window_handle::HasWindowHandle,
    colors: Palette,
) {
    ctx.send_viewport_cmd_to(
        egui::ViewportId::ROOT,
        egui::ViewportCommand::SetTheme(if colors.light {
            egui::SystemTheme::Light
        } else {
            egui::SystemTheme::Dark
        }),
    );
    ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(icon(colors).into())));
    #[cfg(windows)]
    tint_caption(host, colors);
}

#[cfg(windows)]
fn tint_caption(host: &impl raw_window_handle::HasWindowHandle, colors: Palette) {
    use raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
    };

    let Ok(handle) = host.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(window) = handle.as_raw() else {
        return;
    };
    let set = |attribute: i32, value: u32| {
        // SAFETY: the window is borrowed from the live creation context. DWM
        // copies these 32-bit BOOL/COLORREF values during the synchronous call.
        unsafe {
            DwmSetWindowAttribute(
                window.hwnd.get() as *mut _,
                attribute as u32,
                std::ptr::from_ref(&value).cast(),
                size_of_val(&value) as u32,
            ) >= 0
        }
    };
    let color = |c: egui::Color32| u32::from_le_bytes([c.r(), c.g(), c.b(), 0]);
    set(DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(!colors.light));
    // If the OS only supports native light/dark themes, let it pick text contrast.
    if set(DWMWA_CAPTION_COLOR, color(colors.editor)) {
        set(DWMWA_TEXT_COLOR, color(colors.text));
    }
}

/// Window bounds are physical pixels, independent of the learner's text zoom.
/// Ignore minimization, and retain the previous normal bounds when maximized.
pub fn remember(ctx: &egui::Context, placement: &mut WindowPlacement) {
    ctx.input(|input| {
        let viewport = input.viewport();
        if viewport.minimized == Some(true) || viewport.fullscreen == Some(true) {
            return;
        }
        if let Some(maximized) = viewport.maximized {
            placement.maximized = maximized;
        }
        if let Some(rect) = viewport.outer_rect
            && !placement.maximized
            && rect.is_positive()
            && rect.is_finite()
        {
            let pixels = rect * input.pixels_per_point();
            let bounds = [pixels.left(), pixels.top(), pixels.right(), pixels.bottom()]
                .map(|v| v.round() as i32);
            if valid(bounds) {
                placement.bounds = Some(bounds);
            }
        }
    });
}

fn valid([left, top, right, bottom]: [i32; 4]) -> bool {
    (500..=32768).contains(&right.saturating_sub(left))
        && (340..=32768).contains(&bottom.saturating_sub(top))
        && left > -32000
        && top > -32000
}

#[cfg(any(windows, test))]
fn fit(bounds: [i32; 4], work: [i32; 4]) -> Option<[i32; 4]> {
    let [x, y, right, bottom] = bounds;
    let [left, top, max_x, max_y] = work;
    if !valid(bounds) || !valid(work) {
        return None;
    }
    let width = (right - x).min(max_x - left);
    let height = (bottom - y).min(max_y - top);
    // Preserve the native invisible resize border of windows snapped to an edge.
    let x = x.clamp(left - 10, max_x - width + 10);
    let y = y.clamp(top, max_y - height + 10);
    Some([x, y, width, height])
}

#[cfg(windows)]
pub fn restore(cc: &eframe::CreationContext<'_>, placement: WindowPlacement) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{
        Foundation::RECT,
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect},
        UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos},
    };
    if let Some(bounds @ [left, top, right, bottom]) = placement.bounds
        && valid(bounds)
        && let Ok(handle) = cc.window_handle()
        && let RawWindowHandle::Win32(window) = handle.as_raw()
    {
        let rect = RECT {
            left,
            top,
            right,
            bottom,
        };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: the borrowed native window is live for this call. The RECT and
        // correctly sized MONITORINFO remain on our stack. No z-order change.
        unsafe {
            let monitor = MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST);
            if GetMonitorInfoW(monitor, &mut info) != 0 {
                let r = info.rcWork;
                if let Some([x, y, w, h]) = fit(bounds, [r.left, r.top, r.right, r.bottom]) {
                    SetWindowPos(
                        window.hwnd.get() as *mut _,
                        std::ptr::null_mut(),
                        x,
                        y,
                        w,
                        h,
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                }
            }
        }
    }
    if placement.maximized {
        cc.egui_ctx
            .send_viewport_cmd(egui::ViewportCommand::Maximized(true));
    }
}

/// Small-size variant of the sidebar mark, with thicker strokes and a solid
/// centre so the R remains legible at 16 px and against a light taskbar.
fn icon(colors: Palette) -> IconData {
    const SIDE: u32 = 64;
    let pixels = image::RgbaImage::from_fn(SIDE, SIDE, |x, y| {
        let p =
            (vec2(x as f32, y as f32) + Vec2::splat(0.5)) * (2.0 / SIDE as f32) - Vec2::splat(1.0);
        let radius = p.length();
        let sector = std::f32::consts::TAU / 12.0;
        let tooth = (p.angle() / sector).round() * sector;
        let gear = radius >= 0.69
            && (radius <= 0.84
                || (radius <= 1.0 && p.dot(Vec2::angled(tooth).rot90()).abs() <= 0.095));
        let stem = (p.x + 0.29).abs() <= 0.085 && p.y.abs() <= 0.42;
        let bowl = (-0.3..=0.1).contains(&p.x) && ((p.y + 0.14).abs() - 0.2).abs() <= 0.085
            || p.x > 0.1 && ((p - vec2(0.1, -0.14)).length() - 0.2).abs() <= 0.085;
        let leg = (0.0..=0.42).contains(&p.y) && (p.x - 0.85 * p.y).abs() <= 0.105;
        image::Rgba(if gear || stem || bowl || leg {
            colors.accent.to_array()
        } else if radius < 0.69 {
            colors.editor.to_array()
        } else {
            [0; 4]
        })
    });
    IconData {
        rgba: pixels.into_raw(),
        width: SIDE,
        height: SIDE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_negative_desktop_coordinates_and_fits_a_removed_display() {
        let bounds = [-1680, 60, -360, 900];
        assert_eq!(
            fit(bounds, [-1920, 0, 0, 1040]),
            Some([-1680, 60, 1320, 840])
        );
        assert_eq!(fit(bounds, [0, 0, 1280, 800]), Some([-10, 10, 1280, 800]));
        assert_eq!(fit([i32::MIN, 0, i32::MAX, 600], [0, 0, 1280, 800]), None);
        assert_eq!(fit([0, 0, 0, 0], [0, 0, 1280, 800]), None);
    }

    #[test]
    fn native_icon_has_a_transparent_margin_and_contrasting_mark() {
        let mut options = eframe::NativeOptions::default();
        configure(&mut options);
        let icon = options.viewport.icon.unwrap();
        assert_eq!(icon.width, icon.height);
        assert_eq!(icon.rgba.len(), (icon.width * icon.height * 4) as usize);
        assert_eq!(icon.rgba[3], 0);
        let colors = Palette::default();
        for color in [colors.editor, colors.accent] {
            assert!(icon.rgba.as_chunks::<4>().0.contains(&color.to_array()));
        }
    }
}
