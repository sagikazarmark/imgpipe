use serde::{Deserialize, Serialize};

/// A compass anchor, or a point measured from the top left. Crops keep the
/// focal point as close to the centre as possible without crossing an edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
#[non_exhaustive]
pub enum Gravity {
    /// Middle of both axes.
    #[default]
    Center,
    /// Top centre.
    North,
    /// Top right.
    NorthEast,
    /// Middle right.
    East,
    /// Bottom right.
    SouthEast,
    /// Bottom centre.
    South,
    /// Bottom left.
    SouthWest,
    /// Middle left.
    West,
    /// Top left.
    NorthWest,
    /// Percentages in 0..=100. Written as `{ x = "25%", y = "60%" }`.
    #[serde(untagged)]
    Focal {
        /// Percentage from the left.
        #[serde(with = "percent")]
        #[cfg_attr(
            feature = "schemars",
            schemars(
                with = "String",
                regex(pattern = r"^([0-9]{1,2}(\.[0-9]+)?|100(\.0+)?)%$")
            )
        )]
        x: f32,
        /// Percentage from the top.
        #[serde(with = "percent")]
        #[cfg_attr(
            feature = "schemars",
            schemars(
                with = "String",
                regex(pattern = r"^([0-9]{1,2}(\.[0-9]+)?|100(\.0+)?)%$")
            )
        )]
        y: f32,
    },
}

mod percent {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(value: &f32, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(&format_args!("{value}%"))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
        super::super::parse_percent(&String::deserialize(d)?)
            .filter(|v| (0.0..=100.0).contains(v))
            .ok_or_else(|| serde::de::Error::custom("expected a percentage from 0% to 100%"))
    }
}

impl Gravity {
    pub(super) fn check(self) -> Result<(), String> {
        if let Self::Focal { x, y } = self
            && ![x, y].iter().all(|v| (0.0..=100.0).contains(v))
        {
            return Err("focal coordinates must be between 0% and 100%".into());
        }
        Ok(())
    }

    pub(super) fn fractions(self) -> [f64; 2] {
        match self {
            Self::NorthWest => [0., 0.],
            Self::North => [0.5, 0.],
            Self::NorthEast => [1., 0.],
            Self::West => [0., 0.5],
            Self::Center => [0.5, 0.5],
            Self::East => [1., 0.5],
            Self::SouthWest => [0., 1.],
            Self::South => [0.5, 1.],
            Self::SouthEast => [1., 1.],
            Self::Focal { x, y } => [f64::from(x) / 100., f64::from(y) / 100.],
        }
    }

    pub(super) fn origin(self, source: [u32; 2], crop: [f64; 2]) -> [f64; 2] {
        let point = self.fractions();
        std::array::from_fn(|i| {
            let extent = f64::from(source[i]);
            let space = (extent - crop[i]).max(0.);
            match self {
                Self::Focal { .. } => (point[i] * extent - crop[i] / 2.).clamp(0., space),
                _ => point[i] * space,
            }
        })
    }
}
