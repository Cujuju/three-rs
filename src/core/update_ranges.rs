//! `BufferAttribute.updateRanges`: which elements of an attribute's array the
//! next upload writes, instead of the whole of it.

use std::cell::{Cell, Ref, RefCell};
use std::ops::Range;

/// One entry of `BufferAttribute.updateRanges`: `count` elements of the typed
/// array from `start` on. Elements, not items: vertex `i` of a `vec3`
/// attribute starts at `i * 3`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpdateRange {
    /// The first element.
    pub start: usize,
    /// How many elements.
    pub count: usize,
}

/// An attribute's queued ranges.
///
/// One array can be behind several GPU buffers: two renderers', two
/// geometries' views of one interleaved buffer, or an instance matrix bound
/// both as uniforms and as vertices. The first to upload clears the ranges, as
/// three's does, so they also say which version they were queued on top of: a
/// buffer older than that has missed some and is written whole.
#[derive(Debug, Default)]
pub(crate) struct UpdateRanges {
    ranges: RefCell<Vec<UpdateRange>>,
    /// The attribute's version when an upload last cleared the ranges.
    since: Cell<u32>,
}

impl UpdateRanges {
    /// `attribute.updateRanges`.
    pub fn list(&self) -> Ref<'_, [UpdateRange]> {
        Ref::map(self.ranges.borrow(), Vec::as_slice)
    }

    /// `attribute.addUpdateRange( start, count )`.
    pub fn add(&self, start: usize, count: usize) {
        self.ranges.borrow_mut().push(UpdateRange { start, count });
    }

    /// `attribute.clearUpdateRanges()`.
    pub fn clear(&self) {
        self.ranges.borrow_mut().clear();
    }

    /// The renderer's `clearUpdateRanges()`: a buffer now holds `version`.
    pub fn uploaded(&self, version: u32) {
        self.clear();
        self.since.set(version);
    }

    /// The ranges that bring a buffer holding version `held` up to date, or
    /// `None` if it has to be written whole.
    pub fn for_buffer(&self, held: u32) -> Option<Ref<'_, [UpdateRange]>> {
        let ranges = self.list();
        (!ranges.is_empty() && held >= self.since.get()).then_some(ranges)
    }
}

/// `ranges` in groups of `size` elements, in order, with the ones that
/// overlap or touch merged. Each group is written whole, and none past `end`.
pub(crate) fn merged_groups(ranges: &[UpdateRange], size: usize, end: usize) -> Vec<Range<usize>> {
    let mut groups: Vec<Range<usize>> = ranges
        .iter()
        .filter(|range| range.count > 0)
        .map(|range| {
            let last = range.start.saturating_add(range.count);
            range.start / size..last.div_ceil(size).min(end)
        })
        .filter(|groups| !groups.is_empty())
        .collect();
    groups.sort_unstable_by_key(|groups| groups.start);
    groups.dedup_by(|next, kept| {
        let touches = next.start <= kept.end;
        if touches {
            kept.end = kept.end.max(next.end);
        }
        touches
    });
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_cover_the_ranges_and_merge() {
        let ranges = |list: &[(usize, usize)]| -> Vec<UpdateRange> {
            let range = |&(start, count)| UpdateRange { start, count };
            list.iter().map(range).collect()
        };
        let list = ranges(&[(6, 3), (8, 2), (0, 2), (4, 0), (99, 5)]);
        assert_eq!(merged_groups(&list, 1, 12), [0..2, 6..10]);
        // By the vec3: elements 6 to 9 are in items 2 and 3.
        assert_eq!(merged_groups(&list, 3, 4), [0..1, 2..4]);
        assert_eq!(
            merged_groups(&ranges(&[(2, usize::MAX), (0, 1)]), 1, 5),
            [0..1, 2..5]
        );
        // One range inside another.
        assert_eq!(
            merged_groups(&ranges(&[(0, 9), (2, 1), (11, 1)]), 1, 12),
            [0..9, 11..12]
        );
    }

    #[test]
    fn a_buffer_that_missed_an_upload_is_written_whole() {
        let ranges = UpdateRanges::default();
        assert!(ranges.for_buffer(0).is_none(), "nothing is queued");
        ranges.add(0, 3);
        assert!(ranges.for_buffer(0).is_some());
        // Another buffer takes version 1, and then version 2 is queued.
        ranges.uploaded(1);
        assert!(ranges.for_buffer(0).is_none());
        ranges.add(3, 3);
        assert!(ranges.for_buffer(0).is_none(), "version 1's are gone");
        assert_eq!(ranges.for_buffer(1).unwrap().len(), 1);
    }
}
