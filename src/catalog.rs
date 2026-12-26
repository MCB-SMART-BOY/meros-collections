mod impact;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

use meros::query::Query;
use meros::{
    Links, Model, ObjectId, ObjectMap, Objects, Provenance::Declared, RoleTarget, ScopeView, Store,
};
use serde::Deserialize;

use crate::Result;

const FILES: Objects<String> = Objects::new("catalog.file");
const RECORDS: Links = Links::new("catalog.inclusion", "collection", "member");
const MANAGES: Links = Links::new("catalog.management", "collection", "file");

#[derive(Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    collections: Vec<String>,
    files: Vec<String>,
    #[serde(default)]
    records: BTreeMap<String, Inclusion>,
    #[serde(default)]
    owners: BTreeMap<String, Vec<String>>,
}

// Decode the whole sequence before checking its length. A fixed-size serde
// tuple alone can leave extra TOML array elements unread.
#[derive(Deserialize, Eq, PartialEq)]
#[serde(try_from = "Vec<String>")]
struct Inclusion {
    scope: String,
    member: String,
}

impl TryFrom<Vec<String>> for Inclusion {
    type Error = &'static str;

    fn try_from(values: Vec<String>) -> std::result::Result<Self, Self::Error> {
        let [scope, member] = values
            .try_into()
            .map_err(|_| "expected [collection, member]")?;
        Ok(Self { scope, member })
    }
}

pub struct Catalog {
    store: Store,
    items: ObjectMap<String>,
    records: ObjectMap<String>,
}

pub struct Withdrawal {
    scope: ObjectId,
    member: ObjectId,
    pub retained: bool,
}

fn validate_name(name: &str) -> Result<()> {
    if name.is_empty() || name.trim() != name || name.contains(char::is_control) {
        return Err(format!("invalid name {name:?}").into());
    }
    Ok(())
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Self> {
        Ok(toml_edit::de::from_str(text)?)
    }

    /// Preserve TOML formatting, but verify the serialized result against the
    /// intended data change before the caller creates any destination.
    pub fn without_record(mut self, text: &str, key: &str) -> Result<String> {
        self.records
            .remove(key)
            .ok_or("missing record in manifest")?;
        let mut document = text.parse::<toml_edit::DocumentMut>()?;
        document
            .get_mut("records")
            .and_then(toml_edit::Item::as_table_like_mut)
            .and_then(|records| records.remove(key))
            .ok_or("missing record in document")?;
        let output = document.to_string();
        if Self::parse(&output)? != self {
            return Err(format!("unexpected manifest change after withdrawing {key:?}").into());
        }
        Ok(output)
    }
}

impl Catalog {
    #[cfg(test)]
    fn parse(text: &str) -> Result<Self> {
        Self::build(&Manifest::parse(text)?)
    }

