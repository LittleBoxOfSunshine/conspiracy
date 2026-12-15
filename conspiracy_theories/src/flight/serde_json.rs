use serde_json::Value;

use super::{Flattenable, Merge};

impl Flattenable for Value {
    type Key = String;

    fn children_keys(&self) -> Option<impl Iterator<Item = &Self::Key>> {
        self.as_object().map(|map| map.keys())
    }

    fn child(&self, key: &Self::Key) -> Option<&Self> {
        self.as_object()?.get(key)
    }

    fn child_mut(&mut self, key: &Self::Key) -> Option<&mut Self> {
        self.as_object_mut()?.get_mut(key)
    }

    fn children_values_mut(&mut self) -> Option<impl Iterator<Item = &mut Self>> {
        let (object, array) = match self {
            Value::Object(map) => (Some(map.values_mut()), None),
            Value::Array(array) => (None, Some(array.iter_mut())),
            _ => return None,
        };
        Some(
            object
                .into_iter()
                .flatten()
                .chain(array.into_iter().flatten()),
        )
    }

    fn promote_child(&mut self, key: &Self::Key) {
        if let Value::Object(map) = self
            && let Some(Value::Object(child)) = map.remove(key)
        {
            map.extend(child);
        }
    }

    fn drop_child(&mut self, key: &Self::Key) {
        if let Value::Object(map) = self {
            map.remove(key);
        }
    }
}

impl Merge for Value {
    fn overriding_merge(&mut self, other: Self) {
        match (self, other) {
            (Value::Object(target), Value::Object(source)) => {
                for (key, value) in source {
                    target
                        .entry(key)
                        .or_insert(Value::Null)
                        .overriding_merge(value);
                }
            }
            (target, source) => *target = source,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn objects_merge_recursively_but_arrays_scalars_and_null_replace() {
        let mut config = json!({
            "nested": {"keep": true, "change": 1},
            "array": [1, 2],
            "scalar": true,
            "null": {"old": true}
        });
        config.overriding_merge(json!({
            "nested": {"change": 2},
            "array": [3],
            "scalar": {"new": true},
            "null": null
        }));
        assert_eq!(
            config,
            json!({
                "nested": {"keep": true, "change": 2},
                "array": [3],
                "scalar": {"new": true},
                "null": null
            })
        );
    }
}
