use serde_json::Value;

use super::CatalogRefusal;

/// Discovery catalog items a mod adds to the game's own catalog answer: a JSON array of objects, each with a text `Id`.
#[derive(Clone, Debug, PartialEq)]
pub struct CatalogItems {
    items: Vec<Value>,
}

impl CatalogItems {
    /// The most items one mod adds.
    pub const MAX_ITEMS: usize = 64;
    /// The longest items text accepted, in bytes.
    pub const MAX_TEXT: usize = 256 * 1024;

    /// Reads `text`: a JSON array of at most `MAX_ITEMS` objects whose `Id` is a non-empty text, at most `MAX_TEXT`
    /// bytes long. An Id that comes twice keeps its first item.
    pub fn parse(text: &str) -> Result<Self, CatalogRefusal> {
        if text.len() > Self::MAX_TEXT {
            return Err(CatalogRefusal::BadItems);
        }
        let Ok(Value::Array(array)) = serde_json::from_str::<Value>(text) else {
            return Err(CatalogRefusal::BadItems);
        };
        if array.len() > Self::MAX_ITEMS {
            return Err(CatalogRefusal::BadItems);
        }
        let mut items: Vec<Value> = Vec::with_capacity(array.len());
        for item in array {
            let id = item.get("Id").and_then(Value::as_str).filter(|id| !id.is_empty());
            let Some(id) = id else { return Err(CatalogRefusal::BadItems) };
            if !items.iter().any(|kept| kept["Id"] == id) {
                items.push(item);
            }
        }
        Ok(Self { items })
    }

    /// The Id of each item, in order.
    pub fn ids(&self) -> Vec<String> {
        self.items.iter().filter_map(|item| item["Id"].as_str().map(str::to_string)).collect()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The catalog answer `answer` with these items added at the end of `data.Items`, skipping an Id the answer already
    /// lists, and `data.Count` raised by the number added. `None` when `answer` is not a catalog answer: the caller
    /// then passes it on unchanged.
    pub fn merge_into(&self, answer: &[u8]) -> Option<Vec<u8>> {
        let mut root: Value = serde_json::from_slice(answer).ok()?;
        let data = root.get_mut("data")?.as_object_mut()?;
        let listed = data.get_mut("Items")?.as_array_mut()?;
        let mut added = 0u64;
        for item in &self.items {
            if !listed.iter().any(|old| old.get("Id") == item.get("Id")) {
                listed.push(item.clone());
                added += 1;
            }
        }
        if let Some(count) = data.get("Count").and_then(Value::as_u64) {
            data.insert("Count".into(), Value::from(count + added));
        }
        serde_json::to_vec(&root).ok()
    }
}
