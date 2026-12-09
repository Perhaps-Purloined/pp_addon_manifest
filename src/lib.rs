//! Manifest format for Perhaps Purloined add-ons.
//!
//! Every add-on has a `manifest.json` at its root. This crate defines that file and checks
//! that it's valid, so the game and any other tool can share the same rules.
//!
//! ```
//! let manifest = pp_addon_manifest::AddonManifest::from_json(br#"{
//!     "addon": "farm_tools",
//!     "display_name": "Farm Tools",
//!     "format_version": "0.0.2",
//!     "version": "1.0.0",
//!     "dependencies": { "core": "0.1" }
//! }"#).unwrap();
//!
//! assert_eq!(manifest.addon, "farm_tools");
//! ```

use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// The manifest format this crate reads and writes.
pub const FORMAT_VERSION: &str = "0.0.2";

/// The longest allowed add-on id.
pub const MAX_ADDON_ID_LEN: usize = 64;

/// The contents of an add-on's `manifest.json`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AddonManifest {
    /// Unique id of the add-on, for example `farm_tools`. Other add-ons use it to depend on
    /// this one.
    pub addon: String,
    /// Name shown to players.
    pub display_name: String,
    /// Short description shown to players.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Version of the manifest format. Must be [`FORMAT_VERSION`].
    pub format_version: String,
    /// Version of the add-on itself, in `MAJOR.MINOR.PATCH` form.
    pub version: String,
    /// Add-ons this one needs, by id. The core add-on is a dependency like any other.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dependencies: BTreeMap<String, Dependency>,
}

/// A dependency on another add-on.
///
/// It can be written as just a version requirement, `"core": "0.1"`, or as a table with an
/// optional git URL, `"alchemy": { "version": "0.3", "git": "https://github.com/owner/alchemy" }`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Dependency {
    Version(String),
    Detailed(DetailedDependency),
}

/// The table form of a [`Dependency`].
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DetailedDependency {
    pub version: String,
    /// Where to download the add-on from. Only GitHub repositories are supported for now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git: Option<String>,
}

impl Dependency {
    /// The version requirement, for example `0.1` or `^1.2`.
    pub fn version(&self) -> &str {
        match self {
            Dependency::Version(version) => version,
            Dependency::Detailed(detailed) => &detailed.version,
        }
    }

    /// The git URL, if one is given.
    pub fn git(&self) -> Option<&str> {
        match self {
            Dependency::Version(_) => None,
            Dependency::Detailed(detailed) => detailed.git.as_deref(),
        }
    }
}

impl AddonManifest {
    /// Parses a manifest and validates it.
    pub fn from_json(bytes: &[u8]) -> Result<Self, ManifestError> {
        let manifest: AddonManifest = serde_json::from_slice(bytes)
            .map_err(|error| ManifestError::Json(error.to_string()))?;
        manifest.validate().map_err(ManifestError::Invalid)?;
        Ok(manifest)
    }

