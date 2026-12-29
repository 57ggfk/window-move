use super::{BatchSelection, MultiSelect};

fn span(rows: &[usize], first: usize, second: usize) -> Option<(usize, usize)> {
    let first_index = rows.iter().position(|&row| row == first)?;
    let second_index = rows.iter().position(|&row| row == second)?;
    Some(if first_index <= second_index {
        (first_index, second_index)
    } else {
        (second_index, first_index)
    })
}

/// Pure anchor/range state shared by Shift clicks and Shift+arrow navigation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RangeSelection {
    pub selected: MultiSelect,
    pub anchor: Option<usize>,
    pub endpoint: Option<usize>,
    /// Selection kept outside the active additive range.
    pub base: MultiSelect,
    pub additive: bool,
}

impl RangeSelection {
    pub fn valid_anchor(&self, rows: &[usize]) -> Option<usize> {
        self.anchor.filter(|anchor| rows.contains(anchor))
    }

    pub fn reset(&mut self, hwnd: usize, extended: bool) {
        self.selected.apply(
            hwnd,
            if extended {
                BatchSelection::Toggle
            } else {
                BatchSelection::Single
            },
        );
        self.anchor = Some(hwnd);
        self.endpoint = Some(hwnd);
        self.base = MultiSelect::default();
        self.additive = false;
    }

    pub fn set_range(&mut self, rows: &[usize], anchor: usize, endpoint: usize, additive: bool) {
        let Some((start, end)) = span(rows, anchor, endpoint) else {
            return;
        };
        let range = &rows[start..=end];
        if additive {
            if !self.additive || self.anchor != Some(anchor) {
                self.base = self.selected.clone();
            }
            let mut final_handles: Vec<usize> = self.base.handles().collect();
            final_handles.extend_from_slice(range);
            self.selected.set_range(&final_handles, false);
        } else {
            self.selected.set_range(range, false);
            self.base = MultiSelect::default();
        }
        self.anchor = Some(anchor);
        self.endpoint = Some(endpoint);
        self.additive = additive;
    }

    pub fn extend(&mut self, rows: &[usize], down: bool, additive: bool) -> Option<usize> {
        let anchor = self.valid_anchor(rows)?;
        let anchor_index = rows.iter().position(|&row| row == anchor)?;
        let current_index = self
            .endpoint
            .and_then(|endpoint| rows.iter().position(|&row| row == endpoint))
            .unwrap_or(anchor_index);
        let next_index = if down {
            (current_index + 1).min(rows.len() - 1)
        } else {
            current_index.saturating_sub(1)
        };
        let target = rows[next_index];
        self.set_range(rows, anchor, target, additive);
        Some(target)
    }

    pub fn drop_stale(&mut self, windows: &[crate::model::WindowInfo]) {
        self.selected.retains_existing(windows);
        self.base.retains_existing(windows);
        let valid: std::collections::BTreeSet<usize> = windows.iter().map(|win| win.hwnd).collect();
        self.anchor = self.anchor.filter(|hwnd| valid.contains(hwnd));
        self.endpoint = self.endpoint.filter(|hwnd| valid.contains(hwnd));
    }
}
