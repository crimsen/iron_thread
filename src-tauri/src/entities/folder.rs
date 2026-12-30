//! `SeaORM` entity for the `folder` table (#28).
//!
//! Ein Ordner-Baum je Liste: `scope ∈ fabric|pattern|project|person` ist
//! unveränderlich. `parent_id = NULL` ist die Wurzel. Der zusammengesetzte FK
//! `(parent_id, scope) → folder(id, scope)` (siehe Migration) erzwingt den
//! gleichen Scope; die Zyklus-/Scope-Prüfung macht zusätzlich der Schreibpfad.

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Default, Debug, DeriveEntity)]
pub struct Entity;

impl EntityName for Entity {
    fn table_name(&self) -> &'static str {
        "folder"
    }
}

#[derive(
    Clone,
    Debug,
    PartialEq,
    DeriveModel,
    DeriveActiveModel,
    Eq,
    Serialize,
    Deserialize,
    ts_rs::TS,
)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "Folder")]
#[ts(export_to = "../../src/types/folder.ts")]
pub struct Model {
    pub id: String,
    /// One of `fabric|pattern|project|person`; immutable after creation.
    pub scope: String,
    pub name: String,
    /// Parent folder id; `NULL` at the root of the tree.
    pub parent_id: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveColumn)]
pub enum Column {
    Id,
    Scope,
    Name,
    ParentId,
}

#[derive(Copy, Clone, Debug, EnumIter, DerivePrimaryKey)]
pub enum PrimaryKey {
    Id,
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
            Self::Id => ColumnType::String(StringLen::None).def(),
            Self::Scope => ColumnType::String(StringLen::None).def(),
            Self::Name => ColumnType::String(StringLen::None).def(),
            Self::ParentId => ColumnType::String(StringLen::None).def().null(),
        }
    }
}

impl RelationTrait for Relation {
    fn def(&self) -> RelationDef {
        panic!("No RelationDef")
    }
}

impl ActiveModelBehavior for ActiveModel {}
