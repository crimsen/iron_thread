//! SeaORM Entity for the unified `file` table.
//!
//! Stores file paths for all entity types using Single-Table Inheritance:
//! - `fabric_id` set → Fabric photo
//! - `project_id` set → Project photo (`is_main = 1` = Hauptfoto)
//! - `pattern_id` set → Pattern PDF
//! - `person_id` set → Person photo

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Default, Debug, DeriveEntity)]
pub struct Entity;

impl EntityName for Entity {
    fn table_name(&self) -> &'static str {
        "file"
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
    ts_rs :: TS,
)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "File")]
#[ts(export_to = "../../src/types/file.ts")]
pub struct Model {
    pub id: String,
    pub path: String,
    pub preview_path: Option<String>,
    pub display_name: Option<String>,
    pub pattern_id: Option<String>,
    pub fabric_id: Option<String>,
    pub project_id: Option<String>,
    pub person_id: Option<String>,
    pub is_main: bool,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveColumn)]
pub enum Column {
    Id,
    Path,
    PreviewPath,
    DisplayName,
    PatternId,
    FabricId,
    ProjectId,
    PersonId,
    IsMain,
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
    Fabric,
    Project,
    Pattern,
    Person,
}

impl ColumnTrait for Column {
    type EntityName = Entity;
    fn def(&self) -> ColumnDef {
        match self {
            Self::Id => ColumnType::String(StringLen::None).def(),
            Self::Path => ColumnType::String(StringLen::None).def(),
            Self::PreviewPath => {
                ColumnType::String(StringLen::None).def().null()
            }
            Self::DisplayName => ColumnType::Text.def().null(),
            Self::PatternId => ColumnType::String(StringLen::None).def().null(),
            Self::FabricId => ColumnType::String(StringLen::None).def().null(),
            Self::ProjectId => ColumnType::String(StringLen::None).def().null(),
            Self::PersonId => ColumnType::String(StringLen::None).def().null(),
            Self::IsMain => ColumnType::Boolean.def(),
        }
    }
}

impl RelationTrait for Relation {
    fn def(&self) -> RelationDef {
        match self {
            Self::Fabric => Entity::belongs_to(super::fabric::Entity)
                .from(Column::FabricId)
                .to(super::fabric::Column::Id)
                .into(),
            Self::Project => Entity::belongs_to(super::project::Entity)
                .from(Column::ProjectId)
                .to(super::project::Column::Id)
                .into(),
            Self::Pattern => Entity::belongs_to(super::pattern::Entity)
                .from(Column::PatternId)
                .to(super::pattern::Column::Id)
                .into(),
            Self::Person => Entity::belongs_to(super::person::Entity)
                .from(Column::PersonId)
                .to(super::person::Column::Id)
                .into(),
        }
    }
}

impl Related<super::fabric::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Fabric.def()
    }
}

impl Related<super::project::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Project.def()
    }
}

impl Related<super::pattern::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Pattern.def()
    }
}

impl Related<super::person::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Person.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