    pub fn build(manifest: &Manifest) -> Result<Self> {
        let mut store = Model::new()
            .objects(FILES)
            .links(RECORDS, RoleTarget::AnyScope, RoleTarget::Any)
            .links(MANAGES, RoleTarget::AnyScope, FILES.role())
            .store()?;

        let mut items = ObjectMap::new();
        for name in &manifest.collections {
            validate_name(name)?;
            let id = store.create_scope([], Declared)?;
            items
                .bind(name.clone(), id.object_id())
                .map_err(|_| format!("duplicate item {name:?}"))?;
        }
        for path in &manifest.files {
            validate_name(path)?;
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
        for (key, record) in &manifest.records {
            validate_name(key)?;
            let scope = catalog.collection(&record.scope)?;
            let target = catalog.item(&record.member)?;
            let id = RECORDS.insert(&mut catalog.store, scope, target, Declared)?;
            catalog.records.bind(key.clone(), id.object_id())?;
            catalog.store.add_member(scope, target)?;
        }
        for (path, names) in &manifest.owners {
            let file = catalog.file(path)?;
            if names.is_empty() {
                return Err(format!("missing owner for {path:?}").into());
            }
            let mut owners = BTreeSet::new();
            for name in names {
                let scope = catalog.collection(name)?;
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

    /// Use a single read view. Neither input nor result creates new scopes.
    fn view(&self, mode: &str, name: &str) -> Result<ScopeView> {
        let scope = self.collection(name)?;
        match mode {
            "direct" => Ok(self.store.view(scope)?),
            "files" => Ok(ScopeView::from_members(
                self.store
                    .reachable(scope)?
                    .into_iter()
                    .filter(|&id| !self.store.is_scope(id)),
            )),
            _ => Err(format!("expected direct or files, got {mode:?}").into()),
        }
    }

    fn labels(
        &self,
        members: impl IntoIterator<Item = ObjectId>,
        files_only: bool,
    ) -> Result<Vec<String>> {
        let mut rows = Vec::new();
        for id in members {
            let label = self.name(id)?;
            if files_only {
                rows.push(label.to_owned());
            } else if self.store.is_scope(id) {
                rows.push(format!("collection {label}"));
            } else {
                rows.push(format!("file {label}"));
            }
        }
        rows.sort_unstable();
        Ok(rows)
    }

    pub fn combine(&self, operation: &str, mode: &str, a: &str, b: &str) -> Result<Vec<String>> {
        let left = self.view(mode, a)?;
        let right = self.view(mode, b)?;
        let result = match operation {
            "union" => left.union(&right),
            "intersection" => left.intersection(&right),
            "difference" => left.difference(&right),
            _ => return Err(format!("unknown set operation {operation:?}").into()),
        };
        self.labels(result.iter(), mode == "files")
    }

    /// Search inclusion records so each step can name the actual reason for
    /// membership. A path back to the starting scope must use at least one edge.
    pub fn path(&self, from: &str, to: &str) -> Result<Vec<String>> {
        let start = self.collection(from)?;
        let goal = self.item(to)?;
        let mut queue = VecDeque::from([start]);
        let mut previous = BTreeMap::new();
        'search: while let Some(scope) = queue.pop_front() {
            let mut edges = Vec::new();
            for (id, next) in RECORDS.targets(&self.store, scope)? {
                if next == goal || self.store.is_scope(next) {
                    let key = self.records.key(id.object_id()).ok_or("unnamed record")?;
                    edges.push((key, next));
                }
            }
            edges.sort_unstable();
            for (key, next) in edges {
                if next == goal {
                    previous.insert(next, (scope, key));
                    break 'search;
                }
                if next != start && !previous.contains_key(&next) {
                    previous.insert(next, (scope, key));
                    queue.push_back(next);
                }
            }
        }
        let mut rows = Vec::new();
        let mut member = goal;
        while let Some(&(scope, key)) = previous.get(&member) {
            rows.push(format!(
                "{}\t{key}\t{}",
                self.name(scope)?,
                self.name(member)?
            ));
            if scope == start {
                break;
            }
            member = scope;
        }
        rows.reverse();
        Ok(rows)
    }

    pub fn query(&self, command: &str, name: &str) -> Result<Vec<String>> {
        let mut rows = Vec::new();
        let db = &self.store;
        match command {
            "direct" => return self.labels(db.members(self.collection(name)?)?, false),
            "reachable" => return self.labels(db.reachable(self.collection(name)?)?, false),
            "files" => {
                let members = db.reachable(self.collection(name)?)?;
                return self.labels(members.into_iter().filter(|&id| !db.is_scope(id)), true);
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
    pub fn withdraw(&mut self, key: &str) -> Result<Withdrawal> {
        let receipt = self
            .records
            .commit(&mut self.store, |tx, keys| -> Result<Withdrawal> {
                let id = keys
                    .id(key)
                    .ok_or_else(|| format!("unknown record {key:?}"))?;
                let (scope, member) = RECORDS.endpoints(tx, id)?.ok_or("invalid inclusion")?;
                keys.remove(tx, key)?;
                let retained = RECORDS
                    .sources(tx, member)?
                    .any(|(_, source)| source == scope);
                if !retained {
                    tx.remove_member(scope, member)?;
                }
                Ok(Withdrawal {
                    scope,
                    member,
                    retained,
                })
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

        assert!(catalog.withdraw("quick-start")?.retained);
        assert!(!catalog.store.exists(second));
        assert_eq!(
            RECORDS.endpoints(&catalog.store, first)?,
            Some((release, readme))
        );
        assert!(catalog.store.contains_member(release, readme)?);
        assert!(catalog.withdraw("quick-start").is_err());

        assert!(!catalog.withdraw("front-page")?.retained);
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
        assert!(!catalog.withdraw("self")?.retained);
        assert!(catalog.query("reachable", "a")?.is_empty());
        assert_ne!(catalog.collection("a")?, catalog.collection("b")?);
        Ok(())
    }

    #[test]
    fn rebuilding_with_changed_local_ids_keeps_paths_and_owners_by_name() -> Result<()> {
        let links = r#"
            [records]
            self = ["a", "a"]
            second = ["a", "b"]
            first = ["a", "c"]
            other = ["b", "x"]
            path = ["c", "x"]
            [owners]
            x = ["b", "c"]
        "#;
        let before = Catalog::parse(&format!(
            "collections=['a','b','c']\nfiles=['x','y']{links}"
        ))?;
        let mut after = Catalog::parse(&format!(
            "collections=['b','c','a']\nfiles=['y','x']{links}"
        ))?;
        assert_ne!(before.file("x")?, after.file("x")?);
        assert_ne!(before.collection("a")?, after.collection("a")?);
        assert_eq!(before.path("a", "x")?, ["a\tfirst\tc", "c\tpath\tx"]);
        assert_eq!(before.path("a", "x")?, after.path("a", "x")?);
        assert_eq!(after.path("a", "a")?, ["a\tself\ta"]);
        assert!(after.path("b", "b")?.is_empty());
        assert_eq!(after.query("owners", "x")?, ["b", "c"]);
        after.withdraw("first")?;
        assert_eq!(after.path("a", "x")?, ["a\tsecond\tb", "b\tother\tx"]);
        after.withdraw("second")?;
        assert!(after.path("a", "x")?.is_empty());
        assert_eq!(before.query("owners", "x")?, after.query("owners", "x")?);
        assert_eq!(after.query("parents", "x")?, ["b", "c"]);
        Ok(())
    }

    #[test]
    fn document_edits_preserve_other_entries_in_supported_table_forms() -> Result<()> {
        for records in [
            "[records]\n'literal.key' = ['a','x']\nalso = ['a','x']",
            "records.'literal.key' = ['a','x']\nrecords.also = ['a','x']",
            "records = { 'literal.key' = ['a','x'], also = ['a','x'] }",
        ] {
            let text =
                format!("# keep\ncollections=['a']\nfiles=['x']\n{records}\n[owners]\nx=['a']\n");
            let edited = Manifest::parse(&text)?.without_record(&text, "literal.key")?;
            assert!(edited.starts_with("# keep"));
            assert_eq!(Catalog::parse(&edited)?.query("records", "a")?, ["also\tx"]);
            let empty = Manifest::parse(&edited)?.without_record(&edited, "also")?;
            let catalog = Catalog::parse(&empty)?;
            assert!(catalog.query("direct", "a")?.is_empty());
            assert_eq!(catalog.query("owners", "x")?, ["a"]);
            let changed = text.replace("x=['a']", "x=[]");
            assert!(
                Manifest::parse(&text)?
                    .without_record(&changed, "literal.key")
                    .is_err()
            );
        }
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
