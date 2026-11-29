//! Tiles' positions in a list by the relationships a child read tests: by
//! parent tile, by own tile id, and those with no tile id. The one index both
//! child reads narrow with: a wrapper's semantic children (each nodegroup's
//! tiles, [`ResourceInstanceWrapperCore`](crate::ResourceInstanceWrapperCore))
//! and tree conversion's (each node's pseudo list,
//! [`ChildMatchIndex`](crate::pseudo_value_core::ChildMatchIndex)). It only
//! narrows: each read still applies its own rule to the candidates.

use std::collections::HashMap;

use crate::graph::StaticTile;

/// Positions (ascending) in a list of tiles.
#[derive(Debug, Default)]
pub struct TilePositions {
    by_parent: HashMap<Option<String>, Vec<usize>>,
    by_tileid: HashMap<String, Vec<usize>>,
    without_tileid: Vec<usize>,
}

impl TilePositions {
    /// From each position's tile, in order (`None`: no tile, counted as one
    /// with no tile id).
    pub fn of<'t>(tiles: impl IntoIterator<Item = Option<&'t StaticTile>>) -> Self {
        let mut index = TilePositions::default();
        for (position, tile) in tiles.into_iter().enumerate() {
            let Some(tile) = tile else {
                index.without_tileid.push(position);
                continue;
            };
            index
                .by_parent
                .entry(tile.parenttile_id.clone())
                .or_default()
                .push(position);
            match &tile.tileid {
                Some(id) => index
                    .by_tileid
                    .entry(id.clone())
                    .or_default()
                    .push(position),
                None => index.without_tileid.push(position),
            }
        }
        index
    }

    /// The tiles under `parent` (`None`: under no tile).
    pub fn under(&self, parent: Option<&String>) -> &[usize] {
        self.by_parent
            .get(&parent.cloned())
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    /// The tiles whose own id is `id`.
    pub fn with_id(&self, id: &str) -> &[usize] {
        self.by_tileid
            .get(id)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    /// The positions with no tile, or a tile with no id.
    pub fn without_id(&self) -> &[usize] {
        &self.without_tileid
    }
}

/// `lists`' positions together, ascending and each once: candidates in the
/// list's own order.
pub fn merged(lists: &[&[usize]]) -> Vec<usize> {
    let mut positions = lists.concat();
    positions.sort_unstable();
    positions.dedup();
    positions
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(id: Option<&str>, parent: Option<&str>) -> StaticTile {
        let mut tile = StaticTile::new_empty("ng".into());
        tile.tileid = id.map(Into::into);
        tile.parenttile_id = parent.map(Into::into);
        tile
    }

    #[test]
    fn positions_are_found_by_parent_by_id_and_without_an_id() {
        let tiles = [
            tile(Some("a"), None),
            tile(Some("b"), Some("a")),
            tile(None, Some("a")),
            tile(Some("c"), Some("b")),
        ];
        let index = TilePositions::of(tiles.iter().map(Some).chain([None]));
        assert_eq!(index.under(None), &[0]);
        assert_eq!(index.under(Some(&"a".into())), &[1, 2]);
        assert_eq!(index.under(Some(&"b".into())), &[3]);
        assert_eq!(index.under(Some(&"z".into())), &[] as &[usize]);
        assert_eq!(index.with_id("b"), &[1]);
        // The tile with no id, and the position with no tile.
        assert_eq!(index.without_id(), &[2, 4]);
    }

    #[test]
    fn merged_positions_are_ascending_and_each_once() {
        assert_eq!(merged(&[&[3, 1], &[1, 2], &[]]), vec![1, 2, 3]);
    }
}