    /// Checks every rule and returns all the problems it finds, not just the first one.
    pub fn validate(&self) -> Result<(), Vec<ValidationError>> {
        let mut errors = Vec::new();

        if let Err(reason) = check_addon_id(&self.addon) {
            errors.push(ValidationError::InvalidAddonId {
                id: self.addon.clone(),
                reason,
            });
        }
        if self.display_name.trim().is_empty() {
            errors.push(ValidationError::EmptyDisplayName);
        }
        if self.format_version != FORMAT_VERSION {
            errors.push(ValidationError::UnsupportedFormatVersion(
                self.format_version.clone(),
            ));
        }
        if let Err(reason) = check_version(&self.version) {
            errors.push(ValidationError::InvalidVersion {
                version: self.version.clone(),
                reason,
            });
        }

        for (id, dependency) in &self.dependencies {
            if let Err(reason) = check_addon_id(id) {
                errors.push(ValidationError::InvalidAddonId {
                    id: id.clone(),
                    reason,
                });
            }
            if *id == self.addon {
                errors.push(ValidationError::DependsOnItself);
            }
            if let Err(error) = VersionReq::parse(dependency.version()) {
                errors.push(ValidationError::InvalidVersionRequirement {
                    dependency: id.clone(),
                    requirement: dependency.version().to_string(),
                    reason: error.to_string(),
                });
            }
            if let Some(url) = dependency.git() {
                if !is_github_repository_url(url) {
                    errors.push(ValidationError::InvalidGitUrl {
                        dependency: id.clone(),
                        url: url.to_string(),
                    });
                }
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// The add-on version. Returns `None` if the manifest hasn't been validated and the version
    /// is invalid.
    pub fn parsed_version(&self) -> Option<Version> {
        check_version(&self.version).ok()
    }
}

fn check_addon_id(id: &str) -> Result<(), String> {
    if id.is_empty() {
        return Err("it is empty".into());
    }
    if id.len() > MAX_ADDON_ID_LEN {
        return Err(format!("it is longer than {MAX_ADDON_ID_LEN} characters"));
    }
    if !id.starts_with(|c: char| c.is_ascii_lowercase()) {
        return Err("it must start with a lowercase letter".into());
    }
    if !id
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return Err("it may only contain lowercase letters, digits and underscores".into());
    }
    Ok(())
}

/// Only plain `MAJOR.MINOR.PATCH` versions are allowed, without pre-release or build parts.
fn check_version(version: &str) -> Result<Version, String> {
    let parsed = Version::parse(version).map_err(|error| error.to_string())?;
    if !parsed.pre.is_empty() || !parsed.build.is_empty() {
        return Err("pre-release and build parts aren't supported, use MAJOR.MINOR.PATCH".into());
    }
    Ok(parsed)
}

fn is_github_repository_url(url: &str) -> bool {
    let Some(path) = url.strip_prefix("https://github.com/") else {
        return false;
    };
    let path = path.strip_suffix('/').unwrap_or(path);
    let path = path.strip_suffix(".git").unwrap_or(path);
    let mut parts = path.split('/');
    let (Some(owner), Some(repo), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let is_slug = |part: &str| {
        !part.is_empty()
            && !matches!(part, "." | "..")
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    is_slug(owner) && is_slug(repo)
}

/// Why a manifest couldn't be read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ManifestError {
    /// The file isn't valid JSON or doesn't match the manifest structure.
    Json(String),
    /// The file was read, but some values break the rules.
    Invalid(Vec<ValidationError>),
}

/// One rule a manifest breaks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ValidationError {
    InvalidAddonId {
        id: String,
        reason: String,
    },
    EmptyDisplayName,
    UnsupportedFormatVersion(String),
    InvalidVersion {
        version: String,
        reason: String,
    },
    DependsOnItself,
    InvalidVersionRequirement {
        dependency: String,
        requirement: String,
        reason: String,
    },
    InvalidGitUrl {
        dependency: String,
        url: String,
    },
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ValidationError::InvalidAddonId { id, reason } => {
                write!(f, "add-on id \"{id}\" is invalid: {reason}")
            }
            ValidationError::EmptyDisplayName => write!(f, "display_name is empty"),
            ValidationError::UnsupportedFormatVersion(version) => write!(
                f,
                "format_version {version} is not supported, expected {FORMAT_VERSION}"
            ),
            ValidationError::InvalidVersion { version, reason } => {
                write!(f, "version \"{version}\" is invalid: {reason}")
            }
            ValidationError::DependsOnItself => write!(f, "the add-on depends on itself"),
            ValidationError::InvalidVersionRequirement {
                dependency,
                requirement,
                reason,
            } => write!(
                f,
                "dependency {dependency} has an invalid version requirement \"{requirement}\": {reason}"
            ),
            ValidationError::InvalidGitUrl { dependency, url } => write!(
                f,
                "dependency {dependency} has an invalid git URL \"{url}\", expected https://github.com/owner/repository"
            ),
        }
    }
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ManifestError::Json(error) => write!(f, "manifest.json could not be read: {error}"),
            ManifestError::Invalid(errors) => {
                write!(f, "manifest.json is invalid:")?;
                for error in errors {
                    write!(f, "\n- {error}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ValidationError {}
impl std::error::Error for ManifestError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(json: &str) -> Result<AddonManifest, ManifestError> {
        AddonManifest::from_json(json.as_bytes())
    }

    fn errors(json: &str) -> Vec<ValidationError> {
        match manifest(json) {
            Err(ManifestError::Invalid(errors)) => errors,
            other => panic!("expected validation errors, got {other:?}"),
        }
    }

    #[test]
    fn reads_a_minimal_manifest() {
        let manifest = manifest(
            r#"{"addon": "core", "display_name": "Perhaps Purloined Core", "format_version": "0.0.2", "version": "0.1.0"}"#,
        )
        .unwrap();
        assert_eq!(manifest.addon, "core");
        assert_eq!(manifest.description, None);
        assert!(manifest.dependencies.is_empty());
        assert_eq!(manifest.parsed_version(), Some(Version::new(0, 1, 0)));
    }

    #[test]
    fn reads_both_dependency_forms() {
        let manifest = manifest(
            r#"{
                "addon": "farm_tools_x_alchemy",
                "display_name": "Farm Tools x Alchemy",
                "format_version": "0.0.2",
                "version": "0.1.0",
                "dependencies": {
                    "farm_tools": "1.2",
                    "alchemy": { "version": "0.3", "git": "https://github.com/owner/alchemy" }
                }
            }"#,
        )
        .unwrap();
        assert_eq!(manifest.dependencies["farm_tools"].version(), "1.2");
        assert_eq!(manifest.dependencies["farm_tools"].git(), None);
        assert_eq!(
            manifest.dependencies["alchemy"].git(),
            Some("https://github.com/owner/alchemy")
        );
    }

    #[test]
    fn reads_an_optional_description() {
        let manifest = manifest(
            r#"{"addon": "a", "display_name": "A", "description": "Adds things.", "format_version": "0.0.2", "version": "1.0.0"}"#,
        )
        .unwrap();
        assert_eq!(manifest.description.as_deref(), Some("Adds things."));
    }

    #[test]
    fn round_trips_through_json() {
        let original = manifest(
            r#"{"addon": "a", "display_name": "A", "format_version": "0.0.2", "version": "1.0.0", "dependencies": {"core": "0.1"}}"#,
        )
        .unwrap();
        let json = serde_json::to_vec(&original).unwrap();
        assert_eq!(AddonManifest::from_json(&json).unwrap(), original);
    }

    #[test]
    fn rejects_unknown_fields() {
        // Catches typos like "dependecies" and the old "name" field.
        assert!(matches!(
            manifest(
                r#"{"addon": "a", "name": "A", "display_name": "A", "format_version": "0.0.2", "version": "1.0.0"}"#
            ),
            Err(ManifestError::Json(_))
        ));
    }

    #[test]
    fn rejects_missing_fields() {
        assert!(matches!(
            manifest(r#"{"addon": "a", "display_name": "A", "format_version": "0.0.2"}"#),
            Err(ManifestError::Json(_))
        ));
    }

    #[test]
    fn rejects_bad_addon_ids() {
        for id in [
            "",
            "Farm",
            "1farm",
            "farm-tools",
            "farm tools",
            &"a".repeat(65),
        ] {
            let json = format!(
                r#"{{"addon": "{id}", "display_name": "A", "format_version": "0.0.2", "version": "1.0.0"}}"#
            );
            assert!(
                matches!(errors(&json)[..], [ValidationError::InvalidAddonId { .. }]),
                "{id:?} should be rejected"
            );
        }
    }

    #[test]
    fn rejects_a_blank_display_name() {
        assert_eq!(
            errors(
                r#"{"addon": "a", "display_name": "  ", "format_version": "0.0.2", "version": "1.0.0"}"#
            ),
            [ValidationError::EmptyDisplayName]
        );
    }

    #[test]
    fn rejects_other_format_versions() {
        assert_eq!(
            errors(
                r#"{"addon": "a", "display_name": "A", "format_version": "0.0.1", "version": "1.0.0"}"#
            ),
            [ValidationError::UnsupportedFormatVersion("0.0.1".into())]
        );
    }

    #[test]
    fn only_accepts_plain_versions() {
        for version in ["1.0", "1.0.0-beta", "1.0.0+build", "v1.0.0"] {
            let json = format!(
                r#"{{"addon": "a", "display_name": "A", "format_version": "0.0.2", "version": "{version}"}}"#
            );
            assert!(
                matches!(errors(&json)[..], [ValidationError::InvalidVersion { .. }]),
                "{version:?} should be rejected"
            );
        }
    }

    #[test]
    fn rejects_bad_dependencies() {
        let found = errors(
            r#"{
                "addon": "a",
                "display_name": "A",
                "format_version": "0.0.2",
                "version": "1.0.0",
                "dependencies": {
                    "a": "1",
                    "b": "not a version",
                    "c": { "version": "1", "git": "https://gitlab.com/owner/c" }
                }
            }"#,
        );
        assert_eq!(found.len(), 3);
        assert!(found.contains(&ValidationError::DependsOnItself));
        assert!(found
            .iter()
            .any(|error| matches!(error, ValidationError::InvalidVersionRequirement { dependency, .. } if dependency == "b")));
        assert!(found
            .iter()
            .any(|error| matches!(error, ValidationError::InvalidGitUrl { dependency, .. } if dependency == "c")));
    }

    #[test]
    fn accepts_github_urls() {
        for url in [
            "https://github.com/owner/repo",
            "https://github.com/owner/repo/",
            "https://github.com/owner/repo.git",
            "https://github.com/Perhaps-Purloined/pp_core_addon",
        ] {
            assert!(is_github_repository_url(url), "{url} should be accepted");
        }
        for url in [
            "http://github.com/owner/repo",
            "https://github.com/owner",
            "https://github.com/owner/repo/issues",
            "https://github.com/owner/repo?tab=readme",
            "https://github.com/owner/..",
            "https://github.com/owner/.",
            "https://github.com/../repo",
            "https://github.com/./repo",
        ] {
            assert!(!is_github_repository_url(url), "{url} should be rejected");
        }
    }

    #[test]
    fn reports_every_problem_at_once() {
        assert_eq!(
            errors(r#"{"addon": "A", "display_name": "", "format_version": "9", "version": "x"}"#)
                .len(),
            4
        );
    }
}
