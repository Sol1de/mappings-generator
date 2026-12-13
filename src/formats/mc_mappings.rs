//! Downstream conversion of `mappings` outputs into the mc-mappings table format
//! (schema version 2, see `mc_mappings/spec/table-format.md`).
//!
//! The input catalog names each semantic symbol by its Mojang name and its semantic types;
//! the runtime names, declaring classes, static flags and descriptors come from the generated
//! files. Every catalog symbol must resolve in every configuration of the Minecraft versions it
//! exists in, or the export fails.

use super::json::{ClassRec, File};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

pub const CATALOG_FORMAT: &str = "mc_mappings_catalog";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Type {
    Primitive { name: String },
    Class { id: String },
    External { runtime_name: String },
    Array { element: Box<Type> },
    Void,
}

/// The name to look up in `version`: Mojang names (`mojang`, unless `mojang_by_version`
/// overrides it for renamed symbols), or MCP names for files without Mojang names (`mcp`,
/// unless `mcp_by_version` overrides it). `None`: the symbol has no MCP name for `version`.
fn for_version<'a>(
    (mojang, mojang_by_version): (&'a str, &'a BTreeMap<String, String>),
    (mcp, mcp_by_version): (&'a Option<String>, &'a BTreeMap<String, String>),
    version: &str,
    use_mcp: bool,
) -> Option<&'a str> {
    if use_mcp {
        mcp_by_version
            .get(version)
            .or(mcp.as_ref())
            .map(String::as_str)
    } else {
        Some(
            mojang_by_version
                .get(version)
                .map_or(mojang, String::as_str),
        )
    }
}

