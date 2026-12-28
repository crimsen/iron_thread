//! `SeaORM` Entity for the `conflict` table.
//!
//! Offene parallele Änderungen (unterschiedlicher Inhalt) für die Konfliktanzeige.
//! Intern für den Sync.

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Default, Debug, DeriveEntity)]
pub struct Entity;

impl EntityName for Entity {
    fn table_name(&self) -> &'static str {
        "conflict"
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
    pub local_json: Option<String>,
    pub incoming_json: Option<String>,
    pub local_vector: Option<String>,
    pub incoming_vector: Option<String>,
    pub created_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveColumn)]
pub enum Column {
    Entity,
    RowUid,
    LocalJson,
    IncomingJson,
    LocalVector,
    IncomingVector,
    CreatedAt,
}

#[derive(Copy, Clone, Debug, EnumIter, DerivePrimaryKey)]
pub enum PrimaryKey {
    Entity,
    RowUid,
}

impl PrimaryKeyTrait for PrimaryKey {
    type ValueType = (String, String);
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
            Self::LocalJson => ColumnType::Text.def().null(),
            Self::IncomingJson => ColumnType::Text.def().null(),
            Self::LocalVector => ColumnType::Text.def().null(),
            Self::IncomingVector => ColumnType::Text.def().null(),
            Self::CreatedAt => ColumnType::BigInteger.def(),
        }
    }
}

impl RelationTrait for Relation {
    fn def(&self) -> RelationDef {
        panic!("No RelationDef")
    }
}

impl ActiveModelBehavior for ActiveModel {}
