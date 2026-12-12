//
//  describe_snapshot.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use swift_graph::agent::Agent;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().collect();
    let [_, database, id] = args.as_slice() else {
        return Err("Usage: describe_snapshot DATABASE SNAPSHOT_ID".into());
    };
    let snapshot = id.to_string_lossy().parse()?;
    let agent = Agent::openai();
    tauri::async_runtime::block_on(async {
        if !agent.connect(None).await? {
            return Err("Сначала подключите агента в Swift Graph.".into());
        }
        let report = agent.describe_snapshot(database.into(), snapshot).await?;
        println!("{}", serde_json::to_string_pretty(&report)?);
        if !report.failures.is_empty() {
            return Err("Повторите команду для оставшихся сценариев.".into());
        }
        Ok(())
    })
}
