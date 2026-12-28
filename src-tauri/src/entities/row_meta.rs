//! `SeaORM` Entity for the `row_meta` table.
//!
//! Ein Satz Sync-Metadaten je Zeile: `content_hash` (kanonischer Hash der
//! semantischen Felder) und `deleted_at` (Grabstein). Intern für den Sync.

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Default, Debug, DeriveEntity)]
pub struct Entity;

impl EntityName for Entity {
    fn table_name(&self) -> &'static str {
        "row_meta"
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
    pub content_hash: Option<String>,
    pub deleted_at: Option<i64>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveColumn)]
pub enum Column {
    Entity,
    RowUid,
    ContentHash,
    DeletedAt,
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
            Self::ContentHash => {
                ColumnType::String(StringLen::None).def().null()
            }
            Self::DeletedAt => ColumnType::BigInteger.def().null(),
        }
    }
}

impl RelationTrait for Relation {
    fn def(&self) -> RelationDef {
        panic!("No RelationDef")
    }
}

impl ActiveModelBehavior for ActiveModel {}
