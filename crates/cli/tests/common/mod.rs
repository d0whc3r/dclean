//! Shared setup of the CLI tests.

use std::path::PathBuf;

/// Switches off the container engine rules in the config folder `config` (the value of
/// `XDG_CONFIG_HOME`), so a test never runs the real `docker` or `podman`. Returns `config`.
pub fn no_engines(config: PathBuf) -> PathBuf {
    let rules = config.join("dclean/rules.d");
    std::fs::create_dir_all(&rules).unwrap();
    std::fs::write(
        rules.join("no-engines.toml"),
        "[[rule]]\nid = \"docker-system-prune\"\nname = \"Docker unused objects\"\nsafety = \"safe\"\nenabled = false\n\n\
         [[rule]]\nid = \"podman\"\nname = \"Podman unused objects\"\nsafety = \"safe\"\nenabled = false\n",
    )
    .unwrap();
    config
}
