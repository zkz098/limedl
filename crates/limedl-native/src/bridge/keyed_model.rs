//! Generic key-indexed Slint `Model` with in-place reconciliation.

use std::any::Any;
use std::borrow::Borrow;
use std::cell::RefCell;
use std::hash::Hash;
use std::rc::Rc;

use foldhash::{HashMap, HashMapExt, HashSet};
use slint::{Model, ModelNotify, ModelRc, ModelTracker};

struct KeyedInner<K, T> {
    rows: Vec<T>,
    index: HashMap<K, usize>,
}

/// A reactive Slint [`Model`] whose elements are keyed by `K`.
///
/// Supports O(1) key lookup / single-row updates via [`Self::update_by_key`] and
/// structural in-place diffing via [`Self::reconcile`], preserving component state
/// (hover, pointer grabs, animations) for surviving rows.
pub struct KeyedModel<K, T> {
    key_fn: fn(&T) -> K,
    inner: RefCell<KeyedInner<K, T>>,
    notify: ModelNotify,
}

impl<K, T> KeyedModel<K, T>
where
    K: Eq + Hash + Clone + 'static,
    T: Clone + PartialEq + 'static,
{
    pub fn new(key_fn: fn(&T) -> K, initial: Vec<T>) -> Self {
        let model = Self {
            key_fn,
            inner: RefCell::new(KeyedInner {
                rows: initial,
                index: HashMap::new(),
            }),
            notify: ModelNotify::default(),
        };
        model.rebuild_index();
        model
    }

    pub fn contains_key<Q>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.inner.borrow().index.contains_key(key)
    }

    #[cfg(test)]
    pub fn get_by_key<Q>(&self, key: &Q) -> Option<T>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let inner = self.inner.borrow();
        inner
            .index
            .get(key)
            .and_then(|&idx| inner.rows.get(idx))
            .cloned()
    }

    /// Replace the row matching `key` in place if its value changed.
    ///
    /// Returns `true` when the key exists in the model (even if unchanged).
    pub fn update_by_key<Q>(&self, key: &Q, item: T) -> bool
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let idx = self.inner.borrow().index.get(key).copied();
        let Some(idx) = idx else {
            return false;
        };
        let changed = {
            let mut inner = self.inner.borrow_mut();
            if inner.rows[idx] != item {
                inner.rows[idx] = item;
                true
            } else {
                false
            }
        };
        if changed {
            self.notify.row_changed(idx);
        }
        true
    }

    /// Reconcile the model contents to match `target` in place, emitting minimal
    /// row remove / insert / change notifications.
    pub fn reconcile(&self, target: Vec<T>) {
        if self.try_update_in_place(&target) {
            return;
        }
        self.remove_stale_rows(&target);
        self.reconcile_order(target);
        self.rebuild_index();
    }

    fn try_update_in_place(&self, target: &[T]) -> bool {
        let same_order = {
            let inner = self.inner.borrow();
            inner.rows.len() == target.len()
                && inner
                    .rows
                    .iter()
                    .zip(target.iter())
                    .all(|(existing, next)| (self.key_fn)(existing) == (self.key_fn)(next))
        };
        if !same_order {
            return false;
        }
        for (row, item) in target.iter().enumerate() {
            let changed = {
                let mut inner = self.inner.borrow_mut();
                if &inner.rows[row] != item {
                    inner.rows[row] = item.clone();
                    true
                } else {
                    false
                }
            };
            if changed {
                self.notify.row_changed(row);
            }
        }
        true
    }

    fn remove_stale_rows(&self, target: &[T]) {
        let target_keys: HashSet<K> = target.iter().map(|item| (self.key_fn)(item)).collect();
        let len = self.inner.borrow().rows.len();
        for row in (0..len).rev() {
            let remove = {
                let inner = self.inner.borrow();
                !target_keys.contains(&(self.key_fn)(&inner.rows[row]))
            };
            if remove {
                {
                    let mut inner = self.inner.borrow_mut();
                    inner.rows.remove(row);
                }
                self.notify.row_removed(row, 1);
            }
        }
    }

    fn reconcile_order(&self, target: Vec<T>) {
        let target_len = target.len();
        for (target_idx, item) in target.into_iter().enumerate() {
            let item_key = (self.key_fn)(&item);
            let existing_pos = {
                let inner = self.inner.borrow();
                if let Some(existing) = inner.rows.get(target_idx)
                    && (self.key_fn)(existing) == item_key
                {
                    if *existing != item {
                        Some(OrderStep::Changed)
                    } else {
                        Some(OrderStep::Noop)
                    }
                } else {
                    inner
                        .rows
                        .get(target_idx.min(inner.rows.len())..)
                        .and_then(|tail| tail.iter().position(|r| (self.key_fn)(r) == item_key))
                        .map(|rel| OrderStep::MoveFrom(target_idx + rel))
                }
            };

            match existing_pos.unwrap_or(OrderStep::Insert) {
                OrderStep::Noop => {}
                OrderStep::Changed => {
                    {
                        let mut inner = self.inner.borrow_mut();
                        inner.rows[target_idx] = item;
                    }
                    self.notify.row_changed(target_idx);
                }
                OrderStep::MoveFrom(old_idx) => {
                    {
                        let mut inner = self.inner.borrow_mut();
                        inner.rows.remove(old_idx);
                    }
                    self.notify.row_removed(old_idx, 1);
                    {
                        let mut inner = self.inner.borrow_mut();
                        inner.rows.insert(target_idx, item);
                    }
                    self.notify.row_added(target_idx, 1);
                }
                OrderStep::Insert => {
                    {
                        let mut inner = self.inner.borrow_mut();
                        inner.rows.insert(target_idx, item);
                    }
                    self.notify.row_added(target_idx, 1);
                }
            }
        }

        loop {
            let removed_idx = {
                let mut inner = self.inner.borrow_mut();
                if inner.rows.len() > target_len {
                    inner.rows.pop();
                    Some(inner.rows.len())
                } else {
                    None
                }
            };
            match removed_idx {
                Some(idx) => self.notify.row_removed(idx, 1),
                None => break,
            }
        }
    }

    fn rebuild_index(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.index.clear();
        let entries: Vec<(K, usize)> = inner
            .rows
            .iter()
            .enumerate()
            .map(|(i, item)| ((self.key_fn)(item), i))
            .collect();
        for (k, i) in entries {
            inner.index.entry(k).or_insert(i);
        }
    }
}

