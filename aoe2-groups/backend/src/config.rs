use std::{
    collections::{HashMap, HashSet},
    fmt,
    path::Path,
};

use anyhow::{Context, Result, anyhow};
use figment::{
    Figment,
    providers::{Env, Format, Toml},
};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct RawConfig {
    #[serde(default)]
    server: RawServer,
    #[serde(default)]
    tournaments: Vec<RawTournament>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawServer {
    bind_addr: Option<String>,
    port: Option<u16>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTournament {
    slug: String,
    name: String,
    #[serde(default)]
    brackets: Vec<Bracket>,
}

/// Wire format of the sheet-ids secret file:
/// `[sheet_ids]\n<slug> = "<sheet_id>"\n…`
#[derive(Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawSheetIds {
    #[serde(default)]
    sheet_ids: HashMap<String, SheetId>,
}

/// A Google Sheets spreadsheet ID. It grants edit access to the sheet, so
/// `Debug` redacts it and there is no `Display`; only the Sheets client
/// reads it, through [`SheetId::as_str`].
#[derive(Clone, Deserialize)]
#[serde(transparent)]
pub struct SheetId(String);

impl SheetId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SheetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SheetId(<redacted>)")
    }
}

#[cfg(test)]
impl From<&str> for SheetId {
    fn from(id: &str) -> Self {
        Self(id.to_string())
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bracket {
    pub name: String,
    pub group_ranges: Vec<String>,
}

/// Groups are labelled A–Z.
pub const MAX_GROUPS: usize = 26;

/// The frontend's route for a tournament's all-brackets overlay
/// (`/<slug>/all`), so no bracket may have this name.
const RESERVED_BRACKET_NAME: &str = "all";

#[derive(Debug, Clone)]
pub struct Tournament {
    pub slug: String,
    /// Display name, shown on the frontend's index pages.
    pub name: String,
    /// `None` only for placeholder tournaments, which have no brackets.
    pub sheet_id: Option<SheetId>,
    pub brackets: Vec<Bracket>,
}

impl Tournament {
    pub fn bracket(&self, name: &str) -> Option<&Bracket> {
        self.brackets.iter().find(|b| b.name == name)
    }
}

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub bind_addr: String,
    pub port: u16,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub server: ServerConfig,
    /// In tournaments.toml order, which is the order the index page lists them in.
    pub tournaments: Vec<Tournament>,
}

impl Config {
    pub fn tournament(&self, slug: &str) -> Option<&Tournament> {
        self.tournaments.iter().find(|t| t.slug == slug)
    }

