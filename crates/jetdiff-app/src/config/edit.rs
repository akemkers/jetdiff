//! Edit only changed settings, keeping comments and unknown keys.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use tempfile::NamedTempFile;
use toml_edit::{Array, DocumentMut, Item, Value};

use super::{Config, TEMPLATE, parse, path};

pub struct ConfigEdit {
    path: PathBuf,
    original: Option<String>,
    initial: Config,
}

impl ConfigEdit {
    pub fn open() -> Result<Self, String> {
        Self::read(path().ok_or("Could not find the config directory")?)
    }

    fn read(path: PathBuf) -> Result<Self, String> {
        let original = read_file(&path)?;
        let initial = parse(original.as_deref().unwrap_or(TEMPLATE))?;
        Ok(Self {
            path,
            original,
            initial,
        })
    }

    pub fn initial(&self) -> &Config {
        &self.initial
    }

    pub fn save(&self, config: &Config) -> Result<(), String> {
        if config == &self.initial {
            return Ok(());
        }
        let text = self.updated(config)?;
        if read_file(&self.path)? != self.original {
            return Err("Settings changed on disk. Reopen Settings and try again.".into());
        }
        let target = if self.original.is_some() {
            self.path.canonicalize().map_err(|e| e.to_string())?
        } else {
            self.path.clone()
        };
        write_file(&target, &text).map_err(|e| format!("{}: {e}", target.display()))
    }

    fn updated(&self, config: &Config) -> Result<String, String> {
        let mut document = self
            .original
            .as_deref()
            .unwrap_or(TEMPLATE)
            .parse::<DocumentMut>()
            .map_err(|e| e.to_string())?;
        let before = &self.initial;
        if before.theme != config.theme {
            replace(&mut document["theme"], config.theme.key());
        }
        if before.font_size != config.font_size {
            let size = config.font_size;
            let value = if size.fract() == 0. {
                Value::from(size as i64)
            } else {
                Value::from(f64::from(size))
            };
            replace(&mut document["font_size"], value);
        }
        if before.fold_unchanged != config.fold_unchanged {
            replace(&mut document["fold_unchanged"], config.fold_unchanged);
        }
        if before.unified != config.unified {
            replace(
                &mut document["diff_mode"],
                if config.unified { "unified" } else { "split" },
            );
        }
        if before.side_panel != config.side_panel {
            replace(&mut document["side_panel"]["open"], config.side_panel.open);
        }
        if before.terminal.icons != config.terminal.icons {
            replace(&mut document["terminal"]["icons"], config.terminal.icons);
        }
        if before.terminal.smooth_scroll != config.terminal.smooth_scroll {
            replace(
                &mut document["terminal"]["smooth_scroll"],
                config.terminal.smooth_scroll,
            );
        }
        let walkthrough = &config.walkthrough;
        if before.walkthrough.command != walkthrough.command {
            replace(
                &mut document["walkthrough"]["command"],
                command_array(&walkthrough.command),
            );
        }
        if before.walkthrough.model != walkthrough.model {
            replace(
                &mut document["walkthrough"]["model"],
                walkthrough.model.as_str(),
            );
        }
        if before.walkthrough.language != walkthrough.language {
            replace(
                &mut document["walkthrough"]["language"],
                walkthrough.language.as_str(),
            );
        }
        let text = document.to_string();
        if parse(&text)? != *config {
            return Err("Could not encode settings".into());
        }
        Ok(text)
    }

    pub fn command_text(&self) -> String {
        command_array(&self.initial.walkthrough.command).to_string()
    }

    pub fn parse_command(text: &str) -> Result<Vec<String>, String> {
        let command: Vec<String> = text
            .parse::<toml::Value>()
            .ok()
            .and_then(|value| value.try_into().ok())
            .ok_or("Use a list of strings, like [\"claude\"]")?;
        if command
            .first()
            .is_none_or(|program| program.trim().is_empty())
        {
            return Err("Enter a walkthrough command".into());
        }
        Ok(command)
    }
}

fn command_array(command: &[String]) -> Array {
    command.iter().map(String::as_str).collect()
}

fn replace(item: &mut Item, value: impl Into<Value>) {
    let mut value = value.into();
    if let Some(previous) = item.as_value() {
        *value.decor_mut() = previous.decor().clone();
    }
    *item = Item::Value(value);
}

fn read_file(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == ErrorKind::NotFound && !path.is_symlink() => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn write_file(path: &Path, text: &str) -> std::io::Result<()> {
    let directory = path.parent().unwrap();
    fs::create_dir_all(directory)?;
    let mut file = NamedTempFile::new_in(directory)?;
    if let Ok(metadata) = path.metadata() {
        file.as_file().set_permissions(metadata.permissions())?;
    }
    file.write_all(text.as_bytes())?;
    file.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jetdiff_viewmodel::ThemeName;

    #[test]
    fn command_needs_a_program_and_string_arguments() {
        for invalid in ["[]", r#"[""]"#, r#"["claude", 1]"#, "claude"] {
            assert!(ConfigEdit::parse_command(invalid).is_err());
        }
    }

    #[test]
    fn preserves_comments_and_fills_missing_tables() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.toml");
        fs::write(&path, "# custom\nfont_size = 17 # zoom\nunknown = 5\n").unwrap();
        let edit = ConfigEdit::read(path.clone()).unwrap();
        let mut config = edit.initial().clone();
        config.theme = ThemeName::Christmas;
        config.font_size = 18.;
        config.side_panel.open = true;
        config.terminal.icons = false;
        config.walkthrough.command = vec!["claude".into(), "two words".into()];
        edit.save(&config).unwrap();
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .starts_with("# custom\nfont_size = 18 # zoom\nunknown = 5\n")
        );
        let reopened = ConfigEdit::read(path).unwrap();
        assert_eq!(reopened.initial(), &config);
        assert_eq!(
            ConfigEdit::parse_command(&reopened.command_text()).unwrap(),
            config.walkthrough.command
        );
    }

    #[test]
    fn rejects_invalid_settings_and_external_edits() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.toml");
        let edit = ConfigEdit::read(path.clone()).unwrap();
        let mut config = edit.initial().clone();
        config.font_size = 100.;
        assert!(edit.save(&config).is_err());
        assert!(!path.exists());
        fs::write(&path, "font_size = 12").unwrap();
        config.font_size = 18.;
        assert!(edit.save(&config).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "font_size = 12");
    }
}
