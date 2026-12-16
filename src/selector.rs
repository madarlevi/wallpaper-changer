//! The picking algorithm.
//!
//! 1. **Group**: weighted random choice among the enabled, non-empty groups, where
//!    - the last `group_cooldown` groups are excluded (capped at `groups - 1`, so something is always pickable),
//!    - the weight is `base(weighting) × user weight × freshness`, and
//!    - freshness grows with the number of picks since the group was last shown
//!      (`(age / n) ^ freshness_bias`), so long-unseen groups are more likely.
//! 2. **Image** inside the group, by [`ImageOrder`]:
//!    - `Shuffle`: a shuffled "bag" per group; every image comes once before any repeats,
//!      and a new bag never starts with the image that ended the previous one.
//!    - `Random`: uniform, but never the same image twice in a row.
//!    - `Sequential`: alphabetical, wraps around.
//!
//! The state is serializable, so the rotation continues across restarts.

use crate::config::{GroupWeighting, ImageOrder, Mode, Selection};
use crate::scan::Group;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

/// How many recent group keys are remembered.
const RECENT_CAP: usize = 64;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModeState {
    /// Number of picks made so far.
    pub tick: u64,
    /// Recently picked group keys, most recent last.
    pub recent_groups: VecDeque<String>,
    /// Tick at which each group was last picked.
    pub group_last_tick: HashMap<String, u64>,
    /// Remaining images of the current shuffle bag per group (popped from the end).
    pub bags: HashMap<String, Vec<PathBuf>>,
    /// Last image shown per group.
    pub last_image: HashMap<String, PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub group: String,
    pub image: PathBuf,
}

impl ModeState {
    /// Picks the next image. Returns `None` if no enabled group has any image.
    pub fn pick(
        &mut self,
        groups: &[Group],
        mode: &Mode,
        sel: &Selection,
        rng: &mut fastrand::Rng,
    ) -> Option<Pick> {
        self.prune(groups);

        let eligible: Vec<(&Group, f64)> = groups
            .iter()
            .filter(|g| !g.images.is_empty())
            .filter_map(|g| {
                let s = mode.group_settings(&g.key);
                (s.enabled && s.weight.is_finite() && s.weight > 0.0).then_some((g, s.weight))
            })
            .collect();
        if eligible.is_empty() {
            return None;
        }

        let n = eligible.len();
        let blocked = self.recently_used(sel.group_cooldown.min(n - 1), &eligible);
        let candidates: Vec<(&Group, f64)> = eligible
            .iter()
            .copied()
            .filter(|(g, _)| !blocked.contains(g.key.as_str()))
            .collect();

        let bias = if sel.freshness_bias.is_finite() {
            sel.freshness_bias.max(0.0)
        } else {
            0.0
        };
        let weights: Vec<f64> = candidates
            .iter()
            .map(|(g, user_weight)| {
                let count = g.images.len() as f64;
                let base = match sel.group_weighting {
                    GroupWeighting::Equal => 1.0,
                    GroupWeighting::ImageCount => count,
                    GroupWeighting::SqrtImageCount => count.sqrt(),
                };
                let fresh = (self.age(&g.key, n) as f64 / n as f64).powf(bias);
                base * user_weight * fresh
            })
            .collect();

        let group = candidates[weighted_index(&weights, rng)].0;
        let image = self.pick_image(group, sel.image_order, rng);
        self.record(&group.key, &image);
        Some(Pick {
            group: group.key.clone(),
            image,
        })
    }

    /// Keys of the last `k` distinct eligible groups.
    fn recently_used<'a>(&'a self, k: usize, eligible: &[(&Group, f64)]) -> HashSet<&'a str> {
        let mut blocked = HashSet::new();
        if k == 0 {
            return blocked;
        }
        for key in self.recent_groups.iter().rev() {
            if eligible.iter().any(|(g, _)| &g.key == key) {
                blocked.insert(key.as_str());
                if blocked.len() >= k {
                    break;
                }
            }
        }
        blocked
    }

    /// Picks since the group was last shown, in `1..=2n`; never shown counts as `2n`.
    fn age(&self, key: &str, n: usize) -> u64 {
        let cap = 2 * n as u64;
        match self.group_last_tick.get(key) {
            Some(&t) => self.tick.saturating_sub(t).clamp(1, cap),
            None => cap,
        }
    }

    fn pick_image(&mut self, group: &Group, order: ImageOrder, rng: &mut fastrand::Rng) -> PathBuf {
        let images = &group.images;
        let last = self.last_image.get(&group.key);
        if images.len() == 1 {
            return images[0].clone();
        }
        match order {
            ImageOrder::Shuffle => {
                let existing: HashSet<&PathBuf> = images.iter().collect();
                let bag = self.bags.entry(group.key.clone()).or_default();
                bag.retain(|p| existing.contains(p));
                if bag.is_empty() {
                    let mut fresh = images.clone();
                    rng.shuffle(&mut fresh);
                    // Don't start the new round with the image that ended the previous one.
                    if fresh.last() == last {
                        let end = fresh.len() - 1;
                        fresh.swap(0, end);
                    }
                    *bag = fresh;
                }
                bag.pop().expect("bag refilled above")
            }
            ImageOrder::Random => {
                let others: Vec<&PathBuf> = images.iter().filter(|p| Some(*p) != last).collect();
                others[rng.usize(..others.len())].clone()
            }
            ImageOrder::Sequential => {
                let next = last
                    .and_then(|l| images.iter().position(|p| p == l))
                    .map_or(0, |i| (i + 1) % images.len());
                images[next].clone()
            }
        }
    }

    fn record(&mut self, group: &str, image: &Path) {
        self.tick += 1;
        self.group_last_tick.insert(group.to_string(), self.tick);
        self.recent_groups.push_back(group.to_string());
        while self.recent_groups.len() > RECENT_CAP {
            self.recent_groups.pop_front();
        }
        self.last_image
            .insert(group.to_string(), image.to_path_buf());
    }

    /// Forgets groups that no longer exist so the state file doesn't grow forever.
    fn prune(&mut self, groups: &[Group]) {
        let keys: HashSet<&str> = groups.iter().map(|g| g.key.as_str()).collect();
        self.bags.retain(|k, _| keys.contains(k.as_str()));
        self.last_image.retain(|k, _| keys.contains(k.as_str()));
        self.group_last_tick
            .retain(|k, _| keys.contains(k.as_str()));
    }
}

/// Weighted random index; falls back to uniform if the weights are unusable.
fn weighted_index(weights: &[f64], rng: &mut fastrand::Rng) -> usize {
    let total: f64 = weights.iter().filter(|w| w.is_finite() && **w > 0.0).sum();
    if !(total.is_finite() && total > 0.0) {
        return rng.usize(..weights.len());
    }
    let mut r = rng.f64() * total;
    for (i, &w) in weights.iter().enumerate() {
        if !(w.is_finite() && w > 0.0) {
            continue;
        }
        if r < w {
            return i;
        }
        r -= w;
    }
    // Floating point leftovers: return the last positive weight.
    weights
        .iter()
        .rposition(|w| w.is_finite() && *w > 0.0)
        .unwrap_or(0)
}
