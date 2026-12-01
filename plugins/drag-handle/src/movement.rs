//! Plan an atomic move at a schema-compatible block boundary.
use gpdoc::BlockDropTarget;
use gpdoc_plugin::core::{
    DocPos, Document, Editor, ReplaceAroundStep, ReplaceStep, ResolvedPos, Selection, Slice, Step,
    Transaction,
};
use gpui::Pixels;
#[cfg(target_family = "wasm")]
use gpui_browser as gpui;
use std::ops::Range;

/// Install as plugin metadata to participate in moves made by the existing handle.
pub struct BlockDragLayout {
    /// A layout that supplies its own handle gutters.
    pub container_node: &'static str,
    /// A nested block whose left gutter owns the handles of its descendants.
    pub gutter_node: &'static str,
    /// Choose a destination from the measured candidates, or defer to the next layout.
    pub placement: fn(&Editor, Selection, &[BlockDropTarget], Pixels) -> Option<BlockPlacement>,
    /// Replace an entire container when moving out all of its children.
    pub remove_empty: fn(&ResolvedPos, usize) -> Option<Step>,
}

/// A layout's interpretation of the current pointer position.
pub enum BlockPlacement {
    /// Move to an ordinary block boundary with this indicator.
    Boundary(BlockDropTarget),
    /// Insert the dragged content into a new structure before removing the original.
    Insert {
        target: BlockDropTarget,
        step: Step,
        /// Start of the inserted blocks in the document after this step.
        moved_at: usize,
    },
    /// The pointer is over a recognized destination that cannot accept this move.
    Reject,
}

pub(super) fn plan(
    editor: &Editor,
    selection: Selection,
    targets: &[BlockDropTarget],
    gutter_width: Pixels,
) -> Option<(BlockDropTarget, Transaction)> {
    let doc = editor.document();
    let range = selection.bounds(doc);
    let positions = range.start.0..range.end.0;
    let width = positions.len();
    let placement = editor
        .config()
        .plugin_data::<BlockDragLayout>()
        .find_map(|(_, layout)| (layout.placement)(editor, selection, targets, gutter_width));
    let (target, mut tx, new_at) = match placement {
        Some(BlockPlacement::Reject) => return None,
        Some(BlockPlacement::Insert {
            target,
            step,
            moved_at,
        }) => {
            let (tx, new_at) = insert_then_remove(editor, positions, step, moved_at)?;
            (target, tx, new_at)
        }
        Some(BlockPlacement::Boundary(target)) => {
            boundary_move(editor, positions, std::slice::from_ref(&target))?
        }
        None => {
            if targets
                .first()?
                .block_before
                .is_some_and(|before| range.contains(&before))
            {
                return None;
            }
            boundary_move(editor, positions, targets)?
        }
    };
    tx.select(match selection {
        Selection::NodeRange { anchor, head } if anchor > head => Selection::NodeRange {
            anchor: DocPos(new_at + width),
            head: DocPos(new_at),
        },
        Selection::NodeRange { .. } => Selection::NodeRange {
            anchor: DocPos(new_at),
            head: DocPos(new_at + width),
        },
        _ => Selection::Node {
            before: DocPos(new_at),
        },
    });
    Some((target, tx))
}

fn boundary_move(
    editor: &Editor,
    range: Range<usize>,
    targets: &[BlockDropTarget],
) -> Option<(BlockDropTarget, Transaction, usize)> {
    let doc = editor.document();
    let source = doc.resolve(DocPos(range.start)).ok()?;
    let slice = doc.root().slice(range.start, range.end, false).ok()?;
    targets.iter().find_map(|target| {
        let at = target.at.0;
        if (range.start..=range.end).contains(&at) {
            return None;
        }
        let dest = doc.resolve(target.at).ok()?;
        let (tx, new_at) = if source.same_parent(&dest) {
            let mut tx = editor.transaction();
            let new_at = reorder_siblings(doc, range.clone(), at, slice.clone(), &mut tx)?;
            (tx, new_at)
        } else {
            let insert = Step::Replace(ReplaceStep {
                from: at,
                to: at,
                slice: slice.clone(),
                structure: false,
            });
            insert_then_remove(editor, range.clone(), insert, at)?
        };
        Some((*target, tx, new_at))
    })
}

fn reorder_siblings(
    doc: &Document,
    range: Range<usize>,
    at: usize,
    slice: Slice,
    tx: &mut Transaction,
) -> Option<usize> {
    // Keep intervening siblings mapped through the gap, including their bookmarks.
    let width = slice.size();
    let (gap_from, gap_to, insert, new_at) = if at > range.end {
        (range.end, at, 0, at - width)
    } else {
        (at, range.start, width, at)
    };
    let step = ReplaceAroundStep {
        from: range.start.min(at),
        to: range.end.max(at),
        gap_from,
        gap_to,
        insert,
        slice,
        structure: false,
    };
    step.apply(doc.schema(), doc.root()).ok()?;
    tx.push(Step::ReplaceAround(step));
    Some(new_at)
}

fn insert_then_remove(
    editor: &Editor,
    range: Range<usize>,
    insert: Step,
    moved_at: usize,
) -> Option<(Transaction, usize)> {
    let map = insert.get_map();
    let mut removed = map.map(range.start, 1)..map.map(range.end, -1);
    if removed.len() != range.len() || removed.contains(&moved_at) {
        return None;
    }
    let mut tx = editor.transaction();
    tx.push(insert);
    let inserted = tx.document().ok()?;
    let source = inserted.resolve(DocPos(removed.start)).ok()?;
    for depth in (0..=source.depth()).rev() {
        let entire = removed == (source.start(depth)..source.end(depth));
        let cleanup = entire
            .then(|| {
                editor
                    .config()
                    .plugin_data::<BlockDragLayout>()
                    .find_map(|(_, layout)| (layout.remove_empty)(&source, depth))
            })
            .flatten();
        let step = cleanup.unwrap_or_else(|| {
            Step::Replace(ReplaceStep {
                from: removed.start,
                to: removed.end,
                slice: Slice::empty(),
                structure: false,
            })
        });
        if step.apply(editor.schema(), inserted.root()).is_ok() {
            let new_at = step.get_map().map(moved_at, 1);
            tx.push(step);
            tx.document().ok()?;
            return Some((tx, new_at));
        }
        // Prune empty quotes and lists, but retain structural slots such as table cells.
        if depth == 0
            || !entire
            || !editor
                .schema()
                .node_type(&source.node(depth).kind)?
                .in_group("block")
        {
            return None;
        }
        removed = source.before(depth).ok()?..source.after(depth).ok()?;
    }
    None
}
