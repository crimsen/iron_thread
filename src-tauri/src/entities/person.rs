//! SeaORM entity for the `person` table.

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Default, Debug, DeriveEntity)]
pub struct Entity;

impl EntityName for Entity {
    fn table_name(&self) -> &'static str {
        "person"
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
#[ts(rename = "Person")]
#[ts(export_to = "../../src/types/person.ts")]
pub struct Model {
    pub id: String,
    pub name: Option<String>,
    /// Measurement values in canonical meters, stored as sorted JSON text.
    pub measurements: Option<String>,
    pub notes: Option<String>,
    /// Ordner-Zuordnung (#28); `NULL` = ohne Ordner.
    pub folder_id: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveColumn)]
pub enum Column {
    Id,
    Name,
    Measurements,
    Notes,
    FolderId,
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
pub enum Relation {
    File,
    Project,
}

impl ColumnTrait for Column {
    type EntityName = Entity;
    fn def(&self) -> ColumnDef {
        match self {
            Self::Id => ColumnType::String(StringLen::None).def(),
            Self::Name => ColumnType::String(StringLen::None).def().null(),
            Self::Measurements => ColumnType::Text.def().null(),
            Self::Notes => ColumnType::Text.def().null(),
            Self::FolderId => ColumnType::String(StringLen::None).def().null(),
        }
    }
}

impl RelationTrait for Relation {
    fn def(&self) -> RelationDef {
        match self {
            Self::File => Entity::has_many(super::file::Entity).into(),
            Self::Project => Entity::has_many(super::project::Entity).into(),
        }
    }
}

impl Related<super::file::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::File.def()
    }
}

impl Related<super::project::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Project.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
