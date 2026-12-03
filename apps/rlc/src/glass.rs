//! Presentation-only glass surfaces. The backdrop is a tiny, rate-limited
//! sample of the same checked YUV planes sent to the video renderer.
use egui::{
    epaint::{Mesh, Shadow, Vertex, WHITE_UV},
    pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextureHandle, TextureId,
};
use rlc_core::{ColorMatrix, VideoFrame};
use std::{
    f32::consts::{FRAC_PI_2, TAU},
    time::{Duration, Instant},
};

const BACKDROP_WIDTH: usize = 48;
const BACKDROP_HEIGHT: usize = 28;
const SAMPLE_COUNT: usize = BACKDROP_WIDTH * BACKDROP_HEIGHT;
const REFRESH: Duration = Duration::from_millis(125);

#[derive(Clone, Copy)]
pub struct Material {
    pub radius: f32,
    pub kind: SurfaceKind,
    pub light: bool,
    pub solid: bool,
    pub high_contrast: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SurfaceKind {
    Overlay,
    Reading,
}

#[derive(Default)]
pub struct Backdrop {
    texture: Option<TextureHandle>,
    luma: Vec<u8>,
    last_sample: Option<Instant>,
    generation: u64,
}

impl Backdrop {
    pub fn clear(&mut self) {
        self.texture = None;
        self.luma.clear();
        self.last_sample = None;
    }

    /// Observe after the renderer has validated the frame and accepted upload.
    pub fn observe(&mut self, ctx: &egui::Context, frame: &VideoFrame, enabled: bool) {
        if !enabled {
            return;
        }
        if self.generation == frame.generation
            && self
                .last_sample
                .is_some_and(|last| last.elapsed() < REFRESH)
        {
            return;
        }
        let pixels = frosted_pixels(frame);
        self.luma.clear();
        self.luma.extend(pixels.iter().map(|p| {
            ((u16::from(p.r()) * 54 + u16::from(p.g()) * 183 + u16::from(p.b()) * 19) / 256) as u8
        }));
        let image = egui::ColorImage::new([BACKDROP_WIDTH, BACKDROP_HEIGHT], pixels);
        if let Some(texture) = &mut self.texture {
            // A positional update lets egui-wgpu reuse the fixed-size GPU
            // texture and bind group, even when the whole sample changes.
            texture.set_partial([0, 0], image, egui::TextureOptions::LINEAR);
        } else {
            self.texture =
                Some(ctx.load_texture("video glass backdrop", image, egui::TextureOptions::LINEAR));
        }
        self.generation = frame.generation;
        self.last_sample = Some(Instant::now());
    }

