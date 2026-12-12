use std::collections::HashMap;

use serde_json::{Map, Value};

// The `components/schemas` of the OpenAPI document. A route schema from schemars keeps its nested types in a root
// `$defs` block; `add` moves them here under `<module>_<Name>` and points the `$ref`s of the schema at them. The set
// holds the types of the catalogs, which are bounded by the catalog limits of the hub.
pub struct SchemaSet {
    schemas: Map<String, Value>,
    // the type as the route gave it, by the name it got here
    given: HashMap<String, Value>,
}

impl SchemaSet {
    pub fn new(schemas: Map<String, Value>) -> Self {
        Self { schemas, given: HashMap::new() }
    }

    // the schema of a route of `module`, with its types moved into the set and no `$schema`
    pub fn add(&mut self, module: &str, schema: &Value) -> Value {
        let mut schema = schema.clone();
        let defs = match schema.as_object_mut() {
            Some(root) => {
                root.remove("$schema");
                match root.remove("$defs") {
                    Some(Value::Object(defs)) => defs,
                    _ => Map::new(),
                }
            }
            None => return schema,
        };
        let mapping: HashMap<String, String> =
            defs.iter().map(|(name, def)| (name.clone(), self.name_for(module, name, def))).collect();
        for (name, mut def) in defs {
            Self::rewrite(&mut def, &mapping);
            if let Some(id) = mapping.get(&name) {
                self.schemas.entry(id.clone()).or_insert(def);
            }
        }
        Self::rewrite(&mut schema, &mapping);
        schema
    }

    pub fn into_schemas(self) -> Map<String, Value> {
        self.schemas
    }

    // `<module>_<name>`; a name that another type of a different shape already holds gets `_2`, `_3` ...
    fn name_for(&mut self, module: &str, name: &str, def: &Value) -> String {
        let clean: String = name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' { c } else { '_' })
            .collect();
        let base = format!("{module}_{clean}");
        let mut candidate = base.clone();
        let mut attempt = 1u32;
        loop {
            match self.given.get(&candidate) {
                Some(existing) if existing == def => return candidate,
                None if !self.schemas.contains_key(&candidate) => {
                    self.given.insert(candidate.clone(), def.clone());
                    return candidate;
                }
                _ => {
                    attempt += 1;
                    candidate = format!("{base}_{attempt}");
                }
            }
        }
    }

    fn rewrite(value: &mut Value, mapping: &HashMap<String, String>) {
        match value {
            Value::Object(map) => {
                let target = map
                    .get("$ref")
                    .and_then(Value::as_str)
                    .and_then(|reference| reference.strip_prefix("#/$defs/"))
                    .and_then(|name| mapping.get(name))
                    .map(|id| format!("#/components/schemas/{id}"));
                if let Some(target) = target {
                    map.insert("$ref".to_owned(), Value::String(target));
                }
                for inner in map.values_mut() {
                    Self::rewrite(inner, mapping);
                }
            }
            Value::Array(items) => {
                for inner in items {
                    Self::rewrite(inner, mapping);
                }
            }
            _ => {}
        }
    }
}
