//! SeaORM Entity for the unified `file` table.
//!
//! Stores file paths for all entity types:
//! - Fabric photos (`fabric.file_id` → `file.id`, `pattern_id` = NULL)
//! - Project photos (`project.file_id` → `file.id`, `pattern_id` = NULL)
//! - Pattern PDFs (`file.pattern_id` → `pattern.id`)

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Default, Debug, DeriveEntity)]
pub struct Entity;

impl EntityName for Entity {
    fn table_name(&self) -> &str {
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
    pub id: i32,
    pub path: String,
    pub pattern_id: Option<i32>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveColumn)]
pub enum Column {
    Id,
    Path,
    PatternId,
}

#[derive(Copy, Clone, Debug, EnumIter, DerivePrimaryKey)]
pub enum PrimaryKey {
    Id,
}

impl PrimaryKeyTrait for PrimaryKey {
    type ValueType = i32;
    fn auto_increment() -> bool {
        true
    }
}

#[derive(Copy, Clone, Debug, EnumIter)]
pub enum Relation {
    Fabric,
    Project,
    Pattern,
}

impl ColumnTrait for Column {
    type EntityName = Entity;
    fn def(&self) -> ColumnDef {
        match self {
            Self::Id => ColumnType::Integer.def(),
            Self::Path => ColumnType::String(StringLen::None).def(),
            Self::PatternId => ColumnType::Integer.def().null(),
        }
    }
}

impl RelationTrait for Relation {
    fn def(&self) -> RelationDef {
        match self {
            Self::Fabric => Entity::has_many(super::fabric::Entity).into(),
            Self::Project => Entity::has_many(super::project::Entity).into(),
            Self::Pattern => Entity::belongs_to(super::pattern::Entity)
                .from(Column::PatternId)
                .to(super::pattern::Column::Id)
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

impl ActiveModelBehavior for ActiveModel {}
