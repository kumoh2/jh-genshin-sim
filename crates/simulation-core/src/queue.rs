use core::cmp::Ordering;
use core::fmt;
use std::collections::BinaryHeap;

use crate::event::{DomainEvent, EventPriority};
use crate::frame::Frame;
use crate::id::EventId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueError {
    EventIdExhausted,
}

impl fmt::Display for QueueError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EventIdExhausted => formatter.write_str("event identifier space exhausted"),
        }
    }
}

impl std::error::Error for QueueError {}

/// A domain event plus deterministic scheduling keys.
#[derive(Debug, Clone, Copy)]
pub struct ScheduledEvent {
    id: EventId,
    frame: Frame,
    priority: EventPriority,
    event: DomainEvent,
}

impl ScheduledEvent {
    const fn new(id: EventId, frame: Frame, priority: EventPriority, event: DomainEvent) -> Self {
        Self {
            id,
            frame,
            priority,
            event,
        }
    }

    #[must_use]
    pub const fn id(self) -> EventId {
        self.id
    }

    #[must_use]
    pub const fn frame(self) -> Frame {
        self.frame
    }

    #[must_use]
    pub const fn priority(self) -> EventPriority {
        self.priority
    }

    #[must_use]
    pub const fn event(self) -> DomainEvent {
        self.event
    }

    const fn ordering_key(self) -> (Frame, EventPriority, EventId) {
        (self.frame, self.priority, self.id)
    }
}

impl PartialEq for ScheduledEvent {
    fn eq(&self, other: &Self) -> bool {
        self.ordering_key() == other.ordering_key()
    }
}

impl Eq for ScheduledEvent {}

impl PartialOrd for ScheduledEvent {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ScheduledEvent {
    fn cmp(&self, other: &Self) -> Ordering {
        // BinaryHeap is a max heap, so reverse every component. The result is
        // ascending frame, then ascending priority, then insertion EventId.
        other
            .frame
            .cmp(&self.frame)
            .then_with(|| other.priority.cmp(&self.priority))
            .then_with(|| other.id.cmp(&self.id))
    }
}

#[derive(Debug, Default)]
pub(crate) struct EventQueue {
    heap: BinaryHeap<ScheduledEvent>,
    next_id: u64,
}

impl EventQueue {
    pub(crate) fn schedule(
        &mut self,
        frame: Frame,
        priority: EventPriority,
        event: DomainEvent,
    ) -> Result<EventId, QueueError> {
        let next_id = self
            .next_id
            .checked_add(1)
            .ok_or(QueueError::EventIdExhausted)?;
        let id = EventId::new(self.next_id);
        self.next_id = next_id;
        self.heap
            .push(ScheduledEvent::new(id, frame, priority, event));
        Ok(id)
    }

    pub(crate) fn pop(&mut self) -> Option<ScheduledEvent> {
        self.heap.pop()
    }

    pub(crate) fn peek(&self) -> Option<&ScheduledEvent> {
        self.heap.peek()
    }

    pub(crate) fn len(&self) -> usize {
        self.heap.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::EventQueue;
    use crate::event::{DomainEvent, EventPriority};
    use crate::frame::Frame;

    #[test]
    fn queue_orders_by_frame_then_priority_then_insertion() {
        let mut queue = EventQueue::default();
        queue
            .schedule(
                Frame::new(20),
                EventPriority::new(5),
                DomainEvent::marker(1),
            )
            .unwrap();
        queue
            .schedule(
                Frame::new(10),
                EventPriority::new(9),
                DomainEvent::marker(2),
            )
            .unwrap();
        queue
            .schedule(
                Frame::new(10),
                EventPriority::new(1),
                DomainEvent::marker(3),
            )
            .unwrap();
        queue
            .schedule(
                Frame::new(10),
                EventPriority::new(1),
                DomainEvent::marker(4),
            )
            .unwrap();

        let markers: Vec<_> = std::iter::from_fn(|| queue.pop())
            .map(|scheduled| scheduled.event().reference())
            .collect();

        assert_eq!(
            markers,
            [
                crate::event::EventReference::Marker(3),
                crate::event::EventReference::Marker(4),
                crate::event::EventReference::Marker(2),
                crate::event::EventReference::Marker(1),
            ]
        );
    }

    #[test]
    fn queue_reports_length_and_empty_state() {
        let mut queue = EventQueue::default();
        assert!(queue.is_empty());
        queue
            .schedule(Frame::ZERO, EventPriority::DEFAULT, DomainEvent::marker(1))
            .unwrap();
        assert_eq!(queue.len(), 1);
        assert!(!queue.is_empty());
    }
}
