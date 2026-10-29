use crate::{IslansiaError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachMode {
    Attached,
    Detached,
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Alignment {
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "mode", content = "outputs")]
pub enum OutputPolicy {
    Primary,
    Named(String),
    Selected(Vec<String>),
    All,
}

impl Default for OutputPolicy {
    fn default() -> Self {
        Self::Primary
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GeometrySettings {
    pub margin_edge_pct: f64,
    pub margin_lateral_pct: f64,
    pub offset_x_pct: f64,
    pub offset_y_pct: f64,
    pub compact_width_pct: f64,
    pub min_width_pct: f64,
    pub max_width_pct: f64,
    pub compact_height_pct: f64,
    pub expanded_height_pct: f64,
    pub radius_px: f64,
    pub border_px: f64,
    pub padding_px: f64,
    pub safe_area: bool,
    pub exclusive_zone: u32,
}

impl Default for GeometrySettings {
    fn default() -> Self {
        Self {
            margin_edge_pct: 0.008,
            margin_lateral_pct: 0.01,
            offset_x_pct: 0.0,
            offset_y_pct: 0.0,
            compact_width_pct: 0.22,
            min_width_pct: 0.12,
            max_width_pct: 0.50,
            compact_height_pct: 0.052,
            expanded_height_pct: 0.32,
            radius_px: 18.0,
            border_px: 1.0,
            padding_px: 10.0,
            safe_area: true,
            exclusive_zone: 0,
        }
    }
}

impl GeometrySettings {
    pub fn validate(&self) -> Result<()> {
        let nonnegative = [
            self.margin_edge_pct,
            self.margin_lateral_pct,
            self.compact_width_pct,
            self.min_width_pct,
            self.max_width_pct,
            self.compact_height_pct,
            self.expanded_height_pct,
            self.radius_px,
            self.border_px,
            self.padding_px,
        ];
        if nonnegative
            .iter()
            .any(|value| !value.is_finite() || *value < 0.0)
        {
            return Err(IslansiaError::InvalidConfig(
                "géométrie négative ou non finie".to_owned(),
            ));
        }
        if self.margin_edge_pct > 0.2 || self.margin_lateral_pct > 0.2 {
            return Err(IslansiaError::InvalidConfig(
                "marge supérieure à 20 % de la sortie".to_owned(),
            ));
        }
        if self.offset_x_pct.abs() > 0.2 || self.offset_y_pct.abs() > 0.2 {
            return Err(IslansiaError::InvalidConfig(
                "décalage supérieur à 20 % de la sortie".to_owned(),
            ));
        }
        if self.min_width_pct > self.compact_width_pct
            || self.compact_width_pct > self.max_width_pct
            || self.max_width_pct > 1.0
        {
            return Err(IslansiaError::InvalidConfig(
                "largeurs min/compacte/max incohérentes".to_owned(),
            ));
        }
        if self.compact_height_pct > self.expanded_height_pct || self.expanded_height_pct > 0.9 {
            return Err(IslansiaError::InvalidConfig(
                "hauteurs compacte/étendue incohérentes".to_owned(),
            ));
        }
        if self.exclusive_zone > 4096 {
            return Err(IslansiaError::InvalidConfig(
                "zone exclusive excessive".to_owned(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct SafeArea {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutputInfo {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub x: i32,
    pub y: i32,
    pub primary: bool,
    pub safe_area: SafeArea,
}

impl OutputInfo {
    pub fn logical_width(&self) -> f64 {
        self.width as f64 / self.scale
    }

    pub fn logical_height(&self) -> f64 {
        self.height as f64 / self.scale
    }

    pub fn validate(&self) -> Result<()> {
        if self.name.is_empty()
            || self.width == 0
            || self.height == 0
            || !self.scale.is_finite()
            || self.scale <= 0.0
        {
            return Err(IslansiaError::InvalidConfig(
                "sortie vidéo invalide".to_owned(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LogicalRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IslandPlacement {
    pub output: String,
    pub logical: LogicalRect,
    pub pixels: PixelRect,
    pub expanded_height: f64,
    pub exclusive_zone: u32,
    pub used_fallback: bool,
}

pub fn resolve_outputs<'a>(
    policy: &OutputPolicy,
    outputs: &'a [OutputInfo],
) -> Vec<(&'a OutputInfo, bool)> {
    if outputs.is_empty() {
        return Vec::new();
    }
    let fallback = outputs
        .iter()
        .find(|output| output.primary)
        .unwrap_or(&outputs[0]);
    match policy {
        OutputPolicy::Primary => vec![(fallback, false)],
        OutputPolicy::Named(name) => outputs
            .iter()
            .find(|output| &output.name == name)
            .map(|output| vec![(output, false)])
            .unwrap_or_else(|| vec![(fallback, true)]),
        OutputPolicy::Selected(names) => {
            let selected = outputs
                .iter()
                .filter(|output| names.contains(&output.name))
                .map(|output| (output, false))
                .collect::<Vec<_>>();
            if selected.is_empty() {
                vec![(fallback, true)]
            } else {
                selected
            }
        }
        OutputPolicy::All => outputs.iter().map(|output| (output, false)).collect(),
    }
}

pub fn compute_placement(
    output: &OutputInfo,
    settings: &GeometrySettings,
    attach: AttachMode,
    edge: Edge,
    alignment: Alignment,
    used_fallback: bool,
) -> Result<IslandPlacement> {
    output.validate()?;
    settings.validate()?;
    let width = output.logical_width();
    let height = output.logical_height();
    let safe = if settings.safe_area {
        output.safe_area
    } else {
        SafeArea::default()
    };
    let left = safe.left.max(0.0).min(width * 0.45);
    let right = safe.right.max(0.0).min(width * 0.45);
    let top = safe.top.max(0.0).min(height * 0.45);
    let bottom = safe.bottom.max(0.0).min(height * 0.45);
    let available_width = (width - left - right).max(1.0);
    let available_height = (height - top - bottom).max(1.0);
    let lateral = settings.margin_lateral_pct * width;
    let max_width = (available_width - 2.0 * lateral).max(1.0);
    let rect_width = (settings.compact_width_pct * width)
        .max(settings.min_width_pct * width)
        .min(settings.max_width_pct * width)
        .min(max_width);
    let rect_height = (settings.compact_height_pct * height)
        .min(available_height - top - bottom)
        .max(1.0);
    let expanded_height = (settings.expanded_height_pct * height)
        .min(available_height)
        .max(rect_height);
    let margin = match attach {
        AttachMode::Attached => 0.0,
        AttachMode::Detached | AttachMode::Auto => settings.margin_edge_pct * height,
    };
    let horizontal = width * settings.offset_x_pct;
    let vertical = height * settings.offset_y_pct;
    let main_margin = margin.max(match edge {
        Edge::Top => top,
        Edge::Bottom => bottom,
        Edge::Left => left,
        Edge::Right => right,
    });
    let (mut x, mut y) = match edge {
        Edge::Top | Edge::Bottom => {
            let start = left + lateral;
            let end = width - right - lateral - rect_width;
            let x = match alignment {
                Alignment::Start => start,
                Alignment::Center => left + (available_width - rect_width) / 2.0,
                Alignment::End => end,
            } + horizontal;
            let y = if edge == Edge::Top {
                main_margin + vertical
            } else {
                height - main_margin - rect_height + vertical
            };
            (x, y)
        }
        Edge::Left | Edge::Right => {
            let start = top + lateral;
            let end = height - bottom - lateral - rect_height;
            let y = match alignment {
                Alignment::Start => start,
                Alignment::Center => top + (available_height - rect_height) / 2.0,
                Alignment::End => end,
            } + vertical;
            let x = if edge == Edge::Left {
                main_margin + horizontal
            } else {
                width - main_margin - rect_width + horizontal
            };
            (x, y)
        }
    };
    // Le clamp final garantit l’accessibilité même avec offsets agressifs.
    x = x.max(0.0).min((width - rect_width).max(0.0));
    y = y.max(0.0).min((height - rect_height).max(0.0));
    let logical = LogicalRect {
        x: output.x as f64 + x,
        y: output.y as f64 + y,
        width: rect_width,
        height: rect_height,
    };
    // Un seul arrondi, à la frontière de rendu.
    let x1 = (logical.x * output.scale).round();
    let y1 = (logical.y * output.scale).round();
    let x2 = ((logical.x + logical.width) * output.scale).round();
    let y2 = ((logical.y + logical.height) * output.scale).round();
    Ok(IslandPlacement {
        output: output.name.clone(),
        logical,
        pixels: PixelRect {
            x: x1 as i32,
            y: y1 as i32,
            width: (x2 - x1).max(1.0) as u32,
            height: (y2 - y1).max(1.0) as u32,
        },
        expanded_height,
        exclusive_zone: if attach == AttachMode::Attached {
            settings.exclusive_zone
        } else {
            0
        },
        used_fallback,
    })
}

pub fn place_island(
    outputs: &[OutputInfo],
    policy: &OutputPolicy,
    settings: &GeometrySettings,
    attach: AttachMode,
    edge: Edge,
    alignment: Alignment,
) -> Result<Vec<IslandPlacement>> {
    if outputs.is_empty() {
        return Err(IslansiaError::InvalidState(
            "aucune sortie disponible".to_owned(),
        ));
    }
    resolve_outputs(policy, outputs)
        .into_iter()
        .map(|(output, fallback)| {
            compute_placement(output, settings, attach, edge, alignment, fallback)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(name: &str, width: u32, height: u32, scale: f64, primary: bool) -> OutputInfo {
        OutputInfo {
            name: name.to_owned(),
            width,
            height,
            scale,
            x: 0,
            y: 0,
            primary,
            safe_area: SafeArea::default(),
        }
    }

    #[test]
    fn une_deux_et_quatre_sorties() {
        let outputs = (0..4)
            .map(|index| output(&format!("DP-{index}"), 1920, 1080, 1.0, index == 0))
            .collect::<Vec<_>>();
        for count in [1, 2, 4] {
            let placements = place_island(
                &outputs[..count],
                &OutputPolicy::All,
                &GeometrySettings::default(),
                AttachMode::Detached,
                Edge::Top,
                Alignment::Center,
            )
            .unwrap();
            assert_eq!(placements.len(), count);
        }
    }

    #[test]
    fn hotplug_replie_par_nom_puis_principal() {
        let outputs = vec![output("DP-2", 1920, 1080, 1.0, true)];
        let placements = place_island(
            &outputs,
            &OutputPolicy::Named("DP-1".to_owned()),
            &GeometrySettings::default(),
            AttachMode::Auto,
            Edge::Top,
            Alignment::Center,
        )
        .unwrap();
        assert_eq!(placements[0].output, "DP-2");
        assert!(placements[0].used_fallback);
    }

    #[test]
    fn echelles_fractionnaires_un_seul_arrondi() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let display = output("DP-1", 2561, 1441, scale, true);
            let placement = compute_placement(
                &display,
                &GeometrySettings::default(),
                AttachMode::Detached,
                Edge::Top,
                Alignment::Center,
                false,
            )
            .unwrap();
            let right = ((placement.logical.x + placement.logical.width) * scale).round() as i32;
            assert_eq!(placement.pixels.x + placement.pixels.width as i32, right);
            assert!(placement.pixels.width > 0);
        }
    }

    #[test]
    fn bornes_invalides_refusees() {
        let settings = GeometrySettings {
            margin_edge_pct: -0.1,
            ..GeometrySettings::default()
        };
        assert!(settings.validate().is_err());
        let settings = GeometrySettings {
            max_width_pct: 0.1,
            ..GeometrySettings::default()
        };
        assert!(settings.validate().is_err());
    }

    #[test]
    fn offsets_ne_sortent_pas_la_bulle_de_l_ecran() {
        let display = output("DP-1", 1920, 1080, 1.0, true);
        let settings = GeometrySettings {
            offset_x_pct: 0.2,
            offset_y_pct: -0.2,
            ..GeometrySettings::default()
        };
        let placement = compute_placement(
            &display,
            &settings,
            AttachMode::Detached,
            Edge::Top,
            Alignment::End,
            false,
        )
        .unwrap();
        assert!(placement.logical.x >= 0.0);
        assert!(placement.logical.y >= 0.0);
        assert!(placement.logical.x + placement.logical.width <= 1920.0);
    }

    #[test]
    fn zone_exclusive_uniquement_en_mode_attache() {
        let display = output("DP-1", 1920, 1080, 1.0, true);
        let settings = GeometrySettings {
            exclusive_zone: 42,
            ..GeometrySettings::default()
        };
        let detached = compute_placement(
            &display,
            &settings,
            AttachMode::Detached,
            Edge::Top,
            Alignment::Center,
            false,
        )
        .unwrap();
        assert_eq!(detached.exclusive_zone, 0);
    }
}
