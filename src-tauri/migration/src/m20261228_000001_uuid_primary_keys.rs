//! Migration: Primär- und Fremdschlüssel aller Tabellen auf **UUIDv7** (TEXT).
//!
//! Autoincrement-`i32`-IDs kollidieren zwischen Geräten und taugen nicht als
//! globale Sync-Identität. Deshalb werden die PKs einmalig auf zeitlich
//! sortierbare UUIDv7 (als TEXT) umgestellt; bestehende Zeilen behalten ihre
//! Daten und bekommen eine stabile UUID.
//!
//! SQLite kann den Typ einer Spalte nicht ändern → vollständiger Tabellen-Rebuild
//! (`*_new` anlegen, mit gemappten IDs kopieren, alte Tabelle droppen, umbenennen).
//! Die Zuordnung `old_id -> new_id` läuft über eine temporäre `id_map`.
//!
//! Robustheit (Review-Auflagen):
//! - **Atomar:** der ganze Rebuild läuft in einer Transaktion (Commit am Ende,
//!   sonst Rollback) → kein Halbzustand nach einem Fehler.
//! - **Retry-sicher:** `*_new`-Tabellen und `id_map` werden vorher verworfen.
//! - **Keine stille Datenänderung:** der Bestand wird vor dem Copy auf
//!   FK-Verletzungen geprüft; eine fehlende Zuordnung darf nie still zu `NULL`
//!   werden — deshalb werden Zeilenzahlen vor dem Swap verglichen.
//! - **FK-unabhängig:** die `*_new`-Tabellen referenzieren die `*_new`-Eltern,
//!   sodass der Copy auch bei aktiven Fremdschlüsseln gültig bleibt.
//! - **Reihenfolge:** IDs werden aufsteigend nach alter ID vergeben, damit die
//!   zeitlich sortierbare UUIDv7 die bisherige Reihenfolge (z. B. „zuletzt
//!   angelegt“) beibehält.

use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::{
    ConnectionTrait, DbBackend, Statement, Value,
};

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Tabellen mit eigenem `id`-Primärschlüssel.
const ID_TABLES: [&str; 5] =
    ["kind_of_fabric", "fabric", "project", "pattern", "file"];

/// Alle Tabellen, deren Zeilenzahl der Rebuild erhalten muss.
const ALL_TABLES: [&str; 7] = [
    "kind_of_fabric",
    "fabric",
    "project",
    "pattern",
    "file",
    "fabric_x_project",
    "pattern_x_project",
];

/// Alte `i32`-Junction-Tabellen heißen `*_old`, neue UUID-Tabellen `*_new`.
fn drop_if_exists(prefix: &str) -> [String; 7] {
    ALL_TABLES.map(|t| format!("DROP TABLE IF EXISTS {t}{prefix}"))
}

