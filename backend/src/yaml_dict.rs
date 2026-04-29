//! YAML master dictionary — global replacements and file exceptions.

use std::path::Path;

use slate_lib::AppError;
pub use slate_lib::types::YamlDict;

/// Load a `YamlDict` from a YAML file on disk.
pub fn load(path: &Path) -> Result<YamlDict, AppError> {
    let source = std::fs::read_to_string(path)?;
    serde_yml::from_str(&source).map_err(|e| AppError::Yaml(e.to_string()))
}

/// Save a `YamlDict` to a YAML file on disk.
pub fn save(path: &Path, dict: &YamlDict) -> Result<(), AppError> {
    let yaml = serde_yml::to_string(dict).map_err(|e| AppError::Yaml(e.to_string()))?;
    std::fs::write(path, yaml)?;
    Ok(())
}
