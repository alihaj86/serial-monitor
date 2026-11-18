use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Mode {
    Include,
    Exclude,
    Highlight,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Filter {
    pub enabled: bool,
    pub pattern: String,
    pub case_sensitive: bool,
    pub regex: bool,
    pub color: [u8; 3],
    pub mode: Mode,
}
impl Default for Filter {
    fn default() -> Self {
        Self {
            enabled: true,
            pattern: String::new(),
            case_sensitive: false,
            regex: false,
            color: [255, 190, 70],
            mode: Mode::Highlight,
        }
    }
}
pub struct Engine {
    rules: Vec<(Filter, Option<Regex>)>,
    pub errors: Vec<Option<String>>,
}
impl Engine {
    pub fn new(filters: &[Filter]) -> Self {
        let mut errors = Vec::new();
        let rules = filters
            .iter()
            .map(|f| {
                let result = RegexBuilder::new(&if f.regex {
                    f.pattern.clone()
                } else {
                    regex::escape(&f.pattern)
                })
                .case_insensitive(!f.case_sensitive)
                .size_limit(1 << 20)
                .build();
                errors.push(result.as_ref().err().map(ToString::to_string));
                (f.clone(), result.ok())
            })
            .collect();
        Self { rules, errors }
    }
    pub fn evaluate(&self, text: &str) -> (bool, Option<[u8; 3]>, Vec<bool>) {
        let matches: Vec<bool> = self
            .rules
            .iter()
            .map(|(f, r)| f.enabled && r.as_ref().is_some_and(|r| r.is_match(text)))
            .collect();
        let includes = self
            .rules
            .iter()
            .any(|(f, r)| f.enabled && f.mode == Mode::Include && r.is_some());
        let included = self
            .rules
            .iter()
            .zip(&matches)
            .any(|((f, _), m)| *m && f.mode == Mode::Include);
        let excluded = self
            .rules
            .iter()
            .zip(&matches)
            .any(|((f, _), m)| *m && f.mode == Mode::Exclude);
        let color = self
            .rules
            .iter()
            .zip(&matches)
            .find(|(_, m)| **m)
            .map(|((f, _), _)| f.color);
        ((!includes || included) && !excluded, color, matches)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn semantics() {
        let mut f = Filter {
            pattern: "error".into(),
            mode: Mode::Include,
            ..Filter::default()
        };
        assert!(Engine::new(&[f.clone()]).evaluate("ERROR").0);
        assert!(!Engine::new(&[f.clone()]).evaluate("info").0);
        f.case_sensitive = true;
        assert!(!Engine::new(&[f.clone()]).evaluate("ERROR").0);
        f.regex = true;
        f.pattern = "err.*".into();
        let x = Filter {
            pattern: "fatal".into(),
            mode: Mode::Exclude,
            ..Filter::default()
        };
        assert!(!Engine::new(&[f.clone(), x]).evaluate("error fatal").0);
        let h = Filter {
            color: [1, 2, 3],
            ..f.clone()
        };
        assert_eq!(Engine::new(&[h, f]).evaluate("error").1, Some([1, 2, 3]));
    }
    #[test]
    fn invalid_regex() {
        let f = Filter {
            regex: true,
            pattern: "[".into(),
            ..Filter::default()
        };
        assert!(Engine::new(&[f]).errors[0].is_some());
    }
    #[test]
    fn highlight_does_not_hide_and_disabled_rules_do_not_match() {
        let h = Filter {
            pattern: "warn".into(),
            ..Filter::default()
        };
        let e = Engine::new(&[h]);
        assert!(e.evaluate("ordinary").0);
        assert_eq!(e.evaluate("WARN").1, Some([255, 190, 70]));
        let disabled = Filter {
            enabled: false,
            mode: Mode::Include,
            ..Filter::default()
        };
        assert!(Engine::new(&[disabled]).evaluate("anything").0);
    }
    #[test]
    fn includes_are_or_and_exclusion_wins() {
        let rules = vec![
            Filter {
                pattern: "alpha".into(),
                mode: Mode::Include,
                ..Filter::default()
            },
            Filter {
                pattern: "beta".into(),
                mode: Mode::Include,
                ..Filter::default()
            },
            Filter {
                pattern: "secret".into(),
                mode: Mode::Exclude,
                ..Filter::default()
            },
        ];
        let engine = Engine::new(&rules);
        assert!(engine.evaluate("alpha").0);
        assert!(engine.evaluate("beta").0);
        assert!(!engine.evaluate("gamma").0);
        assert!(!engine.evaluate("alpha secret").0);
    }
}
