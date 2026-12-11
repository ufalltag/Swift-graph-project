//
//  import_workspace.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("Expected workspace path")?;
    let workspace = swift_graph::workspace::import_workspace(std::path::Path::new(&path))?;
    println!("{}", serde_json::to_string_pretty(&workspace)?);
    Ok(())
}
