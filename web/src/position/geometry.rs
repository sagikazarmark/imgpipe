//! Draft coordinates are integer-valued source pixels. Use floating point for
//! intermediate calculations so snapping and ratio constraints round only once.
use imgpipe::{Step, steps::Length};

pub type Rect = [f64; 4];

fn pixels(length: Length, total: f64) -> f64 {
    match length {
        Length::Percent(p) => (total * p as f64 / 100.).round(),
        Length::Px(px) => px as f64,
    }
}

pub struct Selection {
    pub rect: Rect,
    pub percent: [bool; 4],
    /// Tight glyph bounds relative to this selection, for CSS-only movement.
    pub layer: Option<Rect>,
}

pub struct Draft {
    pub step: Step,
    pub size: [f64; 2],
    pub boxes: Vec<Selection>,
    pub active: usize,
    pub guides: [Option<u8>; 2],
    pub fixed: bool,
    aspect: Option<f64>,
}

impl Draft {
    pub fn new(step: Step, width: u32, height: u32) -> Self {
        let size = [width as f64, height as f64];
        let selection = |mut rect: Rect, percent| {
            for i in 0..2 {
                rect[i] = rect[i].round().clamp(0., size[i] - 1.);
                rect[i + 2] = rect[i + 2].round().clamp(1., size[i] - rect[i]);
            }
            Selection {
                rect,
                percent,
                layer: None,
            }
        };
        let boxes = match &step {
            Step::Crop(c) => {
                let rect = c
                    .resolve(width, height)
                    .map(|r| r.map(f64::from))
                    .unwrap_or_else(|_| std::array::from_fn(|i| pixels(c.rect[i], size[i % 2])));
                vec![selection(
                    rect,
                    c.rect.map(|l| matches!(l, Length::Percent(_))),
                )]
            }
            Step::Text(t) => t
                .boxes
                .iter()
                .map(|b| {
                    selection(
                        std::array::from_fn(|i| b.rect[i] as f64 * size[i % 2]),
                        [false; 4],
                    )
                })
                .collect(),
            _ => unreachable!("only crop and text steps have selections"),
        };
        Self {
            step,
            size,
            boxes,
            active: 0,
            guides: [None; 2],
            fixed: false,
            aspect: None,
        }
    }

    pub fn selected(&self) -> &Selection {
        &self.boxes[self.active]
    }

    pub fn value(&self, i: usize) -> f64 {
        let value = self.selected().rect[i];
        if self.selected().percent[i] {
            percent(value, self.size[i % 2])
        } else {
            value
        }
    }

    pub fn unit(&mut self, i: usize, percent: bool) {
        self.boxes[self.active].percent[i] = percent;
        self.update(self.selected().rect);
    }

    fn update(&mut self, rect: Rect) {
        let b = &mut self.boxes[self.active];
        // A manual edit replaces the anchor with the visible coordinates.
        // Opening and applying an unchanged draft keeps the reusable anchor.
        if let Step::Crop(c) = &mut self.step
            && c.gravity.is_some()
            && (rect != b.rect || b.percent != c.rect.map(|l| matches!(l, Length::Percent(_))))
        {
            c.gravity = None;
            c.rect[0] = Length::Px(b.rect[0] as u32);
            c.rect[1] = Length::Px(b.rect[1] as u32);
        }
        // A move should not quantize untouched fractional dimensions.
        for (i, &v) in rect.iter().enumerate() {
            let total = self.size[i % 2];
            match &mut self.step {
                Step::Crop(c)
                    if b.rect[i] != v
                        // Moving away from an edge can expose an imported
                        // extent that was previously clipped by that edge.
                        || (i >= 2 && b.rect[i - 2] != rect[i - 2]
                            && pixels(c.rect[i], total).min(total - rect[i - 2]) != v)
                        || b.percent[i] != matches!(c.rect[i], Length::Percent(_)) =>
                {
                    c.rect[i] = if b.percent[i] {
                        Length::Percent(percent(v, total) as f32)
                    } else {
                        Length::Px(v as u32)
                    };
                }
                Step::Text(t) if b.rect[i] != v => {
                    t.boxes[self.active].rect[i] = (v / total) as f32
                }
                _ => {}
            }
        }
        b.rect = rect;
    }

    pub fn field(&mut self, i: usize, value: f64) {
        if !value.is_finite() {
            return;
        }
        let mut rect = self.selected().rect;
        rect[i] = if self.selected().percent[i] {
            value * self.size[i % 2] / 100.
        } else {
            value
        };
        let [x, y, w, h] = rect;
        let [w, h] = fit([w, h], self.size, self.aspect, i == 3);
        self.place([x, y, w, h], None);
    }

    pub fn preset(&mut self, mode: &str) {
        self.fixed = mode == "Fixed size";
        self.aspect = match mode {
            "Original" => Some(self.size[0] / self.size[1]),
            "1:1" => Some(1.),
            "4:3" => Some(4. / 3.),
            "3:2" => Some(1.5),
            "16:9" => Some(16. / 9.),
            _ => None,
        };
        if self.fixed {
            self.boxes[self.active].percent[2..].fill(false);
        }
        let [x, y, w, h] = self.selected().rect;
        let [nw, nh] = fit([w, h], [w, h], self.aspect, false);
        self.place([x + (w - nw) / 2., y + (h - nh) / 2., nw, nh], None);
    }

