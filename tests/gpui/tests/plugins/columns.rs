use super::*;
use gpdoc_core::Selection;
use gpdoc_plugin_columns::columns;
use gpui::{MouseButton, Pixels, Point, point, px};
use std::{cell::Cell, rc::Rc};

fn para(text: &str) -> Node {
    Node::textblock("paragraph", text)
}

fn group(tracks: Vec<Vec<Node>>) -> Node {
    Node::container(
        "columns",
        tracks
            .into_iter()
            .map(|blocks| {
                Node::container("column", blocks)
                    .with_attrs(Attrs::from([("weight".into(), 10_000.into())]))
            })
            .collect(),
    )
}

fn bounds(cx: &mut VisualTestContext, view: &Entity<EditorView>, before: usize) -> Bounds<Pixels> {
    cx.update(|window, cx| view.update(cx, |v, _| v.child_bounds(DocPos(before), window).unwrap()))
}

fn drag(
    cx: &mut VisualTestContext,
    view: &Entity<EditorView>,
    source: usize,
    to: Point<Pixels>,
    marker: &Cell<Option<Bounds<Pixels>>>,
) -> Bounds<Pixels> {
    hover_block(cx, view, source, false);
    let start = cx.debug_bounds("gpdoc-drag-handle").unwrap().center();
    cx.simulate_mouse_move(start, None, Default::default());
    cx.simulate_mouse_down(start, MouseButton::Left, Default::default());
    cx.simulate_mouse_move(
        point(start.x + px(8.), start.y),
        MouseButton::Left,
        Default::default(),
    );
    marker.set(None);
    cx.simulate_mouse_move(to, MouseButton::Left, Default::default());
    cx.run_until_parked();
    let line = marker.get().expect("the drag has an accepted destination");
    cx.simulate_mouse_up(to, MouseButton::Left, Default::default());
    cx.run_until_parked();
    line
}

fn drag_config(gutter: f32) -> (EditorConfig, Rc<Cell<Option<Bounds<Pixels>>>>) {
    let marker = Rc::new(Cell::new(None));
    let config = EditorConfig::builder()
        .plugin(paragraph())
        .plugin(gpdoc_plugin_image::image())
        .plugin(gpdoc_plugin_drag_handle::drag_handle().gutter_width(px(gutter)))
        .plugin(columns())
        .plugin(gpdoc_plugin_drop_cursor::drop_cursor().with_view({
            let marker = marker.clone();
            move |bounds, _, _| marker.set(Some(bounds))
        }))
        .build()
        .unwrap();
    (config, marker)
}

#[test]
fn only_blocks_inside_columns_show_a_grip() {
    let painted = Rc::new(Cell::new(None));
    let config = EditorConfig::builder()
        .plugin(paragraph())
        .plugin(columns())
        .plugin(gpdoc_plugin_drag_handle::drag_handle().with_view({
            let painted = painted.clone();
            move |slot, _, _| {
                let painted = painted.clone();
                gpui::canvas(
                    |_, _, _| (),
                    move |_, _, _, _| painted.set(Some(slot.before)),
                )
            }
        }))
        .build()
        .unwrap();
    let mut app = TestAppContext::single();
    let (view, cx) = open_editor(
        &mut app,
        &config,
        DocumentSource::Blocks(vec![group(vec![vec![para("A")], vec![para("B")]])]),
    );
    for before in [2, 7] {
        hover_block(cx, &view, before, false);
        assert_eq!(painted.get(), Some(DocPos(before)));
        let grip = cx.debug_bounds("gpdoc-drag-handle").unwrap();
        cx.simulate_mouse_move(grip.center(), None, Default::default());
        cx.simulate_mouse_down(grip.center(), MouseButton::Left, Default::default());
        cx.simulate_mouse_up(grip.center(), MouseButton::Left, Default::default());
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).editor().selection(),
                Selection::Node {
                    before: DocPos(before)
                }
            )
        });
        let row = bounds(cx, &view, 0);
        cx.simulate_mouse_move(
            point(row.center().x, row.top() + px(1.)),
            None,
            Default::default(),
        );
        cx.run_until_parked();
        painted.set(None);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert_eq!(painted.get(), None);
    }
}

