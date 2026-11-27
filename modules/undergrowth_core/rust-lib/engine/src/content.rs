//! Game content: what issues *are*. Display only — the rules see an issue as
//! (focus, tier, progress); the catalog gives it a name, a story and a chain
//! it belongs to. An age may ship its own catalog (`AgeConfig::catalog`);
//! otherwise the built-in one is used. Edit `content/issues.json`.

use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueStep {
    pub title: String,
    pub story: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chain {
    pub focus: Focus,
    pub name: String,
    pub steps: Vec<IssueStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalog {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub about: String,
    pub chains: Vec<Chain>,
    #[serde(default)]
    pub regions: BTreeMap<String, String>,
}

/// The built-in catalog.
pub fn default_catalog() -> &'static Catalog {
    static CAT: OnceLock<Catalog> = OnceLock::new();
    CAT.get_or_init(|| serde_json::from_str(include_str!("../content/issues.json")).expect("built-in catalog parses"))
}

/// What an issue is about: (chain name, step 1-5 of N, title, story).
pub struct Described<'a> {
    pub chain: &'a str,
    pub step: usize,
    pub steps: usize,
    pub title: &'a str,
    pub story: &'a str,
}

impl Catalog {
    /// Each region keeps one chain per focus, chosen deterministically; the
    /// issue's tier is its step in that chain.
    pub fn describe(&self, region: &Region, issue: &Issue) -> Option<Described<'_>> {
        let chains: Vec<&Chain> = self
            .chains
            .iter()
            .filter(|c| c.focus == issue.need && !c.steps.is_empty())
            .collect();
        if chains.is_empty() {
            return None;
        }
        let mut h: u64 = 1469598103934665603;
        for b in region.name.bytes() {
            h = (h ^ b as u64).wrapping_mul(1099511628211);
        }
        let chain = chains[(h % chains.len() as u64) as usize];
        let step = (issue.tier.max(1) as usize).min(chain.steps.len());
        let s = &chain.steps[step - 1];
        Some(Described {
            chain: &chain.name,
            step,
            steps: chain.steps.len(),
            title: &s.title,
            story: &s.story,
        })
    }

    pub fn region_blurb(&self, name: &str) -> &str {
        self.regions.get(name).map(String::as_str).unwrap_or("")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_catalog_covers_every_focus_and_region() {
        let c = default_catalog();
        for f in Focus::ALL {
            assert!(c.chains.iter().any(|ch| ch.focus == f && ch.steps.len() == 5), "{f:?}");
        }
        assert_eq!(c.regions.len(), 12);
        let w = World::new(Config::default(), vec!["Coldwater".into()], vec![]);
        let r = &w.regions[0];
        let d = c.describe(r, &r.issues[0]).unwrap();
        assert!(!d.title.is_empty() && d.step == 1);
        assert!(!c.region_blurb("Coldwater").is_empty());
    }
}
