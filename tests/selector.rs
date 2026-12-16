use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use wallpaper_changer::config::{GroupSettings, GroupWeighting, ImageOrder, Mode, Selection};
use wallpaper_changer::scan::Group;
use wallpaper_changer::selector::ModeState;

fn group(key: &str, n: usize) -> Group {
    Group {
        key: key.to_string(),
        images: (0..n)
            .map(|i| PathBuf::from(format!("{key}/{i:03}.png")))
            .collect(),
    }
}

fn library() -> Vec<Group> {
    vec![
        group("Avatar", 6),
        group("Éhezők viadala", 5),
        group("Gemma", 3),
        group("Dűne", 4),
        group("Harry Potter", 8),
    ]
}

fn mode() -> Mode {
    Mode::new("Filmek", "C:/x")
}

fn run(
    groups: &[Group],
    mode: &Mode,
    sel: &Selection,
    seed: u64,
    count: usize,
) -> Vec<(String, PathBuf)> {
    let mut state = ModeState::default();
    let mut rng = fastrand::Rng::with_seed(seed);
    (0..count)
        .map(|_| {
            let p = state.pick(groups, mode, sel, &mut rng).expect("pick");
            (p.group, p.image)
        })
        .collect()
}

#[test]
fn empty_library_gives_none() {
    let mut state = ModeState::default();
    let mut rng = fastrand::Rng::with_seed(1);
    assert!(
        state
            .pick(&[], &mode(), &Selection::default(), &mut rng)
            .is_none()
    );
    let empty = vec![group("A", 0), group("B", 0)];
    assert!(
        state
            .pick(&empty, &mode(), &Selection::default(), &mut rng)
            .is_none()
    );
}

#[test]
fn never_the_same_image_twice_in_a_row() {
    for order in ImageOrder::ALL {
        for cooldown in [0, 1, 2] {
            let sel = Selection {
                image_order: order,
                group_cooldown: cooldown,
                ..Selection::default()
            };
            for seed in 0..20 {
                let picks = run(&library(), &mode(), &sel, seed, 300);
                for w in picks.windows(2) {
                    assert_ne!(
                        w[0].1, w[1].1,
                        "order={order:?} cooldown={cooldown} seed={seed}"
                    );
                }
            }
        }
    }
}

#[test]
fn group_cooldown_is_respected() {
    for cooldown in 0..=4 {
        let sel = Selection {
            group_cooldown: cooldown,
            ..Selection::default()
        };
        for seed in 0..20 {
            let picks = run(&library(), &mode(), &sel, seed, 400);
            for (i, (g, _)) in picks.iter().enumerate() {
                let start = i.saturating_sub(cooldown);
                for (prev, _) in &picks[start..i] {
                    assert_ne!(prev, g, "cooldown={cooldown} seed={seed} at {i}");
                }
            }
        }
    }
}

#[test]
fn cooldown_larger_than_group_count_still_picks() {
    let groups = vec![group("A", 3), group("B", 3)];
    let sel = Selection {
        group_cooldown: 10,
        ..Selection::default()
    };
    let picks = run(&groups, &mode(), &sel, 7, 50);
    // With 2 groups and cooldown capped at 1, groups strictly alternate.
    for w in picks.windows(2) {
        assert_ne!(w[0].0, w[1].0);
    }
}

#[test]
fn single_group_single_image_repeats_without_panicking() {
    let groups = vec![group("Only", 1)];
    let picks = run(&groups, &mode(), &Selection::default(), 3, 5);
    assert!(
        picks
            .iter()
            .all(|(g, i)| g == "Only" && i == &groups[0].images[0])
    );
}

#[test]
fn shuffle_shows_every_image_before_repeating() {
    let groups = vec![group("A", 7)];
    let sel = Selection {
        image_order: ImageOrder::Shuffle,
        ..Selection::default()
    };
    for seed in 0..30 {
        let picks = run(&groups, &mode(), &sel, seed, 70);
        for chunk in picks.chunks(7) {
            let unique: HashSet<_> = chunk.iter().map(|(_, i)| i).collect();
            assert_eq!(unique.len(), 7, "seed={seed}");
        }
    }
}

#[test]
fn shuffle_rounds_are_not_a_fixed_order() {
    let groups = vec![group("A", 6)];
    let picks = run(&groups, &mode(), &Selection::default(), 42, 60);
    let rounds: HashSet<Vec<PathBuf>> = picks
        .chunks(6)
        .map(|c| c.iter().map(|(_, i)| i.clone()).collect())
        .collect();
    assert!(
        rounds.len() > 5,
        "expected varying orders, got {}",
        rounds.len()
    );
}

#[test]
fn group_sequence_is_not_a_fixed_cycle() {
    // With cooldown = n-1 there would be only a few possible orders; with the default it should vary.
    let picks = run(&library(), &mode(), &Selection::default(), 5, 200);
    let groups: Vec<&str> = picks.iter().map(|(g, _)| g.as_str()).collect();
    let windows: HashSet<Vec<&str>> = groups.windows(5).map(|w| w.to_vec()).collect();
    assert!(
        windows.len() > 30,
        "only {} distinct 5-sequences",
        windows.len()
    );
}

