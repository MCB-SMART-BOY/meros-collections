use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use meros::query::Query;
use meros::{Links, ObjectId, ObjectMap, Objects, Provenance::Declared, RoleTarget, Store};
use serde::Deserialize;

use crate::Result;

const FILES: Objects<String> = Objects::new("catalog.file");
const RECORDS: Links = Links::new("catalog.inclusion", "collection", "member");
const MANAGES: Links = Links::new("catalog.management", "collection", "file");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    collections: Vec<String>,
    files: Vec<String>,
    #[serde(default)]
    records: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    owners: BTreeMap<String, Vec<String>>,
}

pub struct Catalog {
    store: Store,
    items: ObjectMap<String>,
    records: ObjectMap<String>,
}

fn validate_name(name: &str) -> Result<()> {
    if name.is_empty() || name.trim() != name || name.contains(char::is_control) {
        return Err(format!("invalid name {name:?}").into());
    }
    Ok(())
}

impl Catalog {
    pub fn parse(text: &str) -> Result<Self> {
        let manifest: Manifest = toml_edit::de::from_str(text)?;
        let mut store = Store::new();
        FILES.register(&mut store)?;
        RECORDS.register_roles(&mut store, RoleTarget::AnyScope, RoleTarget::Any)?;
        MANAGES.register_roles(&mut store, RoleTarget::AnyScope, FILES.role())?;

        let mut items = ObjectMap::new();
        for name in manifest.collections {
            validate_name(&name)?;
            let id = store.create_scope([], Declared)?;
            items
                .bind(name.clone(), id.object_id())
                .map_err(|_| format!("duplicate item {name:?}"))?;
        }
        for path in manifest.files {
            validate_name(&path)?;
            if path.contains(['\\', ':']) || path.split('/').any(|s| matches!(s, "" | "." | "..")) {
                return Err(format!("invalid relative file path {path:?}").into());
            }
            let id = store.insert(path.clone(), Declared)?;
            items
                .bind(path.clone(), id)
                .map_err(|_| format!("duplicate item {path:?}"))?;
        }

        let mut catalog = Self {
            store,
            items,
            records: ObjectMap::new(),
        };
        for (key, pair) in manifest.records {
            validate_name(&key)?;
            let [collection, member] = pair.as_slice() else {
                return Err(format!("record {key:?} expects [collection, member]").into());
            };
            let scope = catalog.collection(collection)?;
            let target = catalog.item(member)?;
            let id = RECORDS.insert(&mut catalog.store, scope, target, Declared)?;
            catalog.records.bind(key, id.object_id())?;
            catalog.store.add_member(scope, target)?;
        }
        for (path, names) in manifest.owners {
            let file = catalog.file(&path)?;
            if names.is_empty() {
                return Err(format!("missing owner for {path:?}").into());
            }
            let mut owners = BTreeSet::new();
            for name in names {
                let scope = catalog.collection(&name)?;
                if !owners.insert(scope) {
                    return Err(format!("duplicate owner {name:?} for {path:?}").into());
                }
                MANAGES.insert(&mut catalog.store, scope, file, Declared)?;
            }
        }
        Ok(catalog)
    }

    fn item(&self, name: &str) -> Result<ObjectId> {
        self.items
            .id(name)
            .ok_or_else(|| format!("unknown item {name:?}").into())
    }

    fn collection(&self, name: &str) -> Result<ObjectId> {
        let id = self.item(name)?;
        if !self.store.is_scope(id) {
            return Err(format!("expected a collection, got {name:?}").into());
        }
        Ok(id)
    }

    fn file(&self, name: &str) -> Result<ObjectId> {
        let id = self.item(name)?;
        if self.store.is_scope(id) {
            return Err(format!("expected a file, got {name:?}").into());
        }
        Ok(id)
    }

    pub fn check(&self, root: &Path) -> Result<String> {
        if !root.is_dir() {
            return Err(format!("expected a directory: {}", root.display()).into());
        }
        let mut files = 0;
        for file in FILES.iter(&self.store) {
            let (_, name) = file?;
            let path = root.join(name);
            if !path.is_file() {
                return Err(format!("missing or not a regular file: {}", path.display()).into());
            }
            files += 1;
        }
        Ok(format!(
            "ok collections={} files={files} records={} assignments={}",
            self.items.len() - files,
            self.records.len(),
            self.store.relations_of(MANAGES.schema())?.count()
        ))
    }

    fn name(&self, id: ObjectId) -> Result<&str> {
        self.items
            .key(id)
            .map(String::as_str)
            .ok_or_else(|| "unnamed item".into())
    }

