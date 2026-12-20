//! Follow one root through a sequence of inclusion withdrawals.
//! The cache exists only while the private catalog is being edited.

use std::collections::{BTreeMap, BTreeSet};

use meros::{ObjectId, Store};

use super::{Catalog, Result, Withdrawal};

/// Keep the scope graph and count distinct reachable parents for each file.
/// Counting parents for *scopes* would keep a disconnected cycle alive.
struct Coverage {
    root: ObjectId,
    children: BTreeMap<ObjectId, BTreeSet<ObjectId>>,
    files: BTreeMap<ObjectId, usize>,
}

impl Coverage {
    fn new(store: &Store, root: ObjectId) -> Result<Self> {
        let mut children = BTreeMap::new();
        let mut files = BTreeMap::new();
        let mut todo = vec![root];
        while let Some(scope) = todo.pop() {
            if children.contains_key(&scope) {
                continue;
            }
            let mut nested = BTreeSet::new();
            for member in store.members(scope)? {
                if store.is_scope(member) {
                    nested.insert(member);
                    todo.push(member);
                } else {
                    *files.entry(member).or_default() += 1;
                }
            }
            children.insert(scope, nested);
        }
        Ok(Self {
            root,
            children,
            files,
        })
    }

    fn remove_parent(&mut self, file: ObjectId, lost: &mut Vec<ObjectId>) -> Result<()> {
        let count = self.files.get_mut(&file).ok_or("missing reachable file")?;
        *count -= 1;
        if *count == 0 {
            self.files.remove(&file);
            lost.push(file);
        }
        Ok(())
    }

    /// Apply a committed removal. Only a lost scope edge can disconnect other
    /// scopes. In that case walk only the scope graph and read files just in
    /// those scopes no longer reachable from the root.
    fn removed(&mut self, store: &Store, change: Withdrawal) -> Result<Vec<ObjectId>> {
        let mut lost = Vec::new();
        let Some(nested) = self.children.get_mut(&change.scope) else {
            return Ok(lost);
        };
        if change.retained {
            return Ok(lost);
        }
        if !store.is_scope(change.member) {
            self.remove_parent(change.member, &mut lost)?;
            return Ok(lost);
        }
        nested.remove(&change.member);
        let mut live = BTreeSet::new();
        let mut todo = vec![self.root];
        while let Some(scope) = todo.pop() {
            if live.insert(scope) {
                todo.extend(&self.children[&scope]);
            }
        }

        let detached: Vec<_> = self
            .children
            .keys()
            .copied()
            .filter(|id| !live.contains(id))
            .collect();
        for scope in detached {
            self.children.remove(&scope);
            for id in store.members(scope)? {
                if !store.is_scope(id) {
                    self.remove_parent(id, &mut lost)?;
                }
            }
        }
        Ok(lost)
    }

    fn matches(&self, store: &Store) -> Result<bool> {
        let mut full = store.reachable(self.root)?;
        full.insert(self.root);
        Ok(full.len() == self.children.len() + self.files.len()
            && self
                .children
                .keys()
                .chain(self.files.keys())
                .all(|id| full.contains(id)))
    }
}

impl Catalog {
    /// Consume a private, in-memory copy. Never emit partial results if a
    /// later record is unknown or the reference check detects a mismatch.
    pub fn impact(mut self, name: &str, records: &[String], check: bool) -> Result<Vec<String>> {
        let root = self.collection(name)?;
        let mut coverage = Coverage::new(&self.store, root)?;
        let mut rows = Vec::new();
        for key in records {
            let change = self.withdraw(key)?;
            let lost = coverage.removed(&self.store, change)?;
            if check && !coverage.matches(&self.store)? {
                return Err(format!("coverage mismatch after withdrawing {key:?}").into());
            }
            if lost.is_empty() {
                rows.push(format!("{key}\tunchanged"));
            } else {
                for file in self.labels(lost, true)? {
                    rows.push(format!("{key}\tlost\t{file}"));
                }
            }
        }
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn withdrawals_match_reloaded_catalogs_across_detached_cycles_and_parallel_paths() -> Result<()>
    {
        let text = r#"
            collections = ["release","docs","src","common"]
            files = ["guide","shared","manual"]
            [records]
            docs = ["release","docs"]
            also = ["release","docs"]
            src = ["release","src"]
            import = ["src","common"]
            index = ["docs","common"]
            back = ["common","docs"]
            self = ["common","common"]
            guide = ["docs","guide"]
            intro = ["docs","guide"]
            shared = ["common","shared"]
            copy = ["src","shared"]
            manual = ["common","manual"]
            [owners]
            shared = ["release","docs"]
        "#;
        let doc: toml_edit::DocumentMut = text.parse()?;
        let mut order: Vec<String> = doc["records"]
            .as_table()
            .unwrap()
            .iter()
            .map(|(k, _)| k.to_owned())
            .collect();
        for _ in 0..order.len() {
            let mut manifest = doc.clone();
            let mut expected = Vec::new();
            let original = Catalog::parse(text)?;
            let mut before: BTreeSet<_> = original.query("files", "release")?.into_iter().collect();
            for key in &order {
                manifest["records"]
                    .as_table_mut()
                    .unwrap()
                    .remove(key)
                    .unwrap();
                let rebuilt = Catalog::parse(&manifest.to_string())?;
                let after: BTreeSet<_> = rebuilt.query("files", "release")?.into_iter().collect();
                assert_eq!(rebuilt.query("owners", "shared")?, ["docs", "release"]);
                if before == after {
                    expected.push(format!("{key}\tunchanged"));
                }
                expected.extend(
                    before
                        .difference(&after)
                        .map(|file| format!("{key}\tlost\t{file}")),
                );
                before = after;
            }
            assert_eq!(original.impact("release", &order, true)?, expected);
            order.rotate_left(1);
        }
        Ok(())
    }
}

#[cfg(test)]
mod measure;
