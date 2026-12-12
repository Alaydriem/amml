use std::collections::HashSet;

// The operation ids of one OpenAPI document. An id that is taken gets `_2`, `_3` ... so each is unique. The set holds
// one id per operation of the catalogs.
pub struct OperationIds {
    taken: HashSet<String>,
}

impl OperationIds {
    pub fn new() -> Self {
        Self { taken: HashSet::new() }
    }

    pub fn claim(&mut self, wanted: &str) -> String {
        let mut id = wanted.to_owned();
        let mut attempt = 1u32;
        while !self.taken.insert(id.clone()) {
            attempt += 1;
            id = format!("{wanted}_{attempt}");
        }
        id
    }
}

impl Default for OperationIds {
    fn default() -> Self {
        Self::new()
    }
}
