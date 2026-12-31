#![allow(non_upper_case_globals)]

use crate::app::a11y::{A11yNode, A11yRole, A11yTree, HIDE_DRAG_THUMBNAIL};
use std::sync::{Arc, LazyLock, RwLock};
use windows::core::implement;
use windows::core::{Error, IUnknown, Result, HRESULT};
use windows::Win32::Foundation::{E_NOINTERFACE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::UiaAppendRuntimeId;
use windows::Win32::UI::Accessibility::{
    ExpandCollapseState, ExpandCollapseState_Collapsed, ExpandCollapseState_Expanded,
    IExpandCollapseProvider, IExpandCollapseProvider_Impl, IRangeValueProvider,
    IRangeValueProvider_Impl, IRawElementProviderFragment, IRawElementProviderFragmentRoot,
    IRawElementProviderFragmentRoot_Impl, IRawElementProviderFragment_Impl,
    IRawElementProviderSimple, IRawElementProviderSimple_Impl, ISelectionItemProvider,
    ISelectionItemProvider_Impl, IToggleProvider, IToggleProvider_Impl, NavigateDirection,
    NavigateDirection_FirstChild, NavigateDirection_LastChild, NavigateDirection_NextSibling,
    NavigateDirection_Parent, NavigateDirection_PreviousSibling, ProviderOptions,
    ProviderOptions_ServerSideProvider, StructureChangeType_ChildrenInvalidated, ToggleState,
    ToggleState_Off, ToggleState_On, UIA_AutomationIdPropertyId, UIA_ButtonControlTypeId,
    UIA_CheckBoxControlTypeId, UIA_ComboBoxControlTypeId, UIA_ControlTypePropertyId,
    UIA_EditControlTypeId, UIA_ExpandCollapseExpandCollapseStatePropertyId,
    UIA_ExpandCollapsePatternId, UIA_GroupControlTypeId, UIA_HasKeyboardFocusPropertyId,
    UIA_IsContentElementPropertyId, UIA_IsControlElementPropertyId, UIA_IsEnabledPropertyId,
    UIA_IsExpandCollapsePatternAvailablePropertyId, UIA_IsKeyboardFocusablePropertyId,
    UIA_IsRangeValuePatternAvailablePropertyId, UIA_IsSelectionItemPatternAvailablePropertyId,
    UIA_IsTogglePatternAvailablePropertyId, UIA_ListControlTypeId, UIA_ListItemControlTypeId,
    UIA_MenuControlTypeId, UIA_MenuItemControlTypeId, UIA_NamePropertyId, UIA_PaneControlTypeId,
    UIA_RadioButtonControlTypeId, UIA_RangeValueMaximumPropertyId, UIA_RangeValueMinimumPropertyId,
    UIA_RangeValuePatternId, UIA_RangeValueValuePropertyId, UIA_SelectionItemPatternId,
    UIA_SliderControlTypeId, UIA_TabControlTypeId, UIA_TogglePatternId,
    UIA_ToggleToggleStatePropertyId, UiaRect, UiaRootObjectId,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::WM_GETOBJECT;
use windows_core::Interface;

const SUBCLASS_ID: usize = 0x574D_4131;

static DRAG_THUMBNAIL_TOGGLES: LazyLock<super::NativeEvents<()>> =
    LazyLock::new(super::NativeEvents::new);

pub(crate) fn drag_thumbnail_toggles() -> impl iced::futures::Stream<Item = ()> {
    DRAG_THUMBNAIL_TOGGLES.stream()
}

struct State {
    hwnd: usize,
    tree: RwLock<A11yTree>,
}

thread_local! {
    static STATE: std::cell::RefCell<Option<Arc<State>>> = const { std::cell::RefCell::new(None) };
}

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IRawElementProviderFragmentRoot,
    ISelectionItemProvider,
    IExpandCollapseProvider,
    IRangeValueProvider,
    IToggleProvider
)]
struct ProviderNode {
    state: Arc<State>,
    node: usize,
    root: bool,
}

