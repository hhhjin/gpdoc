//! A paint-only copy of measured blocks for transient overlays.
use super::*;
use gpui::canvas;

#[derive(Clone)]
struct PreviewRoot {
    part: Part,
    anchor: DocPos,
    origin: Point<Pixels>,
}

// Ordinary containers can lay out just the selected branch. Structural renderers
// own their children's placement (for example grid tracks), so keep those intact.
fn retain_range(part: &mut Part, range: &Range<DocPos>) -> Option<DocPos> {
    let Part::View(wrapper, children) = part else {
        return None;
    };
    let before = wrapper.slot.before;
    if before >= range.end || wrapper.end <= range.start.0 {
        return None;
    }
    if before >= range.start || wrapper.layout.is_some() {
        return Some(before);
    }
    let mut first = None;
    children.retain_mut(|child| {
        let anchor = retain_range(child, range);
        first = first.or(anchor);
        anchor.is_some()
    });
    first
}

/// A block range in its original layout, including its wrappers and node views.
pub struct BlockPreview {
    view: Entity<EditorView>,
    revision: u64,
    range: Range<DocPos>,
    block_count: usize,
    bounds: Bounds<Pixels>,
    document_width: Pixels,
    roots: Vec<PreviewRoot>,
    source: Rc<TextSource>,
    images: Rc<images::Images>,
}

impl BlockPreview {
    /// Capture consecutive measured siblings in the current document.
    pub fn new(entity: &Entity<EditorView>, range: Range<DocPos>, cx: &App) -> Option<Self> {
        let view = entity.read(cx);
        let layout = view.layout.as_ref()?;
        let doc = view.editor().document();
        let mut bounds = layout.child_bounds(range.start)?;
        let mut at = range.start;
        let mut block_count = 0;
        while at < range.end {
            bounds = bounds.union(&layout.child_bounds(at)?);
            at.0 += doc.node_at(at)?.size();
            block_count += 1;
        }
        if at != range.end || range.is_empty() {
            return None;
        }
        // Keep the enclosing layout for nested items so list markers, grid tracks
        // and inherited typography are positioned exactly as in the editor.
        let roots = Part::document(&view.buffer, &view.block_views)
            .into_iter()
            .filter_map(|mut part| {
                let anchor = retain_range(&mut part, &range)?;
                Some(PreviewRoot {
                    anchor,
                    origin: layout.child_bounds(anchor)?.origin,
                    part,
                })
            })
            .collect();
        Some(Self {
            view: entity.clone(),
            revision: view.editor().revision(),
            range,
            block_count,
            bounds,
            document_width: layout.bounds.size.width,
            roots,
            source: Rc::new(TextSource::read(&view.buffer)),
            // All text sections in a frame share its resolved image set. A drag
            // starts during input dispatch, outside GPUI's asset-loading context.
            images: layout
                .sections
                .first()
                .map(|section| section.typography.images.clone())
                .unwrap_or_default(),
        })
    }

    /// Document boundaries of the captured sibling blocks.
    pub fn range(&self) -> Range<DocPos> {
        self.range.clone()
    }

    /// Number of sibling blocks in the captured range.
    pub fn block_count(&self) -> usize {
        self.block_count
    }

    /// The captured range in window coordinates at the start of the drag.
    pub fn bounds(&self) -> Bounds<Pixels> {
        self.bounds
    }

    /// Draw the copy at its measured size.
    pub fn render(&self, cx: &App) -> AnyElement {
        if self.view.read(cx).editor().revision() != self.revision {
            return div().into_any_element();
        }
        let builder = Rc::new(Builder {
            view: self.view.clone(),
            source: self.source.clone(),
            images: self.images.clone(),
            frame: Default::default(),
        });
        let bounds = self.bounds;
        let width = self.document_width;
        let roots = self.roots.clone();
        canvas(
            move |destination, window, cx| {
                let delta = destination.origin - bounds.origin;
                let clip = destination.intersect(&window.content_mask().bounds);
                // Wrapper controls may install their own hitboxes. Give these an
                // empty clip during prepaint so the real drop targets receive input.
                window.with_content_mask(Some(ContentMask::default()), |window| {
                    let mut elements = Vec::new();
                    for root in roots {
                        builder.frame.borrow_mut().preview_anchor = Some((root.anchor, None));
                        let mut element = builder.element(root.part, window, cx);
                        let id = element.request_layout(window, cx);
                        let mut column = Style {
                            display: gpui::Display::Flex,
                            flex_direction: gpui::FlexDirection::Column,
                            ..Default::default()
                        };
                        column.size.width = width.into();
                        let parent = window.request_layout(column, [id], cx);
                        window.compute_layout(
                            parent,
                            size(AvailableSpace::Definite(width), AvailableSpace::MaxContent),
                            cx,
                        );
                        // The original origin already includes any margins on this block.
                        let anchor = builder
                            .frame
                            .borrow()
                            .preview_anchor
                            .and_then(|(_, id)| id)
                            .unwrap_or(id);
                        let inset = window.layout_bounds(anchor).origin - window.element_offset();
                        element.prepaint_at(root.origin + delta - inset, window, cx);
                        elements.push(element);
                    }
                    let layout = builder.frame.borrow_mut().take_layout(destination);
                    elements.extend(crate::node_view::prepaint_controls(
                        &builder.view,
                        &layout,
                        clip,
                        window,
                        cx,
                    ));
                    elements
                })
            },
            move |destination, elements, window, cx| {
                window.with_content_mask(
                    Some(ContentMask {
                        bounds: destination,
                    }),
                    |window| {
                        for mut element in elements {
                            element.paint(window, cx);
                        }
                    },
                );
            },
        )
        .w(bounds.size.width)
        .h(bounds.size.height)
        .into_any_element()
    }
}
