use toml::Value;

use super::{Flattenable, Merge};

impl Flattenable for Value {
    type Key = String;

    fn children_keys(&self) -> Option<impl Iterator<Item = &Self::Key>> {
        self.as_table().map(|table| table.keys())
    }

    fn child(&self, key: &Self::Key) -> Option<&Self> {
        self.as_table()?.get(key)
    }

    fn child_mut(&mut self, key: &Self::Key) -> Option<&mut Self> {
        self.as_table_mut()?.get_mut(key)
    }

    fn children_values_mut(&mut self) -> Option<impl Iterator<Item = &mut Self>> {
        let (table, array) = match self {
            Value::Table(table) => (Some(table.iter_mut().map(|(_, value)| value)), None),
            Value::Array(array) => (None, Some(array.iter_mut())),
            _ => return None,
        };
        Some(
            table
                .into_iter()
                .flatten()
                .chain(array.into_iter().flatten()),
        )
    }

    fn promote_child(&mut self, key: &Self::Key) {
        if let Value::Table(table) = self
            && let Some(Value::Table(child)) = table.remove(key)
        {
            table.extend(child);
        }
    }

    fn drop_child(&mut self, key: &Self::Key) {
        if let Value::Table(table) = self {
            table.remove(key);
        }
    }
}

impl Merge for Value {
    fn overriding_merge(&mut self, other: Self) {
        match (self, other) {
            (Value::Table(target), Value::Table(source)) => {
                for (key, value) in source {
                    match target.get_mut(&key) {
                        Some(existing) => existing.overriding_merge(value),
                        None => {
                            target.insert(key, value);
                        }
                    }
                }
            }
            (target, source) => *target = source,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_merge_recursively_but_arrays_and_scalars_replace() {
        let mut config: Value =
            toml::from_str("array = [1, 2]\nscalar = true\n[nested]\nkeep = true\nchange = 1")
                .unwrap();
        config.overriding_merge(
            toml::from_str("array = [3]\nscalar = 4\n[nested]\nchange = 2").unwrap(),
        );
        let expected: Value =
            toml::from_str("array = [3]\nscalar = 4\n[nested]\nkeep = true\nchange = 2").unwrap();
        assert_eq!(config, expected);
    }
}
