//! `SeaORM` Entity for the `pattern` table.
//!
//! A pattern (Schnittmuster) represents a sewing pattern with:
//! - Optional name
//! - Optional designer name
//! - Optional price
//! - Optional JSON array of sizes (`sizes`, serialized as text)
//! - Optional HTML notes (`notes`)
//! - Multiple PDF files (stored in `file` table with `pattern_id` FK)
//! - Multiple project assignments (via `pattern_x_project` junction)

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Default, Debug, DeriveEntity)]
pub struct Entity;

impl EntityName for Entity {
    fn table_name(&self) -> &'static str {
        "pattern"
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
    ts_rs :: TS,
)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "Pattern")]
#[ts(export_to = "../../src/types/pattern.ts")]
pub struct Model {
    pub id: String,
    pub name: Option<String>,
    pub designer: Option<String>,
    pub price: Option<f64>,
    pub sizes: Option<String>,
    pub notes: Option<String>,
    /// JSON array of category tags (`[{ "axis", "value" }]`), like `sizes`.
    pub categories: Option<String>,
    /// Ordner-Zuordnung (#28); `NULL` = ohne Ordner.
    pub folder_id: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveColumn)]
pub enum Column {
    Id,
    Name,
    Designer,
    Price,
    Sizes,
    Notes,
    Categories,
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
    PatternXProject,
}

impl ColumnTrait for Column {
    type EntityName = Entity;
    fn def(&self) -> ColumnDef {
        match self {
            Self::Id => ColumnType::String(StringLen::None).def(),
            Self::Name => ColumnType::String(StringLen::None).def().null(),
            Self::Designer => ColumnType::String(StringLen::None).def().null(),
            Self::Price => ColumnType::Double.def().null(),
            Self::Sizes => ColumnType::Text.def().null(),
            Self::Notes => ColumnType::Text.def().null(),
            Self::Categories => ColumnType::Text.def().null(),
            Self::FolderId => ColumnType::String(StringLen::None).def().null(),
        }
    }
}

impl RelationTrait for Relation {
    fn def(&self) -> RelationDef {
        match self {
            Self::File => Entity::has_many(super::file::Entity).into(),
            Self::PatternXProject => {
                Entity::has_many(super::pattern_x_project::Entity).into()
            }
        }
    }
}

impl Related<super::file::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::File.def()
    }
}

impl Related<super::pattern_x_project::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::PatternXProject.def()
    }
}

impl Related<super::project::Entity> for Entity {
    fn to() -> RelationDef {
        super::pattern_x_project::Relation::Project.def()
    }
    fn via() -> Option<RelationDef> {
        Some(super::pattern_x_project::Relation::Pattern.def().rev())
    }
}

impl ActiveModelBehavior for ActiveModel {}