    pub fn paint(&self, painter: &Painter, rect: Rect, video_rect: Rect, style: Material) {
        if !rect.is_positive() {
            return;
        }
        let radius = style.radius.min(rect.width().min(rect.height()) * 0.5);
        let rounding = radius.round() as u8;
        let high_contrast = style.high_contrast;
        let solid = style.solid || high_contrast;
        let (base, top, edge) = match (style.light, high_contrast) {
            (true, true) => (Color32::WHITE, Color32::WHITE, Color32::BLACK),
            (false, true) => (Color32::BLACK, Color32::BLACK, Color32::WHITE),
            (true, false) => (
                Color32::from_rgb(228, 240, 250),
                Color32::from_rgb(248, 252, 255),
                Color32::from_rgb(74, 106, 133),
            ),
            (false, false) => (
                Color32::from_rgb(13, 23, 38),
                Color32::from_rgb(26, 41, 59),
                Color32::from_rgb(184, 224, 250),
            ),
        };
        let reading = style.kind == SurfaceKind::Reading;
        if !high_contrast {
            painter.add(
                Shadow {
                    offset: [0, if reading { 10 } else { 5 }],
                    blur: if reading { 30 } else { 22 },
                    spread: 0,
                    color: Color32::from_black_alpha(if reading { 112 } else { 98 }),
                }
                .as_shape(rect, rounding),
            );
        }

        if solid {
            painter.rect_filled(rect, rounding, base);
        } else {
            let path = rounded_path(rect, radius);
            let mut tint = if reading { 0.99 } else { 0.94 };
            if let Some(texture) = self
                .texture
                .as_ref()
                .filter(|_| video_rect.is_positive() && rect.intersects(video_rect))
            {
                let adaptive = self.adaptive_tint(rect, video_rect, style.light);
                tint = if reading {
                    0.97 + (adaptive - 0.80) * 0.15
                } else {
                    adaptive
                };
                let map_uv = |p: Pos2| {
                    // Bend the backdrop toward the center at the rounded rim.
                    let shift = (rect.center() - p).normalized() * 4.0;
                    let p = p + shift;
                    pos2(
                        (p.x - video_rect.left()) / video_rect.width(),
                        (p.y - video_rect.top()) / video_rect.height(),
                    )
                };
                let backdrop = fan(texture.id(), rect.center(), &path, |point| {
                    (map_uv(point), Color32::WHITE)
                });
                painter
                    .with_clip_rect(video_rect.intersect(painter.clip_rect()))
                    .add(Shape::mesh(backdrop));
            }

            // A directional tint and brighter incident light at the upper rim
            // give the panel depth even over a black matte or audio-only stage.
            let surface = fan(TextureId::default(), rect.center(), &path, |point| {
                let t = (point.y - rect.top()) / rect.height();
                let x = (point.x - rect.left()) / rect.width();
                let incident = (1.0 - t) * (0.80 + (1.0 - x) * 0.20);
                (WHITE_UV, mix(base, top, incident).gamma_multiply(tint))
            });
            painter.add(Shape::mesh(surface));
        }

        let outline = if high_contrast { 1.8 } else { 1.0 };
        let rim = if high_contrast {
            1.0
        } else if solid {
            0.52
        } else {
            0.25
        };
        painter.rect_stroke(
            rect,
            rounding,
            Stroke::new(outline, edge.gamma_multiply(rim)),
            StrokeKind::Inside,
        );
        if !solid && rect.width() > radius * 2.0 {
            let rim = Rect::from_min_max(
                pos2(rect.left() + radius, rect.top() + 1.0),
                pos2(rect.right() - radius, rect.top() + 2.0),
            );
            let mut glint = Mesh::default();
            let center = rim.left() + rim.width() * 0.32;
            for (left, right, ramp) in [
                (rim.left(), center, [0.0, 0.38]),
                (center, rim.right(), [0.38, 0.0]),
            ] {
                let left_light = Color32::WHITE.gamma_multiply(ramp[0]);
                let right_light = Color32::WHITE.gamma_multiply(ramp[1]);
                let offset = glint.vertices.len() as u32;
                for (pos, color) in [
                    (pos2(left, rim.top()), left_light),
                    (pos2(right, rim.top()), right_light),
                    (pos2(right, rim.bottom()), Color32::TRANSPARENT),
                    (pos2(left, rim.bottom()), Color32::TRANSPARENT),
                ] {
                    glint.vertices.push(Vertex {
                        pos,
                        uv: WHITE_UV,
                        color,
                    });
                }
                glint.add_triangle(offset, offset + 1, offset + 2);
                glint.add_triangle(offset, offset + 2, offset + 3);
            }
            painter.add(Shape::mesh(glint));
        }
    }

