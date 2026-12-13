use crate::model::{Row, SizeInput};
use dioxus::prelude::*;
use imgpipe::{
    Color, Step,
    overlay::{FontSize, Stroke},
    steps::*,
};

#[component]
fn Slider(label: &'static str, value: f32, min: f32, max: f32, change: Callback<f32>) -> Element {
    // Keep the readout live during a drag, but only commit on native change.
    let mut draft = use_signal(|| None::<f32>);
    let shown = draft().unwrap_or(value);
    let percent = ((shown - min) / (max - min) * 100.).clamp(0., 100.);
    rsx! {
        label { class: "slider",
            span { "{label}" }
            output { class: "rounded-md text-center text-xs leading-5.5 tabular-nums", "{shown:.2}" }
            input {
                class: "h-3.5 w-full appearance-none",
                r#type: "range",
                min,
                max: max.max(value),
                step: "0.01",
                value: shown,
                style: "--fill:{percent}%",
                aria_label: label,
                oninput: move |e| draft.set(e.value().parse().ok()),
                onchange: move |e| {
                    draft.set(None);
                    if let Ok(v) = e.value().parse() {
                        change.call(v);
                    }
                },
            }
        }
    }
}

#[component]
pub fn Settings(
    row: Row,
    onchange: Callback<Step>,
    onsize: Callback<(usize, SizeInput)>,
) -> Element {
    // Keep unexposed settings and IDs from imported JSON intact.
    macro_rules! edit {
        ($kind:ident, $p:ident, $field:ident) => {{
            let mut p = $p.clone();
            move |value| {
                p.$field = value;
                onchange.call(Step::$kind(p.clone()));
            }
        }};
    }
    let fields = match row.step {
        Step::Adjust(p) => rsx! {
            Slider {
                label: "Brightness",
                min: 0.,
                max: 2.,
                value: p.brightness,
                change: edit!(Adjust, p, brightness),
            }
            Slider {
                label: "Contrast",
                min: 0.,
                max: 2.,
                value: p.contrast,
                change: edit!(Adjust, p, contrast),
            }
            Slider {
                label: "Saturation",
                min: 0.,
                max: 2.,
                value: p.saturation,
                change: edit!(Adjust, p, saturation),
            }
            Slider {
                label: "Gamma",
                min: 0.1,
                max: 3.,
                value: p.gamma,
                change: edit!(Adjust, p, gamma),
            }
        },
        Step::Sharpen(p) => rsx! {
            Slider {
                label: "Amount",
                min: 0.,
                max: 3.,
                value: p.amount,
                change: edit!(Sharpen, p, amount),
            }
            Slider {
                label: "Radius",
                min: 0.1,
                max: 10.,
                value: p.sigma,
                change: edit!(Sharpen, p, sigma),
            }
            Number {
                label: "Threshold",
                value: p.threshold as u32,
                change: move |v: u32| {
                    let mut s = p.clone();
                    s.threshold = v.min(255) as u8;
                    onchange.call(Step::Sharpen(s));
                },
            }
        },
        Step::Trim(p) => rsx! {
            Number {
                label: "Padding",
                value: p.padding,
                change: edit!(Trim, p, padding),
            }
            Number {
                label: "Threshold",
                value: p.threshold as u32,
                change: move |v: u32| {
                    let mut s = p.clone();
                    s.threshold = v.min(255) as u8;
                    onchange.call(Step::Trim(s));
                },
            }
        },
        Step::Rotate(p) => rsx! {
            label {
                "Clockwise"
                select {
                    class: "select",
                    value: "{p.degrees.rem_euclid(360)}",
                    onchange: {
                        let mut p = p.clone();
                        move |e| {
                            p.degrees = e.value().parse().unwrap_or(90);
                            onchange.call(Step::Rotate(p.clone()));
                        }
                    },
                    for angle in [0, 90, 180, 270] {
                        option { value: "{angle}", selected: angle == p.degrees.rem_euclid(360), "{angle}°" }
                    }
                }
            }
        },
        Step::Flip(p) => rsx! {
            label {
                "Direction"
                select {
                    class: "select",
                    value: "{p.axis:?}",
                    onchange: {
                        let mut p = p.clone();
                        move |e| {
                            p.axis = if e.value() == "Vertical" { Axis::Vertical } else { Axis::Horizontal };
                            onchange.call(Step::Flip(p.clone()));
                        }
                    },
                    option { selected: p.axis == Axis::Horizontal, "Horizontal" }
                    option { selected: p.axis == Axis::Vertical, "Vertical" }
                }
            }
        },
        Step::Resize(p) => rsx! {
            ResizeFields { p, id: row.id, invalid: row.invalid_sizes, onchange, onsize }
        },
        Step::Crop(p) => rsx! {
            Placement {
                gravity: p.gravity, offsets: true,
                change: {
                    let mut p=p.clone();
                    move |gravity| {
                        p.gravity=gravity;
                        if gravity.is_some() {p.rect[..2].fill(Length::Px(0));}
                        onchange.call(Step::Crop(p.clone()));
                    }
                }
            }
            if p.gravity.is_none() {
            for (i, label) in ["Left", "Top"].into_iter().enumerate() {
                Distance {
                    label,
                    value: p.rect[i],
                    change: {
                        let mut p = p.clone();
                        move |v| {
                            p.rect[i] = v;
                            onchange.call(Step::Crop(p.clone()));
                        }
                    },
                }
            }
            }
            for (field, label) in ["Width", "Height"].into_iter().enumerate() {
                CropSize {
                    label, value: p.rect[field + 2],
                    invalid: row.invalid_sizes[field].clone(),
                    error_id: format!("size-error-{}-{field}", row.id),
                    change: move |input| onsize.call((field, input)),
                }
            }
        },
        Step::Pad(p) => rsx! {
            Distance { label: "Top", value: p.top, change: edit!(Pad, p, top) }
            Distance {
                label: "Right",
                value: p.right,
                change: edit!(Pad, p, right),
            }
            Distance {
                label: "Bottom",
                value: p.bottom,
                change: edit!(Pad, p, bottom),
            }
            Distance { label: "Left", value: p.left, change: edit!(Pad, p, left) }
            ColorField { label: "Color", value: p.color, change: edit!(Pad, p, color) }
        },
        Step::Text(p) => rsx! {
            for (i, b) in p.boxes.iter().enumerate() {
                label {
                    "Text"
                    input {
                        class: "input",
                        value: "{b.text}",
                        oninput: {
                            let mut p = p.clone();
                            move |e| {
                                p.boxes[i].text = e.value();
                                onchange.call(Step::Text(p.clone()));
                            }
                        },
                    }
                }
                label {
                    "Font"
                    select {
                        class: "select",
                        value: b.fonts.first().cloned().unwrap_or_default(),
                        onchange: {
                            let mut p = p.clone();
                            move |e| {
                                p.boxes[i].fonts = vec![e.value()];
                                onchange.call(Step::Text(p.clone()));
                            }
                        },
                        option { value: "anton", "Anton" }
                        option { value: "oswald", "Oswald" }
                    }
                }
                if let FontSize::Fixed(size) = b.size {
                    Slider {
                        label: "Size",
                        min: 0.01,
                        max: 0.25,
                        value: size,
                        change: {
                            let mut p = p.clone();
                            move |v| {
                                p.boxes[i].size = FontSize::Fixed(v);
                                onchange.call(Step::Text(p.clone()));
                            }
                        },
                    }
                }
                StrokeFields {
                    stroke: b.stroke,
                    change: {
                        let mut p = p.clone();
                        move |stroke| {
                            p.boxes[i].stroke = stroke;
                            onchange.call(Step::Text(p.clone()));
                        }
                    },
                }
            }
        },
        _ => rsx! { "Unknown step" },
    };
    rsx! {
        div { class: "settings", {fields} }
    }
}

