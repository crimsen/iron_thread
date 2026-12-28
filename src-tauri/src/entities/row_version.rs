//! `SeaORM` Entity for the `row_version` table.
//!
//! Der Versionsvektor je Zeile, normalisiert: ein Eintrag `(device_id, seq)` je
//! Gerät, das diese Zeile geändert hat (typisch genau einer). Intern für den Sync.

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Default, Debug, DeriveEntity)]
pub struct Entity;

impl EntityName for Entity {
    fn table_name(&self) -> &'static str {
        "row_version"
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
    pub entity: String,
    pub row_uid: String,
    pub device_id: String,
    pub seq: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveColumn)]
pub enum Column {
    Entity,
    RowUid,
    DeviceId,
    Seq,
}

#[derive(Copy, Clone, Debug, EnumIter, DerivePrimaryKey)]
pub enum PrimaryKey {
    Entity,
    RowUid,
    DeviceId,
}

impl PrimaryKeyTrait for PrimaryKey {
    type ValueType = (String, String, String);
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
            Self::Entity => ColumnType::String(StringLen::None).def(),
            Self::RowUid => ColumnType::String(StringLen::None).def(),
            Self::DeviceId => ColumnType::String(StringLen::None).def(),
            Self::Seq => ColumnType::BigInteger.def(),
        }
    }
}

impl RelationTrait for Relation {
    fn def(&self) -> RelationDef {
        panic!("No RelationDef")
    }
}

impl ActiveModelBehavior for ActiveModel {}