#[test]
fn drag_beside_append_and_lift_the_last_block_then_undo() {
    let (config, marker) = drag_config(20.);
    let a = para("A");
    let image = config
        .schema()
        .bind_node(&Node::leaf(
            "image",
            Attrs::from([
                ("alt".into(), "Session plan".into()),
                ("src".into(), "session-plan.png".into()),
                ("width".into(), 80.into()),
                ("height".into(), 24.into()),
            ]),
        ))
        .unwrap();
    let b = para("B");
    let mut app = TestAppContext::single();
    let (view, cx) = open_editor(
        &mut app,
        &config,
        DocumentSource::Blocks(vec![a.clone(), image.clone(), b.clone()]),
    );
    let read = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| view.read(cx).editor().document().blocks().to_vec())
    };
    let rect = bounds(cx, &view, 0);
    let line = drag(
        cx,
        &view,
        3,
        point(rect.right() - px(3.), rect.center().y),
        &marker,
    );
    assert!(line.size.height > line.size.width);
    assert_eq!(
        read(cx),
        [group(vec![vec![a.clone()], vec![image.clone()]]), b.clone()]
    );
    let left = bounds(cx, &view, 2);
    let right = bounds(cx, &view, 7);
    assert!(left.right() <= right.left());
    let line = drag(
        cx,
        &view,
        10,
        point(left.center().x, left.bottom() - px(1.)),
        &marker,
    );
    assert_eq!(line.size.width, left.size.width);
    let layout = group(vec![vec![a.clone(), b.clone()], vec![image.clone()]]);
    assert_eq!(read(cx), [layout.clone()]);
    hover_block(cx, &view, 10, false);
    let handle = cx.debug_bounds("gpdoc-drag-handle").unwrap();
    let right = bounds(cx, &view, 10);
    assert!(handle.left() >= left.right() && handle.right() <= right.left() + px(1.));
    let row = bounds(cx, &view, 0);
    let exit = drag(
        cx,
        &view,
        10,
        point(row.center().x, row.bottom() - px(1.)),
        &marker,
    );
    assert_eq!(exit.left(), left.left());
    assert_eq!(exit.right(), row.right());
    assert_eq!(read(cx), [a, b, image]);
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(read(cx), [layout]);
}

#[test]
fn range_dropped_on_left_preserves_order_and_backward_selection() {
    let (config, marker) = drag_config(20.);
    let [a, b, c] = ["A", "B", "C"].map(para);
    let mut app = TestAppContext::single();
    let (view, cx) = open_editor(
        &mut app,
        &config,
        DocumentSource::Blocks(vec![a.clone(), b.clone(), c.clone()]),
    );
    cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            v.select_document(
                Selection::NodeRange {
                    anchor: DocPos(6),
                    head: DocPos(0),
                },
                window,
                cx,
            )
            .unwrap()
        })
    });
    let rect = bounds(cx, &view, 6);
    drag(
        cx,
        &view,
        3,
        point(rect.left() + px(20.), rect.center().y),
        &marker,
    );
    cx.update(|_, cx| {
        let editor = view.read(cx).editor();
        assert_eq!(
            editor.document().blocks(),
            [group(vec![vec![a, b], vec![c]])]
        );
        assert_eq!(
            editor.selection(),
            Selection::NodeRange {
                anchor: DocPos(8),
                head: DocPos(2)
            }
        );
    });
}

#[test]
fn insert_between_columns_then_append_in_blank_space() {
    let (config, marker) = drag_config(20.);
    let [a, b, c, d, e] = ["A", "B", "C", "D", "E"].map(para);
    let mut app = TestAppContext::single();
    let (view, cx) = open_editor(
        &mut app,
        &config,
        DocumentSource::Blocks(vec![
            group(vec![vec![a.clone(), b.clone()], vec![c.clone()]]),
            d.clone(),
            e.clone(),
        ]),
    );
    let track = bounds(cx, &view, 1);
    let row_size = group(vec![vec![a.clone(), b.clone()], vec![c.clone()]]).size();
    drag(
        cx,
        &view,
        row_size,
        point(track.right() - px(1.), track.center().y),
        &marker,
    );
    let three = group(vec![
        vec![a.clone(), b.clone()],
        vec![d.clone()],
        vec![c.clone()],
    ]);
    cx.update(|_, cx| {
        assert_eq!(
            view.read(cx).editor().document().blocks(),
            [three.clone(), e.clone()]
        )
    });
    let middle_pos = 1 + three.child(0).size();
    let middle = bounds(cx, &view, middle_pos);
    let text = bounds(cx, &view, middle_pos + 1);
    assert!(text.bottom() < middle.bottom());
    drag(
        cx,
        &view,
        three.size(),
        point(middle.center().x, (text.bottom() + middle.bottom()) / 2.),
        &marker,
    );
    let layout = group(vec![
        vec![a.clone(), b.clone()],
        vec![d.clone(), e.clone()],
        vec![c.clone()],
    ]);
    cx.update(|_, cx| assert_eq!(view.read(cx).editor().document().blocks(), [layout.clone()]));
    let last = 2 + layout.child(0).size() + layout.child(1).size();
    let row = bounds(cx, &view, 0);
    drag(
        cx,
        &view,
        last,
        point(row.center().x, row.top() + px(1.)),
        &marker,
    );
    cx.update(|_, cx| {
        assert_eq!(
            view.read(cx).editor().document().blocks(),
            [c, group(vec![vec![a, b], vec![d, e]])]
        )
    });
}

