use crate::frame::Frame;
use crate::id::{ActionId, CharacterId};

/// Ordered user- or search-provider-authored actions.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Rotation {
    actions: Vec<Action>,
}

impl Rotation {
    #[must_use]
    pub fn new(actions: Vec<Action>) -> Self {
        Self { actions }
    }

    #[must_use]
    pub fn actions(&self) -> &[Action] {
        &self.actions
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.actions.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.actions.is_empty()
    }
}

/// One logical rotation action. Simulation timing is derived later and does
/// not alter this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Action {
    actor: CharacterId,
    kind: ActionKind,
}

impl Action {
    #[must_use]
    pub const fn new(actor: CharacterId, kind: ActionKind) -> Self {
        Self { actor, kind }
    }

    #[must_use]
    pub const fn actor(self) -> CharacterId {
        self.actor
    }

    #[must_use]
    pub const fn kind(self) -> ActionKind {
        self.kind
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Skill { variant: u16 },
    Burst,
    Normal { hit: u8 },
    Charged { variant: u16 },
    Plunge { variant: u16 },
    Swap { to: CharacterId },
    Wait { frames: Frame },
    Special { id: ActionId },
}

#[cfg(test)]
mod tests {
    use super::{Action, ActionKind, Rotation};
    use crate::id::CharacterId;

    #[test]
    fn structured_rotation_preserves_logical_order() {
        let first = CharacterId::new(0);
        let second = CharacterId::new(1);
        let rotation = Rotation::new(vec![
            Action::new(first, ActionKind::Skill { variant: 0 }),
            Action::new(first, ActionKind::Swap { to: second }),
            Action::new(second, ActionKind::Burst),
        ]);

        assert_eq!(rotation.len(), 3);
        assert_eq!(rotation.actions()[0].actor(), first);
        assert_eq!(
            rotation.actions()[1].kind(),
            ActionKind::Swap { to: second }
        );
        assert_eq!(rotation.actions()[2].actor(), second);
    }
}
