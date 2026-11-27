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

    /// Describe all of a region's open issues so that no two show the same
    /// story: if an issue's chain step is already taken, it takes the other
    /// chain of its focus (and then the next step).
    pub fn describe_all<'a>(&'a self, region: &Region) -> Vec<Option<Described<'a>>> {
        let mut used: Vec<(usize, usize)> = Vec::new(); // (chain index in self.chains, step)
        region
            .issues
            .iter()
            .map(|issue| {
                let idx: Vec<usize> = self
                    .chains
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.focus == issue.need && !c.steps.is_empty())
                    .map(|(i, _)| i)
                    .collect();
                if idx.is_empty() {
                    return None;
                }
                let mut h: u64 = 1469598103934665603;
                for b in region.name.bytes() {
                    h = (h ^ b as u64).wrapping_mul(1099511628211);
                }
                let start = (h % idx.len() as u64) as usize;
                let tier = issue.tier.max(1) as usize;
                let mut pick = None;
                'outer: for bump in 0..5 {
                    for k in 0..idx.len() {
                        let ci = idx[(start + k) % idx.len()];
                        let step = (tier + bump).min(self.chains[ci].steps.len());
                        if !used.contains(&(ci, step)) {
                            pick = Some((ci, step));
                            break 'outer;
                        }
                    }
                }
                let (ci, step) = pick.unwrap_or((idx[start], tier.min(self.chains[idx[start]].steps.len())));
                used.push((ci, step));
                let chain = &self.chains[ci];
                let st = &chain.steps[step - 1];
                Some(Described {
                    chain: &chain.name,
                    step,
                    steps: chain.steps.len(),
                    title: &st.title,
                    story: &st.story,
                })
            })
            .collect()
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

    #[test]
    fn a_region_never_shows_the_same_issue_twice() {
        let c = default_catalog();
        let mut w = World::new(Config::default(), vec!["Coldwater".into()], vec![]);
        for i in w.regions[0].issues.iter_mut() {
            i.need = Focus::Makers;
            i.tier = 1;
        }
        let d = c.describe_all(&w.regions[0]);
        let titles: Vec<&str> = d.iter().map(|x| x.as_ref().unwrap().title).collect();
        let mut uniq = titles.clone();
        uniq.sort();
        uniq.dedup();
        assert_eq!(uniq.len(), titles.len(), "{titles:?}");
    }
}