impl ProviderNode {
    fn data(&self) -> Option<A11yNode> {
        self.state.tree.read().ok()?.get(self.node).cloned()
    }

    fn sibling(&self, direction: NavigateDirection) -> Option<usize> {
        let tree = self.state.tree.read().ok()?;
        let node = tree.get(self.node)?;
        let parent = node.parent?;
        let siblings = &tree.get(parent)?.children;
        let position = siblings.iter().position(|child| *child == self.node)?;
        match direction {
            NavigateDirection_NextSibling => siblings.get(position + 1).copied(),
            NavigateDirection_PreviousSibling => position
                .checked_sub(1)
                .and_then(|index| siblings.get(index).copied()),
            _ => None,
        }
    }

    fn child(&self, direction: NavigateDirection) -> Option<usize> {
        let tree = self.state.tree.read().ok()?;
        let children = &tree.get(self.node)?.children;
        match direction {
            NavigateDirection_FirstChild => children.first().copied(),
            NavigateDirection_LastChild => children.last().copied(),
            _ => None,
        }
    }
}

fn provider(state: &Arc<State>, node: usize, root: bool) -> IRawElementProviderFragment {
    ProviderNode {
        state: state.clone(),
        node,
        root,
    }
    .into()
}

fn no_element() -> Error {
    Error::from_hresult(E_NOINTERFACE)
}

fn control_type(role: A11yRole) -> i32 {
    match role {
        A11yRole::Pane => UIA_PaneControlTypeId.0,
        A11yRole::Tab => UIA_TabControlTypeId.0,
        A11yRole::RadioButton => UIA_RadioButtonControlTypeId.0,
        A11yRole::Edit => UIA_EditControlTypeId.0,
        A11yRole::ComboBox => UIA_ComboBoxControlTypeId.0,
        A11yRole::Group => UIA_GroupControlTypeId.0,
        A11yRole::List => UIA_ListControlTypeId.0,
        A11yRole::ListItem => UIA_ListItemControlTypeId.0,
        A11yRole::Button => UIA_ButtonControlTypeId.0,
        A11yRole::CheckBox => UIA_CheckBoxControlTypeId.0,
        A11yRole::Menu => UIA_MenuControlTypeId.0,
        A11yRole::MenuItem => UIA_MenuItemControlTypeId.0,
        A11yRole::Slider => UIA_SliderControlTypeId.0,
    }
}

fn runtime_id(node: usize, root: bool) -> Result<*mut SAFEARRAY> {
    let values: [i32; 2] = if root {
        [UiaAppendRuntimeId as i32, node as i32 + 1]
    } else {
        [node as i32 + 1, 0]
    };
    let count = if root { 2 } else { 1 };
    let array = unsafe { SafeArrayCreateVector(VT_I4, 0, count) };
    if array.is_null() {
        return Err(Error::from_hresult(HRESULT(0x8007000Eu32 as i32)));
    }
    for (index, value) in values.iter().take(count as usize).enumerate() {
        let mut index = index as i32;
        unsafe { SafeArrayPutElement(array, &mut index, value as *const i32 as *const _) }
            .map_err(|error| {
                let _ = unsafe { windows::Win32::System::Ole::SafeArrayDestroy(array) };
                error
            })?;
    }
    Ok(array)
}

