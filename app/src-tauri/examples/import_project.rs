//
//  import_project.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("Usage: import_project PATH.xcodeproj")?;
    let project = swift_graph::xcode::import_project(std::path::Path::new(&path))?;
    println!("{}", serde_json::to_string_pretty(&project)?);
    Ok(())
}
