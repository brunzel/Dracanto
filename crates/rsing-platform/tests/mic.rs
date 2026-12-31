//! Tests of the pure microphone planning: assign_inputs, FakeMic,
//! resolve_channel_map.

use std::collections::BTreeMap;

use rsing_platform::mic::{self, resolve_channel_map, DeviceSpec, FakeMic, MAX_PLAYERS};

fn dev(index: usize, name: &str, channels: usize) -> DeviceSpec {
    DeviceSpec {
        index,
        name: name.to_string(),
        max_input_channels: channels,
        remote: false,
    }
}

/// The plan for devices that serve everybody.
fn assign_inputs(
    num_players: usize,
    saved: &mic::Assignments,
    devices: &[DeviceSpec],
    default_index: Option<usize>,
) -> Vec<(usize, usize)> {
    let assigned = mic::assign_inputs(num_players, saved, devices, default_index);
    assigned.into_iter().flatten().collect()
}

/// The plan without any saved choice.
fn plan(
    num_players: usize,
    devices: &[DeviceSpec],
    default_index: Option<usize>,
) -> Vec<(usize, usize)> {
    assign_inputs(num_players, &BTreeMap::new(), devices, default_index)
}

#[test]
fn plan_one_player_uses_default() {
    let devices = vec![dev(0, "a", 1), dev(1, "b", 2)];
    assert_eq!(plan(1, &devices, Some(1)), [(1, 0)]);
    // No default: first device.
    assert_eq!(plan(1, &devices, None), [(0, 0)]);
}

#[test]
fn plan_two_players_two_devices() {
    let devices = vec![dev(0, "a", 2), dev(1, "b", 1)];
    assert_eq!(plan(2, &devices, None), [(0, 0), (1, 0)]);
    // Default device wins the first slot.
    assert_eq!(plan(2, &devices, Some(1)), [(1, 0), (0, 0)]);
}

#[test]
fn plan_two_players_stereo_split() {
    let devices = vec![dev(3, "stereo", 2)];
    assert_eq!(plan(2, &devices, None), [(3, 0), (3, 1)]);
}

#[test]
fn plan_two_players_degrade_to_shared() {
    let devices = vec![dev(2, "mono", 1)];
    assert_eq!(plan(2, &devices, None), [(2, 0), (2, 0)]);
}

#[test]
fn plan_many_players_round_robin() {
    let devices = vec![dev(0, "quad", 4)];
    assert_eq!(plan(4, &devices, None), [(0, 0), (0, 1), (0, 2), (0, 3)]);
    // More players than slots: degrade to sharing slot 0 (count clamped).
    let shared = plan(MAX_PLAYERS + 1, &devices, None);
    assert_eq!(shared.len(), MAX_PLAYERS);
    assert_eq!(shared[3..], [(0, 3), (0, 0), (0, 0)]);
    // One input of each device before second channels, so that an input stays
    // the same whether two or four people sing.
    let two = vec![dev(0, "a", 2), dev(1, "b", 2)];
    assert_eq!(plan(4, &two, None), [(0, 0), (1, 0), (0, 1), (1, 1)]);
    // Three USB receivers with two microphones each serve six singers.
    let three = vec![dev(0, "a", 2), dev(1, "b", 2), dev(2, "c", 2)];
    assert_eq!(
        plan(6, &three, None),
        [(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1)]
    );
}

#[test]
fn saved_choices_win_and_nobody_else_gets_the_same_input() {
    let devices = vec![dev(0, "Built-in", 1), dev(3, "Karaoke", 2)];
    let saved = |entries: &[(i64, &str, i64)]| {
        entries
            .iter()
            .map(|&(player, name, channel)| (player, (name.to_string(), channel)))
            .collect::<BTreeMap<_, _>>()
    };
    // Player 1 chose the second device: player 2 gets a free input.
    let one = saved(&[(0, "Karaoke", 0)]);
    assert_eq!(
        assign_inputs(3, &one, &devices, Some(0)),
        [(3, 0), (0, 0), (3, 1)]
    );
    // An absent device does not count; a channel too high is limited.
    let gone = saved(&[(0, "Gone", 0), (1, "Karaoke", 7)]);
    assert_eq!(assign_inputs(2, &gone, &devices, Some(0)), [(0, 0), (3, 1)]);
    // Nothing free any more: share.
    assert_eq!(plan(4, &devices, Some(3)), [(3, 0), (0, 0), (3, 1), (3, 0)]);
}

