use crate::{IslansiaError, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchCommand {
    pub program: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesktopEntry {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub keywords: Vec<String>,
    pub command: LaunchCommand,
}

impl DesktopEntry {
    /// Lecture déclarative d’un .desktop. Aucun shell n’est appelé pour parser
    /// ou construire la commande ; les field codes sont supprimés explicitement.
    pub fn parse(id: &str, input: &str) -> Result<Option<Self>> {
        let mut section = "";
        let mut values = BTreeMap::new();
        for raw in input.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                section = &line[1..line.len() - 1];
                continue;
            }
            if section != "Desktop Entry" {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                values.insert(key.trim(), value.trim());
            }
        }
        if values.get("Type").copied() != Some("Application")
            || values.get("NoDisplay").and_then(|value| parse_bool(value)) == Some(true)
            || values.get("Hidden").and_then(|value| parse_bool(value)) == Some(true)
        {
            return Ok(None);
        }
        let name = values
            .get("Name")
            .filter(|name| !name.is_empty())
            .ok_or_else(|| IslansiaError::InvalidConfig("desktop sans Name".to_owned()))?
            .to_string();
        let exec = values
            .get("Exec")
            .ok_or_else(|| IslansiaError::InvalidConfig("desktop sans Exec".to_owned()))?;
        let command = parse_exec(exec)?;
        let keywords = values
            .get("Keywords")
            .map(|value| {
                value
                    .split(';')
                    .filter(|keyword| !keyword.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        Ok(Some(Self {
            id: id.to_owned(),
            name: (*name).to_owned(),
            icon: values.get("Icon").map(|icon| (*icon).to_owned()),
            keywords,
            command,
        }))
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

pub fn parse_exec(exec: &str) -> Result<LaunchCommand> {
    let words = split_command_line(exec)?;
    let mut words = words
        .into_iter()
        .filter(|word| {
            !matches!(
                word.as_str(),
                "%f" | "%F" | "%u" | "%U" | "%i" | "%c" | "%k" | "%v" | "%m"
            )
        })
        .collect::<Vec<_>>();
    if words.is_empty() {
        return Err(IslansiaError::InvalidConfig("Exec vide".to_owned()));
    }
    let program = words.remove(0);
    if program == "sh"
        || program == "bash"
        || program.ends_with("/sh")
        || program.ends_with("/bash")
    {
        return Err(IslansiaError::InvalidConfig(
            "lancement shell implicite refusé".to_owned(),
        ));
    }
    Ok(LaunchCommand {
        program,
        args: words,
    })
}

fn split_command_line(input: &str) -> Result<Vec<String>> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut escaped = false;
    for character in input.chars() {
        if escaped {
            current.push(character);
            escaped = false;
            continue;
        }
        if character == '\\' {
            escaped = true;
            continue;
        }
        if let Some(active_quote) = quote {
            if character == active_quote {
                quote = None;
            } else {
                current.push(character);
            }
            continue;
        }
        match character {
            '\'' | '"' => quote = Some(character),
            character if character.is_whitespace() => {
                if !current.is_empty() {
                    words.push(std::mem::take(&mut current));
                }
            }
            ';' | '|' | '&' | '>' | '<' => {
                return Err(IslansiaError::InvalidConfig(
                    "opérateur shell refusé dans Exec".to_owned(),
                ));
            }
            _ => current.push(character),
        }
    }
    if escaped || quote.is_some() {
        return Err(IslansiaError::InvalidConfig(
            "échappement ou quote Exec non terminé".to_owned(),
        ));
    }
    if !current.is_empty() {
        words.push(current);
    }
    Ok(words)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    Application,
    Game,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnifiedEntry {
    pub id: String,
    pub name: String,
    pub kind: EntryKind,
    pub source: String,
    pub favorite: bool,
    pub recent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CirclePoint {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

/// Disposition circulaire sans visuel central : même un résultat unique reste
/// sur le cercle, jamais au centre.
pub fn circular_layout(count: usize, max_results: usize, radius: f64) -> Vec<CirclePoint> {
    let count = count.min(max_results);
    if count == 0 || !radius.is_finite() || radius <= 0.0 {
        return Vec::new();
    }
    (0..count)
        .map(|index| {
            let angle =
                -std::f64::consts::FRAC_PI_2 + index as f64 * std::f64::consts::TAU / count as f64;
            CirclePoint {
                x: radius * angle.cos(),
                y: radius * angle.sin(),
                scale: 1.0,
            }
        })
        .collect()
}

pub fn filter_entries<'a>(entries: &'a [UnifiedEntry], query: &str) -> Vec<&'a UnifiedEntry> {
    let query = query.trim().to_ascii_lowercase();
    let mut filtered = entries
        .iter()
        .filter(|entry| {
            query.is_empty()
                || entry.name.to_ascii_lowercase().contains(&query)
                || entry.id.to_ascii_lowercase().contains(&query)
        })
        .collect::<Vec<_>>();
    filtered.sort_by(|a, b| {
        b.favorite
            .cmp(&a.favorite)
            .then_with(|| b.recent.cmp(&a.recent))
            .then_with(|| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            })
            .then_with(|| a.id.cmp(&b.id))
    });
    filtered
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_standard_et_field_codes() {
        let entry = DesktopEntry::parse(
            "editor.desktop",
            "[Desktop Entry]\nType=Application\nName=Editor\nExec=editor --new %F\nIcon=editor\nKeywords=code;text;\n",
        )
        .unwrap()
        .unwrap();
        assert_eq!(entry.command.program, "editor");
        assert_eq!(entry.command.args, vec!["--new"]);
    }

    #[test]
    fn entree_cachee_et_shell_refuses() {
        assert!(DesktopEntry::parse(
            "hidden.desktop",
            "[Desktop Entry]\nType=Application\nName=Hidden\nNoDisplay=true\nExec=hidden\n"
        )
        .unwrap()
        .is_none());
        assert!(parse_exec("sh -c 'echo hello'").is_err());
        assert!(parse_exec("editor; rm file").is_err());
    }

    #[test]
    fn apps_et_jeux_partagent_recherche_et_cercle() {
        let entries = vec![
            UnifiedEntry {
                id: "app".to_owned(),
                name: "Alpha".to_owned(),
                kind: EntryKind::Application,
                source: "desktop".to_owned(),
                favorite: false,
                recent: false,
            },
            UnifiedEntry {
                id: "game".to_owned(),
                name: "Beta".to_owned(),
                kind: EntryKind::Game,
                source: "cartridges".to_owned(),
                favorite: true,
                recent: false,
            },
        ];
        assert_eq!(filter_entries(&entries, "a").len(), 2);
        let points = circular_layout(2, 12, 100.0);
        assert_eq!(points.len(), 2);
        assert!(points
            .iter()
            .all(|point| point.x.abs() + point.y.abs() > 90.0));
    }
}
