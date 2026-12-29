//! `SeaORM` Entity for the `device` table.
//!
//! Sync-Identität: genau eine lokale Zeile (`is_local = 1`) und je gekoppeltem
//! Gerät eine weitere. `local_seq` ist der monotone Zähler eigener Änderungen.
//! Intern für den Sync; nicht in der API/ts-rs.

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Default, Debug, DeriveEntity)]
pub struct Entity;

impl EntityName for Entity {
    fn table_name(&self) -> &'static str {
        "device"
    }
}

#[derive(
    Clone,
    Debug,
    PartialEq,
    DeriveModel,
    DeriveActiveModel,
    Serialize,
    Deserialize,
)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    pub device_id: String,
    pub name: Option<String>,
    pub public_key: Option<String>,
    pub is_local: bool,
    pub local_seq: i64,
    pub last_seen: Option<i64>,
    pub revoked: bool,
    pub address: Option<String>,
    pub platform: Option<String>,
    /// SAS-Freigabe: nur bestätigte Peers (`confirmed = 1`) sind nutzbar.
    pub confirmed: bool,
    /// Zeitpunkt der Kopplung bei noch unbestätigten Peers (Aufräumen nach TTL).
    pub pending_since: Option<i64>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveColumn)]
pub enum Column {
    DeviceId,
    Name,
    PublicKey,
    IsLocal,
    LocalSeq,
    LastSeen,
    Revoked,
    Address,
    Platform,
    Confirmed,
    PendingSince,
}

#[derive(Copy, Clone, Debug, EnumIter, DerivePrimaryKey)]
pub enum PrimaryKey {
    DeviceId,
}

impl PrimaryKeyTrait for PrimaryKey {
    type ValueType = String;
    fn auto_increment() -> bool {
        false
    }
}

#[derive(Copy, Clone, Debug, EnumIter)]
pub enum Relation {}

impl ColumnTrait for Column {
    type EntityName = Entity;
    fn def(&self) -> ColumnDef {
        match self {
            Self::DeviceId => ColumnType::String(StringLen::None).def(),
            Self::Name => ColumnType::String(StringLen::None).def().null(),
            Self::PublicKey => ColumnType::String(StringLen::None).def().null(),
            Self::IsLocal => ColumnType::Boolean.def(),
            Self::LocalSeq => ColumnType::BigInteger.def(),
            Self::LastSeen => ColumnType::BigInteger.def().null(),
            Self::Revoked => ColumnType::Boolean.def(),
            Self::Address => ColumnType::String(StringLen::None).def().null(),
            Self::Platform => ColumnType::String(StringLen::None).def().null(),
            Self::Confirmed => ColumnType::Boolean.def(),
            Self::PendingSince => ColumnType::BigInteger.def().null(),
        }
    }
}

impl RelationTrait for Relation {
    fn def(&self) -> RelationDef {
        panic!("No RelationDef")
    }
}

impl ActiveModelBehavior for ActiveModel {}
