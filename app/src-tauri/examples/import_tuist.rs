//
//  import_tuist.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("Usage: import_tuist DIRECTORY_OR_MANIFEST")?;
    let projects = swift_graph::tuist::import_tuist(&PathBuf::from(path))?;
    println!("{}", serde_json::to_string_pretty(&projects)?);
    Ok(())
}