/// DDL der neuen Tabellen (TEXT-IDs; FKs verweisen auf die `*_new`-Eltern).
const CREATE_STATEMENTS: [&str; 7] = [
    "CREATE TABLE kind_of_fabric_new (
        id TEXT NOT NULL PRIMARY KEY,
        name TEXT NOT NULL UNIQUE,
        preset_key TEXT NULL
    )",
    "CREATE TABLE project_new (
        id TEXT NOT NULL PRIMARY KEY,
        name TEXT NOT NULL,
        size INTEGER NULL,
        notes TEXT NULL
    )",
    "CREATE TABLE pattern_new (
        id TEXT NOT NULL PRIMARY KEY,
        name TEXT NULL,
        designer TEXT NULL,
        price REAL NULL,
        sizes TEXT NULL,
        notes TEXT NULL
    )",
    "CREATE TABLE fabric_new (
        id TEXT NOT NULL PRIMARY KEY,
        name TEXT NULL,
        \"length\" REAL NULL,
        width REAL NULL,
        costs REAL NULL,
        total_costs REAL NULL,
        producer TEXT NULL,
        kind_of_fabric_id TEXT NULL REFERENCES kind_of_fabric_new(id)
            ON DELETE RESTRICT ON UPDATE CASCADE,
        date_of_purchase DATE NULL,
        hidden BOOLEAN NOT NULL DEFAULT 0
    )",
    "CREATE TABLE file_new (
        id TEXT NOT NULL PRIMARY KEY,
        path TEXT NOT NULL,
        preview_path TEXT NULL,
        display_name TEXT NULL,
        pattern_id TEXT NULL REFERENCES pattern_new(id)
            ON DELETE CASCADE ON UPDATE CASCADE,
        fabric_id TEXT NULL REFERENCES fabric_new(id)
            ON DELETE CASCADE ON UPDATE CASCADE,
        project_id TEXT NULL REFERENCES project_new(id)
            ON DELETE CASCADE ON UPDATE CASCADE,
        is_main BOOLEAN NOT NULL DEFAULT 0
    )",
    "CREATE TABLE fabric_x_project_new (
        fabric_id TEXT NOT NULL,
        project_id TEXT NOT NULL,
        fabric_length REAL NULL,
        PRIMARY KEY (fabric_id, project_id),
        FOREIGN KEY (fabric_id) REFERENCES fabric_new(id) ON DELETE CASCADE,
        FOREIGN KEY (project_id) REFERENCES project_new(id) ON DELETE CASCADE
    )",
    "CREATE TABLE pattern_x_project_new (
        pattern_id TEXT NOT NULL,
        project_id TEXT NOT NULL,
        size TEXT NULL,
        PRIMARY KEY (pattern_id, project_id),
        FOREIGN KEY (pattern_id) REFERENCES pattern_new(id) ON DELETE CASCADE,
        FOREIGN KEY (project_id) REFERENCES project_new(id) ON DELETE CASCADE
    )",
];

/// Kopieranweisungen, Eltern zuerst (erfüllt FKs), mit gemappten IDs/FKs.
const COPY_STATEMENTS: [&str; 7] = [
    "INSERT INTO kind_of_fabric_new (id, name, preset_key)
        SELECT m.new_id, k.name, k.preset_key
        FROM kind_of_fabric k
        JOIN id_map m ON m.entity = 'kind_of_fabric' AND m.old_id = k.id",
    "INSERT INTO project_new (id, name, size, notes)
        SELECT m.new_id, p.name, p.size, p.notes
        FROM project p
        JOIN id_map m ON m.entity = 'project' AND m.old_id = p.id",
    "INSERT INTO pattern_new (id, name, designer, price, sizes, notes)
        SELECT m.new_id, p.name, p.designer, p.price, p.sizes, p.notes
        FROM pattern p
        JOIN id_map m ON m.entity = 'pattern' AND m.old_id = p.id",
    "INSERT INTO fabric_new
        (id, name, \"length\", width, costs, total_costs, producer,
         kind_of_fabric_id, date_of_purchase, hidden)
        SELECT m.new_id, f.name, f.\"length\", f.width, f.costs, f.total_costs,
            f.producer,
            (SELECT k.new_id FROM id_map k
                WHERE k.entity = 'kind_of_fabric' AND k.old_id = f.kind_of_fabric_id),
            f.date_of_purchase, f.hidden
        FROM fabric f
        JOIN id_map m ON m.entity = 'fabric' AND m.old_id = f.id",
    "INSERT INTO file_new
        (id, path, preview_path, display_name, pattern_id, fabric_id, project_id, is_main)
        SELECT m.new_id, f.path, f.preview_path, f.display_name,
            (SELECT nm.new_id FROM id_map nm
                WHERE nm.entity = 'pattern' AND nm.old_id = f.pattern_id),
            (SELECT nm.new_id FROM id_map nm
                WHERE nm.entity = 'fabric' AND nm.old_id = f.fabric_id),
            (SELECT nm.new_id FROM id_map nm
                WHERE nm.entity = 'project' AND nm.old_id = f.project_id),
            f.is_main
        FROM file f
        JOIN id_map m ON m.entity = 'file' AND m.old_id = f.id",
    "INSERT INTO fabric_x_project_new (fabric_id, project_id, fabric_length)
        SELECT
            (SELECT nm.new_id FROM id_map nm
                WHERE nm.entity = 'fabric' AND nm.old_id = x.fabric_id),
            (SELECT nm.new_id FROM id_map nm
                WHERE nm.entity = 'project' AND nm.old_id = x.project_id),
            x.fabric_length
        FROM fabric_x_project x",
    "INSERT INTO pattern_x_project_new (pattern_id, project_id, size)
        SELECT
            (SELECT nm.new_id FROM id_map nm
                WHERE nm.entity = 'pattern' AND nm.old_id = x.pattern_id),
            (SELECT nm.new_id FROM id_map nm
                WHERE nm.entity = 'project' AND nm.old_id = x.project_id),
            x.size
        FROM pattern_x_project x",
];

