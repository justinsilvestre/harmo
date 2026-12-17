//! A small command-line parser: positional arguments plus repeatable `--name value` options.

use std::collections::HashMap;

/// Options that take no value.
const SWITCHES: &[&str] = &[
    "json",
    "help",
    "cadences",
    "disagreements",
    "progressive",
    "offer-delays",
    "embellish",
    "substitute",
    "second",
    "expert",
    "detail",
    "trials",
    "alternatives",
    "sources",
    "code",
    "contrast",
    "facts",
    "path",
    "trace",
    "all",
    "causes",
    "calibration",
    "lone",
    "regions",
    "ranked-first",
    "texture",
    "per-piece",
];

pub struct Args {
    positional: Vec<String>,
    options: HashMap<String, Vec<String>>,
}

impl Args {
    pub fn parse(arguments: impl Iterator<Item = String>) -> Args {
        let mut positional = Vec::new();
        let mut options: HashMap<String, Vec<String>> = HashMap::new();
        let mut arguments = arguments.peekable();
        while let Some(argument) = arguments.next() {
            let Some(name) = argument.strip_prefix("--") else {
                positional.push(argument);
                continue;
            };
            let value = if SWITCHES.contains(&name) { Some("true".to_string()) } else { arguments.next() };
            options.entry(name.to_string()).or_default().extend(value);
        }
        Args { positional, options }
    }

    pub fn command(&self) -> Option<&str> {
        self.positional.first().map(String::as_str)
    }

    /// Returns the positional argument after the command.
    pub fn positional(&self, index: usize) -> Option<&str> {
        self.positional.get(index + 1).map(String::as_str)
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        self.options.get(name).and_then(|v| v.last()).map(String::as_str)
    }

    pub fn values(&self, name: &str) -> Vec<String> {
        self.options.get(name).cloned().unwrap_or_default()
    }

    /// Reports whether `--help` or `-h` was given anywhere on the command line.
    pub fn wants_help(&self) -> bool {
        self.has("help") || self.positional.iter().any(|p| p == "-h")
    }

    pub fn has(&self, name: &str) -> bool {
        self.options.contains_key(name)
    }

    pub fn number(&self, name: &str) -> Result<Option<f64>, String> {
        let parse = |v: &str| v.parse::<f64>().map_err(|_| format!("--{name} expects a number, got {v}"));
        self.value(name).map(parse).transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Args {
        Args::parse(line.split_whitespace().map(String::from))
    }

    #[test]
    fn a_switch_does_not_take_the_next_option_as_its_value() {
        assert_eq!(parse("bench --cadences --weights w.json").value("weights"), Some("w.json"));
    }

    #[test]
    fn offer_delays_does_not_take_the_next_option_as_its_value() {
        assert_eq!(parse("bench --offer-delays --compare a.json").value("compare"), Some("a.json"));
    }

    #[test]
    fn path_does_not_take_the_next_option_as_its_value() {
        assert_eq!(parse("explain s.mxl 6.1 --path --reading iv").value("reading"), Some("iv"));
    }

    #[test]
    fn every_option_read_as_a_switch_is_listed_as_one() {
        let unlisted =
            switches_read_in_source().into_iter().filter(|name| !SWITCHES.contains(&name.as_str()));
        assert_eq!(unlisted.collect::<Vec<_>>(), Vec::<String>::new());
    }

    /// Returns the names that the source files of the command line read with `has("...")`.
    fn switches_read_in_source() -> Vec<String> {
        let source_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let files =
            rust_files_in(&source_dir).into_iter().filter_map(|path| std::fs::read_to_string(path).ok());
        let names = files.flat_map(|text| {
            text.split(".has(\"")
                .skip(1)
                .map(|rest| rest.split('"').next().unwrap().to_string())
                .collect::<Vec<_>>()
        });
        names.collect()
    }

    /// Returns the Rust files in a folder and its subfolders.
    fn rust_files_in(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
        let entries = std::fs::read_dir(folder).unwrap().filter_map(|entry| Some(entry.ok()?.path()));
        entries
            .flat_map(|path| match path.is_dir() {
                true => rust_files_in(&path),
                false => {
                    path.extension().is_some_and(|ext| ext == "rs").then_some(path).into_iter().collect()
                }
            })
            .collect()
    }
}