#[component]
fn ColorField(label: &'static str, value: Color, change: Callback<Color>) -> Element {
    rsx! {
        label {
            "{label}"
            input {
                r#type: "color",
                value: value.to_string()[..7].to_owned(),
                oninput: move |e| {
                    if let Some(mut color) = Color::parse(&e.value()) {
                        // The native picker edits RGB only. Keep any imported alpha.
                        color.0[3] = value.0[3];
                        change.call(color);
                    }
                },
            }
        }
    }
}

#[component]
fn StrokeFields(stroke: Option<Stroke>, change: Callback<Option<Stroke>>) -> Element {
    let mut previous = use_signal(|| Stroke::new(Color::BLACK, 0.08));
    rsx! {
        label {
            "Stroke"
            input {
                class: "toggle toggle-sm",
                r#type: "checkbox",
                checked: stroke.is_some(),
                onchange: move |_| {
                    if let Some(s) = stroke {
                        previous.set(s);
                        change.call(None);
                    } else {
                        change.call(Some(previous()));
                    }
                },
            }
        }
        if let Some(s) = stroke {
            ColorField {
                label: "Stroke color",
                value: s.color,
                change: move |color| change.call(Some(Stroke { color, ..s })),
            }
            Slider {
                label: "Stroke width (% of font size)",
                min: 0.,
                max: 50.,
                value: s.width * 100.,
                change: move |percent| change.call(Some(Stroke::new(s.color, percent / 100.))),
            }
        }
    }
}

