//! Follow one root through a sequence of inclusion withdrawals.
//! The cache exists only while the private catalog is being edited.

use std::collections::{BTreeMap, BTreeSet};

use meros::{ObjectId, Store};

mod reference;

use super::{Catalog, Check, Error, Manifest, Result, Withdrawal};
use reference::Reference;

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
        let count = self
            .files
            .get_mut(&file)
            .ok_or(Error::Invariant(Check::ReachableFile))?;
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
        if !nested.remove(&change.member) {
            return Err(Error::Invariant(Check::NestedScope));
        }
        let mut live = BTreeSet::new();
        let mut todo = vec![self.root];
        while let Some(scope) = todo.pop() {
            if live.insert(scope) {
                todo.extend(
                    self.children
                        .get(&scope)
                        .ok_or(Error::Invariant(Check::CoverageScope))?,
                );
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
}

impl Catalog {
    /// Consume a private, in-memory copy. Never emit partial results if a
    /// later record is unknown or the reference check detects a mismatch.
    pub fn impact(
        mut self,
        name: &str,
        records: &[String],
        check: Option<Manifest>,
    ) -> Result<Vec<String>> {
        let root = self.collection(name)?;
        let mut coverage = Coverage::new(&self.store, root)?;
        let mut reference = check
            .map(|manifest| Reference::new(manifest, name, &self, &coverage))
            .transpose()?;
        let mut rows = Vec::new();
        for (index, key) in records.iter().enumerate() {
            let lost = (|| {
                let change = self.withdraw(key)?;
                let lost = self.labels(coverage.removed(&self.store, change)?, true)?;
                if let Some(reference) = &mut reference {
                    reference.step(key, name, &self, &coverage, &lost)?;
                }
                Ok(lost)
            })()
            .map_err(|mut source| {
                // Inspect the completed prefix only for a missing binding.
                if matches!(source, Error::MissingRecord(_))
                    && let Some(first) = records[..index].iter().position(|prev| prev == key)
                {
                    source = Error::RepeatedWithdrawal {
                        key: key.clone(),
                        first_step: first + 1,
                    };
                }
                Error::Step {
                    scope: name.to_owned(),
                    step: index + 1,
                    source: Box::new(source),
                }
            })?;
            if lost.is_empty() {
                rows.push(format!("{key}\tunchanged"));
            } else {
                for file in lost {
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

    const SAMPLE: &str = include_str!("../../catalog.toml");

    #[test]
    fn reference_detects_wrong_record_even_when_membership_is_identical() -> Result<()> {
        let mut catalog = Catalog::parse(SAMPLE)?;
        let mut coverage = Coverage::new(&catalog.store, catalog.collection("release")?)?;
        let mut reference =
            Reference::new(Manifest::parse(SAMPLE)?, "release", &catalog, &coverage)?;
        let change = catalog.withdraw("front-page")?;
        assert!(coverage.removed(&catalog.store, change)?.is_empty());
        let error = reference
            .step("quick-start", "release", &catalog, &coverage, &[])
            .unwrap_err();
        assert!(matches!(error, Error::Invariant(Check::UnexpectedRecord)));
        Ok(())
    }

    #[test]
    fn reference_detects_stale_counts_missing_losses_and_changed_owners() -> Result<()> {
        let mut catalog = Catalog::parse(SAMPLE)?;
        let mut coverage = Coverage::new(&catalog.store, catalog.collection("release")?)?;
        let mut reference =
            Reference::new(Manifest::parse(SAMPLE)?, "release", &catalog, &coverage)?;
        let readme = catalog.file("README.md")?;
        assert_eq!(coverage.files.insert(readme, 1), Some(2));
        assert!(matches!(
            Reference::new(Manifest::parse(SAMPLE)?, "release", &catalog, &coverage),
            Err(Error::Invariant(Check::ParentCount))
        ));
        coverage.files.insert(readme, 2);
        let mut changed = Manifest::parse(SAMPLE)?;
        changed.owners.remove("README.md");
        assert!(matches!(
            Reference::new(changed, "release", &catalog, &coverage),
            Err(Error::Invariant(Check::Owners))
        ));
        let change = catalog.withdraw("terms")?;
        assert_eq!(coverage.removed(&catalog.store, change)?.len(), 2);
        let error = reference
            .step(
                "terms",
                "release",
                &catalog,
                &coverage,
                &["LICENSE-MIT".into()],
            )
            .unwrap_err();
        assert!(matches!(error, Error::Invariant(Check::LostFiles)));
        Ok(())
    }

    #[test]
    fn all_three_record_sequences_match_a_first_use_table() -> Result<()> {
        // Each record is the only path to its own file. The model uses only
        // declaration bits and first-use slots, never the store or its IDs.
        for mask in 0..8 {
            let mut text = String::from("collections=['c']\nfiles=['fa','fb','fc']\n");
            for (i, key) in ["a", "b", "c"].iter().enumerate() {
                if mask & (1 << i) != 0 {
                    text.push_str(&format!("records.{key}=['c','f{key}']\n"));
                }
            }
            for length in 1..=4 {
                for mut n in 0..3_usize.pow(length) {
                    let mut order = vec![];
                    let mut first = [None; 3];
                    let mut failure = None;
                    let mut rows = vec![];
                    for step in 1..=length as usize {
                        let i = n % 3;
                        n /= 3;
                        let key = ["a", "b", "c"][i];
                        order.push(key.to_owned());
                        if failure.is_none() {
                            if mask & (1 << i) == 0 || first[i].is_some() {
                                failure = Some((step, key, first[i]));
                            } else {
                                first[i] = Some(step);
                                rows.push(format!("{key}\tlost\tf{key}"));
                            }
                        }
                    }
                    for checked in [false, true] {
                        let manifest = Manifest::parse(&text)?;
                        let actual = Catalog::build(&manifest)?.impact(
                            "c",
                            &order,
                            checked.then_some(manifest),
                        );
                        match actual {
                            Ok(got) => {
                                assert_eq!(failure, None);
                                assert_eq!(got, rows);
                            }
                            Err(Error::Step {
                                scope,
                                step,
                                source,
                            }) => {
                                assert_eq!(scope, "c");
                                let (key, earlier) = match source.as_ref() {
                                    Error::MissingRecord(key) => (key, None),
                                    Error::RepeatedWithdrawal { key, first_step } => {
                                        (key, Some(*first_step))
                                    }
                                    other => panic!("unexpected cause {other:?}"),
                                };
                                assert_eq!(Some((step, key.as_str(), earlier)), failure);
                            }
                            Err(other) => return Err(other),
                        }
                    }
                }
            }
        }
        Ok(())
    }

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
            assert_eq!(
                original.impact("release", &order, Some(Manifest::parse(text)?))?,
                expected
            );
            order.rotate_left(1);
        }
        Ok(())
    }
}

#[cfg(test)]
mod measure;