/// Alte Tabellen (Kinder zuerst) und Rename der neuen in ihre Endnamen.
/// `ALTER TABLE ... RENAME` aktualisiert (SQLite ≥ 3.25) die FK-Klauseln der
/// abhängigen `*_new`-Tabellen mit, sodass die Endnamen konsistent sind.
const SWAP_STATEMENTS: [&str; 14] = [
    "DROP TABLE file",
    "DROP TABLE fabric_x_project",
    "DROP TABLE pattern_x_project",
    "DROP TABLE fabric",
    "DROP TABLE project",
    "DROP TABLE pattern",
    "DROP TABLE kind_of_fabric",
    "ALTER TABLE kind_of_fabric_new RENAME TO kind_of_fabric",
    "ALTER TABLE project_new RENAME TO project",
    "ALTER TABLE pattern_new RENAME TO pattern",
    "ALTER TABLE fabric_new RENAME TO fabric",
    "ALTER TABLE file_new RENAME TO file",
    "ALTER TABLE fabric_x_project_new RENAME TO fabric_x_project",
    "ALTER TABLE pattern_x_project_new RENAME TO pattern_x_project",
];

/// Bricht ab, wenn der Bestand bereits FK-Verletzungen enthält — sonst würde
/// eine fehlende `id_map`-Zuordnung still zu `NULL` und die Verknüpfung ginge
/// (trotz erfolgreichem `foreign_key_check` danach) unbemerkt verloren.
async fn assert_old_data_is_consistent<C: ConnectionTrait>(
    db: &C,
) -> Result<(), DbErr> {
    let rows = db
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "PRAGMA foreign_key_check",
        ))
        .await?;
    if !rows.is_empty() {
        return Err(DbErr::Migration(format!(
            "uuid-PK-Migration abgebrochen: {} FK-Verletzung(en) im Bestand",
            rows.len()
        )));
    }
    Ok(())
}

/// Zeilenzahl einer Tabelle.
async fn count_of<C: ConnectionTrait>(
    db: &C,
    table: &str,
) -> Result<i64, DbErr> {
    let rows = db
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            format!("SELECT COUNT(*) FROM {table}"),
        ))
        .await?;
    rows.first()
        .ok_or_else(|| DbErr::RecordNotFound(table.to_string()))?
        .try_get_by_index(0)
}

/// Vergleicht nach dem Copy die Zeilenzahlen `alt` vs. `neu`; jede Abweichung
/// deutet auf einen Verlust (z. B. Cascade) hin und bricht vor dem Swap ab.
async fn assert_row_counts_preserved<C: ConnectionTrait>(
    db: &C,
) -> Result<(), DbErr> {
    for table in ALL_TABLES {
        let old = count_of(db, table).await?;
        let new = count_of(db, &format!("{table}_new")).await?;
        if old != new {
            return Err(DbErr::Migration(format!(
                "uuid-PK-Migration abgebrochen: {table} {old} Zeilen → {new} (Verlust)"
            )));
        }
    }
    Ok(())
}

