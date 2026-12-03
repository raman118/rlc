use egui::{vec2, Color32, Painter, Pos2, Rect, Shape, Stroke};

#[derive(Clone, Copy)]
pub enum Icon {
    Open,
    Play,
    Pause,
    Replay,
    Back,
    Ahead,
    Audio,
    Muted,
    Headphones,
    Subtitles,
    Fullscreen,
    Windowed,
    Playlist,
    Settings,
    Close,
    Chevron,
}

impl Icon {
    pub fn paint(self, painter: &Painter, center: Pos2, color: Color32) {
        let stroke = Stroke::new(1.6, color);
        let p = |x, y| center + vec2(x, y);
        let line = |points: &[(f32, f32)]| {
            painter.add(Shape::line(
                points.iter().map(|&(x, y)| p(x, y)).collect(),
                stroke,
            ));
        };
        let triangle = |points: [(f32, f32); 3]| {
            painter.add(Shape::convex_polygon(
                points.map(|(x, y)| p(x, y)).to_vec(),
                color,
                Stroke::NONE,
            ));
        };
        let box_outline = |left, top, right, bottom| {
            painter.rect_stroke(
                Rect::from_min_max(p(left, top), p(right, bottom)),
                2.0,
                stroke,
                egui::StrokeKind::Inside,
            );
        };
        match self {
            Self::Open => {
                line(&[
                    (-9., 6.),
                    (-9., -6.),
                    (-2., -6.),
                    (0., -3.),
                    (8., -3.),
                    (8., -1.),
                ]);
                line(&[(-9., 6.), (-6., -1.), (10., -1.), (7., 6.), (-9., 6.)]);
            }
            Self::Play => triangle([(-4., -7.), (7., 0.), (-4., 7.)]),
            Self::Pause => {
                for x in [-3.5, 3.5] {
                    painter.rect_filled(
                        Rect::from_center_size(p(x, 0.), vec2(3.4, 13.)),
                        1.,
                        color,
                    );
                }
            }
            Self::Replay | Self::Back | Self::Ahead => {
                let direction = if matches!(self, Self::Ahead) { -1. } else { 1. };
                let mut points = Vec::with_capacity(22);
                for step in 0..22 {
                    let radians = (-0.76 + step as f32 * 0.137) * std::f32::consts::PI;
                    points.push(p(direction * radians.cos() * 6.4, radians.sin() * 6.4));
                }
                painter.add(Shape::line(points, stroke));
                line(&[
                    (-8. * direction, -7.4),
                    (-7.4 * direction, -3.6),
                    (-3.5 * direction, -3.6),
                ]);
                if matches!(self, Self::Replay) {
                    triangle([(-1.8, -2.7), (3.0, 0.0), (-1.8, 2.7)]);
                } else {
                    painter.text(
                        center,
                        egui::Align2::CENTER_CENTER,
                        "5",
                        egui::FontId::proportional(9.),
                        color,
                    );
                }
            }
            Self::Audio | Self::Muted => {
                line(&[
                    (-8., -2.),
                    (-5., -2.),
                    (0., -6.),
                    (0., 6.),
                    (-5., 2.),
                    (-8., 2.),
                    (-8., -2.),
                ]);
                if matches!(self, Self::Muted) {
                    line(&[(3.5, -2.5), (8.5, 2.5)]);
                    line(&[(3.5, 2.5), (8.5, -2.5)]);
                } else {
                    line(&[(3., -3.), (5., 0.), (3., 3.)]);
                    line(&[(6., -5.), (9., 0.), (6., 5.)]);
                }
            }
            Self::Headphones => {
                line(&[
                    (-7.5, 2.),
                    (-7.5, -1.),
                    (-6.5, -4.),
                    (-4., -6.5),
                    (0., -7.5),
                    (4., -6.5),
                    (6.5, -4.),
                    (7.5, -1.),
                    (7.5, 2.),
                ]);
                box_outline(-8., 0., -4., 7.);
                box_outline(4., 0., 8., 7.);
            }
            Self::Subtitles => {
                box_outline(-9., -6.5, 9., 6.5);
                line(&[(-5.5, 0.0), (-1.0, 0.0)]);
                line(&[(1.0, 0.0), (5.5, 0.0)]);
                line(&[(-5.5, 3.0), (3., 3.0)]);
            }
            Self::Fullscreen | Self::Windowed => {
                for x in [-1., 1.] {
                    for y in [-1., 1.] {
                        let (edge, inner) = if matches!(self, Self::Fullscreen) {
                            (7., 3.)
                        } else {
                            (3., 7.)
                        };
                        line(&[
                            (x * inner, y * edge),
                            (x * edge, y * edge),
                            (x * edge, y * inner),
                        ]);
                    }
                }
            }
            Self::Playlist => {
                box_outline(-9., -6.5, 9., 6.5);
                line(&[(2.5, -6.), (2.5, 6.)]);
                line(&[(5.5, -2.), (7., -2.)]);
                line(&[(5.5, 2.), (7., 2.)]);
            }
            Self::Settings => {
                for (y, x) in [(-5., -2.), (0., 3.), (5., -3.)] {
                    line(&[(-8., y), (x - 2., y)]);
                    line(&[(x + 2., y), (8., y)]);
                    painter.circle_stroke(p(x, y), 2., Stroke::new(1.3, color));
                }
            }
            Self::Chevron => line(&[(-2.5, -1.), (0., 1.5), (2.5, -1.)]),
            Self::Close => {
                line(&[(-5., -5.), (5., 5.)]);
                line(&[(-5., 5.), (5., -5.)]);
            }
        }
    }
}