    fn adaptive_tint(&self, rect: Rect, video_rect: Rect, light: bool) -> f32 {
        let intersection = rect.intersect(video_rect);
        let mut total = 0.0;
        for y in [0.2, 0.5, 0.8] {
            for x in [0.2, 0.5, 0.8] {
                let sample =
                    intersection.min + vec2(x * intersection.width(), y * intersection.height());
                let column = (((sample.x - video_rect.left()) / video_rect.width())
                    * (BACKDROP_WIDTH - 1) as f32) as usize;
                let row = (((sample.y - video_rect.top()) / video_rect.height())
                    * (BACKDROP_HEIGHT - 1) as f32) as usize;
                total += f32::from(self.luma[row * BACKDROP_WIDTH + column]);
            }
        }
        let brightness = total / (255.0 * 9.0);
        // Keep even an extreme pixel within the dark/light text contrast
        // budget. Regional luminance determines the additional tint.
        if light {
            0.80 + 0.10 * (1.0 - brightness)
        } else {
            0.82 + 0.10 * brightness
        }
    }
}

fn frosted_pixels(frame: &VideoFrame) -> Vec<Color32> {
    let (kr, kb) = match frame.matrix {
        ColorMatrix::Bt601 => (0.299, 0.114),
        ColorMatrix::Bt709 => (0.2126, 0.0722),
        ColorMatrix::Bt2020 => (0.2627, 0.0593),
    };
    let kg = 1.0 - kr - kb;
    let (black, y_range, chroma_range) = if frame.full_range {
        (0.0, 255.0, 255.0)
    } else {
        (16.0, 219.0, 224.0)
    };
    let mut sampled = [[0.0; 3]; SAMPLE_COUNT];
    for (index, pixel) in sampled.iter_mut().enumerate() {
        let x = (2 * (index % BACKDROP_WIDTH) + 1) * frame.width as usize / (2 * BACKDROP_WIDTH);
        let y = (2 * (index / BACKDROP_WIDTH) + 1) * frame.height as usize / (2 * BACKDROP_HEIGHT);
        let luminance = (f32::from(frame.planes[0][y * frame.strides[0] + x]) - black) / y_range;
        let u =
            (f32::from(frame.planes[1][(y / 2) * frame.strides[1] + x / 2]) - 128.0) / chroma_range;
        let v =
            (f32::from(frame.planes[2][(y / 2) * frame.strides[2] + x / 2]) - 128.0) / chroma_range;
        *pixel = [
            luminance + 2.0 * (1.0 - kr) * v,
            luminance - 2.0 * (kb * (1.0 - kb) * u + kr * (1.0 - kr) * v) / kg,
            luminance + 2.0 * (1.0 - kb) * u,
        ];
    }
    let horizontal = blur_axis(&sampled, true);
    blur_axis(&horizontal, false)
        .into_iter()
        .map(|rgb| {
            let [r, g, b] = rgb.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8);
            Color32::from_rgb(r, g, b)
        })
        .collect()
}

fn blur_axis(source: &[[f32; 3]; SAMPLE_COUNT], horizontal: bool) -> [[f32; 3]; SAMPLE_COUNT] {
    let mut result = [[0.0; 3]; SAMPLE_COUNT];
    for (index, pixel) in result.iter_mut().enumerate() {
        let x = index % BACKDROP_WIDTH;
        let y = index / BACKDROP_WIDTH;
        for (offset, weight) in [1.0, 4.0, 6.0, 4.0, 1.0].into_iter().enumerate() {
            let offset = offset as isize - 2;
            let sample = if horizontal {
                y * BACKDROP_WIDTH + x.saturating_add_signed(offset).min(BACKDROP_WIDTH - 1)
            } else {
                y.saturating_add_signed(offset).min(BACKDROP_HEIGHT - 1) * BACKDROP_WIDTH + x
            };
            for (value, channel) in pixel.iter_mut().zip(source[sample]) {
                *value += channel * weight / 16.0;
            }
        }
    }
    result
}

fn rounded_path(rect: Rect, radius: f32) -> Vec<Pos2> {
    let centers = [
        pos2(rect.right() - radius, rect.top() + radius),
        pos2(rect.right() - radius, rect.bottom() - radius),
        pos2(rect.left() + radius, rect.bottom() - radius),
        pos2(rect.left() + radius, rect.top() + radius),
    ];
    let mut points = Vec::with_capacity(28);
    for (corner, center) in centers.into_iter().enumerate() {
        for step in 0..=6 {
            let angle = (corner as f32 - 1.0 + step as f32 / 6.0) * FRAC_PI_2;
            points.push(center + vec2(angle.cos(), angle.sin()) * radius);
        }
    }
    points
}

fn fan(
    texture: TextureId,
    center: Pos2,
    path: &[Pos2],
    shade: impl Fn(Pos2) -> (Pos2, Color32),
) -> Mesh {
    let mut mesh = Mesh::with_texture(texture);
    for pos in std::iter::once(center).chain(path.iter().copied()) {
        let (uv, color) = shade(pos);
        mesh.vertices.push(Vertex { pos, uv, color });
    }
    for i in 0..path.len() as u32 {
        mesh.add_triangle(0, i + 1, (i + 1) % path.len() as u32 + 1);
    }
    mesh
}

