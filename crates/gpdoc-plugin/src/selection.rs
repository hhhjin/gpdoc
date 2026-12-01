//! Locate nodes and ranges covered by a selection.
use gpdoc_core::{CommandContext, ContentRef, DocPos, Node, Selection};

#[derive(Clone, Copy)]
pub struct Located<'a> {
    pub before: usize,
    pub node: &'a Node,
}
impl Located<'_> {
    pub fn end(&self) -> usize {
        self.before + self.node.size()
    }
}

pub fn children_at(nodes: &[Node], start: usize) -> impl Iterator<Item = Located<'_>> {
    nodes.iter().scan(start, |offset, node| {
        let before = *offset;
        *offset += node.size();
        Some(Located { before, node })
    })
}

// A position before an opening boundary belongs to that node for node selections.
pub fn path_at(mut nodes: &[Node], pos: DocPos) -> Vec<Located<'_>> {
    let mut start = 0;
    let mut path = Vec::new();
    while let Some(found) = children_at(nodes, start).find(|node| pos.0 < node.end()) {
        path.push(found);
        match found.node.content() {
            ContentRef::Blocks(children) if pos.0 > found.before => {
                nodes = children;
                start = found.before + 1;
            }
            _ => break,
        }
    }
    path
}

/// Blocks overlapping the selection's content ranges, in document order, including ancestors.
/// Each block appears once. A gap cursor covers no blocks.
pub fn blocks_in_selection(ctx: CommandContext<'_>) -> impl Iterator<Item = Located<'_>> {
    let doc = ctx.document();
    let selection = ctx.selection();
    let ranges = selection.ranges(doc);
    let mut remaining = 0;
    let end = match selection {
        Selection::Gap { .. } => 0,
        _ => ranges.last().map_or(0, |r| r.end.0),
    };
    doc.iter_blocks()
        .take_while(move |(before, _)| before.0 < end)
        .filter_map(move |(before, node)| {
            while ranges.get(remaining).is_some_and(|r| r.end <= before) {
                remaining += 1;
            }
            let range = ranges.get(remaining)?;
            (range.start.0 < before.0 + node.size()).then_some(Located {
                before: before.0,
                node,
            })
        })
}

/// Deepest consecutive sibling blocks for a structural command. A custom selection
/// can wrap a single range of complete siblings, such as the contents of one table cell.
pub fn selected_siblings(editor: CommandContext<'_>) -> Vec<Located<'_>> {
    let doc = editor.document();
    let (from, to) = match editor.selection() {
        Selection::Gap { .. } => return vec![],
        Selection::NodeRange { .. } | Selection::Custom { .. } => {
            let ranges = editor.selection().ranges(doc);
            let (Some(first), Some(last)) = (ranges.first(), ranges.last()) else {
                return vec![];
            };
            if ranges.windows(2).any(|pair| pair[0].end != pair[1].start) {
                return vec![];
            }
            let (Ok(start), Ok(end)) = (doc.resolve(first.start), doc.resolve(last.end)) else {
                return vec![];
            };
            if !start.same_parent(&end) || start.parent().inline_content() {
                return vec![];
            }
            let mut selected = Vec::new();
            let mut before = first.start;
            while before < last.end {
                let Some(node) = doc.node_at(before) else {
                    return vec![];
                };
                selected.push(Located {
                    before: before.0,
                    node,
                });
                before.0 += node.size();
            }
            return selected;
        }
        Selection::Text { anchor, head } => (anchor.min(head), anchor.max(head)),
        Selection::Node { before } => {
            return doc
                .node_at(before)
                .filter(|node| !node.is_inline())
                .map(|node| Located {
                    before: before.0,
                    node,
                })
                .into_iter()
                .collect();
        }
    };
    let left = path_at(doc.blocks(), from);
    let right = path_at(doc.blocks(), to);
    let mut siblings = doc.blocks();
    let mut start = 0;
    for (a, b) in left.iter().zip(&right) {
        if a.before != b.before {
            return children_at(siblings, start)
                .filter(|child| (a.before..=b.before).contains(&child.before))
                .collect();
        }
        if let gpdoc_core::ContentRef::Blocks(children) = a.node.content() {
            siblings = children;
            start = a.before + 1;
        }
    }
    left.last().copied().into_iter().collect()
}