/// Erzeugt `id_map` und füllt sie mit `old_id -> neue UUIDv7` je Tabelle,
/// aufsteigend nach alter ID (erhält die Reihenfolge in der UUIDv7).
async fn fill_id_map<C: ConnectionTrait>(db: &C) -> Result<(), DbErr> {
    db.execute_unprepared(
        "CREATE TEMP TABLE id_map (
            entity TEXT NOT NULL,
            old_id INTEGER NOT NULL,
            new_id TEXT NOT NULL,
            PRIMARY KEY (entity, old_id)
        )",
    )
    .await?;

    for table in ID_TABLES {
        let select = Statement::from_string(
            DbBackend::Sqlite,
            format!("SELECT id FROM {table} ORDER BY id"),
        );
        let rows = db.query_all_raw(select).await?;
        for row in rows {
            let old_id: i32 = row.try_get_by_index(0)?;
            let new_id = uuid::Uuid::now_v7().to_string();
            let insert = Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "INSERT INTO id_map (entity, old_id, new_id) VALUES (?, ?, ?)",
                [
                    Value::from(table),
                    Value::from(old_id),
                    Value::from(new_id),
                ],
            );
            db.execute_raw(insert).await?;
        }
    }
    Ok(())
}

/// Führt den eigentlichen Rebuild innerhalb der offenen Transaktion aus.
async fn rebuild<C: ConnectionTrait>(db: &C) -> Result<(), DbErr> {
    db.execute_unprepared("DROP TABLE IF EXISTS id_map").await?;
    for sql in drop_if_exists("_new") {
        db.execute_unprepared(&sql).await?;
    }

    fill_id_map(db).await?;
    for sql in CREATE_STATEMENTS {
        db.execute_unprepared(sql).await?;
    }
    for sql in COPY_STATEMENTS {
        db.execute_unprepared(sql).await?;
    }
    assert_row_counts_preserved(db).await?;
    for sql in SWAP_STATEMENTS {
        db.execute_unprepared(sql).await?;
    }
    db.execute_unprepared("DROP TABLE IF EXISTS id_map").await?;
    Ok(())
}

/// Rückbau auf `i32`-Autoincrement-IDs. **Nicht identitätserhaltend** (die
/// ursprünglichen IDs sind nicht rekonstruierbar); vergibt fortlaufende IDs
/// **ab 1** in Zeilenreihenfolge. Nur für Entwicklung/Tests gedacht.
async fn rebuild_down<C: ConnectionTrait>(db: &C) -> Result<(), DbErr> {
    db.execute_unprepared("DROP TABLE IF EXISTS id_map").await?;
    for sql in drop_if_exists("_old") {
        db.execute_unprepared(&sql).await?;
    }

    // new_id (uuid) -> fortlaufende alte Integer-ID, ab 1.
    db.execute_unprepared(
        "CREATE TEMP TABLE id_map (
            entity TEXT NOT NULL,
            old_id INTEGER NOT NULL,
            new_id TEXT NOT NULL,
            PRIMARY KEY (entity, new_id)
        )",
    )
    .await?;
    for table in ID_TABLES {
        let select = Statement::from_string(
            DbBackend::Sqlite,
            format!("SELECT id FROM {table} ORDER BY id"),
        );
        let rows = db.query_all_raw(select).await?;
        for (index, row) in rows.into_iter().enumerate() {
            let uuid: String = row.try_get_by_index(0)?;
            let insert = Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "INSERT INTO id_map (entity, old_id, new_id) VALUES (?, ?, ?)",
                [
                    Value::from(table),
                    Value::from(index as i32 + 1),
                    Value::from(uuid),
                ],
            );
            db.execute_raw(insert).await?;
        }
    }

    for sql in DOWN_CREATE_STATEMENTS {
        db.execute_unprepared(sql).await?;
    }
    for sql in DOWN_COPY_STATEMENTS {
        db.execute_unprepared(sql).await?;
    }
    for sql in DOWN_SWAP_STATEMENTS {
        db.execute_unprepared(sql).await?;
    }
    db.execute_unprepared("DROP TABLE IF EXISTS id_map").await?;
    Ok(())
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        assert_old_data_is_consistent(db).await?;
        // FK-Prüfung aus (vor BEGIN, sonst wirkungslos); das DROP der alten
        // Eltern ist damit unabhängig von der FK-Reihenfolge. Der Copy ist über
        // die `*_new`-Referenzen zusätzlich auch mit aktiven FKs gültig.
        db.execute_unprepared("PRAGMA foreign_keys = OFF").await?;
        db.execute_unprepared("BEGIN").await?;
        let rebuild_result: Result<(), DbErr> = match rebuild(db).await {
            Ok(()) => db.execute_unprepared("COMMIT").await.map(|_| ()),
            Err(e) => {
                db.execute_unprepared("ROLLBACK").await.ok();
                Err(e)
            }
        };
        db.execute_unprepared("PRAGMA foreign_keys = ON").await.ok();
        rebuild_result
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared("PRAGMA foreign_keys = OFF").await?;
        db.execute_unprepared("BEGIN").await?;
        let result = rebuild_down(db).await;
        if result.is_ok() {
            db.execute_unprepared("COMMIT").await?;
        } else {
            db.execute_unprepared("ROLLBACK").await.ok();
        }
        db.execute_unprepared("PRAGMA foreign_keys = ON").await.ok();
        result
    }
}

