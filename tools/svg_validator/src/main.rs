use std::collections::{BTreeSet, HashSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
struct PaletteFile {
    colors: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AssetEntry {
    pub id: String,
    pub path: String,
    pub category: String,
    pub width: u32,
    pub height: u32,
    pub view_box: String,
    pub groups: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AssetManifest {
    pub version: String,
    pub total_assets: usize,
    pub categories: Vec<String>,
    pub assets: Vec<AssetEntry>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ValidationReport {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub width: u32,
    pub height: u32,
    pub view_box: String,
    pub groups: Vec<String>,
}

const FORBIDDEN_TAGS: &[&str] = &["image", "foreignObject", "script"];
const COLOR_ATTRS: &[&str] = &["fill", "stroke", "stop-color", "color", "flood-color", "lighting-color"];

pub fn load_palette_colors(palette_path: &Path) -> Result<HashSet<String>, String> {
    let raw = fs::read_to_string(palette_path)
        .map_err(|e| format!("Failed to read palette '{}': {e}", palette_path.display()))?;
    let parsed: PaletteFile = serde_json::from_str(&raw)
        .map_err(|e| format!("Failed to parse palette '{}': {e}", palette_path.display()))?;
    Ok(parsed
        .colors
        .values()
        .map(|c| normalize_hex_color(c).unwrap_or_else(|| c.to_ascii_lowercase()))
        .collect())
}

/// Normalizes `#RGB`, `#RRGGBB`, or `#RRGGBBAA` into lowercase `#rrggbb`.
pub fn normalize_hex_color(raw: &str) -> Option<String> {
    let s = raw.trim();
    if !s.starts_with('#') {
        return None;
    }
    let hex = &s[1..];
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match hex.len() {
        3 => {
            let mut chars = hex.chars();
            let r = chars.next()?;
            let g = chars.next()?;
            let b = chars.next()?;
            Some(format!("#{r}{r}{g}{g}{b}{b}").to_ascii_lowercase())
        }
        6 => Some(format!("#{hex}").to_ascii_lowercase()),
        8 => Some(format!("#{}", &hex[..6]).to_ascii_lowercase()),
        _ => None,
    }
}

/// Extracts all `#...` hex color literals from a string (e.g. a CSS `style` attribute).
fn extract_hex_colors(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                i += 1;
            }
            if let Some(norm) = normalize_hex_color(&text[start..i]) {
                out.push(norm);
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Validates a single SVG XML string against VOIDFALL rules.
pub fn validate_svg_str(
    xml: &str,
    palette: &HashSet<String>,
    strict_palette: bool,
) -> ValidationReport {
    let mut report = ValidationReport::default();

    let doc = match roxmltree::Document::parse(xml) {
        Ok(d) => d,
        Err(e) => {
            report.errors.push(format!("Invalid XML: {e}"));
            return report;
        }
    };

    let root = doc.root_element();
    if root.tag_name().name() != "svg" {
        report.errors.push(format!(
            "Root element must be <svg>, found <{}>",
            root.tag_name().name()
        ));
    }

    match root.tag_name().namespace() {
        Some("http://www.w3.org/2000/svg") => {}
        other => {
            report.errors.push(format!(
                "Root <svg> must have xmlns=\"http://www.w3.org/2000/svg\", found {other:?}"
            ));
        }
    }

    match root.attribute("viewBox") {
        Some(vb) if !vb.trim().is_empty() => {
            let nums: Vec<Result<f64, _>> =
                vb.split_whitespace().map(|p| p.parse::<f64>()).collect();
            if nums.len() != 4 || nums.iter().any(|n| n.is_err()) {
                report
                    .errors
                    .push(format!("Invalid viewBox '{vb}': expected 4 numbers"));
            } else {
                let w = *nums[2].as_ref().unwrap();
                let h = *nums[3].as_ref().unwrap();
                if w <= 0.0 || h <= 0.0 {
                    report
                        .errors
                        .push(format!("viewBox width and height must be > 0, got '{vb}'"));
                }
            }
            report.view_box = vb.trim().to_string();
        }
        _ => {
            report
                .errors
                .push("Missing explicit viewBox attribute on <svg>".to_string());
        }
    }

    match root.attribute("width") {
        Some(w_str) => match w_str.trim().parse::<u32>() {
            Ok(w) if w > 0 => report.width = w,
            _ => report.errors.push(format!(
                "Attribute width must be a positive integer, found '{w_str}'"
            )),
        },
        None => report.errors.push("Missing integer width attribute on <svg>".to_string()),
    }

    match root.attribute("height") {
        Some(h_str) => match h_str.trim().parse::<u32>() {
            Ok(h) if h > 0 => report.height = h,
            _ => report.errors.push(format!(
                "Attribute height must be a positive integer, found '{h_str}'"
            )),
        },
        None => report.errors.push("Missing integer height attribute on <svg>".to_string()),
    }

    let mut groups = BTreeSet::new();

    for node in doc.descendants() {
        if node.is_element() {
            let tag = node.tag_name().name();
            if FORBIDDEN_TAGS.contains(&tag) {
                report
                    .errors
                    .push(format!("Forbidden element <{tag}> found in SVG"));
            }

            if tag == "g" {
                if let Some(id) = node.attribute("id") {
                    if !id.trim().is_empty() {
                        groups.insert(id.trim().to_string());
                    }
                }
            }

            for attr in node.attributes() {
                let name = attr.name();
                let val = attr.value();

                // Check external http/https references (ignoring XML namespace declarations).
                if !name.starts_with("xmlns")
                    && (val.contains("http://") || val.contains("https://"))
                {
                    report.errors.push(format!(
                        "Forbidden external URL reference in attribute '{name}': '{val}'"
                    ));
                }

                // Check palette hex colors.
                if COLOR_ATTRS.contains(&name) || name == "style" {
                    for color in extract_hex_colors(val) {
                        if !palette.is_empty() && !palette.contains(&color) {
                            let msg = format!("Off-palette color {color} in attribute '{name}'");
                            if strict_palette {
                                report.errors.push(msg);
                            } else {
                                report.warnings.push(msg);
                            }
                        }
                    }
                }
            }
        } else if node.is_text() {
            if let Some(txt) = node.text() {
                if txt.contains("http://") || txt.contains("https://") {
                    report
                        .errors
                        .push("Forbidden external URL reference in SVG text content".to_string());
                }
            }
        }
    }

    report.groups = groups.into_iter().collect();
    report
}

fn collect_svg_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if !dir.exists() {
        return Ok(());
    }
    let entries =
        fs::read_dir(dir).map_err(|e| format!("Failed to read '{}': {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Directory entry error: {e}"))?;
        let path = entry.path();
        if path.is_dir() {
            collect_svg_files(&path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("svg") {
            out.push(path);
        }
    }
    Ok(())
}

fn derive_category(svg_root: &Path, file_path: &Path) -> String {
    if let Ok(rel) = file_path.strip_prefix(svg_root) {
        if let Some(first) = rel.components().next() {
            let s = first.as_os_str().to_string_lossy();
            if rel.components().count() > 1 {
                return s.to_string();
            }
        }
    }
    "uncategorized".to_string()
}

pub fn run_validation(
    svg_dir: &Path,
    palette_path: &Path,
    manifest_path: &Path,
    strict_palette: bool,
) -> Result<(AssetManifest, Vec<String>), Vec<String>> {
    let palette = if palette_path.exists() {
        load_palette_colors(palette_path).map_err(|e| vec![e])?
    } else {
        HashSet::new()
    };

    let mut files = Vec::new();
    collect_svg_files(svg_dir, &mut files).map_err(|e| vec![e])?;
    files.sort();

    let mut all_errors = Vec::new();
    let mut all_warnings = Vec::new();
    let mut assets = Vec::new();
    let mut categories = BTreeSet::new();

    for file in &files {
        let content = match fs::read_to_string(file) {
            Ok(c) => c,
            Err(e) => {
                all_errors.push(format!("{}: failed to read: {e}", file.display()));
                continue;
            }
        };

        let report = validate_svg_str(&content, &palette, strict_palette);
        for err in report.errors {
            all_errors.push(format!("{}: {err}", file.display()));
        }
        for warn in report.warnings {
            all_warnings.push(format!("{}: {warn}", file.display()));
        }

        let category = derive_category(svg_dir, file);
        categories.insert(category.clone());

        let id = file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();

        let rel_path = file
            .to_string_lossy()
            .replace('\\', "/");

        assets.push(AssetEntry {
            id,
            path: rel_path,
            category,
            width: report.width,
            height: report.height,
            view_box: report.view_box,
            groups: report.groups,
        });
    }

    if !all_errors.is_empty() {
        return Err(all_errors);
    }

    let manifest = AssetManifest {
        version: "1.0.0".to_string(),
        total_assets: assets.len(),
        categories: categories.into_iter().collect(),
        assets,
    };

    if let Some(parent) = manifest_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| vec![format!("Failed to create manifest directory: {e}")])?;
        }
    }
    let json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| vec![format!("Failed to serialize manifest: {e}")])?;
    fs::write(manifest_path, json)
        .map_err(|e| vec![format!("Failed to write '{}': {e}", manifest_path.display())])?;

    Ok((manifest, all_warnings))
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut strict_palette = false;
    let mut svg_dir = PathBuf::from("assets/svg");
    let mut palette_path = PathBuf::from("assets/palettes/voidfall_palette.json");
    let mut manifest_path = PathBuf::from("assets/asset_manifest.json");

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--strict-palette" => strict_palette = true,
            "--svg-dir" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    svg_dir = PathBuf::from(v);
                }
            }
            "--palette" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    palette_path = PathBuf::from(v);
                }
            }
            "--manifest" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    manifest_path = PathBuf::from(v);
                }
            }
            other => {
                eprintln!("Unknown argument: {other}");
                process::exit(2);
            }
        }
        i += 1;
    }

    match run_validation(&svg_dir, &palette_path, &manifest_path, strict_palette) {
        Ok((manifest, warnings)) => {
            for w in &warnings {
                eprintln!("WARN: {w}");
            }
            println!(
                "Validated {} SVG(s) across {} categories -> {}",
                manifest.total_assets,
                manifest.categories.len(),
                manifest_path.display()
            );
        }
        Err(errors) => {
            for e in &errors {
                eprintln!("ERROR: {e}");
            }
            process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_palette() -> HashSet<String> {
        ["#0b0914", "#9d4edd", "#e0aaff"]
            .into_iter()
            .map(String::from)
            .collect()
    }

    #[test]
    fn valid_svg_passes_and_extracts_groups_and_dimensions() {
        let svg = r##"
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24">
  <g id="body">
    <rect x="4" y="4" width="16" height="16" fill="#9d4edd" stroke="#0b0914"/>
  </g>
  <g id="glow">
    <circle cx="12" cy="12" r="3" fill="#e0aaff"/>
  </g>
</svg>"##;
        let report = validate_svg_str(svg, &test_palette(), true);
        assert!(report.errors.is_empty(), "Unexpected errors: {:?}", report.errors);
        assert!(report.warnings.is_empty());
        assert_eq!(report.width, 24);
        assert_eq!(report.height, 24);
        assert_eq!(report.view_box, "0 0 24 24");
        assert_eq!(report.groups, vec!["body", "glow"]);
    }

    #[test]
    fn forbids_image_foreign_object_script_and_external_urls() {
        let svg = r##"
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="16" height="16">
  <image href="https://example.com/a.png"/>
  <foreignObject/>
  <script>alert(1)</script>
</svg>"##;
        let report = validate_svg_str(svg, &test_palette(), false);
        assert!(report.errors.iter().any(|e| e.contains("<image>")));
        assert!(report.errors.iter().any(|e| e.contains("<foreignObject>")));
        assert!(report.errors.iter().any(|e| e.contains("<script>")));
        assert!(report.errors.iter().any(|e| e.contains("external URL")));
    }

    #[test]
    fn off_palette_warns_by_default_and_errors_in_strict_mode() {
        let svg = r##"
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="16" height="16">
  <rect width="16" height="16" fill="#123456"/>
</svg>"##;
        let warn_report = validate_svg_str(svg, &test_palette(), false);
        assert!(warn_report.errors.is_empty());
        assert_eq!(warn_report.warnings.len(), 1);

        let strict_report = validate_svg_str(svg, &test_palette(), true);
        assert!(strict_report.warnings.is_empty());
        assert_eq!(strict_report.errors.len(), 1);
    }

    #[test]
    fn missing_viewbox_or_integer_dimensions_fails() {
        let svg = r##"
<svg xmlns="http://www.w3.org/2000/svg" width="16.5" height="abc">
  <rect width="10" height="10" fill="#9d4edd"/>
</svg>"##;
        let report = validate_svg_str(svg, &test_palette(), false);
        assert!(report.errors.len() >= 3);
    }
}
