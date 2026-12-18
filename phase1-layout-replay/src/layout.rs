use crate::text::{contains, overflow, Block, FONT, U};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use taffy::prelude::*;

type Spec = (&'static str, i64, bool);
const KPI: [&[Spec]; 3] = [
    &[("sales/title", 32, false), ("sales/summary", 20, false)],
    &[
        ("revenue/label", 18, false),
        ("revenue/value", 40, false),
        ("revenue/won", 18, true),
        ("revenue/next", 18, true),
    ],
    &[
        ("pipeline/label", 18, false),
        ("pipeline/value", 40, false),
        ("pipeline/open", 18, true),
        ("pipeline/next", 18, true),
    ],
];
const COLUMNS: [&[Spec]; 3] = [
    &[("launch/title", 32, false)],
    &[
        ("pilot/heading", 24, false),
        ("pilot/summary", 19, false),
        ("pilot/first", 18, true),
        ("pilot/second", 18, true),
    ],
    &[
        ("national/heading", 24, false),
        ("national/summary", 19, false),
        ("national/first", 18, true),
        ("national/second", 18, true),
    ],
];

fn style(width: f32, gap: f32, direction: FlexDirection) -> Style {
    Style {
        size: Size {
            width: length(width),
            height: auto(),
        },
        flex_direction: direction,
        flex_shrink: 0.,
        align_items: AlignItems::START,
        gap: Size {
            width: length(gap),
            height: length(gap),
        },
        ..Default::default()
    }
}

pub fn resolve(state: &Value) -> Result<BTreeMap<String, Value>, Value> {
    let groups = match state["layout"].as_str() {
        Some("kpi") => KPI,
        Some("columns") => COLUMNS,
        _ => unreachable!(),
    };
    let face = rustybuzz::Face::from_slice(FONT, 0).unwrap();
    let mut t = TaffyTree::<usize>::new();
    t.disable_rounding();
    let mut blocks = vec![];
    let mut stacks = vec![];
    for (n, group) in groups.iter().enumerate() {
        let mut children = vec![];
        let w = if n == 0 { 864 } else { 416 };
        for &(k, pt, bullet) in *group {
            let b = Block::measure(
                &face,
                k,
                state["text"][k].as_str().unwrap(),
                pt,
                bullet,
                w * U,
            )?;
            let id = t
                .new_leaf_with_context(style(w as f32, 0., FlexDirection::Row), blocks.len())
                .unwrap();
            blocks.push((k, id, n, b));
            children.push(id);
        }
        stacks.push(
            t.new_with_children(
                style(
                    w as f32,
                    if n == 0 { 18. } else { 10. },
                    FlexDirection::Column,
                ),
                &children,
            )
            .unwrap(),
        );
    }
    let row = t
        .new_with_children(style(864., 32., FlexDirection::Row), &stacks[1..])
        .unwrap();
    let root = t
        .new_with_children(style(864., 18., FlexDirection::Column), &[stacks[0], row])
        .unwrap();
    t.compute_layout_with_measure(root, Size::MAX_CONTENT, |input, _, ctx, s| {
        taffy::compute_leaf_layout(
            input,
            s,
            |_, _| 0.,
            |known, _| {
                let (_, _, n, block) = &blocks[*ctx.unwrap()];
                Size {
                    width: known.width.unwrap_or(if *n == 0 { 864. } else { 416. }),
                    height: block.height() as f32 / U as f32,
                }
            },
        )
    })
    .unwrap();
    let loc = |id| t.layout(id).unwrap().location;
    let mut scene = BTreeMap::new();
    let mut frames = vec![];
    let mut deepest = (0, 0);
    let emu = |p: f32| (f64::from(p) * U as f64).round() as i64;
    for (k, id, n, block) in blocks {
        let s = loc(stacks[n]);
        let l = t.layout(id).unwrap();
        let x = 48. + s.x + l.location.x + if n == 0 { 0. } else { loc(row).x };
        let y = 36. + s.y + l.location.y + if n == 0 { 0. } else { loc(row).y };
        let rect = [
            emu(x),
            emu(y),
            emu(x + l.size.width),
            emu(y + l.size.height),
        ];
        if rect[3] > deepest.0 {
            deepest = (rect[3], n);
        }
        scene.insert(k.to_owned(), block.place(rect)?);
        frames.push((rect, n));
    }
    if deepest.0 > 504 * U {
        let path: Vec<_> = groups[0]
            .iter()
            .chain(groups[deepest.1].iter())
            .map(|s| s.0)
            .collect();
        return Err(overflow(
            path.last().unwrap(),
            "height",
            deepest.0 - 36 * U,
            468 * U,
            json!({"path":path,"scene":scene}),
        ));
    }
    for (i, &(rect, n)) in frames.iter().enumerate() {
        let [l, t, r, b] = rect;
        if !contains([48 * U, 36 * U, 912 * U, 504 * U], rect)
            || frames[..i].iter().any(|&([a, c, d, e], m)| {
                let gap = if n == 0 || m == 0 { 18 * U } else { 10 * U };
                !(a >= r + 32 * U || l >= d + 32 * U || c >= b + gap || t >= e + gap)
            })
        {
            return Err(
                json!({"ok":false,"code":"GeometryConflict","message":"Spacing or page bounds violated"}),
            );
        }
    }
    Ok(scene)
}
