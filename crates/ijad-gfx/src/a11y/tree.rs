//! Cross-platform AccessKit (`accesskit 0.25`) accessibility tree builder and
//! non-blocking action dispatch queue (`AGENTS.md` Section 8, `P0-08`).

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use accesskit::{
    Action, ActionHandler, ActionRequest, ActivationHandler, Node, NodeId, Rect as A11yRect, Role,
    TreeId, TreeInfo, TreeUpdate,
};
use ijad_core::{DpiScale, RectDip};

/// Default root [`NodeId`] used by ItsJustADock overlay windows.
pub const ROOT_NODE_ID: NodeId = NodeId(1);

/// High-level accessibility node specification mapped into an `accesskit::Node`.
#[derive(Debug, Clone, PartialEq)]
pub struct A11yNodeSpec {
    /// Stable node identifier within the window's accessibility tree.
    pub id: NodeId,
    /// ARIA / UI Automation role (e.g., `Role::Window`, `Role::Toolbar`, `Role::Button`).
    pub role: Role,
    /// Localized accessible label (from Project Fluent `.ftl`, never hardcoded in UI).
    pub label: String,
    /// Optional secondary accessible description.
    pub description: Option<String>,
    /// Bounding rectangle in window-local DIPs.
    pub bounds_dip: RectDip,
    /// Supported assistive technology actions (e.g., `Click`, `Focus`, `ShowContextMenu`).
    pub actions: Vec<Action>,
    /// Ordered child node IDs.
    pub children: Vec<NodeId>,
    /// Optional selection state (`Some(true)` / `Some(false)` for selectable items).
    pub selected: Option<bool>,
    /// Whether this node is hidden from assistive technologies.
    pub hidden: bool,
}

impl A11yNodeSpec {
    /// Creates a new interactive or structural accessibility node specification.
    #[must_use]
    pub fn new(id: NodeId, role: Role, label: impl Into<String>, bounds_dip: RectDip) -> Self {
        Self {
            id,
            role,
            label: label.into(),
            description: None,
            bounds_dip,
            actions: Vec::new(),
            children: Vec::new(),
            selected: None,
            hidden: false,
        }
    }

    /// Attaches a secondary description.
    #[must_use]
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Adds a supported [`Action`].
    #[must_use]
    pub fn with_action(mut self, action: Action) -> Self {
        if !self.actions.contains(&action) {
            self.actions.push(action);
        }
        self
    }

    /// Sets ordered child node IDs.
    #[must_use]
    pub fn with_children(mut self, children: impl Into<Vec<NodeId>>) -> Self {
        self.children = children.into();
        self
    }

    /// Sets selection state.
    #[must_use]
    pub fn with_selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    /// Marks the node hidden from assistive technologies.
    #[must_use]
    pub fn with_hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }

    /// Converts this specification into an [`accesskit::Node`] with physical
    /// pixel bounds scaled by `dpi`.
    #[must_use]
    pub fn to_accesskit_node(&self, dpi: DpiScale) -> Node {
        let mut node = Node::new(self.role);
        if !self.label.is_empty() {
            node.set_label(self.label.clone());
        }
        if let Some(desc) = &self.description
            && !desc.is_empty()
        {
            node.set_description(desc.clone());
        }
        node.set_bounds(dip_rect_to_a11y_rect(self.bounds_dip, dpi));
        for &action in &self.actions {
            node.add_action(action);
        }
        if !self.children.is_empty() {
            node.set_children(self.children.clone());
        }
        if let Some(selected) = self.selected {
            node.set_selected(selected);
        }
        if self.hidden {
            node.set_hidden();
        }
        node
    }
}

/// Converts a DIP rectangle into an [`accesskit::Rect`] in physical pixel coordinates.
#[must_use]
pub fn dip_rect_to_a11y_rect(bounds_dip: RectDip, dpi: DpiScale) -> A11yRect {
    let scale = f64::from(dpi.scale_factor());
    A11yRect {
        x0: f64::from(bounds_dip.left()) * scale,
        y0: f64::from(bounds_dip.top()) * scale,
        x1: f64::from(bounds_dip.right()) * scale,
        y1: f64::from(bounds_dip.bottom()) * scale,
    }
}

/// Complete, validated accessibility tree snapshot for an overlay window.
#[derive(Debug, Clone, PartialEq)]
pub struct A11yTreeSnapshot {
    /// Root node identifier (must exist in `nodes`).
    pub root_id: NodeId,
    /// Currently focused node identifier (defaults to `root_id` if absent from `nodes`).
    pub focus_id: NodeId,
    /// Ordered node specifications making up the full tree.
    pub nodes: Vec<A11yNodeSpec>,
}

