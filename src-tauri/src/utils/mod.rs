pub mod desktop_files;
pub mod fotos;

/// Generate a new time-ordered primary key (UUIDv7, hyphenated lowercase).
///
/// Used wherever a row is created: the PKs are no longer DB-auto-increment
/// (they are globally unique so rows can be reconciled across devices).
pub fn new_uuid() -> String {
    uuid::Uuid::now_v7().to_string()
}
