//! FileSync server bootstrap. Network and storage services are not implemented.
// SPDX-License-Identifier: Apache-2.0

use std::process::ExitCode;

fn main() -> ExitCode {
    match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [argument] if argument == "--version" => {
            println!("filesync-server {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("Usage: filesync-server --version\nServer runtime is not implemented yet.");
            ExitCode::from(2)
        }
    }
}
