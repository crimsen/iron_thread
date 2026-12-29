pub mod backup_commands;
pub mod debug_commands;
pub mod fabric_commands;
pub mod fabric_x_project_commands;
pub mod file_commands;
pub mod folder_commands;
pub mod kind_of_fabric_commands;
pub mod knowledge_commands;
// Desktop "Save a copy" command; registered in `invoke_handler` in a follow-up
// commit, so the (currently unreferenced) command is allowed to be dead code here.
#[allow(dead_code)]
pub mod media_commands;
pub mod opened_file_commands;
pub mod pattern_commands;
pub mod person_commands;
pub mod project_commands;
pub mod restore_commands;
pub mod sync_commands;
pub mod update_commands;