impl A11yTreeSnapshot {
    /// Builds a minimal single-root window tree snapshot.
    #[must_use]
    pub fn single_window(title: impl Into<String>, bounds_dip: RectDip) -> Self {
        let root = A11yNodeSpec::new(ROOT_NODE_ID, Role::Window, title, bounds_dip);
        Self {
            root_id: ROOT_NODE_ID,
            focus_id: ROOT_NODE_ID,
            nodes: vec![root],
        }
    }

    /// Converts this snapshot into an [`accesskit::TreeUpdate`] scaled by `dpi`.
    ///
    /// Guarantees the resulting `TreeUpdate` always contains `root_id`, deduplicates
    /// repeated node IDs (last write wins), and falls back `focus` to `root_id` if
    /// `focus_id` is not present in the tree.
    #[must_use]
    pub fn to_tree_update(&self, dpi: DpiScale) -> TreeUpdate {
        let mut seen = HashSet::with_capacity(self.nodes.len());
        let mut pairs = Vec::with_capacity(self.nodes.len().max(1));

        for spec in &self.nodes {
            if seen.insert(spec.id) {
                pairs.push((spec.id, spec.to_accesskit_node(dpi)));
            }
        }

        if !seen.contains(&self.root_id) {
            let mut fallback = Node::new(Role::Window);
            fallback.set_bounds(A11yRect::default());
            pairs.insert(0, (self.root_id, fallback));
            seen.insert(self.root_id);
        }

        let focus = if seen.contains(&self.focus_id) {
            self.focus_id
        } else {
            self.root_id
        };

        let mut tree = TreeInfo::new(self.root_id);
        tree.toolkit_name = Some("ItsJustADock".to_owned());
        tree.toolkit_version = Some(env!("CARGO_PKG_VERSION").to_owned());

        TreeUpdate {
            nodes: pairs,
            tree: Some(tree),
            tree_id: TreeId::ROOT,
            focus,
        }
    }
}

/// Thread-safe action queue receiving [`ActionRequest`] callbacks from Windows UI
/// Automation and draining them cleanly on the Win32 STA UI thread.
#[derive(Debug, Clone, Default)]
pub struct A11yActionQueue {
    pending: Arc<Mutex<Vec<ActionRequest>>>,
}

impl A11yActionQueue {
    /// Creates an empty action queue.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Pushes an incoming assistive-technology action request.
    pub fn push(&self, request: ActionRequest) {
        if let Ok(mut guard) = self.pending.lock() {
            guard.push(request);
        }
    }

    /// Drains all queued action requests in FIFO order.
    #[must_use]
    pub fn drain(&self) -> Vec<ActionRequest> {
        match self.pending.lock() {
            Ok(mut guard) => std::mem::take(&mut *guard),
            Err(_) => Vec::new(),
        }
    }

    /// Returns the number of currently queued actions.
    #[must_use]
    pub fn len(&self) -> usize {
        self.pending.lock().map(|g| g.len()).unwrap_or(0)
    }

    /// Returns `true` if no actions are pending.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl ActionHandler for A11yActionQueue {
    fn do_action(&mut self, request: ActionRequest) {
        self.push(request);
    }
}

/// Shared lazy [`ActivationHandler`] returning the latest window [`A11yTreeSnapshot`]
/// whenever an assistive technology first connects via `WM_GETOBJECT`.
#[derive(Debug, Clone)]
pub struct SharedA11yState {
    inner: Arc<Mutex<(A11yTreeSnapshot, DpiScale)>>,
}

impl SharedA11yState {
    /// Initializes shared accessibility tree state for an overlay window.
    #[must_use]
    pub fn new(initial: A11yTreeSnapshot, dpi: DpiScale) -> Self {
        Self {
            inner: Arc::new(Mutex::new((initial, dpi))),
        }
    }

    /// Replaces the stored accessibility snapshot and DPI scale.
    pub fn update(&self, snapshot: A11yTreeSnapshot, dpi: DpiScale) {
        if let Ok(mut guard) = self.inner.lock() {
            *guard = (snapshot, dpi);
        }
    }

    /// Updates only the DPI scale used when serializing bounds.
    pub fn set_dpi(&self, dpi: DpiScale) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.1 = dpi;
        }
    }

    /// Builds a fresh [`TreeUpdate`] from the currently stored snapshot and DPI.
    #[must_use]
    pub fn build_tree_update(&self) -> Option<TreeUpdate> {
        let guard = self.inner.lock().ok()?;
        Some(guard.0.to_tree_update(guard.1))
    }
}

impl ActivationHandler for SharedA11yState {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.build_tree_update()
    }
}