    pub fn place(&mut self, mut rect: Rect, tolerance: Option<[f64; 2]>) {
        self.guides = [None; 2];
        for i in 0..2 {
            let max = self.size[i] - rect[i + 2];
            let v = rect[i].round().clamp(0., max);
            rect[i] = v;
            if let Some(tolerance) = tolerance {
                let mut best = tolerance[i];
                for (target, guide) in [(0., 0), (max, 100), (max / 2., 50)] {
                    let distance = (target - v).abs();
                    if distance <= best {
                        best = distance;
                        self.guides[i] = Some(guide);
                        rect[i] = target.round();
                    }
                }
            }
        }
        self.update(rect);
    }

    pub fn resize(&mut self, [x, y, w, h]: Rect, edge: &str, [dx, dy]: [f64; 2], shift: bool) {
        if self.fixed {
            return;
        }
        // Use the pointer-down rectangle, never a rounded intermediate result.
        let ratio = self
            .aspect
            .or_else(|| (shift && matches!(self.step, Step::Crop(_))).then_some(w / h));
        let west = edge.contains('w');
        let north = edge.contains('n');
        let across = west || edge.contains('e');
        let down = north || edge.contains('s');
        let by_height = !across || (down && dy.abs() * ratio.unwrap_or(0.) > dx.abs());
        let max = [
            if west { x + w } else { self.size[0] - x },
            if north { y + h } else { self.size[1] - y },
        ];
        let size = [
            if west {
                w - dx
            } else if across {
                w + dx
            } else {
                w
            },
            if north {
                h - dy
            } else if down {
                h + dy
            } else {
                h
            },
        ];
        let [nw, nh] = fit(size, max, ratio, by_height);
        self.update([
            if west { x + w - nw } else { x },
            if north { y + h - nh } else { y },
            nw,
            nh,
        ]);
    }
}

fn percent(v: f64, total: f64) -> f64 {
    (v * 1e7 / total).round() / 1e5
}

fn fit([mut w, mut h]: [f64; 2], max: [f64; 2], ratio: Option<f64>, by_height: bool) -> [f64; 2] {
    if let Some(r) = ratio {
        w = (if by_height { h * r } else { w })
            .min(max[0])
            .min(max[1] * r);
        h = w / r;
    }
    [w.round().clamp(1., max[0]), h.round().clamp(1., max[1])]
}

#[cfg(test)]
mod tests {
    use super::*;
    use imgpipe::steps::{Crop, Length::*};

    fn crop() -> Draft {
        Draft::new(
            Step::Crop(Crop::new([Px(100), Px(50), Percent(60.), Px(200)])),
            1000,
            500,
        )
    }

    #[test]
    fn canvas_edit_preserves_anchor_until_the_box_moves() {
        let step = Step::Crop(Crop::anchored(
            [Px(30), Percent(50.)],
            imgpipe::steps::Gravity::SouthEast,
        ));
        let mut d = Draft::new(step.clone(), 100, 80);
        assert_eq!(d.selected().rect, [70., 40., 30., 40.]);
        assert_eq!(d.step, step);
        d.field(0, 10.);
        assert_eq!(
            d.step,
            Step::Crop(Crop::new([Px(10), Px(40), Px(30), Percent(50.)]))
        );
    }

    #[test]
    fn moving_a_clipped_crop_saves_visible_extents_without_rounding_others() {
        let mut d = Draft::new(
            Step::Crop(Crop::new([Px(80), Px(0), Px(50), Percent(20.3)])),
            100,
            100,
        );
        d.field(0, 30.);
        d.field(1, 10.);
        assert_eq!(d.selected().rect, [30., 10., 20., 20.]);
        let Step::Crop(c) = d.step else {
            unreachable!()
        };
        assert_eq!(c.rect, [Px(30), Px(10), Px(20), Percent(20.3)]);
    }

    #[test]
    fn shift_uses_drag_origin_and_keeps_opposite_corner_in_bounds() {
        let mut d = crop();
        let start = d.selected().rect;
        d.resize(start, "nw", [100., 0.], false);
        d.resize(start, "nw", [0., 50.], true);
        assert_eq!(d.selected().rect, [250., 100., 450., 150.]);
        d.resize(start, "nw", [-400., 0.], true);
        assert_eq!(d.selected().rect, [0., 17., 700., 233.]);
    }

    #[test]
    fn snap_chooses_nearest_center_or_edge_and_can_be_bypassed() {
        let mut d = crop();
        let rect = [198., 298., 600., 200.];
        d.place(rect, Some([4., 4.]));
        assert_eq!(d.selected().rect, [200., 300., 600., 200.]);
        assert_eq!(d.guides, [Some(50), Some(100)]);
        d.place(rect, None);
        assert_eq!(d.selected().rect, rect);
        assert_eq!(d.guides, [None; 2]);
    }

    #[test]
    fn fixed_size_converts_to_pixels_and_still_allows_numeric_edits() {
        let mut d = crop();
        d.preset("Fixed size");
        d.resize(d.selected().rect, "e", [20., 0.], false);
        d.field(3, 250.);
        d.unit(0, true);
        let Step::Crop(c) = d.step else {
            unreachable!()
        };
        assert_eq!(c.rect, [Percent(10.), Px(50), Px(600), Px(250)]);
    }
}
