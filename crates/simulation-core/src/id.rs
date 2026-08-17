macro_rules! define_id {
    ($name:ident, $inner:ty) => {
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name($inner);

        impl $name {
            #[must_use]
            pub const fn new(value: $inner) -> Self {
                Self(value)
            }

            #[must_use]
            pub const fn value(self) -> $inner {
                self.0
            }
        }

        impl From<$inner> for $name {
            fn from(value: $inner) -> Self {
                Self::new(value)
            }
        }
    };
}

define_id!(CharacterId, u16);
define_id!(EnemyId, u16);
define_id!(BuildId, u32);
define_id!(ActionId, u32);
define_id!(AttackId, u32);
define_id!(BuffId, u32);
define_id!(StatusId, u32);
define_id!(ParticleId, u32);
define_id!(IcdGroupId, u16);
define_id!(IcdTagId, u16);
define_id!(EventId, u64);