fn mix(start: Color32, end: Color32, progress: f32) -> Color32 {
    let lerp = |a, b| (f32::from(a) + (f32::from(b) - f32::from(a)) * progress).round() as u8;
    Color32::from_rgb(
        lerp(start.r(), end.r()),
        lerp(start.g(), end.g()),
        lerp(start.b(), end.b()),
    )
}

/// The welcome artwork draws from the bundled RLC play-orbit identity.
pub fn paint_welcome(painter: &Painter, rect: Rect, light: bool, solid: bool) {
    let (base, bloom, teal, blue) = if light {
        (
            Color32::from_rgb(221, 235, 247),
            Color32::from_rgb(184, 224, 246),
            Color32::from_rgb(6, 134, 144),
            Color32::from_rgb(49, 119, 203),
        )
    } else {
        (
            Color32::from_rgb(6, 13, 24),
            Color32::from_rgb(22, 81, 119),
            Color32::from_rgb(71, 221, 203),
            Color32::from_rgb(111, 182, 255),
        )
    };
    painter.rect_filled(rect, 0, base);
    if solid {
        return;
    }

    let wide = rect.width() >= 640.0 && rect.height() >= 340.0;
    let scale = rect.width().min(rect.height());
    let radius = (scale * 0.285).min(252.0);
    let center = pos2(
        rect.left() + rect.width() * if wide { 0.74 } else { 0.94 },
        rect.top() + rect.height() * if wide { 0.51 } else { 0.32 },
    );
    glow(
        painter,
        center,
        vec2(scale * 0.65, scale * 0.59),
        bloom.gamma_multiply(if wide { 0.55 } else { 0.21 }),
    );
    if !wide {
        return;
    }

    // The lens face catches light diagonally, with the brightest reflection
    // contained inside the rim.
    let path: Vec<_> = (0..96)
        .map(|step| {
            let angle = TAU * step as f32 / 96.0;
            center + vec2(angle.cos(), angle.sin()) * radius
        })
        .collect();
    let lens = fan(TextureId::default(), center, &path, |point| {
        let direction = (point - center) / radius;
        let light_angle = ((-direction.x - direction.y) * 0.35 + 0.5).clamp(0.0, 1.0);
        (WHITE_UV, mix(base, bloom, 0.21 + 0.48 * light_angle))
    });
    painter.add(Shape::mesh(lens));
    glow(
        painter,
        center - vec2(radius * 0.27, radius * 0.28),
        vec2(radius * 0.62, radius * 0.54),
        blue.gamma_multiply(if light { 0.11 } else { 0.17 }),
    );
    ring(painter, center, radius + 4.0, 5.0, blue, teal, 0.10);
    ring(painter, center, radius, 1.6, blue, teal, 0.70);
    ring(painter, center, radius - 5.0, 1.0, blue, teal, 0.26);

    let prism = [
        center + vec2(-0.23, -0.36) * radius,
        center + vec2(0.43, 0.0) * radius,
        center + vec2(-0.23, 0.36) * radius,
    ];
    let mut mark = Mesh::default();
    for (point, color) in prism.into_iter().zip([blue, teal, blue]) {
        mark.colored_vertex(point, color.gamma_multiply(if light { 0.66 } else { 0.73 }));
    }
    mark.add_triangle(0, 1, 2);
    painter.add(Shape::mesh(mark));
}

pub fn paint_brand(painter: &Painter, rect: Rect, light: bool) {
    let side = rect.width().min(rect.height());
    let center = rect.center();
    let (fill, stroke, mark) = if light {
        (
            Color32::from_rgb(211, 236, 251),
            Color32::from_rgb(28, 125, 170),
            Color32::from_rgb(15, 46, 74),
        )
    } else {
        (
            Color32::from_rgb(16, 43, 68),
            Color32::from_rgb(101, 222, 225),
            Color32::from_rgb(241, 251, 255),
        )
    };
    painter.rect_filled(rect, (side * 0.25) as u8, fill);
    let orbit = (0..24)
        .map(|step| {
            let angle = 0.70 + (TAU - 1.40) * step as f32 / 23.0;
            center + vec2(angle.cos(), angle.sin()) * side * 0.32
        })
        .collect();
    painter.add(Shape::line(
        orbit,
        Stroke::new((side * 0.055).max(1.0), stroke),
    ));
    painter.add(Shape::convex_polygon(
        [
            center + vec2(-0.085, -0.15) * side,
            center + vec2(0.16, 0.0) * side,
            center + vec2(-0.085, 0.15) * side,
        ]
        .to_vec(),
        mark,
        Stroke::NONE,
    ));
}