#[component]
fn Number(label: &'static str, value: u32, change: Callback<u32>) -> Element {
    rsx! {
        label {
            "{label}"
            input {
                class: "input",
                r#type: "number",
                min: 0,
                value: "{value}",
                oninput: move |e| change.call(e.value().parse().unwrap_or_default()),
            }
        }
    }
}

#[component]
fn Distance(label: &'static str, value: Length, change: Callback<Length>) -> Element {
    let percent = matches!(value, Length::Percent(_));
    let n = match value {
        Length::Percent(v) => v,
        Length::Px(v) => v as f32,
    };
    let distance = move |v: f32, percent| {
        if percent {
            Length::Percent(v)
        } else {
            Length::Px(v as u32)
        }
    };
    rsx! {
        label {
            "{label}"
            div { class: "flex gap-1",
                input {
                    class: "input",
                    r#type: "number",
                    min: 0,
                    value: "{n}",
                    oninput: move |e| change.call(distance(e.value().parse().unwrap_or_default(), percent)),
                }
                select {
                    class: "select unit",
                    aria_label: "{label} unit",
                    value: if percent { "%" } else { "px" },
                    onchange: move |e| change.call(distance(n, e.value() == "%")),
                    option { "px" }
                    option { "%" }
                }
            }
        }
    }
}

#[component]
fn CropSize(
    label: &'static str,
    value: Length,
    invalid: Option<SizeInput>,
    error_id: String,
    change: Callback<SizeInput>,
) -> Element {
    let bad = invalid.is_some();
    let SizeInput { value, percent } = invalid.unwrap_or_else(|| match value {
        Length::Px(px) => SizeInput::pixels(px.to_string()),
        Length::Percent(n) => SizeInput {
            value: n.to_string(),
            percent: true,
        },
    });
    rsx! {
        label {
            "{label}"
            div { class: "flex gap-1",
                input {
                    class: "input", r#type: "number", required: true,
                    min: if percent { "0" } else { "1" },
                    max: if percent { 100 } else { u32::MAX },
                    step: if percent { "any" } else { "1" },
                    value: "{value}", aria_label: label,
                    aria_invalid: bad, aria_describedby: bad.then(|| error_id.clone()),
                    oninput: move |e| change.call(SizeInput { value: e.value(), percent }),
                }
                select {
                    class: "select unit", aria_label: "{label} unit",
                    value: if percent { "%" } else { "px" },
                    onchange: move |e| change.call(SizeInput { value: value.clone(), percent: e.value() == "%" }),
                    option { selected: !percent, "px" }
                    option { selected: percent, "%" }
                }
            }
            if bad {
                span { id: "{error_id}", class: "field-error w-full", role: "alert",
                    if percent { "{label} must be above 0% and at most 100%." }
                    else { "Enter {label} in whole pixels, at least 1 px." }
                }
            }
        }
    }
}

#[component]
fn Placement(
    gravity: Option<Gravity>,
    offsets: bool,
    change: Callback<Option<Gravity>>,
) -> Element {
    use Gravity::*;
    let choices = [
        ("Top left", NorthWest),
        ("Top", North),
        ("Top right", NorthEast),
        ("Left", West),
        ("Center", Center),
        ("Right", East),
        ("Bottom left", SouthWest),
        ("Bottom", South),
        ("Bottom right", SouthEast),
    ];
    let selected = match gravity {
        None if offsets => "Offsets",
        Some(Focal { .. }) => "Focal point",
        _ => choices
            .iter()
            .find(|(_, g)| *g == gravity.unwrap_or_default())
            .map_or("Center", |(label, _)| label),
    };
    rsx! {
        label {
            "Position"
            select {
                class: "select", value: selected,
                onchange: move |e| {
                    let value=e.value();
                    change.call(match value.as_str() {
                        "Focal point" => Some(Focal{x:50.,y:50.}),
                        _ => choices.into_iter().find(|(label,_)| *label==value).map(|(_,g)|g),
                    });
                },
                if offsets {option {selected: selected=="Offsets", "Offsets"}}
                for (label,_) in choices {option {selected: selected==label, "{label}"}}
                option {selected: selected=="Focal point", "Focal point"}
            }
        }
        if let Some(Focal{x,y})=gravity {
            Slider {label:"Horizontal (%)", min:0.,max:100.,value:x,change:move |x|change.call(Some(Focal{x,y}))}
            Slider {label:"Vertical (%)", min:0.,max:100.,value:y,change:move |y|change.call(Some(Focal{x,y}))}
        }
    }
}

