#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order<K>(Vec<K>);

impl<K> Default for Order<K> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<K: PartialEq + Clone> Order<K> {
    #[must_use]
    pub fn merged(&self, current: &[K]) -> Self {
        let mut order = self.0.clone();
        for (at, key) in current.iter().enumerate() {
            if order.contains(key) {
                continue;
            }
            let after = at
                .checked_sub(1)
                .and_then(|previous| order.iter().position(|kept| *kept == current[previous]))
                .map_or(0, |previous| previous + 1);
            order.insert(after, key.clone());
        }
        Self(order)
    }

    pub fn index_in(&self, key: &K, keys: &[K]) -> usize {
        let rank = |key: &K| self.0.iter().position(|kept| kept == key);
        let Some(mine) = rank(key) else {
            return keys.len();
        };
        let ranks: Vec<Option<usize>> = keys.iter().map(rank).collect();
        ranks
            .iter()
            .position(|theirs| theirs.is_some_and(|theirs| theirs > mine))
            .or_else(|| {
                ranks
                    .iter()
                    .rposition(|theirs| theirs.is_some_and(|theirs| theirs < mine))
                    .map(|before| before + 1)
            })
            .unwrap_or(0)
    }
}
