use core::fmt;

use crate::event::{DomainEvent, EventPriority};
use crate::frame::Frame;
use crate::id::EventId;
use crate::queue::{EventQueue, QueueError, ScheduledEvent};
use crate::timeline::{Timeline, TraceMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineError {
    CannotScheduleInPast {
        current: Frame,
        requested: Frame,
    },
    CannotRunBackward {
        current: Frame,
        requested_end: Frame,
    },
    RetrogradeSameFramePriority {
        frame: Frame,
        processed_priority: EventPriority,
        requested_priority: EventPriority,
    },
    EventIdExhausted,
}

impl fmt::Display for EngineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CannotScheduleInPast { current, requested } => write!(
                formatter,
                "cannot schedule event at {requested}; current frame is {current}"
            ),
            Self::CannotRunBackward {
                current,
                requested_end,
            } => write!(
                formatter,
                "cannot run backwards to {requested_end}; current frame is {current}"
            ),
            Self::RetrogradeSameFramePriority {
                frame,
                processed_priority,
                requested_priority,
            } => write!(
                formatter,
                "cannot schedule priority {} at {frame}; priority {} has already been processed on that frame",
                requested_priority.value(),
                processed_priority.value()
            ),
            Self::EventIdExhausted => formatter.write_str("event identifier space exhausted"),
        }
    }
}

impl std::error::Error for EngineError {}