#[component]
fn ResizeFields(
    p: Resize,
    id: usize,
    invalid: [Option<SizeInput>; 3],
    onchange: Callback<Step>,
    onsize: Callback<(usize, SizeInput)>,
) -> Element {
    let mode = match (p.width, p.height) {
        (Some(_), Some(_)) => "Box",
        (Some(_), _) if p.max_long_side.is_some() => "Width + cap",
        (_, Some(_)) if p.max_long_side.is_some() => "Height + cap",
        (Some(_), _) => "Width",
        (_, Some(_)) => "Height",
        _ => "Long side",
    };
    rsx! {
        label {
            "Resize by"
            select {
                class: "select",
                value: mode,
                onchange: {
                    let mut p = p.clone();
                    move |e| {
                        let mode = e.value();
                        p.width = matches!(mode.as_str(), "Box" | "Width" | "Width + cap")
                            .then_some(p.width.unwrap_or(1024));
                        p.height = matches!(mode.as_str(), "Box" | "Height" | "Height + cap")
                            .then_some(p.height.unwrap_or(768));
                        p.max_long_side = matches!(mode.as_str(), "Long side" | "Width + cap" | "Height + cap")
                            .then_some(p.max_long_side.unwrap_or(1280));
                        if mode != "Box" {
                            p.fit = Fit::Contain;
                            p.gravity = None;
                        }
                        onchange.call(Step::Resize(p.clone()));
                    }
                },
                for v in ["Long side", "Box", "Width", "Height", "Width + cap", "Height + cap"] {
                    option { selected: mode == v, "{v}" }
                }
            }
        }
        for (field, (label, value)) in [("Width", p.width), ("Height", p.height), ("Long side", p.max_long_side)].into_iter().enumerate() {
            if let Some(v) = value {
                label {
                    if field == 2 && mode != "Long side" { "Long side cap" } else { "{label}" }
                    input {
                        class: "input",
                        r#type: "number",
                        required: true,
                        min: 1,
                        step: 1,
                        max: u32::MAX,
                        value: invalid[field].as_ref().map(|input| input.value.clone()).unwrap_or_else(|| v.to_string()),
                        aria_label: label,
                        aria_invalid: invalid[field].is_some(),
                        aria_describedby: invalid[field].as_ref().map(|_| format!("size-error-{id}-{field}")),
                        oninput: move |e| onsize.call((field, SizeInput::pixels(e.value()))),
                    }
                    if let Some(input) = &invalid[field] {
                        span { id: "size-error-{id}-{field}", class: "field-error w-full", role: "alert",
                            if input.value.parse::<f64>().is_ok_and(|v| v > u32::MAX as f64) {
                                "{label} must be at most {u32::MAX} px."
                            } else if input.value.parse::<f64>().is_ok_and(|v| v >= 1.) {
                                "Enter {label} in whole pixels."
                            } else {
                                "{label} must be at least 1 px."
                            }
                        }
                    }
                }
            }
        }
        if mode == "Box" {
            label {
                "Fit"
                select {
                    class: "select",
                    value: "{p.fit:?}",
                    onchange: {
                        let mut p = p.clone();
                        move |e| {
                            p.fit = match e.value().as_str() {
                                "Cover" => Fit::Cover,
                                "Pad" => Fit::Pad,
                                "Exact" => Fit::Exact,
                                _ => Fit::Contain,
                            };
                            if !matches!(p.fit, Fit::Cover | Fit::Pad) {p.gravity=None;}
                            onchange.call(Step::Resize(p.clone()));
                        }
                    },
                    for v in ["Contain", "Cover", "Exact", "Pad"] {
                        option { selected: format!("{:?}", p.fit) == v, "{v}" }
                    }
                }
            }
        }
        if matches!(p.fit, Fit::Cover | Fit::Pad) {
            Placement {
                gravity:p.gravity, offsets:false,
                change: {
                    let mut p=p.clone();
                    move |g| {p.gravity=g; onchange.call(Step::Resize(p.clone()));}
                }
            }
        }
        label {
            "Allow upscale"
            input {
                r#type: "checkbox",
                checked: p.allow_upscale,
                onchange: move |_| {
                    let mut p = p.clone();
                    p.allow_upscale = !p.allow_upscale;
                    onchange.call(Step::Resize(p));
                },
            }
        }
    }
}