    pub fn query(&self, command: &str, name: &str) -> Result<Vec<String>> {
        let mut rows = Vec::new();
        let db = &self.store;
        match command {
            "direct" | "reachable" | "files" => {
                let scope = self.collection(name)?;
                let members = if command == "direct" {
                    Query::new(db).scope_members(scope)?
                } else {
                    db.reachable(scope)?.into_iter().collect()
                };
                for id in members {
                    let label = self.name(id)?;
                    match (command, db.is_scope(id)) {
                        ("files", true) => {}
                        ("files", false) => rows.push(label.to_owned()),
                        (_, true) => rows.push(format!("collection {label}")),
                        (_, false) => rows.push(format!("file {label}")),
                    }
                }
            }
            "parents" => {
                for scope in Query::new(db).scopes_containing(self.item(name)?)? {
                    rows.push(self.name(scope)?.to_owned());
                }
            }
            "records" => {
                for (id, target) in RECORDS.targets(db, self.collection(name)?)? {
                    let key = self.records.key(id.object_id()).ok_or("unnamed record")?;
                    rows.push(format!("{key}\t{}", self.name(target)?));
                }
            }
            "owners" => {
                for (_, scope) in MANAGES.sources(db, self.file(name)?)? {
                    rows.push(self.name(scope)?.to_owned());
                }
            }
            "managed" => {
                for (_, file) in MANAGES.targets(db, self.collection(name)?)? {
                    rows.push(self.name(file)?.to_owned());
                }
            }
            _ => return Err(format!("unknown command {command:?}").into()),
        }
        rows.sort_unstable();
        Ok(rows)
    }

    /// The last inclusion for one pair also removes the direct scope member.
    pub fn withdraw(&mut self, key: &str) -> Result<bool> {
        let receipt = self
            .records
            .commit(&mut self.store, |tx, keys| -> Result<bool> {
                let id = keys
                    .id(key)
                    .ok_or_else(|| format!("unknown record {key:?}"))?;
                let (scope, member) = RECORDS.endpoints(tx, id)?.ok_or("invalid inclusion")?;
                keys.remove(tx, key)?;
                let retained = RECORDS
                    .targets(tx, scope)?
                    .any(|(_, target)| target == member);
                if !retained {
                    tx.remove_member(scope, member)?;
                }
                Ok(retained)
            })?;
        Ok(receipt.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removing_one_inclusion_preserves_the_other_relation_id() -> Result<()> {
        let mut catalog = Catalog::parse(include_str!("../catalog.toml"))?;
        let release = catalog.collection("release")?;
        let readme = catalog.file("README.md")?;
        let first = catalog.records.id("front-page").unwrap();
        let second = catalog.records.id("quick-start").unwrap();
        assert_ne!(first, second);
        for id in [first, second] {
            assert_eq!(
                RECORDS.endpoints(&catalog.store, id)?,
                Some((release, readme))
            );
        }

        assert!(catalog.withdraw("quick-start")?);
        assert!(!catalog.store.exists(second));
        assert_eq!(
            RECORDS.endpoints(&catalog.store, first)?,
            Some((release, readme))
        );
        assert!(catalog.store.contains_member(release, readme)?);
        assert!(catalog.withdraw("quick-start").is_err());

        assert!(!catalog.withdraw("front-page")?);
        assert!(!catalog.store.contains_member(release, readme)?);
        assert!(catalog.store.reachable(release)?.contains(&readme));
        assert_eq!(catalog.query("parents", "README.md")?, ["docs"]);
        assert_eq!(
            catalog.query("owners", "README.md")?,
            ["docs", "maintainers"]
        );
        Ok(())
    }

    #[test]
    fn self_membership_and_empty_scopes_are_distinct() -> Result<()> {
        let mut catalog =
            Catalog::parse("collections=['a','b']\nfiles=[]\n[records]\nself=['a','a']")?;
        assert_eq!(catalog.query("reachable", "a")?, ["collection a"]);
        assert_eq!(catalog.query("parents", "a")?, ["a"]);
        assert!(catalog.query("reachable", "b")?.is_empty());
        assert!(!catalog.withdraw("self")?);
        assert!(catalog.query("reachable", "a")?.is_empty());
        assert_ne!(catalog.collection("a")?, catalog.collection("b")?);
        Ok(())
    }

    #[test]
    fn reject_bad_names_paths_shapes_and_references() {
        let base = "collections=['team']\nfiles=['file']\n";
        for invalid in [
            "extra=1",
            "records.a=['team']",
            "records.a=['team','file','file']",
            "records.a=['team','missing']",
            "records.a=['team','file']\nrecords.a=['team','file']",
            "records.a=['file','team']",
            "owners.team=['team']",
            "owners.file=['file']",
            "owners.file=['missing']",
            "owners.file=['team','team']",
            "owners.file=[]",
        ] {
            assert!(
                Catalog::parse(&format!("{base}{invalid}")).is_err(),
                "{invalid}"
            );
        }
        for files in [
            "['team']",
            "['f','f']",
            "['']",
            "[' f']",
            "['../f']",
            "['a//f']",
            "['a/./b']",
            "['/tmp/f']",
            "['C:\\f']",
            "[\"a\\nb\"]",
        ] {
            assert!(
                Catalog::parse(&format!("collections=['team']\nfiles={files}")).is_err(),
                "{files}"
            );
        }
        assert!(Catalog::parse("collections=['x','x']\nfiles=[]").is_err());
    }
}