fn glow(painter: &Painter, center: Pos2, radius: egui::Vec2, color: Color32) {
    let mut mesh = Mesh::default();
    let rings = [(0.0, 1.0), (0.33, 0.81), (0.66, 0.29), (1.0, 0.0)];
    const SEGMENTS: u32 = 64;
    for (ring, (scale, alpha)) in rings.into_iter().enumerate() {
        for segment in 0..SEGMENTS {
            let angle = TAU * segment as f32 / SEGMENTS as f32;
            let pos = center + vec2(angle.cos() * radius.x, angle.sin() * radius.y) * scale;
            mesh.colored_vertex(pos, color.gamma_multiply(alpha));
            if ring > 0 {
                let first = (ring as u32 - 1) * SEGMENTS;
                let a = first + segment;
                let b = first + (segment + 1) % SEGMENTS;
                mesh.add_triangle(a, b, a + SEGMENTS);
                mesh.add_triangle(b, b + SEGMENTS, a + SEGMENTS);
            }
        }
    }
    painter.add(Shape::mesh(mesh));
}

fn ring(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    width: f32,
    top: Color32,
    bottom: Color32,
    alpha: f32,
) {
    if radius < width {
        return;
    }
    let mut mesh = Mesh::default();
    const SEGMENTS: u32 = 96;
    const BAND_VERTICES: u32 = 4;
    let half_width = width * 0.5;
    let feather = 0.75 / painter.ctx().pixels_per_point();
    for segment in 0..SEGMENTS {
        let angle = TAU * segment as f32 / SEGMENTS as f32;
        let direction = vec2(angle.cos(), angle.sin());
        let color = mix(top, bottom, 0.5 + 0.5 * direction.y)
            .gamma_multiply(alpha * (0.45 + 0.55 * (angle - 0.68).cos().abs()));
        for (offset, color) in [
            (-half_width - feather, Color32::TRANSPARENT),
            (-half_width, color),
            (half_width, color),
            (half_width + feather, Color32::TRANSPARENT),
        ] {
            mesh.colored_vertex(center + direction * (radius + offset), color);
        }
        let first = segment * BAND_VERTICES;
        let next = (first + BAND_VERTICES) % (SEGMENTS * BAND_VERTICES);
        for band in 0..BAND_VERTICES - 1 {
            mesh.add_triangle(first + band, first + band + 1, next + band);
            mesh.add_triangle(first + band + 1, next + band, next + band + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backdrop_respects_odd_planar_dimensions_and_row_padding() {
        let frame = VideoFrame {
            width: 3,
            height: 3,
            planes: [
                vec![235, 235, 235, 16, 235, 235, 235, 16, 235, 235, 235],
                vec![128, 128, 16, 128, 128],
                vec![128, 128, 16, 128, 128],
            ],
            strides: [4, 3, 3],
            pts_us: 0,
            generation: 0,
            full_range: false,
            matrix: ColorMatrix::Bt709,
            aspect: 1.0,
        };
        frame.validate(8192).unwrap();
        let pixels = frosted_pixels(&frame);
        assert_eq!(pixels.len(), SAMPLE_COUNT);
        assert!(pixels.into_iter().all(|p| p == Color32::WHITE));
    }

    #[test]
    fn bright_or_dark_backdrops_strengthen_opposite_materials() {
        let video = Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0));
        let panel = Rect::from_min_max(pos2(15.0, 30.0), pos2(85.0, 70.0));
        let mut backdrop = Backdrop {
            luma: vec![0; SAMPLE_COUNT],
            ..Backdrop::default()
        };
        let (dark_mode, light_mode) = (
            backdrop.adaptive_tint(panel, video, false),
            backdrop.adaptive_tint(panel, video, true),
        );
        backdrop.luma.fill(255);

        assert!(backdrop.adaptive_tint(panel, video, false) > dark_mode);
        assert!(backdrop.adaptive_tint(panel, video, true) < light_mode);
    }
}
