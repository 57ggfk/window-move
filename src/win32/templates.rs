use super::actions::move_window_rect;
use super::{capture_position, enumerate_screens, enumerate_windows, is_current, window_placement};
use crate::model::{Rect, WindowPlacement, WindowState, WindowTarget};
use crate::templates::{
    plan_arrange, plan_single, select_arrange_windows, LayoutTemplate, TemplatesError, UndoBatch,
};
use std::io;

fn template_error(error: TemplatesError) -> io::Error {
    io::Error::other(match error {
        TemplatesError::ScreenTooSmall => "目标屏幕可用区域过小",
        TemplatesError::WindowNotNormal => "请先还原窗口后再应用模板",
        TemplatesError::TooFewWindows => "当前屏幕没有足够的可排列普通窗口",
    })
}

/// Apply a template to real windows after re-verifying identity and screen state.
/// All target windows are checked before the first `SetWindowPos`; a failed
/// precheck leaves every window untouched.
pub(crate) fn apply_template(
    template: LayoutTemplate,
    target: WindowTarget,
    selected_hwnd: Option<usize>,
    pointer_screen: Option<usize>,
) -> io::Result<(UndoBatch, usize)> {
    let screens = enumerate_screens()?;
    let current = window_placement(target.hwnd).filter(|_| is_current(target));
    let Some(current) = current else {
        return Err(io::Error::other("目标窗口已失效"));
    };
    let selected_screen = screens
        .iter()
        .position(|screen| screen.monitor == current.monitor);
    let screen_index = crate::templates::target_screen_index(
        &screens,
        pointer_screen.filter(|&index| index < screens.len()),
        selected_screen,
    )
    .ok_or_else(|| io::Error::other("目标屏幕已断开、发生变化或鼠标不在任何屏幕上"))?;
    let screen = screens[screen_index].clone();

    let (targets, planned): (Vec<(WindowTarget, WindowPlacement)>, Vec<Rect>) = if template
        .is_arrangement()
    {
        let windows = enumerate_windows(0, &screens);
        let indices = select_arrange_windows(&windows, &screens, screen_index, selected_hwnd);
        if indices.len() < 2 {
            return Err(io::Error::other("当前屏幕没有足够的可排列普通窗口"));
        }
        let mut entries = Vec::with_capacity(indices.len());
        let mut originals = Vec::with_capacity(indices.len());
        for index in indices {
            let win_target = windows[index].target();
            let placement = window_placement(win_target.hwnd).filter(|_| is_current(win_target));
            let Some(placement) = placement else {
                return Err(io::Error::other("排列目标中有窗口已失效，已取消"));
            };
            if placement.state != WindowState::Normal {
                return Err(io::Error::other("排列目标中有窗口状态已改变，已取消"));
            }
            entries.push((win_target, placement));
            originals.push(placement.rect);
        }
        let planned =
            plan_arrange(template, &screen, entries.len(), &originals).map_err(template_error)?;
        (entries, planned)
    } else {
        if current.state != WindowState::Normal {
            return Err(io::Error::other("请先还原窗口后再应用模板"));
        }
        let planned = plan_single(template, &screen, current).map_err(template_error)?;
        (vec![(target, current)], vec![planned])
    };

    let mut before = Vec::with_capacity(targets.len());
    for &(win_target, _) in &targets {
        before.push((win_target, capture_position(win_target, &screens)?));
    }

    for ((win_target, _), rect) in targets.iter().zip(planned.iter()) {
        if !is_current(*win_target) {
            return Err(io::Error::other("目标窗口已失效，已停止排列"));
        }
        let after = move_window_rect(win_target.hwnd, *rect)?;
        if after.monitor != screen.monitor
            || after.rect != *rect
            || after.state != WindowState::Normal
        {
            return Err(io::Error::other("设置窗口位置后校验失败"));
        }
    }
    Ok((UndoBatch { entries: before }, screen_index))
}
