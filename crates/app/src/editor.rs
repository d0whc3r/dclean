//! Opens a text in the editor of the user, for `dclean rules edit` and the TUI.

use std::path::Path;

use crate::AppError;

/// Writes `text` to a temporary `.toml` file, opens it in `$VISUAL`, `$EDITOR`, or the default
/// editor (`vi`, or `notepad` on Windows), and returns the text after the editor exits. A command
/// with arguments, such as `code -w`, works.
pub fn edit_in_editor(text: &str, name: &str) -> Result<String, AppError> {
    let file = std::env::temp_dir().join(format!("dclean-{}-{name}.toml", std::process::id()));
    std::fs::write(&file, text)?;
    let result = run_editor(&file).and_then(|()| Ok(std::fs::read_to_string(&file)?));
    let _ = std::fs::remove_file(&file);
    result
}

fn run_editor(file: &Path) -> Result<(), AppError> {
    let editor = ["VISUAL", "EDITOR"]
        .into_iter()
        .find_map(|v| std::env::var(v).ok().filter(|e| !e.trim().is_empty()))
        .unwrap_or_else(|| if cfg!(windows) { "notepad" } else { "vi" }.into());
    // The shell splits the editor command; the file goes as one argument.
    let script = format!("{editor} {}", dclean_core::shell::arg(1));
    let status = dclean_core::shell::shell(&script, &[file.display().to_string()]).status()?;
    if !status.success() {
        return Err(AppError::new(format!(
            "the editor {editor} failed: {status}"
        )));
    }
    Ok(())
}
