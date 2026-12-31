use gpui::{Bounds, Hsla, canvas, fill, hsla, point, prelude::*, px, rgb, size};
use std::time::Instant;

const CELULA: f32 = 64.0; // grid square size in px
const DURATA_MS: f64 = 1400.0; // duration of one impulse in ms
const COADA: f32 = 220.0; // length of the impulse tail in px

/// Renders the animated FacturaFlow grid + glowing light impulse background
/// natively on the GPU using GPUI's `canvas` + `paint_quad`.
pub fn render_grid_background(start_time: Instant, dark: bool) -> gpui::AnyElement {
    let base_bg: Hsla = if dark {
        rgb(0x0c1424).into()
    } else {
        rgb(0xf5f7fb).into()
    };
    let grid_col: Hsla = if dark {
        rgb(0x1c2a45).into()
    } else {
        rgb(0xe2e8f0).into()
    };
    // Pulse core & glow colors (from #2E6BEA -> #7AA7FF in dark mode)
    let (glow_h, glow_s, glow_l) = if dark {
        (220.0 / 360.0, 0.82, 0.55)
    } else {
        (221.0 / 360.0, 0.83, 0.53)
    };
    let (head_h, head_s, head_l) = if dark {
        (220.0 / 360.0, 1.0, 0.74)
    } else {
        (217.0 / 360.0, 0.91, 0.60)
    };

    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _, window, _cx| {
            let ox: f32 = bounds.origin.x.into();
            let oy: f32 = bounds.origin.y.into();
            let w: f32 = bounds.size.width.into();
            let h: f32 = bounds.size.height.into();
            if w <= 1.0 || h <= 1.0 {
                return;
            }

            // 1. Base background fill
            window.paint_quad(fill(bounds, base_bg));

            // 2. 64px grid lines
            let mut x = 0.0f32;
            while x <= w {
                window.paint_quad(fill(
                    Bounds::new(point(px(ox + x), px(oy)), size(px(1.0), px(h))),
                    grid_col,
                ));
                x += CELULA;
            }
            let mut y = 0.0f32;
            while y <= h {
                window.paint_quad(fill(
                    Bounds::new(point(px(ox), px(oy + y)), size(px(w), px(1.0))),
                    grid_col,
                ));
                y += CELULA;
            }

            // 3. Animated glowing impulse traveling along grid lines
            let t = start_time.elapsed().as_secs_f64() * 1000.0;
            let pas = (t / DURATA_MS).floor() as u64;
            let p = ((t % DURATA_MS) / DURATA_MS) as f32;
            let tur = pas / 2;
            let vertical = pas.is_multiple_of(2);

            let col = ((w - 1.0).max(0.0) / CELULA).floor() as u64;
            let rand = ((h - 1.0).max(0.0) / CELULA).floor() as u64;
            let count = if vertical { col } else { rand };
            let poz = (count - (tur % (count + 1))) as f32 * CELULA;
            let lungime = if vertical { h } else { w };
            let cap = p * (lungime + COADA);
            let start_pos = cap - COADA;

            // Draw smooth gradient tail (28 segments) + outer soft glow simulating shadowBlur
            const STEPS: usize = 28;
            let seg_len = COADA / STEPS as f32;
            for i in 0..STEPS {
                let frac = (i as f32 + 0.5) / STEPS as f32; // 0.0 (tail) -> 1.0 (head)
                let seg_start = start_pos + (i as f32) * seg_len;
                let seg_end = seg_start + seg_len + 0.5;
                if seg_end < 0.0 || seg_start > lungime {
                    continue;
                }
                let s0 = seg_start.max(0.0);
                let s1 = seg_end.min(lungime);
                let len = (s1 - s0).max(0.0);
                if len <= 0.0 {
                    continue;
                }

                // Soft outer glow (simulates shadowColor: #2E6BEA, shadowBlur: 12)
                let glow_alpha = frac * frac * if dark { 0.22 } else { 0.14 };
                let glow_color = hsla(glow_h, glow_s, glow_l, glow_alpha);
                let glow_bounds = if vertical {
                    Bounds::new(
                        point(px(ox + poz - 4.0), px(oy + s0)),
                        size(px(9.0), px(len)),
                    )
                } else {
                    Bounds::new(
                        point(px(ox + s0), px(oy + poz - 4.0)),
                        size(px(len), px(9.0)),
                    )
                };
                window.paint_quad(fill(glow_bounds, glow_color));

                // Crisp 2px core impulse ramping from transparent #2E6BEA to bright #7AA7FF
                let core_alpha = frac * if dark { 0.95 } else { 0.80 };
                let core_l = glow_l + (head_l - glow_l) * frac;
                let core_s = glow_s + (head_s - glow_s) * frac;
                let core_color = hsla(head_h, core_s, core_l, core_alpha);
                let core_bounds = if vertical {
                    Bounds::new(
                        point(px(ox + poz - 0.5), px(oy + s0)),
                        size(px(2.0), px(len)),
                    )
                } else {
                    Bounds::new(
                        point(px(ox + s0), px(oy + poz - 0.5)),
                        size(px(len), px(2.0)),
                    )
                };
                window.paint_quad(fill(core_bounds, core_color));
            }

            window.request_animation_frame();
        },
    )
    .absolute()
    .inset_0()
    .size_full()
    .into_any_element()
}
