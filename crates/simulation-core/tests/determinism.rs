use simulation_core::{DomainEvent, EventEngine, EventPriority, EventReference, Frame, TraceMode};

fn execute_scenario() -> Vec<(u32, u16, u64, EventReference)> {
    let mut engine = EventEngine::new(TraceMode::Events);

    engine
        .schedule(
            Frame::new(12),
            EventPriority::new(20),
            DomainEvent::marker(1),
        )
        .unwrap();
    engine
        .schedule(
            Frame::new(8),
            EventPriority::new(20),
            DomainEvent::marker(2),
        )
        .unwrap();
    engine
        .schedule(
            Frame::new(8),
            EventPriority::new(10),
            DomainEvent::marker(3),
        )
        .unwrap();

    engine
        .run_until(Frame::new(20), |engine, scheduled| {
            if scheduled.event().reference() == EventReference::Marker(3) {
                engine.schedule(
                    Frame::new(8),
                    EventPriority::new(10),
                    DomainEvent::marker(4),
                )?;
            }
            Ok(())
        })
        .unwrap();

    engine
        .timeline()
        .entries()
        .iter()
        .map(|entry| {
            (
                entry.frame.value(),
                entry.priority.value(),
                entry.event_id.value(),
                entry.reference,
            )
        })
        .collect()
}

#[test]
fn identical_inputs_produce_identical_event_order_and_trace() {
    let first = execute_scenario();
    let second = execute_scenario();

    assert_eq!(first, second);
    assert_eq!(
        first
            .iter()
            .map(|entry| entry.3)
            .collect::<Vec<EventReference>>(),
        [
            EventReference::Marker(3),
            EventReference::Marker(4),
            EventReference::Marker(2),
            EventReference::Marker(1),
        ]
    );
}
