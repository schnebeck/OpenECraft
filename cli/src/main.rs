//! OpenECraft command line – edits projects and maintains the parts server without a
//! window, and offers the same tools to AI agents as a Model Context Protocol server
//! (`openecraft-cli mcp`).
//!
//! Every command is a tool of [`tools`]; the command line ([`command_line`]) and the
//! MCP server only differ in how they pass the parameters and print the result.

// The tests run on many threads at once, which the allocator of Windows serialises:
// with mimalloc they run side by side.
#[cfg(test)]
#[global_allocator]
static TEST_ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod args;
mod command_line;
mod log_file;
mod mcp;
mod parts_server;
mod project_server;
mod session;
#[cfg(test)]
mod testing;
mod tools;
mod vault;

use openecraft_i18n::tr_fmt;
use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    log_file::install_from_env();
    install_computer();
    for note in openecraft_client::places::install_settings() {
        eprintln!("{note}");
    }
    match command_line::run(&argv) {
        Ok(out) => {
            print!("{out}");
            ExitCode::SUCCESS
        }
        // The exit status tells the kind of the error (`ErrorKind::exit_code`): 1 for most, 10 and up for the others.
        Err(e) => {
            eprintln!("{}", tr_fmt!("Error: {}", e));
            ExitCode::from(openecraft_api::kind_of(&e).exit_code())
        }
    }
}

/// Puts the record of this computer's working copies in place, the file the editor
/// shares ([`openecraft_core::working_copy`]); without one that can be written, a record
/// of this run alone.
fn install_computer() {
    use openecraft_core::working_copy::{self, FILE};
    if let Err(e) = working_copy::install_file(openecraft_client::places::machine_data_dir("OpenECraft").map(|d| d.join(FILE))) {
        eprintln!("{e}");
    }
}
