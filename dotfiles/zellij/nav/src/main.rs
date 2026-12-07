mod agent_notify;
mod agent_status;
mod cli;
mod diagnose;
mod helper;
mod navigation;
mod navigation_runtime;
mod picker;
mod picker_query;
mod picker_rows;
mod picker_runtime;
mod plugin_switch;
mod process;
mod project;
mod runtime;
mod sidecar;
mod tab_preview;
mod target;

use std::process::ExitCode;

fn main() -> ExitCode {
    cli::run(std::env::args().collect())
}