impl IRawElementProviderSimple_Impl for ProviderNode_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }

    fn GetPatternProvider(
        &self,
        patternid: windows::Win32::UI::Accessibility::UIA_PATTERN_ID,
    ) -> Result<IUnknown> {
        let Some(node) = self.data() else {
            return Err(no_element());
        };
        if patternid == UIA_TogglePatternId && node.automation_id == HIDE_DRAG_THUMBNAIL {
            return provider(&self.state, self.node, self.root)
                .cast::<IToggleProvider>()
                .map(Into::into);
        }
        if patternid == UIA_SelectionItemPatternId
            && matches!(node.role, A11yRole::ListItem | A11yRole::RadioButton)
        {
            let simple: IRawElementProviderSimple = ProviderNode {
                state: self.state.clone(),
                node: self.node,
                root: self.root,
            }
            .into();
            return simple.cast::<ISelectionItemProvider>().map(Into::into);
        }
        if patternid == UIA_ExpandCollapsePatternId && node.expanded.is_some() {
            let simple: IRawElementProviderSimple = ProviderNode {
                state: self.state.clone(),
                node: self.node,
                root: self.root,
            }
            .into();
            return simple.cast::<IExpandCollapseProvider>().map(Into::into);
        }
        if patternid == UIA_RangeValuePatternId && node.value.is_some() {
            let simple: IRawElementProviderSimple = ProviderNode {
                state: self.state.clone(),
                node: self.node,
                root: self.root,
            }
            .into();
            return simple.cast::<IRangeValueProvider>().map(Into::into);
        }
        Err(no_element())
    }

    fn GetPropertyValue(
        &self,
        propertyid: windows::Win32::UI::Accessibility::UIA_PROPERTY_ID,
    ) -> Result<VARIANT> {
        let node = self.data().ok_or_else(no_element)?;
        Ok(match propertyid {
            UIA_AutomationIdPropertyId => node.automation_id.as_str().into(),
            UIA_NamePropertyId => node.name.as_str().into(),
            UIA_ControlTypePropertyId => control_type(node.role).into(),
            UIA_IsEnabledPropertyId => node.enabled.into(),
            UIA_HasKeyboardFocusPropertyId => node.focused.into(),
            UIA_IsKeyboardFocusablePropertyId => node.focusable.into(),
            UIA_IsControlElementPropertyId => true.into(),
            UIA_IsContentElementPropertyId => true.into(),
            UIA_ToggleToggleStatePropertyId if node.role == A11yRole::CheckBox => {
                if node.selected {
                    ToggleState_On.0.into()
                } else {
                    ToggleState_Off.0.into()
                }
            }
            UIA_ExpandCollapseExpandCollapseStatePropertyId => match node.expanded {
                Some(true) => ExpandCollapseState_Expanded.0.into(),
                Some(false) => ExpandCollapseState_Collapsed.0.into(),
                None => VARIANT::default(),
            },
            UIA_IsSelectionItemPatternAvailablePropertyId => {
                matches!(node.role, A11yRole::ListItem | A11yRole::RadioButton).into()
            }
            UIA_IsExpandCollapsePatternAvailablePropertyId => node.expanded.is_some().into(),
            UIA_IsRangeValuePatternAvailablePropertyId => node.value.is_some().into(),
            UIA_IsTogglePatternAvailablePropertyId => {
                (node.automation_id == HIDE_DRAG_THUMBNAIL).into()
            }
            UIA_RangeValueValuePropertyId => node
                .value
                .map_or_else(VARIANT::default, |value| f64::from(value).into()),
            UIA_RangeValueMinimumPropertyId => f64::from(node.minimum).into(),
            UIA_RangeValueMaximumPropertyId => f64::from(node.maximum).into(),
            _ => VARIANT::default(),
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        if !self.root {
            return Err(no_element());
        }
        unsafe {
            windows::Win32::UI::Accessibility::UiaHostProviderFromHwnd(HWND(self.state.hwnd as _))
        }
    }
}

impl IRawElementProviderFragment_Impl for ProviderNode_Impl {
    fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let target = match direction {
            NavigateDirection_Parent => self.data().and_then(|node| node.parent),
            NavigateDirection_FirstChild | NavigateDirection_LastChild => self.child(direction),
            NavigateDirection_NextSibling | NavigateDirection_PreviousSibling => {
                self.sibling(direction)
            }
            _ => None,
        };
        target
            .map(|node| provider(&self.state, node, false))
            .ok_or_else(no_element)
    }

    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        runtime_id(self.node, self.root)
    }

    fn BoundingRectangle(&self) -> Result<UiaRect> {
        let mut rect = crate::win32::ffi::RawRect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if unsafe { crate::win32::ffi::GetWindowRect(self.state.hwnd, &mut rect) } == 0 {
            return Err(Error::from_thread());
        }
        let rect = crate::win32::ffi::raw_to_rect(rect);
        Ok(UiaRect {
            left: rect.left as f64,
            top: rect.top as f64,
            width: rect.width() as f64,
            height: rect.height() as f64,
        })
    }

    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }

    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(provider(&self.state, 0, true).cast::<IRawElementProviderFragmentRoot>()?)
    }
}

