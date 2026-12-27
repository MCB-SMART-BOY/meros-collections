//! Rebuild from the remaining named records. Only the comparisons read Meros:
//! the expected traversal, counts and deltas never depend on store IDs.

use std::collections::{BTreeMap, BTreeSet};

use super::{Check, Coverage, Error, ObjectId};
use crate::catalog::{Catalog, FILES, MANAGES, Manifest, RECORDS, Result};

type Members<'a> = BTreeMap<&'a str, BTreeSet<&'a str>>;

pub(super) struct Reference {
    manifest: Manifest,
    previous: BTreeSet<String>,
}

impl Reference {
    pub(super) fn new(
        manifest: Manifest,
        root: &str,
        catalog: &Catalog,
        coverage: &Coverage,
    ) -> Result<Self> {
        let previous = Graph::rebuild(&manifest, root)?.verify(&manifest, catalog, coverage)?;
        Ok(Self { manifest, previous })
    }

    pub(super) fn step(
        &mut self,
        key: &str,
        root: &str,
        catalog: &Catalog,
        coverage: &Coverage,
        lost: &[String],
    ) -> Result<()> {
        self.manifest
            .records
            .remove(key)
            .ok_or(Error::Invariant(Check::ReferenceRecord))?;
        let next =
            Graph::rebuild(&self.manifest, root)?.verify(&self.manifest, catalog, coverage)?;
        if !self.previous.difference(&next).eq(lost) {
            return Err(Error::Invariant(Check::LostFiles));
        }
        self.previous = next;
        Ok(())
    }
}

fn check_relations(manifest: &Manifest, catalog: &Catalog) -> Result<()> {
    let db = &catalog.store;
    let mut files = BTreeSet::new();
    for file in FILES.iter(db) {
        let (id, path) = file?;
        if catalog.name(id)? != path || !files.insert(path) {
            return Err(Error::Invariant(Check::FileBinding));
        }
    }
    if files != manifest.files.iter().collect() {
        return Err(Error::Invariant(Check::DeclaredFiles));
    }

    let records = RECORDS
        .strict_edges(db)
        .map_err(|source| Error::StrictEdge {
            role: "records",
            source,
        })?;
    if records.len() != manifest.records.len() || catalog.records.len() != records.len() {
        return Err(Error::Invariant(Check::RecordCount));
    }
    for edge in records {
        let key = catalog
            .records
            .key(edge.relation)
            .ok_or(Error::Invariant(Check::RecordName))?;
        let record = manifest
            .records
            .get(key)
            .ok_or(Error::Invariant(Check::UnexpectedRecord))?;
        if catalog.name(edge.source)? != record.scope || catalog.name(edge.target)? != record.member
        {
            return Err(Error::Invariant(Check::Endpoints));
        }
    }
    let mut actual = Vec::new();
    for edge in MANAGES
        .strict_edges(db)
        .map_err(|source| Error::StrictEdge {
            role: "owners",
            source,
        })?
    {
        actual.push((catalog.name(edge.target)?, catalog.name(edge.source)?));
    }
    let mut expected: Vec<_> = manifest
        .owners
        .iter()
        .flat_map(|(file, names)| names.iter().map(move |name| (file.as_str(), name.as_str())))
        .collect();
    actual.sort_unstable();
    expected.sort_unstable();
    if actual != expected {
        return Err(Error::Invariant(Check::Owners));
    }
    Ok(())
}

struct Graph<'a> {
    direct: Members<'a>,
    reachable: BTreeSet<&'a str>,
    children: Members<'a>,
    counts: BTreeMap<&'a str, usize>,
}

impl<'a> Graph<'a> {
    fn rebuild(manifest: &'a Manifest, root: &'a str) -> Result<Self> {
        let mut direct: Members = manifest
            .collections
            .iter()
            .map(|name| (name.as_str(), BTreeSet::new()))
            .collect();
        for record in manifest.records.values() {
            direct
                .get_mut(record.scope.as_str())
                .ok_or(Error::Invariant(Check::ReferenceScope))?
                .insert(&record.member);
        }

        // The root always contributes to coverage. It only appears in
        // reachable if there is a nonempty path back to it.
        let mut reachable = BTreeSet::new();
        let mut todo = vec![root];
        while let Some(scope) = todo.pop() {
            for &member in direct
                .get(scope)
                .ok_or(Error::Invariant(Check::ReferenceRoot))?
            {
                if reachable.insert(member) && member != root && direct.contains_key(member) {
                    todo.push(member);
                }
            }
        }
        let mut children = Members::new();
        let mut counts = BTreeMap::new();
        for (&scope, members) in &direct {
            if scope != root && !reachable.contains(scope) {
                continue;
            }
            let nested = children.entry(scope).or_default();
            for &member in members {
                if direct.contains_key(member) {
                    nested.insert(member);
                } else {
                    *counts.entry(member).or_default() += 1;
                }
            }
        }
        Ok(Self {
            direct,
            reachable,
            children,
            counts,
        })
    }

