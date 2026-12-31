use crate::{model::Case, study::Study};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Owners {
    names: Vec<String>,
    pub here: bool,
}
impl Owners {
    pub fn from_drafts<T>(
        s: &Study,
        drafts: &BTreeMap<(String, usize, String), T>,
        is_dirty: impl Fn(&T, &Case) -> bool,
    ) -> Self {
        let mut result = Self::default();
        for ((uid, i, name), d) in drafts {
            if uid != &s.project.uid {
                continue;
            }
            let Some(c) = s.project.cases.get(*i).filter(|v| &v.name == name) else {
                continue;
            };
            if is_dirty(d, c) {
                result.here |= *i == s.selected;
                result.names.push(if name.trim().is_empty() {
                    (i + 1).to_string()
                } else {
                    name.clone()
                });
            }
        }
        result
    }
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}
impl std::fmt::Display for Owners {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.names.join(", "))
    }
}
