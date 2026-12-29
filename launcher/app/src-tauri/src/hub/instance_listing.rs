use std::time::Instant;

// The instances as the launcher listed them last.
#[derive(Debug, Default)]
pub struct InstanceListing {
    // each instance by name, and whether its game runs
    pub instances: Vec<(String, bool)>,
    // the default instance and whether its game runs; none when no default is set or its instance is gone
    pub default: Option<(String, bool)>,
    // when the list was last asked for
    pub read_at: Option<Instant>,
    // why the last read failed, as it was last logged
    fault: Option<String>,
}

impl InstanceListing {
    // Whether this read's failure is to be logged: it is not the one the last read gave.
    pub fn tells(&mut self, fault: Option<String>) -> bool {
        let news = fault.is_some() && fault != self.fault;
        self.fault = fault;
        news
    }

    pub fn running(&self, name: &str) -> Option<bool> {
        self.instances.iter().find(|(listed, _)| listed == name).map(|(_, running)| *running)
    }
}
