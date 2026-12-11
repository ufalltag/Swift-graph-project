//
//  import_geko.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::args_os()
        .nth(1)
        .ok_or("Usage: import_geko DIRECTORY")?;
    let modules = swift_graph::geko::import_geko(&PathBuf::from(root))?;
    println!("{}", serde_json::to_string_pretty(&modules)?);
    Ok(())
}