impl From<QueueError> for EngineError {
    fn from(error: QueueError) -> Self {
        match error {
            QueueError::EventIdExhausted => Self::EventIdExhausted,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunSummary {
    pub start_frame: Frame,
    pub end_frame: Frame,
    pub processed_events: usize,
}

/// Deterministic discrete-event clock and scheduler.
///
/// The engine deliberately knows nothing about damage, characters, the browser,
/// or where a rotation came from. A handler supplied by combat rules processes
/// each event and may schedule follow-up events.
#[derive(Debug)]
pub struct EventEngine {
    current_frame: Frame,
    last_processed: Option<(Frame, EventPriority)>,
    queue: EventQueue,
    timeline: Timeline,
}

impl EventEngine {
    #[must_use]
    pub fn new(trace_mode: TraceMode) -> Self {
        Self {
            current_frame: Frame::ZERO,
            last_processed: None,
            queue: EventQueue::default(),
            timeline: Timeline::new(trace_mode),
        }
    }

    #[must_use]
    pub const fn current_frame(&self) -> Frame {
        self.current_frame
    }

    #[must_use]
    pub fn timeline(&self) -> &Timeline {
        &self.timeline
    }

    #[must_use]
    pub fn pending_events(&self) -> usize {
        self.queue.len()
    }

    #[must_use]
    pub fn has_pending_events(&self) -> bool {
        !self.queue.is_empty()
    }

    pub fn schedule(
        &mut self,
        frame: Frame,
        priority: EventPriority,
        event: DomainEvent,
    ) -> Result<EventId, EngineError> {
        if frame < self.current_frame {
            return Err(EngineError::CannotScheduleInPast {
                current: self.current_frame,
                requested: frame,
            });
        }
        if let Some((processed_frame, processed_priority)) = self.last_processed {
            if frame == processed_frame && priority < processed_priority {
                return Err(EngineError::RetrogradeSameFramePriority {
                    frame,
                    processed_priority,
                    requested_priority: priority,
                });
            }
        }

        self.queue
            .schedule(frame, priority, event)
            .map_err(Into::into)
    }

    /// Processes all events at or before `end_frame`.
    ///
    /// The handler may schedule more events, including events on the current
    /// frame. Ordering remains frame, priority, then insertion `EventId`.
    pub fn run_until<F>(
        &mut self,
        end_frame: Frame,
        mut handler: F,
    ) -> Result<RunSummary, EngineError>
    where
        F: FnMut(&mut Self, ScheduledEvent) -> Result<(), EngineError>,
    {
        if end_frame < self.current_frame {
            return Err(EngineError::CannotRunBackward {
                current: self.current_frame,
                requested_end: end_frame,
            });
        }

        let start_frame = self.current_frame;
        let mut processed_events = 0;

        while self
            .queue
            .peek()
            .is_some_and(|scheduled| scheduled.frame() <= end_frame)
        {
            let scheduled = self
                .queue
                .pop()
                .expect("peek returned an event immediately before pop");
            self.current_frame = scheduled.frame();
            self.last_processed = Some((scheduled.frame(), scheduled.priority()));
            self.timeline.record(scheduled);
            handler(self, scheduled)?;
            processed_events += 1;
        }

        self.current_frame = end_frame;
        Ok(RunSummary {
            start_frame,
            end_frame,
            processed_events,
        })
    }
}

impl Default for EventEngine {
    fn default() -> Self {
        Self::new(TraceMode::default())
    }
}

#[cfg(test)]
mod tests {
    use super::{EngineError, EventEngine};
    use crate::event::{DomainEvent, EventPriority, EventReference};
    use crate::frame::Frame;
    use crate::timeline::TraceMode;

    #[test]
    fn rejects_events_in_the_past() {
        let mut engine = EventEngine::default();
        engine.run_until(Frame::new(10), |_, _| Ok(())).unwrap();

        let error = engine
            .schedule(
                Frame::new(9),
                EventPriority::DEFAULT,
                DomainEvent::marker(1),
            )
            .unwrap_err();

        assert_eq!(
            error,
            EngineError::CannotScheduleInPast {
                current: Frame::new(10),
                requested: Frame::new(9),
            }
        );
    }

    #[test]
    fn rejects_running_backwards() {
        let mut engine = EventEngine::default();
        engine.run_until(Frame::new(10), |_, _| Ok(())).unwrap();

        assert_eq!(
            engine.run_until(Frame::new(9), |_, _| Ok(())).unwrap_err(),
            EngineError::CannotRunBackward {
                current: Frame::new(10),
                requested_end: Frame::new(9),
            }
        );
    }

    #[test]
    fn handler_can_schedule_a_same_frame_follow_up() {
        let mut engine = EventEngine::new(TraceMode::Events);
        engine
            .schedule(
                Frame::new(5),
                EventPriority::DEFAULT,
                DomainEvent::marker(1),
            )
            .unwrap();

        let summary = engine
            .run_until(Frame::new(5), |engine, scheduled| {
                if scheduled.event().reference() == EventReference::Marker(1) {
                    engine.schedule(
                        scheduled.frame(),
                        scheduled.priority(),
                        DomainEvent::marker(2),
                    )?;
                }
                Ok(())
            })
            .unwrap();

        assert_eq!(summary.processed_events, 2);
        assert_eq!(engine.timeline().len(), 2);
        assert_eq!(
            engine.timeline().entries()[1].reference,
            EventReference::Marker(2)
        );
    }

    #[test]
    fn handler_rejects_retrograde_same_frame_priority() {
        let mut engine = EventEngine::new(TraceMode::Events);
        engine
            .schedule(
                Frame::new(5),
                EventPriority::new(10),
                DomainEvent::marker(1),
            )
            .unwrap();

        let error = engine
            .run_until(Frame::new(5), |engine, scheduled| {
                engine.schedule(
                    scheduled.frame(),
                    EventPriority::new(9),
                    DomainEvent::marker(2),
                )?;
                Ok(())
            })
            .unwrap_err();

        assert_eq!(
            error,
            EngineError::RetrogradeSameFramePriority {
                frame: Frame::new(5),
                processed_priority: EventPriority::new(10),
                requested_priority: EventPriority::new(9),
            }
        );
        assert_eq!(engine.timeline().len(), 1);
        assert!(!engine.has_pending_events());
    }

    #[test]
    fn post_run_rejects_retrograde_same_frame_priority() {
        let mut engine = EventEngine::new(TraceMode::Events);
        engine
            .schedule(
                Frame::new(5),
                EventPriority::new(10),
                DomainEvent::marker(1),
            )
            .unwrap();
        engine.run_until(Frame::new(5), |_, _| Ok(())).unwrap();

        assert_eq!(
            engine
                .schedule(Frame::new(5), EventPriority::new(9), DomainEvent::marker(2),)
                .unwrap_err(),
            EngineError::RetrogradeSameFramePriority {
                frame: Frame::new(5),
                processed_priority: EventPriority::new(10),
                requested_priority: EventPriority::new(9),
            }
        );
    }

    #[test]
    fn same_frame_equal_and_higher_priorities_remain_allowed() {
        let mut engine = EventEngine::new(TraceMode::Events);
        engine
            .schedule(
                Frame::new(5),
                EventPriority::new(10),
                DomainEvent::marker(1),
            )
            .unwrap();
        engine.run_until(Frame::new(5), |_, _| Ok(())).unwrap();

        engine
            .schedule(
                Frame::new(5),
                EventPriority::new(10),
                DomainEvent::marker(2),
            )
            .unwrap();
        engine
            .schedule(
                Frame::new(5),
                EventPriority::new(11),
                DomainEvent::marker(3),
            )
            .unwrap();
        engine.run_until(Frame::new(5), |_, _| Ok(())).unwrap();

        let markers = engine
            .timeline()
            .entries()
            .iter()
            .map(|entry| entry.reference)
            .collect::<Vec<_>>();
        assert_eq!(
            markers,
            [
                EventReference::Marker(1),
                EventReference::Marker(2),
                EventReference::Marker(3),
            ]
        );
        assert!(engine.timeline().entries().windows(2).all(|pair| {
            (pair[0].frame, pair[0].priority, pair[0].event_id)
                <= (pair[1].frame, pair[1].priority, pair[1].event_id)
        }));
    }

    #[test]
    fn disabled_trace_does_not_store_entries() {
        let mut engine = EventEngine::new(TraceMode::Disabled);
        engine
            .schedule(Frame::ZERO, EventPriority::DEFAULT, DomainEvent::marker(1))
            .unwrap();
        engine.run_until(Frame::ZERO, |_, _| Ok(())).unwrap();
        assert!(engine.timeline().is_empty());
    }
}