/// DDL der Ursprungstabellen (i32-Autoincrement); FKs auf `*_old`-Eltern.
const DOWN_CREATE_STATEMENTS: [&str; 7] = [
    "CREATE TABLE kind_of_fabric_old (
        id INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL UNIQUE,
        preset_key TEXT NULL
    )",
    "CREATE TABLE project_old (
        id INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL,
        size INTEGER NULL,
        notes TEXT NULL
    )",
    "CREATE TABLE pattern_old (
        id INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
        name TEXT NULL,
        designer TEXT NULL,
        price REAL NULL,
        sizes TEXT NULL,
        notes TEXT NULL
    )",
    "CREATE TABLE fabric_old (
        id INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
        name TEXT NULL,
        \"length\" REAL NULL,
        width REAL NULL,
        costs REAL NULL,
        total_costs REAL NULL,
        producer TEXT NULL,
        kind_of_fabric_id INTEGER NULL REFERENCES kind_of_fabric_old(id)
            ON DELETE RESTRICT ON UPDATE CASCADE,
        date_of_purchase DATE NULL,
        hidden BOOLEAN NOT NULL DEFAULT 0
    )",
    "CREATE TABLE file_old (
        id INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
        path TEXT NOT NULL,
        preview_path TEXT NULL,
        display_name TEXT NULL,
        pattern_id INTEGER NULL REFERENCES pattern_old(id)
            ON DELETE CASCADE ON UPDATE CASCADE,
        fabric_id INTEGER NULL REFERENCES fabric_old(id)
            ON DELETE CASCADE ON UPDATE CASCADE,
        project_id INTEGER NULL REFERENCES project_old(id)
            ON DELETE CASCADE ON UPDATE CASCADE,
        is_main BOOLEAN NOT NULL DEFAULT 0
    )",
    "CREATE TABLE fabric_x_project_old (
        fabric_id INTEGER NOT NULL,
        project_id INTEGER NOT NULL,
        fabric_length REAL NULL,
        PRIMARY KEY (fabric_id, project_id),
        FOREIGN KEY (fabric_id) REFERENCES fabric_old(id) ON DELETE CASCADE,
        FOREIGN KEY (project_id) REFERENCES project_old(id) ON DELETE CASCADE
    )",
    "CREATE TABLE pattern_x_project_old (
        pattern_id INTEGER NOT NULL,
        project_id INTEGER NOT NULL,
        size TEXT NULL,
        PRIMARY KEY (pattern_id, project_id),
        FOREIGN KEY (pattern_id) REFERENCES pattern_old(id) ON DELETE CASCADE,
        FOREIGN KEY (project_id) REFERENCES project_old(id) ON DELETE CASCADE
    )",
];