/// Whether a symbol limited to `versions` (empty: every version) exists in `version`.
fn exists_in(versions: &[String], version: &str) -> bool {
    versions.is_empty() || versions.iter().any(|v| v == version)
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogClass {
    pub id: String,
    pub mojang: String,
    #[serde(default)]
    pub mojang_by_version: BTreeMap<String, String>,
    /// MCP name, for Minecraft versions without Mojang mappings (1.7.10 to 1.8.9).
    #[serde(default)]
    pub mcp: Option<String>,
    #[serde(default)]
    pub mcp_by_version: BTreeMap<String, String>,
    /// Minecraft versions the symbol exists in; empty means all of them.
    #[serde(default)]
    pub versions: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogField {
    pub id: String,
    pub owner: String,
    pub mojang: String,
    #[serde(default)]
    pub mojang_by_version: BTreeMap<String, String>,
    /// MCP name, for Minecraft versions without Mojang mappings (1.7.10 to 1.8.9).
    #[serde(default)]
    pub mcp: Option<String>,
    #[serde(default)]
    pub mcp_by_version: BTreeMap<String, String>,
    #[serde(default)]
    pub versions: Vec<String>,
    #[serde(rename = "type")]
    pub field_type: Type,
    /// Type in the versions where it differs from `type`.
    #[serde(default)]
    pub type_by_version: BTreeMap<String, Type>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogMethod {
    pub id: String,
    pub owner: String,
    pub mojang: String,
    #[serde(default)]
    pub mojang_by_version: BTreeMap<String, String>,
    /// MCP name, for Minecraft versions without Mojang mappings (1.7.10 to 1.8.9).
    #[serde(default)]
    pub mcp: Option<String>,
    #[serde(default)]
    pub mcp_by_version: BTreeMap<String, String>,
    #[serde(default)]
    pub versions: Vec<String>,
    pub parameters: Vec<Type>,
    pub returns: Type,
    /// Signature parts in the versions where they differ from `parameters` and `returns`.
    #[serde(default)]
    pub parameters_by_version: BTreeMap<String, Vec<Type>>,
    #[serde(default)]
    pub returns_by_version: BTreeMap<String, Type>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub format: String,
    pub format_version: u32,
    #[serde(default)]
    #[allow(dead_code)] // free text for humans
    pub description: String,
    pub classes: Vec<CatalogClass>,
    pub fields: Vec<CatalogField>,
    pub methods: Vec<CatalogMethod>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ClassRecord {
    pub id: String,
    pub runtime_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FieldRecord {
    pub id: String,
    pub owner: String,
    pub runtime_name: String,
    #[serde(rename = "static")]
    pub is_static: bool,
    #[serde(rename = "type")]
    pub field_type: Type,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MethodRecord {
    pub id: String,
    pub owner: String,
    pub runtime_name: String,
    #[serde(rename = "static")]
    pub is_static: bool,
    pub parameters: Vec<Type>,
    pub returns: Type,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Profile {
    pub profile_id: String,
    pub classes: Vec<ClassRecord>,
    pub fields: Vec<FieldRecord>,
    pub methods: Vec<MethodRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct ConfigurationRecord {
    pub minecraft_version: String,
    pub launcher: String,
    pub loader: String,
    pub profile_id: String,
}

#[derive(Debug, Serialize)]
pub struct VersionScope {
    pub id: String,
    pub minecraft_versions: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct CatalogIds {
    pub classes: Vec<String>,
    pub fields: Vec<String>,
    pub methods: Vec<String>,
    /// Symbols that exist only in some Minecraft versions.
    pub scoped: Vec<VersionScope>,
}

/// `catalog.json` of a data directory: the dataset without its configurations and profiles.
#[derive(Debug, Serialize)]
pub struct CatalogFile<'a> {
    pub schema_version: u32,
    pub data_version: u64,
    pub catalog: &'a CatalogIds,
}

/// `<version>/<launcher>/<loader>/mappings.json` of a data directory: one profile's tables.
#[derive(Debug, Serialize)]
pub struct TablesFile<'a> {
    pub classes: &'a [ClassRecord],
    pub fields: &'a [FieldRecord],
    pub methods: &'a [MethodRecord],
}

#[derive(Debug, Serialize)]
pub struct Dataset {
    pub schema_version: u32,
    pub data_version: u64,
    pub catalog: CatalogIds,
    pub configurations: Vec<ConfigurationRecord>,
    pub profiles: Vec<Profile>,
}

fn valid_id(id: &str) -> bool {
    id.split('.').all(|seg| {
        let mut b = seg.bytes();
        b.next().is_some_and(|c| c.is_ascii_lowercase())
            && b.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
    })
}

impl Catalog {
    /// Checks identifiers (grammar, global uniqueness), owners and type references.
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.format != CATALOG_FORMAT || self.format_version != 1 {
            errors.push(format!(
                "unsupported catalog format {} v{}",
                self.format, self.format_version
            ));
        }
        let mut seen = std::collections::HashSet::new();
        let ids = self
            .classes
            .iter()
            .map(|c| &c.id)
            .chain(self.fields.iter().map(|f| &f.id))
            .chain(self.methods.iter().map(|m| &m.id));
        for id in ids {
            if !valid_id(id) {
                errors.push(format!("invalid semantic identifier {id:?}"));
            }
            if !seen.insert(id.as_str()) {
                errors.push(format!("duplicate identifier {id}"));
            }
        }
        let classes: std::collections::HashSet<&str> =
            self.classes.iter().map(|c| c.id.as_str()).collect();
        fn check_type(
            t: &Type,
            classes: &std::collections::HashSet<&str>,
            void_ok: bool,
            ctx: &str,
            errors: &mut Vec<String>,
        ) {
            match t {
                Type::Primitive { name }
                    if !matches!(
                        name.as_str(),
                        "boolean" | "byte" | "char" | "short" | "int" | "long" | "float" | "double"
                    ) =>
                {
                    errors.push(format!("{ctx}: unknown primitive {name}"))
                }
                Type::Class { id } if !classes.contains(id.as_str()) => {
                    errors.push(format!("{ctx}: unknown class id {id}"))
                }
                Type::External { runtime_name }
                    if runtime_name.contains('.') || runtime_name.is_empty() =>
                {
                    errors.push(format!("{ctx}: invalid external name {runtime_name:?}"))
                }
                Type::Array { element } => check_type(element, classes, false, ctx, errors),
                Type::Void if !void_ok => {
                    errors.push(format!("{ctx}: void is only allowed as a return type"))
                }
                _ => {}
            }
        }
        for f in &self.fields {
            if !classes.contains(f.owner.as_str()) {
                errors.push(format!("{}: unknown owner {}", f.id, f.owner));
            }
            for t in [&f.field_type]
                .into_iter()
                .chain(f.type_by_version.values())
            {
                check_type(t, &classes, false, &f.id, &mut errors);
            }
        }
        for m in &self.methods {
            if !classes.contains(m.owner.as_str()) {
                errors.push(format!("{}: unknown owner {}", m.id, m.owner));
            }
            for p in m
                .parameters
                .iter()
                .chain(m.parameters_by_version.values().flatten())
            {
                check_type(p, &classes, false, &m.id, &mut errors);
            }
            for r in [&m.returns]
                .into_iter()
                .chain(m.returns_by_version.values())
            {
                check_type(r, &classes, true, &m.id, &mut errors);
            }
        }
        errors
    }
}

/// Keys of the `names` objects holding the catalog's names for classes and members in `file`,
/// and whether they are MCP names (files without Mojang names: Minecraft 1.7.10 to 1.8.9).
fn name_keys(file: &File) -> Result<(&'static str, &'static str, bool), String> {
    let has = |ns: &str| file.namespaces.iter().any(|n| n == ns);
    let pick = |alias: &serde_json::Value| -> Result<(&'static str, bool), String> {
        match alias.as_str() {
            Some("mojang") => Ok(("runtime", false)),
            _ if has("mojang") => Ok(("mojang", false)),
            Some("mcp") => Ok(("runtime", true)),
            _ if has("mcp") => Ok(("mcp", true)),
            _ => Err("no Mojang or MCP names in this file".into()),
        }
    };
    let runtime = &file.aliases["runtime"];
    let ((ck, c_mcp), (mk, m_mcp)) = if runtime.is_string() {
        (pick(runtime)?, pick(runtime)?)
    } else {
        (pick(&runtime["classes"])?, pick(&runtime["members"])?)
    };
    if c_mcp != m_mcp {
        return Err("classes and members use different naming schemes".into());
    }
    Ok((ck, mk, c_mcp))
}

fn primitive_desc(name: &str) -> char {
    match name {
        "boolean" => 'Z',
        "byte" => 'B',
        "char" => 'C',
        "short" => 'S',
        "int" => 'I',
        "long" => 'J',
        "float" => 'F',
        "double" => 'D',
        _ => unreachable!("validated catalog"),
    }
}

/// Appends the runtime descriptor of `t`; fails with the class id this version does not have.
fn runtime_desc<'t>(
    t: &'t Type,
    class_rt: &HashMap<&str, &str>,
    out: &mut String,
) -> Result<(), &'t str> {
    match t {
        Type::Primitive { name } => out.push(primitive_desc(name)),
        Type::Class { id } => {
            out.push('L');
            out.push_str(class_rt.get(id.as_str()).ok_or(id.as_str())?);
            out.push(';');
        }
        Type::External { runtime_name } => {
            out.push('L');
            out.push_str(runtime_name);
            out.push(';');
        }
        Type::Array { element } => {
            out.push('[');
            runtime_desc(element, class_rt, out)?;
        }
        Type::Void => out.push('V'),
    }
    Ok(())
}

/// Mapping-file-specific mc-mappings identity of a configuration.
pub fn identity(cfg: &super::json::Configuration) -> Result<(String, String), String> {
    let launcher = match cfg.launcher.as_str() {
        "official" => "standard",
        "lunar" => "lunar",
        other => return Err(format!("launcher {other} has no mc-mappings equivalent")),
    };
    let loader = match (cfg.launcher.as_str(), cfg.loader.as_str()) {
        (_, "vanilla") | ("lunar", "lunar") => "none",
        (_, "fabric") => "fabric",
        ("official", "forge") => "forge",
        (_, other) => return Err(format!("loader {other} has no mc-mappings equivalent")),
    };
    Ok((launcher.into(), loader.into()))
}

/// Declaring class (owner or nearest ancestor), runtime name and static flag of a member,
/// looked up by Mojang name and runtime descriptor.
fn find<'f>(
    by_runtime: &HashMap<&'f str, &'f ClassRec>,
    mojang_key: &str,
    owner_rt: &'f str,
    mojang: &str,
    desc: &str,
    methods: bool,
) -> Option<(&'f str, &'f str, bool)> {
    let mut queue = VecDeque::from([owner_rt]);
    let mut seen = HashSet::from([owner_rt]);
    while let Some(rt) = queue.pop_front() {
        let class = by_runtime.get(rt)?;
        let list = if methods {
            &class.methods
        } else {
            &class.fields
        };
        let hit = list
            .iter()
            .find(|m| m.descriptor == desc && m.names.get(mojang_key).is_some_and(|n| n == mojang));
        if let Some(m) = hit {
            return Some((
                class.names["runtime"].as_str(),
                m.names["runtime"].as_str(),
                m.is_static,
            ));
        }
        for p in class.super_name.iter().chain(&class.interfaces) {
            if by_runtime.contains_key(p.as_str()) && seen.insert(p.as_str()) {
                queue.push_back(p.as_str());
            }
        }
    }
    None
}

/// Builds the profile of one configuration. Returns every unresolved symbol on failure.
pub fn profile(catalog: &Catalog, file: &File, profile_id: &str) -> Result<Profile, Vec<String>> {
    let version = file.configuration.minecraft_version.as_str();
    let (ck, mk, use_mcp) = name_keys(file).map_err(|e| vec![e])?;
    let by_mojang: HashMap<&str, &ClassRec> = file
        .classes
        .iter()
        .filter_map(|c| c.names.get(ck).map(|n| (n.as_str(), c)))
        .collect();
    let by_runtime = file.by_runtime();
    let mut errors = Vec::new();
    let mut class_rt: HashMap<&str, &str> = HashMap::new();
    let mut id_of_rt: HashMap<&str, &str> = HashMap::new();
    let mut classes = Vec::new();
    for c in catalog
        .classes
        .iter()
        .filter(|c| exists_in(&c.versions, version))
    {
        let Some(name) = for_version(
            (&c.mojang, &c.mojang_by_version),
            (&c.mcp, &c.mcp_by_version),
            version,
            use_mcp,
        ) else {
            errors.push(format!("class {} has no MCP name for {version}", c.id));
            continue;
        };
        match by_mojang.get(name) {
            Some(rec) => {
                let rt = rec.names["runtime"].as_str();
                class_rt.insert(&c.id, rt);
                if let Some(other) = id_of_rt.insert(rt, &c.id) {
                    errors.push(format!(
                        "{} and {other} both map to runtime class {rt}",
                        c.id
                    ));
                }
                classes.push(ClassRecord {
                    id: c.id.clone(),
                    runtime_name: rt.to_owned(),
                });
            }
            None => errors.push(format!("class {} ({name}) not found", c.id)),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    // Runtime descriptor of a member in this version (`returns` set for a method), or why it
    // has none.
    let describe = |parameters: &[Type], returns: Option<&Type>| -> Result<String, String> {
        let mut desc = String::new();
        if returns.is_some() {
            desc.push('(');
        }
        for t in parameters {
            runtime_desc(t, &class_rt, &mut desc)
                .map_err(|id| format!("class {id} does not exist in {version}"))?;
        }
        if let Some(t) = returns {
            desc.push(')');
            runtime_desc(t, &class_rt, &mut desc)
                .map_err(|id| format!("class {id} does not exist in {version}"))?;
        }
        for mut t in parameters.iter().chain(returns) {
            while let Type::Array { element } = t {
                t = element;
            }
            // A game class has names besides its runtime one; classes known only by their
            // runtime name (libraries and launcher classes in a Lunar cache) stay external.
            let game = |c: &&ClassRec| c.names.len() > 1;
            if let Type::External { runtime_name } = t
                && (by_runtime.get(runtime_name.as_str()).is_some_and(game)
                    || by_mojang.get(runtime_name.as_str()).is_some_and(game))
            {
                return Err(format!(
                    "external type {runtime_name} is a mapped class: use its class id"
                ));
            }
        }
        Ok(desc)
    };
    let owner_rt = |owner: &str| {
        class_rt
            .get(owner)
            .copied()
            .ok_or_else(|| format!("owner {owner} does not exist in {version}"))
    };
    let mut seen_members = HashSet::new();
    let mut fields = Vec::new();
    for f in catalog
        .fields
        .iter()
        .filter(|f| exists_in(&f.versions, version))
    {
        let field_type = f.type_by_version.get(version).unwrap_or(&f.field_type);
        let (desc, owner) = match (
            describe(std::slice::from_ref(field_type), None),
            owner_rt(&f.owner),
        ) {
            (Ok(desc), Ok(owner)) => (desc, owner),
            (Err(e), _) | (_, Err(e)) => {
                errors.push(format!("field {}: {e}", f.id));
                continue;
            }
        };
        let Some(name) = for_version(
            (&f.mojang, &f.mojang_by_version),
            (&f.mcp, &f.mcp_by_version),
            version,
            use_mcp,
        ) else {
            errors.push(format!("field {} has no MCP name for {version}", f.id));
            continue;
        };
        match find(&by_runtime, mk, owner, name, &desc, false) {
            Some((decl, rt_name, is_static)) => match id_of_rt.get(decl) {
                Some(owner) if seen_members.insert(('f', decl, rt_name, desc.clone())) => fields
                    .push(FieldRecord {
                        id: f.id.clone(),
                        owner: (*owner).to_owned(),
                        runtime_name: rt_name.to_owned(),
                        is_static,
                        field_type: field_type.clone(),
                    }),
                Some(_) => errors.push(format!(
                    "field {}: another catalog field maps to {decl}.{rt_name}",
                    f.id
                )),
                None => errors.push(format!(
                    "field {}: declared in {decl}, which is not a catalog class",
                    f.id
                )),
            },
            None => errors.push(format!(
                "field {} ({name} {desc}) not found from {}",
                f.id, f.owner
            )),
        }
    }
    let mut methods = Vec::new();
    for m in catalog
        .methods
        .iter()
        .filter(|m| exists_in(&m.versions, version))
    {
        let parameters = m
            .parameters_by_version
            .get(version)
            .unwrap_or(&m.parameters);
        let returns = m.returns_by_version.get(version).unwrap_or(&m.returns);
        let (desc, owner) = match (describe(parameters, Some(returns)), owner_rt(&m.owner)) {
            (Ok(desc), Ok(owner)) => (desc, owner),
            (Err(e), _) | (_, Err(e)) => {
                errors.push(format!("method {}: {e}", m.id));
                continue;
            }
        };
        let Some(name) = for_version(
            (&m.mojang, &m.mojang_by_version),
            (&m.mcp, &m.mcp_by_version),
            version,
            use_mcp,
        ) else {
            errors.push(format!("method {} has no MCP name for {version}", m.id));
            continue;
        };
        match find(&by_runtime, mk, owner, name, &desc, true) {
            Some((decl, rt_name, is_static)) => match id_of_rt.get(decl) {
                Some(owner) if seen_members.insert(('m', decl, rt_name, desc.clone())) => methods
                    .push(MethodRecord {
                        id: m.id.clone(),
                        owner: (*owner).to_owned(),
                        runtime_name: rt_name.to_owned(),
                        is_static,
                        parameters: parameters.clone(),
                        returns: returns.clone(),
                    }),
                Some(_) => errors.push(format!(
                    "method {}: another catalog method maps to {decl}.{rt_name}{desc}",
                    m.id
                )),
                None => errors.push(format!(
                    "method {}: declared in {decl}, which is not a catalog class",
                    m.id
                )),
            },
            None => errors.push(format!(
                "method {} ({name}{desc}) not found from {}",
                m.id, m.owner
            )),
        }
    }
    if errors.is_empty() {
        Ok(Profile {
            profile_id: profile_id.to_owned(),
            classes,
            fields,
            methods,
        })
    } else {
        Err(errors)
    }
}

/// Converts generated files (one per configuration) into one dataset. Configurations whose
/// tables are identical share one profile; their identities stay separate.
pub fn export(
    catalog: &Catalog,
    files: &[File],
    data_version: u64,
) -> Result<Dataset, Vec<String>> {
    let mut errors = catalog.validate();
    if data_version == 0 {
        errors.push("data_version must be positive".into());
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut entries = Vec::new();
    for file in files {
        match identity(&file.configuration) {
            Ok((launcher, loader)) => entries.push((
                file.configuration.minecraft_version.clone(),
                launcher,
                loader,
                file,
            )),
            Err(e) => errors.push(e),
        }
    }
    entries.sort_by(|a, b| (&a.0, &a.1, &a.2).cmp(&(&b.0, &b.1, &b.2)));
    let mut profiles: Vec<Profile> = Vec::new();
    let mut configurations: Vec<ConfigurationRecord> = Vec::new();
    for (version, launcher, loader, file) in entries {
        let own_id = format!("mc{}.{launcher}.{loader}", version.replace(['.', '-'], "_"));
        if configurations.iter().any(|c| {
            (&c.minecraft_version, &c.launcher, &c.loader) == (&version, &launcher, &loader)
        }) {
            errors.push(format!(
                "duplicate configuration {version} {launcher} {loader}"
            ));
            continue;
        }
        let profile = match profile(catalog, file, &own_id) {
            Ok(p) => p,
            Err(es) => {
                errors.extend(
                    es.into_iter()
                        .map(|e| format!("{version} {launcher} {loader}: {e}")),
                );
                continue;
            }
        };
        let same = |p: &&Profile| {
            (&p.classes, &p.fields, &p.methods)
                == (&profile.classes, &profile.fields, &profile.methods)
        };
        let profile_id = match profiles.iter().find(same) {
            Some(existing) => existing.profile_id.clone(),
            None => {
                profiles.push(profile);
                own_id
            }
        };
        configurations.push(ConfigurationRecord {
            minecraft_version: version,
            launcher,
            loader,
            profile_id,
        });
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    // Name each profile after every configuration that uses it, so a shared table never looks
    // specific to one launcher.
    for p in &mut profiles {
        let users: Vec<String> = configurations
            .iter()
            .filter(|c| c.profile_id == p.profile_id)
            .map(|c| {
                format!(
                    "mc{}_{}_{}",
                    c.minecraft_version.replace(['.', '-'], "_"),
                    c.launcher,
                    c.loader
                )
            })
            .collect();
        let new_id = users.join(".");
        for c in configurations
            .iter_mut()
            .filter(|c| c.profile_id == p.profile_id)
        {
            c.profile_id.clone_from(&new_id);
        }
        p.profile_id = new_id;
    }
    profiles.sort_by(|a, b| a.profile_id.cmp(&b.profile_id));
    let scopes = (catalog.classes.iter().map(|c| (&c.id, &c.versions)))
        .chain(catalog.fields.iter().map(|f| (&f.id, &f.versions)))
        .chain(catalog.methods.iter().map(|m| (&m.id, &m.versions)));
    Ok(Dataset {
        schema_version: 2,
        data_version,
        catalog: CatalogIds {
            classes: catalog.classes.iter().map(|c| c.id.clone()).collect(),
            fields: catalog.fields.iter().map(|f| f.id.clone()).collect(),
            methods: catalog.methods.iter().map(|m| m.id.clone()).collect(),
            scoped: scopes
                .filter(|(_, versions)| !versions.is_empty())
                .map(|(id, versions)| VersionScope {
                    id: id.clone(),
                    minecraft_versions: versions.clone(),
                })
                .collect(),
        },
        configurations,
        profiles,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::json;

    /// A two-class file; Mojang names are either extra keys or the runtime names themselves.
    fn file(launcher: &str, loader: &str, version: &str, runtime_is_mojang: bool) -> File {
        named_file(launcher, loader, version, runtime_is_mojang, "mojang")
    }

    /// Same, with the catalog names under the `named` namespace (`mojang` or `mcp`).
    fn named_file(
        launcher: &str,
        loader: &str,
        version: &str,
        runtime_is_mojang: bool,
        named: &str,
    ) -> File {
        let (client, entity, player, tick) = (
            "net/minecraft/client/Minecraft",
            "net/minecraft/Entity",
            "player",
            "tick",
        );
        let rt =
            |obf: &'static str, mojang: &'static str| if runtime_is_mojang { mojang } else { obf };
        let names = |obf: &'static str, mojang: &'static str| {
            if runtime_is_mojang {
                serde_json::json!({ "runtime": mojang })
            } else {
                let mut names = serde_json::Map::new();
                names.insert("runtime".into(), obf.into());
                names.insert(named.into(), mojang.into());
                serde_json::Value::Object(names)
            }
        };
        let value = serde_json::json!({
            "format": "mappings", "format_version": 1,
            "configuration": { "minecraft_version": version, "launcher": launcher, "loader": loader },
            "namespaces": if runtime_is_mojang { serde_json::json!(["runtime"]) } else { serde_json::json!(["runtime", named]) },
            "aliases": { "runtime": if runtime_is_mojang { named } else { "official" } },
            "classes": [
                { "names": names("a", client), "super": rt("b", entity), "interfaces": [],
                  "fields": [{ "names": names("c", player), "descriptor": format!("L{};", rt("b", entity)), "access": 1, "static": false }],
                  "methods": [{ "names": names("<init>", "<init>"), "descriptor": "()V", "access": 1, "static": false }] },
                { "names": names("b", entity), "interfaces": [], "fields": [],
                  "methods": [{ "names": names("d", tick), "descriptor": format!("([[ILjava/lang/String;)L{};", rt("b", entity)), "access": 9, "static": true }] }
            ],
            "provenance": {}
        });
        json::read(value.to_string().as_bytes()).unwrap()
    }

    fn catalog() -> Catalog {
        serde_json::from_value(serde_json::json!({
            "format": "mc_mappings_catalog", "format_version": 1,
            "classes": [
                { "id": "minecraft.client", "mojang": "net/minecraft/client/Minecraft" },
                { "id": "minecraft.entity", "mojang": "net/minecraft/Entity" }
            ],
            "fields": [{ "id": "minecraft.client.player", "owner": "minecraft.client", "mojang": "player", "type": { "kind": "class", "id": "minecraft.entity" } }],
            "methods": [
                { "id": "minecraft.client.new", "owner": "minecraft.client", "mojang": "<init>", "parameters": [], "returns": { "kind": "void" } },
                { "id": "minecraft.client.tick", "owner": "minecraft.client", "mojang": "tick",
                  "parameters": [
                      { "kind": "array", "element": { "kind": "array", "element": { "kind": "primitive", "name": "int" } } },
                      { "kind": "external", "runtime_name": "java/lang/String" }
                  ],
                  "returns": { "kind": "class", "id": "minecraft.entity" } }
            ]
        }))
        .unwrap()
    }

    #[test]
    fn exports_and_shares_identical_profiles() {
        let files = [
            file("official", "vanilla", "1.21", false),
            file("lunar", "lunar", "1.21", false),
            file("official", "forge", "1.21", true),
        ];
        let d = export(&catalog(), &files, 3).unwrap();
        assert_eq!((d.profiles.len(), d.configurations.len()), (2, 3));
        let lunar = d
            .configurations
            .iter()
            .find(|c| c.launcher == "lunar")
            .unwrap();
        assert_eq!(
            (lunar.loader.as_str(), lunar.profile_id.as_str()),
            ("none", "mc1_21_lunar_none.mc1_21_standard_none")
        );
        let vanilla = d
            .configurations
            .iter()
            .find(|c| c.loader == "none" && c.launcher == "standard")
            .unwrap();
        assert_eq!(
            vanilla.profile_id, "mc1_21_lunar_none.mc1_21_standard_none",
            "identical tables are shared"
        );
        let p = d
            .profiles
            .iter()
            .find(|p| p.profile_id == "mc1_21_lunar_none.mc1_21_standard_none")
            .unwrap();
        let tick = p
            .methods
            .iter()
            .find(|m| m.id == "minecraft.client.tick")
            .unwrap();
        assert_eq!(
            (
                tick.owner.as_str(),
                tick.runtime_name.as_str(),
                tick.is_static
            ),
            ("minecraft.entity", "d", true)
        );
        assert_eq!(p.fields[0].runtime_name, "c");
        let forge = d
            .profiles
            .iter()
            .find(|p| p.profile_id == "mc1_21_standard_forge")
            .unwrap();
        assert_eq!(
            forge.classes[0].runtime_name,
            "net/minecraft/client/Minecraft"
        );
        let text = serde_json::to_string(&d).unwrap();
        assert!(text.contains(r#"{"kind":"array","element":{"kind":"array","element":{"kind":"primitive","name":"int"}}}"#), "{text}");
        assert!(text.starts_with(r#"{"schema_version":2,"data_version":3,"catalog":{"classes":["minecraft.client","minecraft.entity"]"#));
    }

    #[test]
    fn missing_symbols_and_bad_catalogs_fail() {
        let vanilla = || [file("official", "vanilla", "1.21", false)];
        let mut c = catalog();
        c.methods[1].mojang = "missing".into();
        let err = export(&c, &vanilla(), 1).unwrap_err();
        assert!(
            err.iter()
                .any(|e| e.contains("minecraft.client.tick") && e.contains("not found")),
            "{err:?}"
        );
        let mut c = catalog();
        c.fields[0].field_type = Type::External {
            runtime_name: "b".into(),
        };
        let err = export(&c, &vanilla(), 1).unwrap_err();
        assert!(err.iter().any(|e| e.contains("external type b")), "{err:?}");
        let mut c = catalog();
        c.classes[0].id = "Minecraft.Client".into();
        assert!(export(&c, &[], 1).is_err());
        assert!(export(&catalog(), &[], 0).is_err());
        assert!(export(&catalog(), &[file("official", "quilt", "1.21", false)], 1).is_err());
    }

    #[test]
    fn per_version_names() {
        let mut c = catalog();
        c.classes[1].mojang = "net/minecraft/OldEntity".into();
        c.classes[1]
            .mojang_by_version
            .insert("1.21".into(), "net/minecraft/Entity".into());
        assert!(export(&c, &[file("official", "vanilla", "1.21", false)], 1).is_ok());
    }

    #[test]
    fn mcp_names_for_files_without_mojang_names() {
        let legacy = || {
            [
                named_file("official", "vanilla", "1.8.9", false, "mcp"),
                named_file("lunar", "lunar", "1.8.9", true, "mcp"),
            ]
        };
        // Mojang names are never looked up in an MCP file.
        let err = export(&catalog(), &legacy(), 1).unwrap_err();
        assert!(
            err.iter()
                .any(|e| e.contains("class minecraft.client has no MCP name for 1.8.9")),
            "{err:?}"
        );
        let mut c = catalog();
        c.classes[0].mcp = Some("net/minecraft/client/Minecraft".into());
        c.classes[1].mcp = Some("net/minecraft/OldEntity".into());
        c.classes[1]
            .mcp_by_version
            .insert("1.8.9".into(), "net/minecraft/Entity".into());
        c.fields[0].mcp = Some("player".into());
        c.methods[0].mcp = Some("<init>".into());
        c.methods[1].mcp = Some("tick".into());
        let d = export(&c, &legacy(), 1).unwrap();
        let rt = |launcher: &str| {
            let cfg = d
                .configurations
                .iter()
                .find(|x| x.launcher == launcher)
                .unwrap();
            let p = d
                .profiles
                .iter()
                .find(|p| p.profile_id == cfg.profile_id)
                .unwrap();
            (
                p.classes[1].runtime_name.clone(),
                p.fields[0].runtime_name.clone(),
            )
        };
        assert_eq!(rt("standard"), ("b".into(), "c".into()));
        assert_eq!(
            rt("lunar"),
            ("net/minecraft/Entity".into(), "player".into())
        );
        // A Mojang file still ignores MCP names.
        assert!(export(&c, &[file("official", "vanilla", "1.21", false)], 1).is_ok());
    }

    #[test]
    fn per_version_types_and_version_scopes() {
        let files = || {
            let mut newer = file("official", "vanilla", "1.21.11", false);
            newer.classes[0].fields[0].descriptor = "I".into();
            newer.classes[1].methods[0].descriptor = "(I)V".into();
            [file("official", "vanilla", "1.21", false), newer]
        };
        let newer = |d: &Dataset| {
            let mut profiles = d.profiles.iter();
            let p = profiles.find(|p| p.profile_id == "mc1_21_11_standard_none");
            p.unwrap().clone()
        };
        let int = Type::Primitive { name: "int".into() };
        let mut c = catalog();
        c.fields[0]
            .type_by_version
            .insert("1.21.11".into(), int.clone());
        c.methods[1]
            .parameters_by_version
            .insert("1.21.11".into(), vec![int.clone()]);
        c.methods[1]
            .returns_by_version
            .insert("1.21.11".into(), Type::Void);
        let d = export(&c, &files(), 1).unwrap();
        assert_eq!(d.profiles.len(), 2, "different tables are not shared");
        let p = newer(&d);
        assert_eq!(p.fields[0].field_type, int);
        let tick = &p.methods[1];
        assert_eq!(
            (tick.id.as_str(), &tick.parameters, &tick.returns),
            ("minecraft.client.tick", &vec![int.clone()], &Type::Void)
        );
        assert!(d.catalog.scoped.is_empty());
        // A symbol limited to 1.21 has no record in the 1.21.11 profile.
        c.methods[1].versions = vec!["1.21".into()];
        let d = export(&c, &files(), 1).unwrap();
        assert_eq!(newer(&d).methods.len(), 1);
        assert_eq!(d.catalog.scoped.len(), 1);
        assert_eq!(
            (
                d.catalog.scoped[0].id.as_str(),
                &d.catalog.scoped[0].minecraft_versions
            ),
            ("minecraft.client.tick", &vec!["1.21".to_owned()])
        );
        // A member cannot exist in a version that lacks a class of its signature.
        c.fields[0].type_by_version.clear();
        c.classes[1].versions = vec!["1.21".into()];
        let err = export(&c, &files(), 1).unwrap_err();
        assert!(
            err.iter()
                .any(|e| e.contains("class minecraft.entity does not exist in 1.21.11")),
            "{err:?}"
        );
        // Per-version types are validated like the default ones.
        let mut c = catalog();
        let unknown = Type::Class {
            id: "minecraft.unknown".into(),
        };
        c.fields[0]
            .type_by_version
            .insert("1.21.11".into(), unknown);
        let err = export(&c, &files(), 1).unwrap_err();
        assert!(
            err.iter().any(|e| e.contains("unknown class id")),
            "{err:?}"
        );
    }

    #[test]
    fn shipped_catalog_is_valid() {
        let text = include_str!("../../consumers/mc_mappings/catalog-v1.json");
        let c: Catalog = serde_json::from_str(text).unwrap();
        assert_eq!(c.validate(), Vec::<String>::new());
    }

    #[test]
    fn runtime_only_classes_stay_external() {
        // A Lunar cache also lists library classes, known by their runtime name only.
        let mut lunar = file("lunar", "lunar", "1.21", false);
        lunar.classes.push(serde_json::from_value(serde_json::json!({
            "names": { "runtime": "com/mojang/authlib/GameProfile" }, "interfaces": [], "fields": [], "methods": []
        })).unwrap());
        lunar.classes[0].fields[0].descriptor = "Lcom/mojang/authlib/GameProfile;".into();
        let mut c = catalog();
        c.fields[0].field_type = Type::External {
            runtime_name: "com/mojang/authlib/GameProfile".into(),
        };
        let result = export(&c, &[lunar], 1);
        assert!(result.is_ok(), "{:?}", result.err());
    }
}