    pub fn load(
        config_path: &Path,
        tournaments_path: &Path,
        sheet_ids_path: &Path,
    ) -> Result<Self> {
        // tournaments.toml is required (a ConfigMap mount in prod); config.toml is
        // optional (used for local dev overrides). `file_exact` because
        // `Toml::file` treats a missing file as empty and searches parent
        // directories for relative paths.
        let mut fig = Figment::new().merge(Toml::file_exact(tournaments_path));
        if config_path.exists() {
            fig = fig.merge(Toml::file_exact(config_path));
        }
        let raw: RawConfig = fig
            .merge(Env::prefixed("AOE2_GROUPS_").split("__"))
            .extract()
            .with_context(|| {
                format!(
                    "loading config from {} (+ optional {})",
                    tournaments_path.display(),
                    config_path.display(),
                )
            })?;

        // sheet-ids.toml lives outside the image (k8s Secret mount in prod,
        // gitignored local file in dev). Missing / empty file is allowed at this
        // stage — `validate` enforces presence per-slug for tournaments that
        // have brackets configured.
        let sheet_ids = load_sheet_ids(sheet_ids_path)?;

        Ok(Config {
            server: server_config(raw.server),
            tournaments: validate(raw.tournaments, &sheet_ids)?,
        })
    }
}

fn load_sheet_ids(path: &Path) -> Result<HashMap<String, SheetId>> {
    if !path.exists() {
        tracing::warn!(
            path = %path.display(),
            "sheet-ids file not found; tournaments with brackets will fail validation"
        );
        return Ok(HashMap::new());
    }
    // The figment error is dropped: a TOML syntax error quotes the offending
    // source line, which would put a sheet ID in the logs.
    let raw: RawSheetIds = Figment::new()
        .merge(Toml::file_exact(path))
        .extract()
        .map_err(|_| {
            anyhow!(
                "sheet-ids file {} is not valid; expected `[sheet_ids]` with `<slug> = \"<sheet_id>\"` entries",
                path.display()
            )
        })?;
    Ok(raw.sheet_ids)
}

fn server_config(raw: RawServer) -> ServerConfig {
    ServerConfig {
        bind_addr: raw.bind_addr.unwrap_or_else(|| "0.0.0.0".to_string()),
        port: raw.port.unwrap_or(8080),
    }
}

fn validate(
    raw: Vec<RawTournament>,
    sheet_ids: &HashMap<String, SheetId>,
) -> Result<Vec<Tournament>> {
    let mut tournaments = Vec::with_capacity(raw.len());
    let mut slugs = HashSet::new();
    let mut missing_ids = Vec::new();

    for t in raw {
        if t.slug.is_empty() {
            return Err(anyhow!("tournament has empty slug"));
        }
        if !slugs.insert(t.slug.clone()) {
            return Err(anyhow!("duplicate tournament slug '{}'", t.slug));
        }
        if t.name.trim().is_empty() {
            return Err(anyhow!("tournament '{}' has empty name", t.slug));
        }
        let mut bracket_names = HashSet::new();
        for b in &t.brackets {
            if b.name.is_empty() {
                return Err(anyhow!(
                    "tournament '{}' has bracket with empty name",
                    t.slug
                ));
            }
            if b.name == RESERVED_BRACKET_NAME {
                return Err(anyhow!(
                    "tournament '{}' has a bracket named '{RESERVED_BRACKET_NAME}', which is reserved",
                    t.slug
                ));
            }
            if b.group_ranges.len() > MAX_GROUPS {
                return Err(anyhow!(
                    "tournament '{}' bracket '{}' has more than {MAX_GROUPS} groups",
                    t.slug,
                    b.name
                ));
            }
            if !bracket_names.insert(b.name.as_str()) {
                return Err(anyhow!(
                    "tournament '{}' has duplicate bracket '{}'",
                    t.slug,
                    b.name
                ));
            }
        }

        // Tournaments with no brackets are placeholders — they short-circuit
        // to an empty response in the handler and don't need a sheet ID.
        let sheet_id = sheet_ids
            .get(&t.slug)
            .filter(|id| !id.as_str().trim().is_empty())
            .cloned();
        if sheet_id.is_none() && !t.brackets.is_empty() {
            missing_ids.push(t.slug.clone());
        }

        tournaments.push(Tournament {
            slug: t.slug,
            name: t.name,
            sheet_id,
            brackets: t.brackets,
        });
    }

    if !missing_ids.is_empty() {
        return Err(anyhow!(
            "tournament(s) with configured brackets but no sheet_id in [sheet_ids]: {}",
            missing_ids.join(", ")
        ));
    }
    Ok(tournaments)
}

#[cfg(test)]
#[expect(
    clippy::result_large_err,
    reason = "figment::Error is large; Jail's closure can't avoid it"
)]
mod tests {
    use super::*;
    use figment::Jail;

    #[test]
    fn loads_tournaments_and_merges_sheet_ids() {
        Jail::expect_with(|jail| {
            jail.create_file(
                "tournaments.toml",
                r#"
[[tournaments]]
slug = "ttlc2"
name = "TTLC 2"

[[tournaments.brackets]]
name = "Obsidian"
group_ranges = ["G4:P9", "V4:AE9"]

[[tournaments.brackets]]
name = "Titanium"
group_ranges = ["G4:P9", "V4:AE9", "G23:P28"]
"#,
            )?;
            jail.create_file(
                "sheet-ids.toml",
                r#"
[sheet_ids]
ttlc2 = "sheet-123"
"#,
            )?;
            let cfg = Config::load(
                Path::new("does-not-exist-config.toml"),
                Path::new("tournaments.toml"),
                Path::new("sheet-ids.toml"),
            )
            .map_err(|e| e.to_string())?;
            assert_eq!(cfg.tournaments.len(), 1);
            let t = cfg.tournament("ttlc2").unwrap();
            assert_eq!(t.name, "TTLC 2");
            assert_eq!(t.sheet_id.as_ref().map(SheetId::as_str), Some("sheet-123"));
            assert_eq!(t.brackets.len(), 2);
            assert_eq!(t.brackets[0].name, "Obsidian");
            assert_eq!(t.brackets[1].group_ranges.len(), 3);
            Ok(())
        });
    }

