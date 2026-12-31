use super::{work_area, ArrangeSize, LayoutTemplate, Rect, Screen, TemplatesError};

/// The largest minimum in a column/row reserves space for every member.
/// Share the rest evenly. Leave integer remainders along the outside edge.
fn tracks(start: i32, length: i32, minimum: &[i32]) -> Result<Vec<(i32, i32)>, TemplatesError> {
    let excess = minimum.iter().map(|&n| i64::from(n)).sum::<i64>() - i64::from(length);
    if excess > 0 {
        return overlapping_tracks(start, minimum, excess);
    }
    let mut sorted = minimum.to_vec();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    let mut spare = length;
    let mut share = 0;
    for (index, &required) in sorted.iter().enumerate() {
        share = spare / (minimum.len() - index) as i32;
        if required <= share {
            break;
        }
        spare -= required;
    }
    let mut cursor = start;
    Ok(minimum
        .iter()
        .map(|&min| {
            let width = min.max(share);
            let position = cursor;
            cursor += width;
            (position, width)
        })
        .collect())
}

/// A shared edge may consume less than half of either neighbor. This keeps
/// the center of each cell exposed regardless of the participants' Z order.
fn overlapping_tracks(
    start: i32,
    minimum: &[i32],
    excess: i64,
) -> Result<Vec<(i32, i32)>, TemplatesError> {
    let capacity = |pair: &[i32]| i64::from((pair[0].min(pair[1]) - 1) / 2);
    let total: i64 = minimum.windows(2).map(capacity).sum();
    if total < excess {
        return Err(TemplatesError::ScreenTooSmall);
    }
    let mut tracks = vec![(start, minimum[0])];
    let mut cursor = start;
    let mut remainder = 0;
    for pair in minimum.windows(2) {
        remainder += capacity(pair) * excess;
        let overlap = remainder / total;
        remainder %= total;
        cursor += pair[0] - overlap as i32;
        tracks.push((cursor, pair[1]));
    }
    Ok(tracks)
}

/// The front window is offset furthest. All windows behind it expose
/// at least one strip, even when they originally filled the work area.
fn cascade(area: Rect, dpi: u32, sizes: &[ArrangeSize]) -> Result<Vec<Rect>, TemplatesError> {
    let mut step = (32 * dpi.max(96) / 96) as i32;
    for (depth, size) in sizes.iter().rev().enumerate().skip(1) {
        let room = (area.width() - size.min.0).min(area.height() - size.min.1);
        step = step.min(room / depth as i32);
    }
    if step < 1 {
        return Err(TemplatesError::ScreenTooSmall);
    }
    Ok(sizes
        .iter()
        .enumerate()
        .map(|(index, size)| {
            let offset = (sizes.len() - 1 - index) as i32 * step;
            let left = area.left + offset;
            let top = area.top + offset;
            let width = size
                .normal
                .width()
                .clamp(size.min.0, size.max.0)
                .min(area.right - left);
            let height = size
                .normal
                .height()
                .clamp(size.min.1, size.max.1)
                .min(area.bottom - top);
            Rect {
                left,
                top,
                right: left + width,
                bottom: top + height,
            }
        })
        .collect())
}

pub(super) fn arrange_rects(
    template: LayoutTemplate,
    screen: &Screen,
    sizes: &[ArrangeSize],
) -> Result<Vec<Rect>, TemplatesError> {
    let count = sizes.len();
    if count < 2 || !template.is_arrangement() {
        return Err(TemplatesError::TooFewWindows);
    }
    let area = work_area(screen);
    if sizes.iter().any(|s| {
        s.min.0 < 1
            || s.min.1 < 1
            || s.min.0 > s.max.0.min(area.width())
            || s.min.1 > s.max.1.min(area.height())
    }) {
        return Err(TemplatesError::ScreenTooSmall);
    }
    let short = count.isqrt();
    let long = count.div_ceil(short);
    let (columns, rows) = match template {
        LayoutTemplate::Cascade => return cascade(area, screen.dpi, sizes),
        LayoutTemplate::Stack => (short, long),
        LayoutTemplate::Tile => (long, short),
        LayoutTemplate::TileHorizontal => (1, count),
        LayoutTemplate::TileVertical => (count, 1),
        _ => unreachable!(),
    };
    let cell = |index| {
        if template == LayoutTemplate::Stack {
            (index / rows, index % rows)
        } else {
            (index % columns, index / columns)
        }
    };
    let mut widths = vec![0; columns];
    let mut heights = vec![0; rows];
    for (index, size) in sizes.iter().enumerate() {
        let (column, row) = cell(index);
        widths[column] = widths[column].max(size.min.0);
        heights[row] = heights[row].max(size.min.1);
    }
    let columns = tracks(area.left, area.width(), &widths)?;
    let rows = tracks(area.top, area.height(), &heights)?;
    Ok(sizes
        .iter()
        .enumerate()
        .map(|(index, size)| {
            let (column, row) = cell(index);
            let (x, cell_width) = columns[column];
            let (y, cell_height) = rows[row];
            let width = cell_width.min(size.max.0);
            let height = cell_height.min(size.max.1);
            let left = x + (cell_width - width) / 2;
            let top = y + (cell_height - height) / 2;
            Rect {
                left,
                top,
                right: left + width,
                bottom: top + height,
            }
        })
        .collect())
}