#[test]
fn legacy_duplicates_do_not_feed_two_singers_or_move_to_a_free_channel() {
    let devices = [dev(0, "Radio", 2), dev(1, "Camera", 2)];
    let mut saved = BTreeMap::from([
        (0, ("Radio".into(), 0)),
        (1, ("Camera".into(), 0)),
        (2, ("Camera".into(), 0)),
    ]);
    assert_eq!(
        mic::assign_inputs(3, &saved, &devices, None),
        [Some((0, 0)), Some((1, 0)), None]
    );
    saved.insert(1, ("Radio".into(), 1));
    assert_eq!(
        mic::assign_inputs(3, &saved, &devices, None),
        [Some((0, 0)), Some((0, 1)), Some((1, 0))]
    );
}

#[test]
fn an_explicitly_empty_input_survives_free_channels_and_hotplug() {
    let saved = BTreeMap::from([(0, (String::new(), 0)), (1, ("USB".into(), 0))]);
    let mut devices = vec![dev(0, "USB", 1)];
    assert_eq!(
        mic::assign_inputs(3, &saved, &devices, None),
        [None, Some((0, 0)), None]
    );
    devices.push(dev(1, "Other", 2));
    assert_eq!(
        mic::assign_inputs(3, &saved, &devices, Some(1)),
        [None, Some((0, 0)), Some((1, 0))]
    );
}

#[test]
fn a_microphone_in_the_network_serves_only_who_chose_it() {
    let phone = DeviceSpec {
        remote: true,
        ..dev(7, "Ada", 1)
    };
    let ada = BTreeMap::from([(1, ("Ada".to_string(), 0))]);
    let devices = [phone.clone(), dev(0, "a", 1)];
    assert_eq!(
        assign_inputs(3, &ada, &devices, None),
        [(0, 0), (7, 0), (0, 0)]
    );
    assert_eq!(plan(2, &devices, None), [(0, 0), (0, 0)]);
    let alone = mic::assign_inputs(2, &ada, &[phone], None);
    assert_eq!(alone, [None, Some((7, 0))]);
}

#[test]
fn plan_empty_and_clamped() {
    assert!(plan(1, &[], None).is_empty());
    assert!(plan(0, &[dev(0, "a", 1)], None).is_empty());
    // Player count clamps to MAX_PLAYERS.
    assert_eq!(plan(99, &[dev(0, "quad", 4)], None).len(), MAX_PLAYERS);
}

#[test]
fn fake_mic_replays_then_silence() {
    let mut mic = FakeMic::new(
        2,
        4,
        vec![
            vec![vec![1.0; 4], vec![2.0; 4]],
            vec![vec![3.0; 4], vec![4.0; 4]],
        ],
    );
    assert_eq!(mic.read(), [vec![1.0; 4], vec![2.0; 4]]);
    assert_eq!(mic.read(), [vec![3.0; 4], vec![4.0; 4]]);
    // Then silence, forever.
    assert_eq!(mic.read(), [vec![0.0; 4], vec![0.0; 4]]);
    mic.stop();
    assert_eq!(mic.read(), [vec![0.0; 4], vec![0.0; 4]]);
}

#[test]
fn channel_map_resolves_by_name() {
    let devices = vec![dev(0, "Built-in Mic", 2), dev(5, "USB Mic", 1)];
    let mut map = BTreeMap::new();
    map.insert(0, ("USB Mic".to_string(), 1));
    map.insert(1, ("Built-in Mic".to_string(), 0));
    map.insert(2, ("Ghost Device".to_string(), 0)); // gone -> dropped

    let resolved = resolve_channel_map(&map, &devices);
    assert_eq!(resolved.len(), 2);
    assert_eq!(resolved[&0], (5, 1));
    assert_eq!(resolved[&1], (0, 0));
}

#[test]
fn channel_map_keeps_identical_microphones_apart() {
    let devices = vec![dev(3, "USB Mic", 1), dev(4, "USB Mic (2)", 1)];
    let map = BTreeMap::from([
        (0, ("USB Mic".to_string(), 0)),
        (1, ("USB Mic (2)".to_string(), 0)),
    ]);
    let resolved = resolve_channel_map(&map, &devices);
    assert_eq!(resolved[&0], (3, 0));
    assert_eq!(resolved[&1], (4, 0));
}