    #[test]
    fn rejects_when_populated_tournament_missing_sheet_id() {
        Jail::expect_with(|jail| {
            jail.create_file(
                "tournaments.toml",
                r#"
[[tournaments]]
slug = "ttlc2"
name = "TTLC 2"
[[tournaments.brackets]]
name = "Obsidian"
group_ranges = ["G4:P9"]
"#,
            )?;
            jail.create_file("sheet-ids.toml", "[sheet_ids]\n")?;
            let err = Config::load(
                Path::new("nope.toml"),
                Path::new("tournaments.toml"),
                Path::new("sheet-ids.toml"),
            )
            .unwrap_err()
            .to_string();
            assert!(err.contains("ttlc2"), "{err}");
            assert!(err.contains("no sheet_id"), "{err}");
            Ok(())
        });
    }

    #[test]
    fn allows_placeholder_tournament_with_no_brackets_and_no_id() {
        Jail::expect_with(|jail| {
            jail.create_file(
                "tournaments.toml",
                r#"
[[tournaments]]
slug = "spec2-nomad"
name = "SPEC 2 Nomad"
brackets = []
"#,
            )?;
            jail.create_file("sheet-ids.toml", "[sheet_ids]\n")?;
            let cfg = Config::load(
                Path::new("nope.toml"),
                Path::new("tournaments.toml"),
                Path::new("sheet-ids.toml"),
            )
            .map_err(|e| e.to_string())?;
            let t = cfg.tournament("spec2-nomad").unwrap();
            assert!(t.sheet_id.is_none());
            assert!(t.brackets.is_empty());
            Ok(())
        });
    }

    #[test]
    fn sheet_id_debug_is_redacted() {
        assert_eq!(
            format!("{:?}", SheetId::from("secret-id")),
            "SheetId(<redacted>)"
        );
    }

    #[test]
    fn malformed_sheet_ids_error_does_not_quote_the_file() {
        Jail::expect_with(|jail| {
            jail.create_file("tournaments.toml", "")?;
            jail.create_file("sheet-ids.toml", "[sheet_ids]\nx = \"secret-id\n")?;
            let err = Config::load(
                Path::new("nope.toml"),
                Path::new("tournaments.toml"),
                Path::new("sheet-ids.toml"),
            )
            .unwrap_err();
            let err = format!("{err:#}");
            assert!(err.contains("sheet-ids file"), "{err}");
            assert!(!err.contains("secret-id"), "{err}");
            Ok(())
        });
    }

    #[test]
    fn missing_sheet_ids_file_is_tolerated_for_placeholders() {
        Jail::expect_with(|jail| {
            jail.create_file(
                "tournaments.toml",
                r#"
[[tournaments]]
slug = "spec2-nomad"
name = "SPEC 2 Nomad"
brackets = []
"#,
            )?;
            let cfg = Config::load(
                Path::new("nope.toml"),
                Path::new("tournaments.toml"),
                Path::new("also-nope.toml"),
            )
            .map_err(|e| e.to_string())?;
            assert!(cfg.tournament("spec2-nomad").is_some());
            Ok(())
        });
    }

    #[test]
    fn rejects_duplicate_slugs() {
        Jail::expect_with(|jail| {
            jail.create_file(
                "tournaments.toml",
                r#"
[[tournaments]]
slug = "x"
name = "X"

[[tournaments]]
slug = "x"
name = "X"
"#,
            )?;
            jail.create_file("sheet-ids.toml", "[sheet_ids]\n")?;
            let err = Config::load(
                Path::new("nope.toml"),
                Path::new("tournaments.toml"),
                Path::new("sheet-ids.toml"),
            )
            .unwrap_err()
            .to_string();
            assert!(err.contains("duplicate"), "{err}");
            Ok(())
        });
    }

    #[test]
    fn defaults_when_no_server_section() {
        Jail::expect_with(|jail| {
            jail.create_file(
                "tournaments.toml",
                r#"
[[tournaments]]
slug = "a"
name = "A"
brackets = []
"#,
            )?;
            jail.create_file("sheet-ids.toml", "[sheet_ids]\n")?;
            let cfg = Config::load(
                Path::new("nope.toml"),
                Path::new("tournaments.toml"),
                Path::new("sheet-ids.toml"),
            )
            .map_err(|e| e.to_string())?;
            assert_eq!(cfg.server.bind_addr, "0.0.0.0");
            assert_eq!(cfg.server.port, 8080);
            Ok(())
        });
    }