#[test]
fn sequential_order_is_alphabetical_and_wraps() {
    let groups = vec![group("A", 3)];
    let sel = Selection {
        image_order: ImageOrder::Sequential,
        ..Selection::default()
    };
    let picks = run(&groups, &mode(), &sel, 1, 7);
    let idx: Vec<String> = picks
        .iter()
        .map(|(_, p)| p.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(idx, ["000", "001", "002", "000", "001", "002", "000"]);
}

#[test]
fn equal_weighting_is_roughly_uniform() {
    let sel = Selection {
        group_cooldown: 0,
        freshness_bias: 0.0,
        group_weighting: GroupWeighting::Equal,
        ..Selection::default()
    };
    let picks = run(&library(), &mode(), &sel, 11, 10_000);
    let mut counts: HashMap<String, usize> = HashMap::new();
    for (g, _) in &picks {
        *counts.entry(g.clone()).or_default() += 1;
    }
    for (g, c) in &counts {
        assert!((1700..=2300).contains(c), "{g}: {c}");
    }
}

#[test]
fn image_count_weighting_prefers_big_groups() {
    let groups = vec![group("Small", 1), group("Big", 9)];
    let sel = Selection {
        group_cooldown: 0,
        freshness_bias: 0.0,
        group_weighting: GroupWeighting::ImageCount,
        ..Selection::default()
    };
    let picks = run(&groups, &mode(), &sel, 3, 5000);
    let big = picks.iter().filter(|(g, _)| g == "Big").count();
    assert!((4200..=4800).contains(&big), "big={big}");
}

#[test]
fn user_weight_changes_probability() {
    let groups = vec![group("A", 3), group("B", 3)];
    let mut m = mode();
    m.groups.insert(
        "A".into(),
        GroupSettings {
            enabled: true,
            weight: 3.0,
        },
    );
    let sel = Selection {
        group_cooldown: 0,
        freshness_bias: 0.0,
        ..Selection::default()
    };
    let picks = run(&groups, &m, &sel, 9, 4000);
    let a = picks.iter().filter(|(g, _)| g == "A").count();
    assert!((2800..=3200).contains(&a), "a={a}");
}

#[test]
fn disabled_and_zero_weight_groups_are_never_picked() {
    let mut m = mode();
    m.groups.insert(
        "Avatar".into(),
        GroupSettings {
            enabled: false,
            weight: 1.0,
        },
    );
    m.groups.insert(
        "Gemma".into(),
        GroupSettings {
            enabled: true,
            weight: 0.0,
        },
    );
    let picks = run(&library(), &m, &Selection::default(), 4, 500);
    assert!(picks.iter().all(|(g, _)| g != "Avatar" && g != "Gemma"));
}

#[test]
fn freshness_bias_spreads_groups_out() {
    // With a strong bias, the average gap between two appearances of a group should be close to n.
    let lib = library();
    let n = lib.len() as f64;
    let gap = |bias: f64| {
        let sel = Selection {
            group_cooldown: 0,
            freshness_bias: bias,
            ..Selection::default()
        };
        let picks = run(&lib, &mode(), &sel, 21, 3000);
        let mut last: HashMap<&str, usize> = HashMap::new();
        let mut gaps = Vec::new();
        for (i, (g, _)) in picks.iter().enumerate() {
            if let Some(prev) = last.insert(g.as_str(), i) {
                gaps.push((i - prev) as f64);
            }
        }
        // Variance of gaps: lower = more even spacing.
        let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
        gaps.iter().map(|g| (g - mean).powi(2)).sum::<f64>() / gaps.len() as f64
    };
    let uniform = gap(0.0);
    let biased = gap(3.0);
    assert!(
        biased < uniform,
        "biased variance {biased} should be < uniform {uniform} (n={n})"
    );
}

#[test]
fn removed_images_disappear_from_the_bag() {
    let mut groups = vec![group("A", 5)];
    let m = mode();
    let sel = Selection::default();
    let mut state = ModeState::default();
    let mut rng = fastrand::Rng::with_seed(2);
    state.pick(&groups, &m, &sel, &mut rng).unwrap();
    let removed = groups[0].images.remove(2);
    for _ in 0..20 {
        let p = state.pick(&groups, &m, &sel, &mut rng).unwrap();
        assert_ne!(p.image, removed);
    }
}

#[test]
fn state_survives_serialization() {
    let groups = library();
    let m = mode();
    let sel = Selection::default();
    let mut a = ModeState::default();
    let mut rng = fastrand::Rng::with_seed(8);
    for _ in 0..13 {
        a.pick(&groups, &m, &sel, &mut rng).unwrap();
    }
    let json = serde_json::to_string(&a).unwrap();
    let mut b: ModeState = serde_json::from_str(&json).unwrap();
    assert_eq!(a, b);
    let mut rng_a = fastrand::Rng::with_seed(99);
    let mut rng_b = fastrand::Rng::with_seed(99);
    for _ in 0..20 {
        assert_eq!(
            a.pick(&groups, &m, &sel, &mut rng_a),
            b.pick(&groups, &m, &sel, &mut rng_b)
        );
    }
}

#[test]
fn removed_groups_are_pruned_from_state() {
    let m = mode();
    let sel = Selection::default();
    let mut state = ModeState::default();
    let mut rng = fastrand::Rng::with_seed(1);
    for _ in 0..20 {
        state.pick(&library(), &m, &sel, &mut rng).unwrap();
    }
    let only = vec![group("Avatar", 6)];
    state.pick(&only, &m, &sel, &mut rng).unwrap();
    assert!(state.bags.keys().all(|k| k == "Avatar"));
    assert!(state.group_last_tick.keys().all(|k| k == "Avatar"));
}
