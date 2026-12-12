//
//  mod.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use std::{fs::File, io::BufWriter, io::Write, path::PathBuf};
use swift_graph::graph::Graph;

/// Preserve the analyzer output before assertions, even when a regression fails a test.
pub fn export_graph(graph: &Graph, file: &str) {
    if let Some(dir) = std::env::var_os("SWIFT_GRAPH_VALIDATION_DIR") {
        let mut writer = BufWriter::new(File::create(PathBuf::from(dir).join(file)).unwrap());
        for row in graph.records() {
            serde_json::to_writer(&mut writer, row).unwrap();
            writeln!(writer).unwrap();
        }
        writer.flush().unwrap();
    }
}