#[test]
fn dragging_a_divider_resizes_only_its_neighbors_and_undo_restores_their_widths() {
    let (config, _) = drag_config(20.);
    let layout = group(vec![vec![para("A")], vec![para("B")], vec![para("C")]]);
    let mut app = TestAppContext::single();
    let (view, cx) = open_editor(
        &mut app,
        &config,
        DocumentSource::Blocks(vec![layout.clone()]),
    );
    let tracks = |cx: &mut VisualTestContext| [1, 6, 11].map(|at| bounds(cx, &view, at));
    let original = tracks(cx);
    let start = point(original[0].right() - px(2.), original[0].center().y);
    let end = point(start.x + px(35.), start.y);
    cx.simulate_mouse_move(start, None, Default::default());
    cx.simulate_mouse_down(start, MouseButton::Left, Default::default());
    cx.simulate_mouse_move(end, MouseButton::Left, Default::default());
    cx.simulate_mouse_up(end, MouseButton::Left, Default::default());
    cx.run_until_parked();
    let resized = tracks(cx);
    assert!((resized[0].size.width - original[0].size.width - px(35.)).abs() <= px(1.));
    assert!((resized[1].size.width - original[1].size.width + px(35.)).abs() <= px(1.));
    assert_eq!(resized[2], original[2]);
    let json = cx.update(|_, cx| view.read(cx).editor().document().to_json().unwrap());
    let mut reopened_app = TestAppContext::single();
    let (reopened, other) = open_editor(&mut reopened_app, &config, DocumentSource::Json(&json));
    assert_eq!(bounds(other, &reopened, 1), resized[0]);
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(tracks(cx), original);
    cx.update(|_, cx| assert_eq!(view.read(cx).editor().document().blocks(), [layout]));
}

#[test]
fn composed_divider_resizes_the_editable_columns() {
    use gpdoc_plugin_columns::column_layout;
    use gpui::{div, prelude::*};

    let config = EditorConfig::builder()
        .plugin(paragraph())
        .plugin(columns().with_view(|| {
            column_layout(|track, _, _| {
                track
                    .content(div().py(px(4.)))
                    .divider(div().debug_selector(|| "custom-column-divider".into()))
            })
        }))
        .build()
        .unwrap();
    let mut app = TestAppContext::single();
    let (view, cx) = open_editor(
        &mut app,
        &config,
        DocumentSource::Blocks(vec![group(vec![vec![para("A")], vec![para("B")]])]),
    );

    let left = bounds(cx, &view, 1);
    let divider = cx.debug_bounds("custom-column-divider").unwrap();
    assert_eq!(divider.right(), left.right());
    assert_eq!(bounds(cx, &view, 2).top(), left.top() + px(4.));
    let start = divider.center();
    let end = point(start.x + px(30.), start.y);
    cx.simulate_mouse_down(start, MouseButton::Left, Default::default());
    cx.simulate_mouse_move(end, MouseButton::Left, Default::default());
    cx.simulate_mouse_up(end, MouseButton::Left, Default::default());
    cx.run_until_parked();
    assert!((bounds(cx, &view, 1).right() - left.right() - px(30.)).abs() <= px(1.));
}

#[test]
fn drop_at_an_inner_blocks_visible_left_edge_creates_a_sibling_column() {
    let (config, marker) = drag_config(32.);
    let [a, b, c] = ["A", "B", "C"].map(para);
    let layout = group(vec![vec![a.clone()], vec![b.clone()]]);
    let mut app = TestAppContext::single();
    let (view, cx) = open_editor(
        &mut app,
        &config,
        DocumentSource::Blocks(vec![layout.clone(), c.clone()]),
    );
    let right = bounds(cx, &view, 7);
    let track = bounds(cx, &view, 6);
    hover_block(cx, &view, 7, false);
    let grip = cx.debug_bounds("gpdoc-drag-handle").unwrap();
    assert_eq!(grip.size.width, px(32.));
    assert_eq!(grip.right(), right.left());
    let line = drag(
        cx,
        &view,
        layout.size(),
        point(right.left() + px(2.), right.center().y),
        &marker,
    );
    assert_eq!(line.left(), track.left());
    assert_eq!(line.size.height, track.size.height);
    cx.update(|_, cx| {
        assert_eq!(
            view.read(cx).editor().document().blocks(),
            [group(vec![vec![a], vec![c], vec![b]])]
        )
    });
}