impl IRawElementProviderFragmentRoot_Impl for ProviderNode_Impl {
    fn ElementProviderFromPoint(&self, _x: f64, _y: f64) -> Result<IRawElementProviderFragment> {
        Ok(provider(&self.state, 0, true))
    }

    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        let focused = self
            .state
            .tree
            .read()
            .ok()
            .and_then(|tree| tree.nodes.iter().position(|node| node.focused))
            .unwrap_or(0);
        Ok(provider(&self.state, focused, focused == 0))
    }
}

impl ISelectionItemProvider_Impl for ProviderNode_Impl {
    fn Select(&self) -> Result<()> {
        Ok(())
    }

    fn AddToSelection(&self) -> Result<()> {
        Ok(())
    }

    fn RemoveFromSelection(&self) -> Result<()> {
        Ok(())
    }

    fn IsSelected(&self) -> Result<windows::core::BOOL> {
        Ok(self
            .data()
            .map(|node| node.selected)
            .unwrap_or(false)
            .into())
    }

    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> {
        let parent = self.data().and_then(|node| node.parent).unwrap_or(0);
        provider(&self.state, parent, parent == 0).cast::<IRawElementProviderSimple>()
    }
}

impl IExpandCollapseProvider_Impl for ProviderNode_Impl {
    fn Expand(&self) -> Result<()> {
        Ok(())
    }

    fn Collapse(&self) -> Result<()> {
        Ok(())
    }

    fn ExpandCollapseState(&self) -> Result<ExpandCollapseState> {
        Ok(match self.data().and_then(|node| node.expanded) {
            Some(true) => ExpandCollapseState_Expanded,
            _ => ExpandCollapseState_Collapsed,
        })
    }
}

impl IToggleProvider_Impl for ProviderNode_Impl {
    fn Toggle(&self) -> Result<()> {
        // Providers can outlive a settings page. Recheck the current node before dispatch.
        let node = self.data().ok_or_else(no_element)?;
        if node.automation_id != HIDE_DRAG_THUMBNAIL || !node.enabled {
            return Err(no_element());
        }
        DRAG_THUMBNAIL_TOGGLES.send(());
        Ok(())
    }

    fn ToggleState(&self) -> Result<ToggleState> {
        let node = self
            .data()
            .filter(|node| node.automation_id == HIDE_DRAG_THUMBNAIL)
            .ok_or_else(no_element)?;
        Ok(if node.selected {
            ToggleState_On
        } else {
            ToggleState_Off
        })
    }
}

impl IRangeValueProvider_Impl for ProviderNode_Impl {
    fn SetValue(&self, _value: f64) -> Result<()> {
        // The slider is driven from the widget tree, not from UIA.
        Ok(())
    }

    fn Value(&self) -> Result<f64> {
        Ok(self
            .data()
            .and_then(|node| node.value)
            .map_or(0.0, f64::from))
    }

    fn IsReadOnly(&self) -> Result<windows::core::BOOL> {
        Ok(false.into())
    }

    fn Maximum(&self) -> Result<f64> {
        Ok(self.data().map_or(0.0, |node| f64::from(node.maximum)))
    }

    fn Minimum(&self) -> Result<f64> {
        Ok(self.data().map_or(0.0, |node| f64::from(node.minimum)))
    }

    fn LargeChange(&self) -> Result<f64> {
        Ok(10.0)
    }