enum OrderStep {
    Noop,
    Changed,
    MoveFrom(usize),
    Insert,
}

impl<K, T> Model for KeyedModel<K, T>
where
    K: Eq + Hash + Clone + 'static,
    T: Clone + PartialEq + 'static,
{
    type Data = T;

    fn row_count(&self) -> usize {
        self.inner.borrow().rows.len()
    }

    fn row_data(&self, row: usize) -> Option<Self::Data> {
        self.inner.borrow().rows.get(row).cloned()
    }

    fn set_row_data(&self, row: usize, data: Self::Data) {
        let updated = {
            let mut inner = self.inner.borrow_mut();
            if row < inner.rows.len() {
                inner.rows[row] = data;
                true
            } else {
                false
            }
        };
        if updated {
            self.rebuild_index();
            self.notify.row_changed(row);
        }
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.notify
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Reconcile `items` into `current` in place if it already holds a [`KeyedModel<K, T>`],
/// otherwise construct and return a new [`ModelRc<T>`] for the caller to assign.
pub fn reconcile_or_init<K, T>(
    current: &ModelRc<T>,
    key_fn: fn(&T) -> K,
    items: Vec<T>,
) -> Option<ModelRc<T>>
where
    K: Eq + Hash + Clone + 'static,
    T: Clone + PartialEq + 'static,
{
    if let Some(model) = current.as_any().downcast_ref::<KeyedModel<K, T>>() {
        model.reconcile(items);
        None
    } else {
        Some(Rc::new(KeyedModel::new(key_fn, items)).into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    struct Row {
        id: i32,
        val: &'static str,
    }

    fn row(id: i32, val: &'static str) -> Row {
        Row { id, val }
    }

    fn key(r: &Row) -> i32 {
        r.id
    }

    #[test]
    fn keyed_model_reconciles_update_insert_remove_and_reorder() {
        let model = KeyedModel::new(key, vec![row(1, "a"), row(2, "b"), row(3, "c")]);
        assert_eq!(model.row_count(), 3);
        assert_eq!(model.get_by_key(&2), Some(row(2, "b")));

        // In-place update
        assert!(model.update_by_key(&2, row(2, "b2")));
        assert!(!model.update_by_key(&99, row(99, "z")));
        assert_eq!(model.row_data(1), Some(row(2, "b2")));

        // Remove 1, reorder 3 before 2, insert 4
        model.reconcile(vec![row(3, "c"), row(4, "d"), row(2, "b3")]);
        assert_eq!(model.row_count(), 3);
        assert_eq!(model.row_data(0), Some(row(3, "c")));
        assert_eq!(model.row_data(1), Some(row(4, "d")));
        assert_eq!(model.row_data(2), Some(row(2, "b3")));
        assert!(!model.contains_key(&1));
        assert_eq!(model.get_by_key(&2), Some(row(2, "b3")));
    }
}