const DOWN_COPY_STATEMENTS: [&str; 7] = [
    "INSERT INTO kind_of_fabric_old (id, name, preset_key)
        SELECT m.old_id, k.name, k.preset_key
        FROM kind_of_fabric k
        JOIN id_map m ON m.entity = 'kind_of_fabric' AND m.new_id = k.id",
    "INSERT INTO project_old (id, name, size, notes)
        SELECT m.old_id, p.name, p.size, p.notes
        FROM project p
        JOIN id_map m ON m.entity = 'project' AND m.new_id = p.id",
    "INSERT INTO pattern_old (id, name, designer, price, sizes, notes)
        SELECT m.old_id, p.name, p.designer, p.price, p.sizes, p.notes
        FROM pattern p
        JOIN id_map m ON m.entity = 'pattern' AND m.new_id = p.id",
    "INSERT INTO fabric_old
        (id, name, \"length\", width, costs, total_costs, producer,
         kind_of_fabric_id, date_of_purchase, hidden)
        SELECT m.old_id, f.name, f.\"length\", f.width, f.costs, f.total_costs,
            f.producer,
            (SELECT k.old_id FROM id_map k
                WHERE k.entity = 'kind_of_fabric' AND k.new_id = f.kind_of_fabric_id),
            f.date_of_purchase, f.hidden
        FROM fabric f
        JOIN id_map m ON m.entity = 'fabric' AND m.new_id = f.id",
    "INSERT INTO file_old
        (id, path, preview_path, display_name, pattern_id, fabric_id, project_id, is_main)
        SELECT m.old_id, f.path, f.preview_path, f.display_name,
            (SELECT nm.old_id FROM id_map nm
                WHERE nm.entity = 'pattern' AND nm.new_id = f.pattern_id),
            (SELECT nm.old_id FROM id_map nm
                WHERE nm.entity = 'fabric' AND nm.new_id = f.fabric_id),
            (SELECT nm.old_id FROM id_map nm
                WHERE nm.entity = 'project' AND nm.new_id = f.project_id),
            f.is_main
        FROM file f
        JOIN id_map m ON m.entity = 'file' AND m.new_id = f.id",
    "INSERT INTO fabric_x_project_old (fabric_id, project_id, fabric_length)
        SELECT
            (SELECT nm.old_id FROM id_map nm
                WHERE nm.entity = 'fabric' AND nm.new_id = x.fabric_id),
            (SELECT nm.old_id FROM id_map nm
                WHERE nm.entity = 'project' AND nm.new_id = x.project_id),
            x.fabric_length
        FROM fabric_x_project x",
    "INSERT INTO pattern_x_project_old (pattern_id, project_id, size)
        SELECT
            (SELECT nm.old_id FROM id_map nm
                WHERE nm.entity = 'pattern' AND nm.new_id = x.pattern_id),
            (SELECT nm.old_id FROM id_map nm
                WHERE nm.entity = 'project' AND nm.new_id = x.project_id),
            x.size
        FROM pattern_x_project x",
];

const DOWN_SWAP_STATEMENTS: [&str; 14] = [
    "DROP TABLE file",
    "DROP TABLE fabric_x_project",
    "DROP TABLE pattern_x_project",
    "DROP TABLE fabric",
    "DROP TABLE project",
    "DROP TABLE pattern",
    "DROP TABLE kind_of_fabric",
    "ALTER TABLE kind_of_fabric_old RENAME TO kind_of_fabric",
    "ALTER TABLE project_old RENAME TO project",
    "ALTER TABLE pattern_old RENAME TO pattern",
    "ALTER TABLE fabric_old RENAME TO fabric",
    "ALTER TABLE file_old RENAME TO file",
    "ALTER TABLE fabric_x_project_old RENAME TO fabric_x_project",
    "ALTER TABLE pattern_x_project_old RENAME TO pattern_x_project",
];

#[cfg(test)]
mod tests {
    use sea_orm_migration::sea_orm::{
        ConnectOptions, ConnectionTrait, Database, DatabaseConnection, DbBackend,
        Statement,
    };
    use sea_orm_migration::MigratorTrait;

    /// Anzahl der Migrationen bis **vor** der UUID-PK-Migration.
    const PRE_UUID: u32 = 15;

    async fn migrated(up_to: Option<u32>) -> DatabaseConnection {
        let mut opt = ConnectOptions::new("sqlite::memory:".to_owned());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        crate::Migrator::up(&db, up_to).await.unwrap();
        db
    }

