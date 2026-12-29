use super::{MAX_TRACKS, Track, Traffic};

#[test]
fn reading_unused_tracks_does_not_allocate_queues() {
    let mut traffic = Traffic::default();
    traffic.ensure_lanes(1000);
    for lane in 0..1000 {
        for index in 0..MAX_TRACKS as u8 {
            assert!(traffic.queue(Track::new(lane, index)).is_empty());
        }
    }
    assert!(traffic.more.iter().all(|queues| queues.capacity() == 0));
    assert!(traffic.occupied().next().is_none());
    assert!(traffic.cars(1000).next().is_none());
}

#[test]
fn gaps_between_turn_lanes_keep_their_numbers_and_queue_order() {
    let mut traffic = Traffic::default();
    traffic.ensure_lanes(3);
    let bay = Track::new(2, MAX_TRACKS as u8 - 1);
    traffic.queue_mut(bay).extend([10, 11]);
    traffic.queue_mut(Track::kerb(2)).push_back(9);
    traffic.queue_mut(Track::new(1, 1)).push_back(8);
    traffic.ensure_lanes(6);
    assert!(traffic.queue(Track::new(2, bay.index - 1)).is_empty());
    assert_eq!(traffic.cars(2).collect::<Vec<_>>(), [9, 10, 11]);
    assert_eq!(
        traffic
            .occupied()
            .map(|(track, _)| track)
            .collect::<Vec<_>>(),
        [Track::new(1, 1), Track::kerb(2), bay]
    );
    traffic.queue_mut(bay).clear();
    assert_eq!(traffic.occupied().count(), 2);
    assert_eq!(traffic.cars(2).collect::<Vec<_>>(), [9]);
}
