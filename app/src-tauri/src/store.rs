//
//  store.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

use crate::{
    description::Description,
    graph::{Envelope, Graph, Location, NodeId, Record, Target},
};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, fs, path::Path};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error(transparent)]
    InvalidGraph(#[from] crate::graph::ReadError),
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
    #[error(transparent)]
    Record(#[from] serde_json::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("Источник изменён или его версию невозможно подтвердить. Повторите анализ.")]
    RevisionUnavailable,
    #[error("Недопустимый диапазон UTF-8 в снимке")]
    InvalidRange,
    #[error("У записи нет места вызова")]
    NoCallLocation,
}

type Result<T> = std::result::Result<T, StoreError>;

pub struct Store(Connection);

pub struct StoredEdge {
    pub id: i64,
    pub record: Envelope,
}

pub enum Direction {
    Incoming,
    Outgoing,
}

impl Store {
    pub fn open_read_only(path: &Path) -> Result<Self> {
        Ok(Self(Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?))
    }

    pub(crate) fn explanation(&self, snapshot: i64, entry: &NodeId) -> Result<Option<Vec<u8>>> {
        if !self.0.table_exists(None, "explanations")? {
            return Ok(None);
        }
        Ok(self
            .0
            .query_row(
                "SELECT body FROM explanations WHERE snapshot=? AND entry=?",
                params![snapshot, entry.0],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub(crate) fn save_explanation(
        &self,
        snapshot: i64,
        entry: &NodeId,
        value: &crate::actions::Explanation,
    ) -> Result<()> {
        self.0.execute(
            "INSERT INTO explanations(snapshot,entry,body) VALUES (?,?,?)
            ON CONFLICT(snapshot,entry) DO UPDATE SET body=excluded.body",
            params![snapshot, entry.0, serde_json::to_vec(value)?],
        )?;
        Ok(())
    }

    pub(crate) fn save_description(
        &self,
        snapshot: i64,
        entry: &NodeId,
        description: &Description,
    ) -> Result<bool> {
        Ok(self.0.execute(
            "INSERT INTO descriptions(snapshot,entry,body) VALUES (?,?,?)
            ON CONFLICT(snapshot,entry) DO NOTHING",
            params![snapshot, entry.0, serde_json::to_string(description)?],
        )? == 1)
    }

    pub(crate) fn descriptions(&self, snapshot: i64) -> Result<HashMap<NodeId, Description>> {
        let mut result = HashMap::new();
        // A read-only MCP session may still be using a database created before 6.3.
        if !self.0.table_exists(None, "descriptions")? {
            return Ok(result);
        }
        let mut stmt = self
            .0
            .prepare("SELECT entry,body FROM descriptions WHERE snapshot=?")?;
        let mut rows = stmt.query([snapshot])?;
        while let Some(row) = rows.next()? {
            result.insert(
                NodeId(row.get(0)?),
                serde_json::from_str(&row.get::<_, String>(1)?)?,
            );
        }
        Ok(result)
    }

    pub(crate) fn data_version(&self) -> Result<i64> {
        Ok(self
            .0
            .query_row("PRAGMA main.data_version", [], |row| row.get(0))?)
    }

    pub(crate) fn index_names(
        &self,
        graph: &Graph,
        descriptions: &HashMap<NodeId, Description>,
    ) -> Result<()> {
        let tx = self.0.unchecked_transaction()?;
        tx.execute_batch(
            "CREATE VIRTUAL TABLE IF NOT EXISTS temp.names USING fts5(name, tokenize='trigram');
             DELETE FROM temp.names;",
        )?;
        let mut insert = tx.prepare("INSERT INTO temp.names(rowid,name) VALUES (?,?)")?;
        for (index, row) in graph.records().iter().enumerate() {
            if let Record::Node { id, name, .. } = &row.payload {
                let mut text = name.to_lowercase();
                if let Some(d) = descriptions.get(id) {
                    text.push_str(&format!("\n{}\n{}", d.title, d.summary).to_lowercase());
                }
                insert.execute(params![index, text])?;
            }
        }
        drop(insert);
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn search_names(&self, needle: &str, limit: u32, offset: u32) -> Result<Vec<usize>> {
        // Trigrams cannot match one- or two-character names.
        let (predicate, value) = if needle.chars().count() < 3 {
            ("instr(name, ?)", needle.to_owned())
        } else {
            (
                "names MATCH ?",
                format!("\"{}\"", needle.replace('"', "\"\"")),
            )
        };
        let mut stmt = self.0.prepare(&format!(
            "SELECT rowid FROM temp.names WHERE {predicate} ORDER BY rowid LIMIT ? OFFSET ?"
        ))?;
        let rows = stmt.query_map(params![value, limit, offset], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn snapshots(&self) -> Result<Vec<(i64, String)>> {
        let mut stmt = self
            .0
            .prepare("SELECT id,root FROM snapshots ORDER BY id DESC")?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn latest(&self) -> Result<(i64, String)> {
        Ok(self.0.query_row(
            "SELECT id,root FROM snapshots ORDER BY id DESC LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?)
    }

    pub fn graph(&self, snapshot: i64) -> Result<Graph> {
        self.graph_with_ids(snapshot).map(|(graph, _)| graph)
    }

    pub(crate) fn graph_with_ids(&self, snapshot: i64) -> Result<(Graph, Vec<i64>)> {
        self.0.query_row(
            "SELECT id FROM snapshots WHERE id=?",
            [snapshot],
            |_| Ok(()),
        )?;
        let mut stmt = self
            .0
            .prepare("SELECT id,envelope FROM records WHERE snapshot=? ORDER BY id")?;
        let mut rows = stmt.query([snapshot])?;
        let mut records = Vec::new();
        let mut ids = Vec::new();
        while let Some(row) = rows.next()? {
            ids.push(row.get(0)?);
            records.push(serde_json::from_str(&row.get::<_, String>(1)?)?);
        }
        Ok((crate::graph::validate(records.into_iter().map(Ok))?, ids))
    }

    pub fn open(path: &Path) -> Result<Self> {
        let connection = Connection::open(path)?;
        connection.execute_batch(
            "PRAGMA foreign_keys=ON;
             BEGIN;
             CREATE TABLE IF NOT EXISTS snapshots(id INTEGER PRIMARY KEY, root TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS records(
               id INTEGER PRIMARY KEY, snapshot INTEGER NOT NULL REFERENCES snapshots,
               node TEXT, source TEXT, target TEXT, envelope TEXT NOT NULL,
               UNIQUE(snapshot,node)
             );
             CREATE INDEX IF NOT EXISTS outgoing ON records(snapshot,source);
             CREATE INDEX IF NOT EXISTS incoming ON records(snapshot,target);
             CREATE TABLE IF NOT EXISTS explanations(
               snapshot INTEGER NOT NULL, entry TEXT NOT NULL, body BLOB NOT NULL,
               PRIMARY KEY(snapshot,entry),
               FOREIGN KEY(snapshot,entry) REFERENCES records(snapshot,node)
             );
             CREATE TABLE IF NOT EXISTS descriptions(
               snapshot INTEGER NOT NULL, entry TEXT NOT NULL, body TEXT NOT NULL,
               PRIMARY KEY(snapshot,entry),
               FOREIGN KEY(snapshot,entry) REFERENCES records(snapshot,node)
             );
             COMMIT;",
        )?;
        Ok(Self(connection))
    }

    /// The graph has already passed JSONL validation, including forward references.
    pub fn save(&mut self, root: &Path, graph: &Graph) -> Result<i64> {
        let root = root.canonicalize()?;
        let tx = self.0.transaction()?;
        let snapshot = insert_snapshot(&tx, &root, graph)?;
        tx.commit()?;
        Ok(snapshot)
    }

    pub fn node(&self, snapshot: i64, id: &NodeId) -> Result<Option<Envelope>> {
        let json: Option<String> = self
            .0
            .query_row(
                "SELECT envelope FROM records WHERE snapshot=?1 AND node=?2",
                params![snapshot, id.0],
                |row| row.get(0),
            )
            .optional()?;
        Ok(json.map(|s| serde_json::from_str(&s)).transpose()?)
    }

    pub fn edges(
        &self,
        snapshot: i64,
        id: &NodeId,
        direction: Direction,
    ) -> Result<Vec<StoredEdge>> {
        self.edge_page(snapshot, id, direction, i64::MAX, 0)
    }

    pub(crate) fn edge_page(
        &self,
        snapshot: i64,
        id: &NodeId,
        direction: Direction,
        limit: i64,
        offset: u32,
    ) -> Result<Vec<StoredEdge>> {
        let sql = match direction {
            Direction::Incoming => {
                "SELECT id,envelope FROM records WHERE snapshot=? AND target=? ORDER BY id LIMIT ? OFFSET ?"
            }
            Direction::Outgoing => {
                "SELECT id,envelope FROM records WHERE snapshot=? AND source=? ORDER BY id LIMIT ? OFFSET ?"
            }
        };
        let mut stmt = self.0.prepare(sql)?;
        let mut rows = stmt.query(params![snapshot, id.0, limit, offset])?;
        let mut edges = Vec::new();
        while let Some(row) = rows.next()? {
            edges.push(StoredEdge {
                id: row.get(0)?,
                record: serde_json::from_str(&row.get::<_, String>(1)?)?,
            });
        }
        Ok(edges)
    }

    pub fn call_source(&self, snapshot: i64, edge: i64) -> Result<String> {
        let (text, range) = self.call_file(snapshot, edge)?;
        Ok(text[range].to_owned())
    }

    pub(crate) fn inspected_source(&self, snapshot: i64, edge: i64) -> Result<(usize, String)> {
        let (text, range) = self.call_file(snapshot, edge)?;
        let line = text[..range.start].bytes().filter(|b| *b == b'\n').count() + 1;
        Ok((line, text[range].chars().take(4096).collect()))
    }

    /// One-based line number and the whole first line of the call expression.
    pub fn call_line(&self, snapshot: i64, edge: i64) -> Result<(usize, String)> {
        let (text, range) = self.call_file(snapshot, edge)?;
        Self::line_at(&text, range.start)
    }

    pub(crate) fn source_line(
        &self,
        snapshot: i64,
        location: &Location,
    ) -> Result<(usize, String)> {
        let root: String =
            self.0
                .query_row("SELECT root FROM snapshots WHERE id=?", [snapshot], |row| {
                    row.get(0)
                })?;
        let (text, range) = Self::verified_file(Path::new(&root), location)?;
        Self::line_at(&text, range.start)
    }

    fn line_at(text: &str, start_byte: usize) -> Result<(usize, String)> {
        let before = &text[..start_byte];
        let number = before.bytes().filter(|&b| b == b'\n').count() + 1;
        let start = before.rfind('\n').map_or(0, |i| i + 1);
        let line = text[start..]
            .lines()
            .next()
            .ok_or(StoreError::InvalidRange)?;
        Ok((number, line.to_owned()))
    }

    fn call_file(&self, snapshot: i64, edge: i64) -> Result<(String, std::ops::Range<usize>)> {
        let (root, json): (String, String) = self.0.query_row(
            "SELECT root,envelope FROM snapshots s JOIN records r ON r.snapshot=s.id
             WHERE s.id=? AND r.id=?",
            params![snapshot, edge],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let record: Envelope = serde_json::from_str(&json)?;
        let Record::Execution { location, .. } = record.payload else {
            return Err(StoreError::NoCallLocation);
        };
        Self::verified_file(Path::new(&root), &location)
    }

    pub(crate) fn snippet(&self, snapshot: i64, location: &Location) -> Result<(String, bool)> {
        let root: String =
            self.0
                .query_row("SELECT root FROM snapshots WHERE id=?", [snapshot], |row| {
                    row.get(0)
                })?;
        let (text, range) = Self::verified_file(Path::new(&root), location)?;
        let mut chars = text[range].chars();
        let code = chars.by_ref().take(240).collect();
        Ok((code, chars.next().is_some()))
    }

    fn verified_file(root: &Path, location: &Location) -> Result<(String, std::ops::Range<usize>)> {
        let path = root
            .join(&location.file)
            .canonicalize()
            .map_err(|_| StoreError::RevisionUnavailable)?;
        if !path.starts_with(root) {
            return Err(StoreError::RevisionUnavailable);
        }
        let bytes = fs::read(path).map_err(|_| StoreError::RevisionUnavailable)?;
        if revision(&bytes) != location.revision {
            return Err(StoreError::RevisionUnavailable);
        }
        let text = String::from_utf8(bytes).map_err(|_| StoreError::InvalidRange)?;
        let range = location.start_byte as usize..location.end_byte as usize;
        text.get(range.clone()).ok_or(StoreError::InvalidRange)?;
        Ok((text, range))
    }
}

pub(crate) fn revision(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn insert_snapshot(tx: &Transaction<'_>, root: &Path, graph: &Graph) -> Result<i64> {
    let root = root.to_str().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Путь проекта должен быть в UTF-8",
        )
    })?;
    tx.execute("INSERT INTO snapshots(root) VALUES (?)", [root])?;
    let snapshot = tx.last_insert_rowid();
    let mut insert =
        tx.prepare("INSERT INTO records(snapshot,node,source,target,envelope) VALUES (?,?,?,?,?)")?;
    for record in graph.records() {
        let (node, source, target) = match &record.payload {
            Record::Node { id, .. } => (Some(&id.0), None, None),
            Record::Structural { source, target, .. } => (None, Some(&source.0), Some(&target.0)),
            Record::Execution { source, target, .. } => {
                let target = match target {
                    Target::Resolved { node } => Some(&node.0),
                    Target::Unresolved { .. } => None,
                };
                (None, Some(&source.0), target)
            }
        };
        insert.execute(params![
            snapshot,
            node,
            source,
            target,
            serde_json::to_string(record)?
        ])?;
    }
    Ok(snapshot)
}

#[cfg(test)]
mod tests;