    fn SmallChange(&self) -> Result<f64> {
        Ok(1.0)
    }
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_GETOBJECT && lparam.0 as i32 == UiaRootObjectId {
        let root = STATE.with(|state| {
            state
                .borrow()
                .as_ref()
                .map(|state| provider(state, 0, true))
                .and_then(|root| root.cast::<IRawElementProviderSimple>().ok())
        });
        if let Some(root) = root {
            return unsafe {
                windows::Win32::UI::Accessibility::UiaReturnRawElementProvider(
                    hwnd, wparam, lparam, &root,
                )
            };
        }
    }
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

pub(crate) fn attach(hwnd: usize) {
    if hwnd == 0 {
        return;
    }
    STATE.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.as_ref().is_some_and(|state| state.hwnd == hwnd) {
            return;
        }
        let state = Arc::new(State {
            hwnd,
            tree: RwLock::new(A11yTree::placeholder()),
        });
        *slot = Some(state);
    });
    unsafe {
        let _ = SetWindowSubclass(HWND(hwnd as _), Some(subclass_proc), SUBCLASS_ID, 0);
    }
}

pub(crate) fn publish(tree: A11yTree) {
    let root = STATE.with(|cell| {
        let slot = cell.borrow();
        let Some(state) = slot.as_ref() else {
            return None;
        };
        if let Ok(mut current) = state.tree.write() {
            *current = tree;
        }
        provider(state, 0, true)
            .cast::<IRawElementProviderSimple>()
            .ok()
    });
    let Some(root) = root else {
        return;
    };
    if unsafe { windows::Win32::UI::Accessibility::UiaClientsAreListening() }.as_bool() {
        unsafe {
            let _ = windows::Win32::UI::Accessibility::UiaRaiseStructureChangedEvent(
                &root,
                StructureChangeType_ChildrenInvalidated,
                std::ptr::null_mut(),
                0,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_thumbnail_toggle_reports_state_and_rejects_a_stale_provider() {
        use iced::futures::{FutureExt, StreamExt};
        let mut tree = A11yTree::placeholder();
        let node = &mut tree.nodes[0];
        node.role = A11yRole::CheckBox;
        node.automation_id = HIDE_DRAG_THUMBNAIL.into();
        node.selected = true;
        let state = Arc::new(State {
            hwnd: 0,
            tree: RwLock::new(tree),
        });
        let simple = provider(&state, 0, true)
            .cast::<IRawElementProviderSimple>()
            .unwrap();
        let toggle = unsafe { simple.GetPatternProvider(UIA_TogglePatternId) }
            .unwrap()
            .cast::<IToggleProvider>()
            .unwrap();
        let mut events = drag_thumbnail_toggles();
        assert_eq!(unsafe { toggle.ToggleState() }.unwrap(), ToggleState_On);
        unsafe { toggle.Toggle() }.unwrap();
        assert_eq!(events.next().now_or_never(), Some(Some(())));
        state.tree.write().unwrap().nodes[0].selected = false;
        assert_eq!(unsafe { toggle.ToggleState() }.unwrap(), ToggleState_Off);
        *state.tree.write().unwrap() = A11yTree::placeholder();
        assert!(unsafe { toggle.Toggle() }.is_err());
        assert!(events.next().now_or_never().is_none());
    }

    #[test]
    fn roles_use_uia_control_type_ids() {
        assert_eq!(
            control_type(A11yRole::RadioButton),
            UIA_RadioButtonControlTypeId.0
        );
        assert_eq!(
            control_type(A11yRole::ListItem),
            UIA_ListItemControlTypeId.0
        );
        assert_eq!(control_type(A11yRole::Menu), UIA_MenuControlTypeId.0);
        assert_eq!(
            control_type(A11yRole::MenuItem),
            UIA_MenuItemControlTypeId.0
        );
        assert_eq!(control_type(A11yRole::Pane), UIA_PaneControlTypeId.0);
    }
}