    async fn scalar_i64(db: &DatabaseConnection, sql: &str) -> i64 {
        db.query_all_raw(Statement::from_string(DbBackend::Sqlite, sql.to_owned()))
            .await
            .unwrap()
            .first()
            .unwrap()
            .try_get_by_index(0)
            .unwrap()
    }

    /// Ein realistischer 1.2.0-Bestand (Altschema mit Integer-IDs) darf durch die
    /// UUID-Migration nicht verloren gehen: Zeilen, Fremdschlüssel und Presets
    /// bleiben erhalten, ohne FK-Verletzung.
    #[tokio::test]
    async fn legacy_v1_2_0_data_survives_the_uuid_migration() {
        let db = migrated(Some(PRE_UUID)).await;
        db.execute_unprepared("PRAGMA foreign_keys=ON").await.unwrap();
        for sql in [
            "INSERT INTO kind_of_fabric (id,name,preset_key) VALUES (1001,'Webware',NULL)",
            "INSERT INTO project (id,name,notes) VALUES (1,'Kleid','<p>x</p>')",
            "INSERT INTO fabric (id,name,kind_of_fabric_id,\"length\",total_costs,hidden) VALUES (1,'Blau',1001,3.0,30.0,0)",
            "INSERT INTO pattern (id,name,designer,sizes,notes) VALUES (1,'Muster','Vogue','[\"M\"]','<p>n</p>')",
            "INSERT INTO fabric_x_project (fabric_id,project_id,fabric_length) VALUES (1,1,2.0)",
            "INSERT INTO pattern_x_project (pattern_id,project_id,size) VALUES (1,1,'M')",
            "INSERT INTO file (id,path,preview_path,display_name,pattern_id,is_main) VALUES (1,'pattern/a.pdf','pattern/a.thumb.png','A',1,1)",
        ] {
            db.execute_unprepared(sql).await.unwrap();
        }
        let presets_before = scalar_i64(
            &db,
            "SELECT count(*) FROM kind_of_fabric WHERE preset_key IS NOT NULL",
        )
        .await;

        // Restliche Migrationen (UUID-PK + Sync-Tabellen).
        crate::Migrator::up(&db, None).await.unwrap();

        assert_eq!(scalar_i64(&db, "SELECT count(*) FROM fabric").await, 1);
        assert_eq!(scalar_i64(&db, "SELECT count(*) FROM file").await, 1);
        assert_eq!(scalar_i64(&db, "SELECT count(*) FROM fabric_x_project").await, 1);
        assert_eq!(scalar_i64(&db, "SELECT count(*) FROM pattern_x_project").await, 1);
        assert_eq!(
            scalar_i64(
                &db,
                "SELECT count(*) FROM kind_of_fabric WHERE preset_key IS NOT NULL"
            )
            .await,
            presets_before,
            "Presets bleiben erhalten"
        );
        // Der Stoff verweist weiterhin auf die (remappte) eigene Stoffart.
        assert_eq!(
            scalar_i64(
                &db,
                "SELECT count(*) FROM fabric f JOIN kind_of_fabric k \
                 ON k.id = f.kind_of_fabric_id WHERE k.name = 'Webware'"
            )
            .await,
            1
        );
        // Die Datei verweist weiterhin auf das Muster.
        assert_eq!(
            scalar_i64(
                &db,
                "SELECT count(*) FROM file WHERE pattern_id = \
                 (SELECT id FROM pattern WHERE name = 'Muster')"
            )
            .await,
            1
        );
        // Keine FK-Verletzung, Datenbank intakt.
        assert_eq!(
            scalar_i64(&db, "SELECT count(*) FROM pragma_foreign_key_check").await,
            0
        );
        let integrity: String = db
            .query_all_raw(Statement::from_string(
                DbBackend::Sqlite,
                "PRAGMA integrity_check".to_owned(),
            ))
            .await
            .unwrap()
            .first()
            .unwrap()
            .try_get_by_index(0)
            .unwrap();
        assert_eq!(integrity, "ok");
    }
}