    fn load_error(tournaments_toml: &str) -> String {
        let mut out = String::new();
        Jail::expect_with(|jail| {
            jail.create_file("tournaments.toml", tournaments_toml)?;
            jail.create_file("sheet-ids.toml", "[sheet_ids]\nx = \"sid\"\n")?;
            let err = Config::load(
                Path::new("nope.toml"),
                Path::new("tournaments.toml"),
                Path::new("sheet-ids.toml"),
            )
            .unwrap_err();
            out = format!("{err:#}");
            Ok(())
        });
        out
    }

    #[test]
    fn keeps_tournaments_in_file_order() {
        Jail::expect_with(|jail| {
            jail.create_file(
                "tournaments.toml",
                r#"
[[tournaments]]
slug = "b"
name = "B"

[[tournaments]]
slug = "a"
name = "A"
"#,
            )?;
            let cfg = Config::load(
                Path::new("nope.toml"),
                Path::new("tournaments.toml"),
                Path::new("nope.toml"),
            )
            .map_err(|e| e.to_string())?;
            let slugs: Vec<_> = cfg.tournaments.iter().map(|t| t.slug.as_str()).collect();
            assert_eq!(slugs, ["b", "a"]);
            Ok(())
        });
    }

    #[test]
    fn rejects_missing_tournaments_file() {
        Jail::expect_with(|jail| {
            jail.create_file("sheet-ids.toml", "[sheet_ids]\n")?;
            let err = Config::load(
                Path::new("nope.toml"),
                Path::new("missing-tournaments.toml"),
                Path::new("sheet-ids.toml"),
            )
            .unwrap_err();
            let err = format!("{err:#}");
            assert!(err.contains("missing-tournaments.toml"), "{err}");
            Ok(())
        });
    }

    #[test]
    fn server_port_comes_from_prefixed_env() {
        Jail::expect_with(|jail| {
            jail.set_env("AOE2_GROUPS_SERVER__PORT", "9090");
            jail.create_file("tournaments.toml", "")?;
            let cfg = Config::load(
                Path::new("nope.toml"),
                Path::new("tournaments.toml"),
                Path::new("nope.toml"),
            )
            .map_err(|e| e.to_string())?;
            assert_eq!(cfg.server.port, 9090);
            Ok(())
        });
    }

    #[test]
    fn rejects_unknown_tournament_keys() {
        let err = load_error("[[tournaments]]\nslug = \"x\"\nname = \"X\"\nbracket = []\n");
        assert!(err.contains("unknown field: found `bracket`"), "{err}");
    }

    #[test]
    fn rejects_empty_name() {
        let err = load_error("[[tournaments]]\nslug = \"x\"\nname = \" \"\n");
        assert!(err.contains("empty name"), "{err}");
    }

    #[test]
    fn rejects_reserved_bracket_name() {
        let err = load_error(
            "[[tournaments]]\nslug = \"x\"\nname = \"X\"\n[[tournaments.brackets]]\nname = \"all\"\ngroup_ranges = [\"G4:P9\"]\n",
        );
        assert!(err.contains("reserved"), "{err}");
    }

    #[test]
    fn rejects_more_than_26_groups() {
        let ranges = vec!["\"G4:P9\""; 27].join(", ");
        let err = load_error(&format!(
            "[[tournaments]]\nslug = \"x\"\nname = \"X\"\n[[tournaments.brackets]]\nname = \"A\"\ngroup_ranges = [{ranges}]\n"
        ));
        assert!(err.contains("more than 26 groups"), "{err}");
    }

    #[test]
    fn rejects_duplicate_bracket_names() {
        let err = load_error(
            "[[tournaments]]\nslug = \"x\"\nname = \"X\"\n[[tournaments.brackets]]\nname = \"A\"\ngroup_ranges = [\"G4:P9\"]\n[[tournaments.brackets]]\nname = \"A\"\ngroup_ranges = [\"G4:P9\"]\n",
        );
        assert!(err.contains("duplicate bracket"), "{err}");
    }
}
