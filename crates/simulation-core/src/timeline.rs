use crate::event::{EntityRef, EventKind, EventPriority, EventReference};
use crate::frame::Frame;
use crate::id::EventId;
use crate::queue::ScheduledEvent;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TraceMode {
    Disabled,
    #[default]
    Events,
}

/// Stable, typed debug trace entry produced by one executed event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelineEntry {
    pub event_id: EventId,
    pub frame: Frame,
    pub priority: EventPriority,
    pub kind: EventKind,
    pub source: Option<EntityRef>,
    pub target: Option<EntityRef>,
    pub reference: EventReference,
}

impl From<ScheduledEvent> for TimelineEntry {
    fn from(scheduled: ScheduledEvent) -> Self {
        let event = scheduled.event();
        Self {
            event_id: scheduled.id(),
            frame: scheduled.frame(),
            priority: scheduled.priority(),
            kind: event.kind(),
            source: event.source(),
            target: event.target(),
            reference: event.reference(),
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Timeline {
    mode: TraceMode,
    entries: Vec<TimelineEntry>,
}

impl Timeline {
    #[must_use]
    pub const fn new(mode: TraceMode) -> Self {
        Self {
            mode,
            entries: Vec::new(),
        }
    }

    pub(crate) fn record(&mut self, scheduled: ScheduledEvent) {
        if self.mode == TraceMode::Events {
            self.entries.push(scheduled.into());
        }
    }

    #[must_use]
    pub fn entries(&self) -> &[TimelineEntry] {
        &self.entries
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