    fn verify(
        self,
        manifest: &Manifest,
        catalog: &Catalog,
        coverage: &Coverage,
    ) -> Result<BTreeSet<String>> {
        check_relations(manifest, catalog)?;
        for (scope, members) in self.direct {
            let actual = catalog.store.members(catalog.collection(scope)?)?;
            if names(catalog, actual)? != members {
                return Err(Error::Invariant(Check::DirectMembers));
            }
        }
        if names(catalog, catalog.store.reachable(coverage.root)?)? != self.reachable {
            return Err(Error::Invariant(Check::Reachable));
        }
        if self.children.len() != coverage.children.len()
            || self.counts.len() != coverage.files.len()
        {
            return Err(Error::Invariant(Check::CoverageSize));
        }
        for (scope, members) in self.children {
            let nested = coverage
                .children
                .get(&catalog.collection(scope)?)
                .ok_or(Error::Invariant(Check::ReachableScope))?;
            if names(catalog, nested.iter().copied())? != members {
                return Err(Error::Invariant(Check::NestedCoverage));
            }
        }
        for (&file, count) in &self.counts {
            if coverage.files.get(&catalog.file(file)?) != Some(count) {
                return Err(Error::Invariant(Check::ParentCount));
            }
        }
        Ok(self.counts.into_keys().map(str::to_owned).collect())
    }
}

fn names(catalog: &Catalog, ids: impl IntoIterator<Item = ObjectId>) -> Result<BTreeSet<&str>> {
    ids.into_iter().map(|id| catalog.name(id)).collect()
}

#[test]
fn strict_verification_separates_table_and_instance_and_preserves_role() -> Result<()> {
    use crate::diagnostic::Failure;
    use meros::{
        MerosError, Multiplicity::ZeroOrMore, Provenance::Declared, RoleTarget::Any, Store,
        StrictEdgeError,
    };
    use std::error::Error as _;

    let manifest = Manifest::parse("collections=[]\nfiles=[]")?;
    for (links, role) in [(RECORDS, "records"), (MANAGES, "owners")] {
        let mut catalog = Catalog::build(&manifest)?;
        catalog.store = Store::new();
        if links == MANAGES {
            RECORDS.register_roles(&mut catalog.store, Any, Any)?;
        }
        let table = check_relations(&manifest, &catalog).unwrap_err();
        let db = &mut catalog.store;
        db.register_schema(
            links.schema(),
            [
                (links.source_role(), Any, ZeroOrMore),
                (links.target_role(), Any, ZeroOrMore),
            ],
        )?;
        let owner = db.create_scope([], Declared)?.object_id();
        let bad = db.insert_relation(links.schema(), &[(links.source_role(), owner)], Declared)?;
        let instance = check_relations(&manifest, &catalog).unwrap_err();
        for (error, id, reason) in [
            (table, None, "relation_table_failed"),
            (instance, Some(bad.object_id()), "relation_failed"),
        ] {
            let source = error
                .source()
                .unwrap()
                .downcast_ref::<StrictEdgeError>()
                .unwrap();
            assert_eq!(source.relation, id);
            let cause = source
                .source()
                .unwrap()
                .downcast_ref::<MerosError>()
                .unwrap();
            match (id, cause) {
                (None, MerosError::SchemaNotFound(schema)) => {
                    assert_eq!(schema.as_str(), links.schema())
                }
                (Some(_), MerosError::MissingRole { role, .. }) => {
                    assert_eq!(role.as_str(), links.target_role())
                }
                _ => panic!("unexpected strict scan failure"),
            }
            let diagnostic = Failure::Operation(error).diagnostic(Some("impact-check"));
            assert_eq!(
                diagnostic,
                serde_json::json!({
                    "code":format!("collections.{reason}"), "stage":"verify",
                    "action":"report_issue", "command":"impact-check", "role":role
                }),
                "{id:?}"
            );
        }
    }
    Ok(())
}
