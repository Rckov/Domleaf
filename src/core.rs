use std::collections::HashMap;
use std::num::NonZeroIsize;
use std::rc::Rc;
use std::sync::Arc;
use std::thread::{self, ThreadId};
use std::time::Duration;

use blitz_dom::{EventDriver, LocalName, NodeData, NodeId};
use blitz_html::HtmlDocument;

use crate::binding::{BindingSet, EventKind, ModelHost, Problem, Value};
use crate::diagnostics::{Diagnostic, DiagnosticCode, DiagnosticSeverity};
use crate::handles::{Owner, SlotTable};
use crate::input::{self, Dispatch, SemanticCapture, SemanticEvent};
use crate::renderer::RendererState;
use crate::resources::{ResourceLoader, ResourceStore};
use crate::shell::DocumentShell;
use crate::upstream;
use crate::{
    CoreError, CoreOptions, DiagnosticContext, DocumentHandle, DocumentSource, HandleError,
    InputEvent, NodeAttribute, NodeHandle, NodeKind, NodeSnapshot, Point, Rect, RenderResult,
    RenderTargetHandle, ResourceHandle, ResourceKind, ResourceSource, Rgba8Readback, ShellRequests,
    SurfaceHandle, UiEvent, UiEventData, UiEventKind, Viewport,
};

/// The in-memory document engine bound to the thread that created it.
pub struct Core {
    owner: Owner,
    thread: ThreadId,
    renderer: RendererState,
    documents: SlotTable<DocumentState>,
    nodes: SlotTable<NodeEntry>,
    resources: Arc<ResourceStore>,
    model_host: Option<Rc<dyn ModelHost>>,
    ui_events: Vec<UiEvent>,
    diagnostics: Vec<Diagnostic>,
}

pub(crate) struct DocumentState {
    pub(crate) document: HtmlDocument,
    shell: Arc<DocumentShell>,
    viewport: Viewport,
    /// Node slots handed out for this document, keyed by the Blitz node.
    node_slots: HashMap<NodeId, u32>,
    bindings: Option<BindingSet>,
    pub(crate) dirty: bool,
    input_ready: bool,
}

impl DocumentState {
    fn mark_dirty(&mut self) {
        self.dirty = true;
        self.input_ready = false;
    }

    fn mark_input_dirty(&mut self) {
        self.dirty = true;
    }

    fn mark_resolved(&mut self) {
        self.dirty = false;
        self.input_ready = true;
    }
}

struct NodeEntry {
    document: u32,
    node: NodeId,
}

impl Core {
    pub fn new(options: CoreOptions) -> Result<Self, CoreError> {
        let owner = Owner::allocate()?;
        Ok(Self {
            owner,
            thread: thread::current().id(),
            renderer: RendererState::new(options.power_preference),
            documents: SlotTable::default(),
            nodes: SlotTable::default(),
            resources: Arc::new(ResourceStore::new(owner)),
            model_host: None,
            ui_events: Vec::new(),
            diagnostics: Vec::new(),
        })
    }

    pub fn create_document(
        &mut self,
        mut source: DocumentSource,
        viewport: Viewport,
    ) -> Result<DocumentHandle, CoreError> {
        self.check_thread()?;
        validate_viewport(viewport)?;
        validate_document_source(&mut source)?;
        let shell = Arc::new(DocumentShell::default());
        let document = upstream::create_document(
            &source,
            viewport,
            self.resources.provider(),
            Arc::clone(&shell),
        )?;
        let state = DocumentState {
            document,
            shell,
            viewport,
            node_slots: HashMap::new(),
            bindings: None,
            dirty: true,
            input_ready: false,
        };
        let (slot, generation) = self.documents.insert(state, "document")?;
        Ok(DocumentHandle::new(self.owner, slot, generation))
    }

    pub fn destroy_document(&mut self, handle: DocumentHandle) -> Result<(), CoreError> {
        self.check_thread()?;
        let (slot, generation) = handle.decode(self.owner)?;
        let mut state = self.documents.remove(slot, generation)?;
        release_all_nodes(&mut self.nodes, &mut state);
        self.resources.forget_document(state.document.id())
    }

    pub fn replace_document_source(
        &mut self,
        handle: DocumentHandle,
        mut source: DocumentSource,
    ) -> Result<(), CoreError> {
        self.check_thread()?;
        validate_document_source(&mut source)?;
        let current = self.document(handle)?;
        let replacement = upstream::create_document(
            &source,
            current.viewport,
            self.resources.provider(),
            Arc::clone(&current.shell),
        )?;
        let (slot, generation) = handle.decode(self.owner)?;
        let state = self.documents.get_mut(slot, generation)?;
        release_all_nodes(&mut self.nodes, state);
        self.resources.forget_document(state.document.id())?;
        state.bindings = None;
        state.document = replacement;
        state.mark_dirty();
        Ok(())
    }

    pub fn find_element_by_id(
        &mut self,
        handle: DocumentHandle,
        id: &str,
    ) -> Result<Option<NodeHandle>, CoreError> {
        self.check_thread()?;
        if id.is_empty() {
            return Ok(None);
        }
        let (slot, generation) = handle.decode(self.owner)?;
        let state = self.documents.get_mut(slot, generation)?;
        let Some(node_id) = state.document.get_element_by_id(id) else {
            return Ok(None);
        };
        node_handle(self.owner, &mut self.nodes, state, slot, node_id).map(Some)
    }

    pub fn root_node(&mut self, document: DocumentHandle) -> Result<NodeHandle, CoreError> {
        self.check_thread()?;
        let (slot, generation) = document.decode(self.owner)?;
        let state = self.documents.get_mut(slot, generation)?;
        let node_id = state.document.root_node().id;
        node_handle(self.owner, &mut self.nodes, state, slot, node_id)
    }

    pub fn snapshot_node(
        &mut self,
        document: DocumentHandle,
        node: NodeHandle,
    ) -> Result<NodeSnapshot, CoreError> {
        self.check_thread()?;
        let (slot, generation) = document.decode(self.owner)?;
        let node_id = self.node_id(slot, node)?;
        let state = self.documents.get_mut(slot, generation)?;
        let entry = live_node(&state.document, node_id)?;
        let (kind, name, text, attributes) = match &entry.data {
            NodeData::Document(_) => (NodeKind::Document, String::new(), String::new(), Vec::new()),
            NodeData::Element(element) => (
                NodeKind::Element,
                element.name.local.to_string(),
                String::new(),
                snapshot_attributes(element),
            ),
            NodeData::AnonymousBlock(element) => (
                NodeKind::AnonymousBlock,
                element.name.local.to_string(),
                String::new(),
                snapshot_attributes(element),
            ),
            NodeData::Text(text) => (
                NodeKind::Text,
                String::new(),
                text.content.clone(),
                Vec::new(),
            ),
            NodeData::Comment { contents } => (
                NodeKind::Comment,
                String::new(),
                contents.clone(),
                Vec::new(),
            ),
        };
        let child_ids = match &entry.data {
            NodeData::Element(element) => element
                .template_contents
                .and_then(|contents_id| state.document.get_node(contents_id))
                .map_or_else(
                    || entry.children.clone(),
                    |contents| contents.children.clone(),
                ),
            _ => entry.children.clone(),
        };
        let mut children = Vec::with_capacity(child_ids.len());
        for child_id in child_ids {
            children.push(node_handle(
                self.owner,
                &mut self.nodes,
                state,
                slot,
                child_id,
            )?);
        }
        Ok(NodeSnapshot {
            kind,
            name,
            text,
            attributes,
            children,
        })
    }

    pub fn create_element(
        &mut self,
        document: DocumentHandle,
        name: &str,
    ) -> Result<NodeHandle, CoreError> {
        self.check_thread()?;
        validate_markup_name(name, "element name")?;
        let (slot, generation) = document.decode(self.owner)?;
        let state = self.documents.get_mut(slot, generation)?;
        let node_id = state
            .document
            .mutate()
            .create_element(upstream::html_name(name), Vec::new());
        state.mark_dirty();
        node_handle(self.owner, &mut self.nodes, state, slot, node_id)
    }

    pub fn create_text(
        &mut self,
        document: DocumentHandle,
        text: &str,
    ) -> Result<NodeHandle, CoreError> {
        self.check_thread()?;
        let (slot, generation) = document.decode(self.owner)?;
        let state = self.documents.get_mut(slot, generation)?;
        let node_id = state.document.mutate().create_text_node(text);
        state.mark_dirty();
        node_handle(self.owner, &mut self.nodes, state, slot, node_id)
    }

    pub fn append_node(
        &mut self,
        document: DocumentHandle,
        parent: NodeHandle,
        child: NodeHandle,
    ) -> Result<(), CoreError> {
        self.check_thread()?;
        let (slot, generation) = document.decode(self.owner)?;
        let parent_id = self.node_id(slot, parent)?;
        let child_id = self.node_id(slot, child)?;
        let state = self.documents.get_mut(slot, generation)?;
        validate_parent(&state.document, parent_id)?;
        validate_insertion(&state.document, parent_id, child_id)?;
        require_detached(&state.document, child_id)?;
        state
            .document
            .mutate()
            .append_children(parent_id, &[child_id]);
        state.mark_dirty();
        Ok(())
    }

    pub fn insert_node_before(
        &mut self,
        document: DocumentHandle,
        anchor: NodeHandle,
        node: NodeHandle,
    ) -> Result<(), CoreError> {
        self.check_thread()?;
        let (slot, generation) = document.decode(self.owner)?;
        let anchor_id = self.node_id(slot, anchor)?;
        let node_id = self.node_id(slot, node)?;
        let state = self.documents.get_mut(slot, generation)?;
        let parent_id = live_node(&state.document, anchor_id)?
            .parent
            .ok_or_else(|| CoreError::InvalidMutation {
                reason: "anchor has no parent".to_owned(),
            })?;
        validate_parent(&state.document, parent_id)?;
        validate_insertion(&state.document, parent_id, node_id)?;
        require_detached(&state.document, node_id)?;
        state
            .document
            .mutate()
            .insert_nodes_before(anchor_id, &[node_id]);
        state.mark_dirty();
        Ok(())
    }

    pub fn move_node(
        &mut self,
        document: DocumentHandle,
        node: NodeHandle,
        new_parent: NodeHandle,
        before: Option<NodeHandle>,
    ) -> Result<(), CoreError> {
        self.check_thread()?;
        let (slot, generation) = document.decode(self.owner)?;
        let node_id = self.node_id(slot, node)?;
        let parent_id = self.node_id(slot, new_parent)?;
        let before_id = before
            .map(|before| self.node_id(slot, before))
            .transpose()?;
        let state = self.documents.get_mut(slot, generation)?;
        validate_parent(&state.document, parent_id)?;
        if live_node(&state.document, node_id)?.parent.is_none() {
            return Err(CoreError::InvalidMutation {
                reason: "detached node must be inserted before it can be moved".to_owned(),
            });
        }
        validate_insertion(&state.document, parent_id, node_id)?;
        if let Some(before_id) = before_id {
            if before_id == node_id {
                return Err(CoreError::InvalidMutation {
                    reason: "node cannot be moved before itself".to_owned(),
                });
            }
            if live_node(&state.document, before_id)?.parent != Some(parent_id) {
                return Err(CoreError::InvalidMutation {
                    reason: "the insertion anchor is not a child of the new parent".to_owned(),
                });
            }
        }

        let mut mutator = state.document.mutate();
        match before_id {
            Some(before_id) => mutator.insert_nodes_before(before_id, &[node_id]),
            None => mutator.append_children(parent_id, &[node_id]),
        }
        drop(mutator);
        state.mark_dirty();
        Ok(())
    }

    /// Removes a node and its subtree, whether or not it is attached.
    pub fn remove_node(
        &mut self,
        document: DocumentHandle,
        node: NodeHandle,
    ) -> Result<(), CoreError> {
        self.check_thread()?;
        let (slot, generation) = document.decode(self.owner)?;
        let node_id = self.node_id(slot, node)?;
        let state = self.documents.get_mut(slot, generation)?;
        if matches!(
            live_node(&state.document, node_id)?.data,
            NodeData::Document(_)
        ) {
            return Err(CoreError::InvalidMutation {
                reason: "the document node cannot be removed".to_owned(),
            });
        }
        let mut dropped = Vec::new();
        state
            .document
            .mutate()
            .remove_and_drop_node_with(node_id, &mut |id| dropped.push(id));
        release_nodes(&mut self.nodes, state, &dropped);
        state.mark_dirty();
        Ok(())
    }

    pub fn set_attribute(
        &mut self,
        document: DocumentHandle,
        node: NodeHandle,
        name: &str,
        value: &str,
    ) -> Result<(), CoreError> {
        self.check_thread()?;
        validate_markup_name(name, "attribute name")?;
        let (slot, generation) = document.decode(self.owner)?;
        let node_id = self.node_id(slot, node)?;
        let state = self.documents.get_mut(slot, generation)?;
        validate_element(&state.document, node_id)?;
        state
            .document
            .mutate()
            .set_attribute(node_id, upstream::attribute_name(name), value);
        state.mark_dirty();
        Ok(())
    }

    pub fn remove_attribute(
        &mut self,
        document: DocumentHandle,
        node: NodeHandle,
        name: &str,
    ) -> Result<(), CoreError> {
        self.check_thread()?;
        validate_markup_name(name, "attribute name")?;
        let (slot, generation) = document.decode(self.owner)?;
        let node_id = self.node_id(slot, node)?;
        let state = self.documents.get_mut(slot, generation)?;
        validate_element(&state.document, node_id)?;
        state
            .document
            .mutate()
            .clear_attribute(node_id, upstream::attribute_name(name));
        state.mark_dirty();
        Ok(())
    }

    /// Replaces the data of a text node, or every child of an element with one text node.
    pub fn replace_text_content(
        &mut self,
        document: DocumentHandle,
        node: NodeHandle,
        text: &str,
    ) -> Result<(), CoreError> {
        self.check_thread()?;
        let (slot, generation) = document.decode(self.owner)?;
        let node_id = self.node_id(slot, node)?;
        let state = self.documents.get_mut(slot, generation)?;
        let target = live_node(&state.document, node_id)?;
        if target.is_text_node() {
            state.document.mutate().set_node_text(node_id, text);
        } else if target.is_element() {
            let children = target.children.clone();
            let mut dropped = Vec::new();
            let mut mutator = state.document.mutate();
            for child in children {
                mutator.remove_and_drop_node_with(child, &mut |id| dropped.push(id));
            }
            if !text.is_empty() {
                let text_node = mutator.create_text_node(text);
                mutator.append_children(node_id, &[text_node]);
            }
            drop(mutator);
            release_nodes(&mut self.nodes, state, &dropped);
        } else {
            return Err(CoreError::InvalidMutation {
                reason: "text content can be replaced only on element or text nodes".to_owned(),
            });
        }
        state.mark_dirty();
        Ok(())
    }

    pub fn set_viewport(
        &mut self,
        document: DocumentHandle,
        viewport: Viewport,
    ) -> Result<(), CoreError> {
        self.check_thread()?;
        validate_viewport(viewport)?;
        let state = self.document_mut(document)?;
        upstream::set_viewport(&mut state.document, viewport)?;
        state.viewport = viewport;
        state.mark_dirty();
        Ok(())
    }

    pub fn create_render_target(
        &mut self,
        width: u32,
        height: u32,
    ) -> Result<RenderTargetHandle, CoreError> {
        self.check_thread()?;
        let (target, diagnostic) = self.renderer.create_target(self.owner, width, height)?;
        self.diagnostics.extend(diagnostic);
        Ok(target)
    }

    pub fn resize_render_target(
        &mut self,
        target: RenderTargetHandle,
        width: u32,
        height: u32,
    ) -> Result<(), CoreError> {
        self.check_thread()?;
        self.renderer
            .resize_target(self.owner, target, width, height)
    }

    pub fn destroy_render_target(&mut self, target: RenderTargetHandle) -> Result<(), CoreError> {
        self.check_thread()?;
        self.renderer.destroy_target(self.owner, target)
    }

    /// Creates a presentation surface for a Win32 window owned by this thread.
    ///
    /// # Safety
    ///
    /// `window` must be a valid `HWND` and remain valid until the surface is destroyed.
    #[allow(unsafe_code)]
    pub unsafe fn create_win32_surface(
        &mut self,
        window: NonZeroIsize,
        width: u32,
        height: u32,
    ) -> Result<SurfaceHandle, CoreError> {
        self.check_thread()?;
        // SAFETY: forwarded from this function's contract.
        let (surface, diagnostic) = unsafe {
            self.renderer
                .create_win32_surface(self.owner, window, width, height)?
        };
        self.diagnostics.extend(diagnostic);
        Ok(surface)
    }

    pub fn resize_surface(
        &mut self,
        surface: SurfaceHandle,
        width: u32,
        height: u32,
    ) -> Result<(), CoreError> {
        self.check_thread()?;
        self.renderer
            .resize_surface(self.owner, surface, width, height)
    }

    pub fn destroy_surface(&mut self, surface: SurfaceHandle) -> Result<(), CoreError> {
        self.check_thread()?;
        self.renderer.destroy_surface(self.owner, surface)
    }

    /// Renders a resolved document to a window surface and presents it.
    ///
    /// Returns `Ok(None)` when the window has no frame to present, for example while it is
    /// minimized or occluded; the caller renders again on the next paint request.
    pub fn render_surface(
        &mut self,
        document: DocumentHandle,
        surface: SurfaceHandle,
    ) -> Result<Option<RenderResult>, CoreError> {
        self.check_thread()?;
        let (slot, generation) = document.decode(self.owner)?;
        let state = self.documents.get_mut(slot, generation)?;
        if state.dirty {
            return Err(CoreError::UnresolvedDocument);
        }
        let result = self
            .renderer
            .render_surface(self.owner, surface, &mut state.document);
        self.take_renderer_diagnostics();
        result
    }

    pub fn render(
        &mut self,
        document: DocumentHandle,
        target: RenderTargetHandle,
    ) -> Result<RenderResult, CoreError> {
        self.check_thread()?;
        let (slot, generation) = document.decode(self.owner)?;
        let state = self.documents.get_mut(slot, generation)?;
        if state.dirty {
            return Err(CoreError::UnresolvedDocument);
        }
        let result = self
            .renderer
            .render(self.owner, target, &mut state.document);
        self.take_renderer_diagnostics();
        result
    }

    pub fn readback_rgba8(
        &mut self,
        target: RenderTargetHandle,
    ) -> Result<Rgba8Readback, CoreError> {
        self.check_thread()?;
        self.renderer.readback(self.owner, target)
    }

    pub fn resolve(
        &mut self,
        document: DocumentHandle,
        animation_time: Duration,
    ) -> Result<(), CoreError> {
        self.check_thread()?;
        let (slot, generation) = document.decode(self.owner)?;
        let state = self.documents.get_mut(slot, generation)?;
        let time = animation_time.as_secs_f64();
        if let Some(bindings) = state.bindings.as_mut() {
            bindings.refresh(&mut state.document);
        }
        state.document.resolve(time);
        // Virtualized lists choose their items from the layout, then need one more layout.
        if let Some(bindings) = state.bindings.as_mut()
            && bindings.measure(&state.document, state.viewport)
        {
            bindings.apply_measurements(&mut state.document);
            state.document.resolve(time);
        }
        state.mark_resolved();
        take_binding_output(&mut self.nodes, &mut self.diagnostics, state, document);
        self.collect_missing_resource_diagnostics(document)
    }

    /// Sets the application objects that data bindings read and call.
    pub fn set_model_host(&mut self, host: Rc<dyn ModelHost>) -> Result<(), CoreError> {
        self.check_thread()?;
        self.model_host = Some(host);
        Ok(())
    }

    /// Sets the source of resources that were not registered.
    pub fn set_resource_loader(
        &mut self,
        loader: Arc<dyn ResourceLoader>,
    ) -> Result<(), CoreError> {
        self.check_thread()?;
        self.resources.set_loader(loader)
    }

    /// Binds the placeholders, loops, events and components of a document to a root model.
    ///
    /// Component files linked with `<link rel="component">` are read through the registry and
    /// the resource loader. Binding problems are reported as `DiagnosticCode::BindingError`.
    pub fn bind_document(
        &mut self,
        document: DocumentHandle,
        root: Value,
    ) -> Result<(), CoreError> {
        self.check_thread()?;
        let host = self
            .model_host
            .clone()
            .ok_or(CoreError::UnsupportedOperation {
                operation: "bind document",
                reason: "no model host is set".to_owned(),
            })?;
        if root.object_id().is_none() {
            return Err(CoreError::InvalidArgument {
                name: "root model",
                reason: "the root model must be an object".to_owned(),
            });
        }
        let (slot, generation) = document.decode(self.owner)?;
        let state = self.documents.get_mut(slot, generation)?;
        if state.bindings.is_some() {
            return Err(CoreError::InvalidMutation {
                reason: "the document is already bound".to_owned(),
            });
        }
        let mut components = Vec::new();
        let mut problems = Vec::new();
        for uri in BindingSet::component_links(&state.document) {
            let source = match self.resources.read(&uri) {
                Ok(Some(bytes)) => String::from_utf8(bytes.to_vec())
                    .map_err(|_| "the component file is not UTF-8".to_owned()),
                Ok(None) => Err("the component file is not registered".to_owned()),
                Err(reason) => Err(reason),
            };
            match source {
                Ok(html) => components.push((uri, html)),
                Err(message) => problems.push(Problem {
                    source: "component file".to_owned(),
                    markup: uri,
                    message,
                }),
            }
        }
        let mut bindings = BindingSet::bind(&mut state.document, host, root, &components);
        bindings.problems.splice(0..0, problems);
        state.bindings = Some(bindings);
        state.mark_dirty();
        take_binding_output(&mut self.nodes, &mut self.diagnostics, state, document);
        Ok(())
    }

    /// Marks the bindings that read a property of an object, or any of its properties when
    /// `property` is `None`. Call it with `None` when the items of a collection change.
    pub fn model_changed(&mut self, object: u64, property: Option<&str>) -> Result<(), CoreError> {
        self.check_thread()?;
        for (_, state) in self.documents.iter_mut() {
            if let Some(bindings) = state.bindings.as_mut()
                && bindings.invalidate(object, property)
            {
                state.mark_dirty();
            }
        }
        Ok(())
    }

    /// Reports whether the document has changes that `resolve` has not applied yet.
    pub fn needs_resolve(&self, document: DocumentHandle) -> Result<bool, CoreError> {
        self.check_thread()?;
        let state = self.document(document)?;
        Ok(state.dirty
            || state
                .bindings
                .as_ref()
                .is_some_and(BindingSet::has_pending_changes))
    }

    /// Returns how far the viewport is scrolled, in CSS pixels; add it to viewport coordinates to
    /// get document coordinates.
    pub fn viewport_scroll(&self, document: DocumentHandle) -> Result<Point, CoreError> {
        self.check_thread()?;
        let scroll = self.document(document)?.document.viewport_scroll();
        Ok(Point::new(scroll.x, scroll.y))
    }

    /// Returns the value of an attribute on the node or its nearest ancestor that has it.
    pub fn closest_attribute(
        &self,
        document: DocumentHandle,
        node: NodeHandle,
        name: &str,
    ) -> Result<Option<String>, CoreError> {
        self.check_thread()?;
        let (slot, _) = document.decode(self.owner)?;
        let node_id = self.node_id(slot, node)?;
        let state = self.document(document)?;
        let name = LocalName::from(name);
        let mut current = Some(node_id);
        while let Some(id) = current {
            let entry = live_node(&state.document, id)?;
            if let Some(value) = entry
                .element_data()
                .and_then(|element| element.attr(name.clone()))
            {
                return Ok(Some(value.to_owned()));
            }
            current = entry.parent;
        }
        Ok(None)
    }

    /// Reports whether the document has running animations, transitions or smooth scrolls.
    pub fn is_animating(&self, document: DocumentHandle) -> Result<bool, CoreError> {
        self.check_thread()?;
        Ok(self.document(document)?.document.is_animating())
    }

    /// Takes the cursor, clipboard, input method, title and redraw requests of a document.
    pub fn take_shell_requests(
        &self,
        document: DocumentHandle,
    ) -> Result<ShellRequests, CoreError> {
        self.check_thread()?;
        Ok(self.document(document)?.shell.take())
    }

    pub fn border_box(
        &self,
        document: DocumentHandle,
        node: NodeHandle,
    ) -> Result<Rect, CoreError> {
        self.check_thread()?;
        let (slot, _) = document.decode(self.owner)?;
        let node_id = self.node_id(slot, node)?;
        let state = self.document(document)?;
        if state.dirty {
            return Err(CoreError::UnresolvedDocument);
        }
        upstream::border_box(&state.document, node_id).ok_or_else(|| CoreError::DocumentFailure {
            stage: "geometry query",
            reason: "node has no border-box geometry".to_owned(),
        })
    }

    /// Returns the padding box of the nearest scroll container that contains the node, or the
    /// viewport when there is none, in document coordinates.
    pub fn scrollport(
        &self,
        document: DocumentHandle,
        node: NodeHandle,
    ) -> Result<Rect, CoreError> {
        self.check_thread()?;
        let (slot, _) = document.decode(self.owner)?;
        let node_id = self.node_id(slot, node)?;
        let state = self.document(document)?;
        if state.dirty {
            return Err(CoreError::UnresolvedDocument);
        }
        upstream::scrollport(&state.document, node_id, state.viewport)
    }

    pub fn hit_test(
        &mut self,
        document: DocumentHandle,
        point: Point,
    ) -> Result<Vec<NodeHandle>, CoreError> {
        self.check_thread()?;
        input::validate_point(point, "point")?;
        let (slot, generation) = document.decode(self.owner)?;
        let state = self.documents.get_mut(slot, generation)?;
        if state.dirty {
            return Err(CoreError::UnresolvedDocument);
        }
        let scroll = state.document.viewport_scroll();
        let viewport_point = Point::new(point.x - scroll.x, point.y - scroll.y);
        input::validate_point(viewport_point, "point")?;
        let ids = state
            .document
            .elements_from_point(viewport_point.x as f32, viewport_point.y as f32);
        let mut handles = Vec::with_capacity(ids.len());
        for id in ids {
            handles.push(node_handle(self.owner, &mut self.nodes, state, slot, id)?);
        }
        Ok(handles)
    }

    pub fn register_resource(
        &mut self,
        source: ResourceSource,
    ) -> Result<ResourceHandle, CoreError> {
        self.check_thread()?;
        let source = validate_resource_source(source)?;
        let (handle, documents) = self.resources.insert(source)?;
        self.mark_documents_dirty(&documents);
        Ok(handle)
    }

    pub fn dispatch_input(
        &mut self,
        document: DocumentHandle,
        event: InputEvent,
    ) -> Result<(), CoreError> {
        self.check_thread()?;
        let (slot, generation) = document.decode(self.owner)?;
        let state = self.documents.get_mut(slot, generation)?;
        if !state.input_ready {
            return Err(CoreError::UnresolvedDocument);
        }
        let mut translated_events = Vec::new();
        let scroll = state.document.viewport_scroll();
        match input::translate(event, Point::new(scroll.x, scroll.y))? {
            Dispatch::Upstream(event) => {
                let capture = SemanticCapture::new(&mut translated_events);
                EventDriver::new(&mut state.document, capture).handle_ui_event(event);
                state.mark_input_dirty();
            }
            Dispatch::FocusGained => {}
            Dispatch::FocusLost => {
                let focused = state.document.get_focussed_node_id().filter(|id| {
                    state
                        .document
                        .get_node(*id)
                        .is_some_and(|node| node.is_focussed())
                });
                state.document.clear_focus();
                if let Some(target) = focused {
                    translated_events.push(SemanticEvent {
                        target,
                        kind: UiEventKind::Blur,
                        data: UiEventData::None,
                    });
                }
                state.mark_input_dirty();
            }
        }

        if let Some(bindings) = state.bindings.as_mut() {
            for event in &translated_events {
                let (kind, text) = match (&event.kind, &event.data) {
                    (UiEventKind::Click, _) => (EventKind::Click, None),
                    (UiEventKind::Input, UiEventData::Text(text)) => {
                        (EventKind::Input, Some(text.as_str()))
                    }
                    (UiEventKind::Input, UiEventData::None) => (EventKind::Input, None),
                    (UiEventKind::Focus, _) => (EventKind::Focus, None),
                    (UiEventKind::Blur, _) => (EventKind::Blur, None),
                };
                bindings.handle_event(&state.document, event.target, kind, text);
            }
        }
        take_binding_output(&mut self.nodes, &mut self.diagnostics, state, document);

        for event in translated_events {
            let target = node_handle(self.owner, &mut self.nodes, state, slot, event.target)?;
            self.ui_events.push(UiEvent {
                target,
                kind: event.kind,
                data: event.data,
            });
        }
        Ok(())
    }

    pub fn drain_ui_events(&mut self) -> Result<Vec<UiEvent>, CoreError> {
        self.check_thread()?;
        Ok(std::mem::take(&mut self.ui_events))
    }

    pub fn replace_resource(
        &mut self,
        handle: ResourceHandle,
        source: ResourceSource,
    ) -> Result<(), CoreError> {
        self.check_thread()?;
        let source = validate_resource_source(source)?;
        let replacement = self.resources.replace(handle, source)?;
        self.mark_documents_dirty(&replacement.documents);
        self.invalidate_resource(&replacement.old_uri);
        if replacement.old_uri != replacement.new_uri {
            self.invalidate_resource(&replacement.new_uri);
        }
        if replacement.old_kind != ResourceKind::AuthorStylesheet
            || replacement.new_kind != ResourceKind::AuthorStylesheet
        {
            self.diagnostics
                .push(eviction_diagnostic(replacement.old_uri));
        }
        Ok(())
    }

    pub fn remove_resource(&mut self, handle: ResourceHandle) -> Result<(), CoreError> {
        self.check_thread()?;
        let (uri, kind) = self.resources.remove(handle)?;
        self.invalidate_resource(&uri);
        self.diagnostics.push(Diagnostic {
            code: DiagnosticCode::MissingResource,
            severity: DiagnosticSeverity::Warning,
            document: None,
            node: None,
            message: "A registered resource was removed".to_owned(),
            context: vec![DiagnosticContext {
                key: "uri".to_owned(),
                value: uri.clone(),
            }],
        });
        if kind != ResourceKind::AuthorStylesheet {
            self.diagnostics.push(eviction_diagnostic(uri));
        }
        Ok(())
    }

    /// Whether diagnostics are waiting for `drain_diagnostics`.
    #[must_use]
    pub fn has_diagnostics(&self) -> bool {
        !self.diagnostics.is_empty()
    }

    pub fn drain_diagnostics(&mut self) -> Result<Vec<Diagnostic>, CoreError> {
        self.check_thread()?;
        Ok(std::mem::take(&mut self.diagnostics))
    }

    pub(crate) fn check_thread(&self) -> Result<(), CoreError> {
        if thread::current().id() == self.thread {
            Ok(())
        } else {
            Err(CoreError::WrongThread)
        }
    }

    pub(crate) fn document(&self, handle: DocumentHandle) -> Result<&DocumentState, CoreError> {
        let (slot, generation) = handle.decode(self.owner)?;
        Ok(self.documents.get(slot, generation)?)
    }

    pub(crate) fn document_mut(
        &mut self,
        handle: DocumentHandle,
    ) -> Result<&mut DocumentState, CoreError> {
        let (slot, generation) = handle.decode(self.owner)?;
        Ok(self.documents.get_mut(slot, generation)?)
    }

    /// Resolves a node handle that must belong to the document in `document_slot`.
    fn node_id(&self, document_slot: u32, node: NodeHandle) -> Result<NodeId, CoreError> {
        let (slot, generation) = node.decode(self.owner)?;
        let entry = self.nodes.get(slot, generation)?;
        if entry.document != document_slot {
            return Err(CoreError::Handle(HandleError::CrossDocument));
        }
        Ok(entry.node)
    }

    /// Marks the documents with the given Blitz ids as needing a resolve.
    fn mark_documents_dirty(&mut self, documents: &[usize]) {
        for (_, state) in self.documents.iter_mut() {
            if documents.contains(&state.document.id()) {
                state.mark_dirty();
            }
        }
    }

    fn take_renderer_diagnostics(&mut self) {
        self.diagnostics.extend(self.renderer.take_diagnostics());
    }

    /// Reloads a replaced or removed resource in every document that references it from `src`
    /// or `href`.
    fn invalidate_resource(&mut self, uri: &str) {
        let names = [LocalName::from("src"), LocalName::from("href")];
        for (_, state) in self.documents.iter_mut() {
            let base_url = state.document.url().clone();
            let mut matches = Vec::new();
            for (node_id, node) in state.document.tree().iter() {
                let Some(element) = node.element_data() else {
                    continue;
                };
                for name in &names {
                    if let Some(value) = element.attr(name.clone())
                        && (value == uri
                            || base_url
                                .join(value)
                                .is_ok_and(|resolved| resolved.as_str() == uri))
                    {
                        matches.push((node_id, name.clone(), value.to_owned()));
                    }
                }
            }
            if matches.is_empty() {
                continue;
            }
            // Writing the unchanged value makes Blitz fetch the resource again.
            let mut mutator = state.document.mutate();
            for (node_id, name, value) in matches {
                mutator.set_attribute(node_id, upstream::attribute_name(&name), &value);
            }
            drop(mutator);
            state.mark_dirty();
        }
    }

    fn collect_missing_resource_diagnostics(
        &mut self,
        document: DocumentHandle,
    ) -> Result<(), CoreError> {
        for (uri, reason) in self.resources.take_missing()? {
            let mut context = vec![DiagnosticContext {
                key: "uri".to_owned(),
                value: uri,
            }];
            context.extend(reason.map(|value| DiagnosticContext {
                key: "reason".to_owned(),
                value,
            }));
            self.diagnostics.push(Diagnostic {
                code: DiagnosticCode::MissingResource,
                severity: DiagnosticSeverity::Warning,
                document: Some(document),
                node: None,
                message: "A document resource could not be resolved".to_owned(),
                context,
            });
        }
        Ok(())
    }
}

/// Moves binding problems into diagnostics and invalidates handles of nodes the bindings removed.
fn take_binding_output(
    nodes: &mut SlotTable<NodeEntry>,
    diagnostics: &mut Vec<Diagnostic>,
    state: &mut DocumentState,
    document: DocumentHandle,
) {
    let Some(bindings) = state.bindings.as_mut() else {
        return;
    };
    let dropped = std::mem::take(&mut bindings.dropped);
    for problem in std::mem::take(&mut bindings.problems) {
        diagnostics.push(Diagnostic {
            code: DiagnosticCode::BindingError,
            severity: DiagnosticSeverity::Warning,
            document: Some(document),
            node: None,
            message: problem.message,
            context: vec![
                DiagnosticContext {
                    key: "source".to_owned(),
                    value: problem.source,
                },
                DiagnosticContext {
                    key: "markup".to_owned(),
                    value: problem.markup,
                },
            ],
        });
    }
    release_nodes(nodes, state, &dropped);
}

fn eviction_diagnostic(uri: String) -> Diagnostic {
    Diagnostic {
        code: DiagnosticCode::CapabilityUnavailable,
        severity: DiagnosticSeverity::Warning,
        document: None,
        node: None,
        message: "The pinned document engine cannot evict decoded resource caches".to_owned(),
        context: vec![DiagnosticContext {
            key: "uri".to_owned(),
            value: uri,
        }],
    }
}

fn snapshot_attributes(element: &blitz_dom::ElementData) -> Vec<NodeAttribute> {
    element
        .attrs
        .iter()
        .map(|attribute| NodeAttribute {
            name: attribute.name.local.to_string(),
            value: attribute.value.clone(),
        })
        .collect()
}

/// Returns the handle for a node, creating one the first time the node is exposed.
fn node_handle(
    owner: Owner,
    nodes: &mut SlotTable<NodeEntry>,
    state: &mut DocumentState,
    document_slot: u32,
    node: NodeId,
) -> Result<NodeHandle, CoreError> {
    if let Some(&slot) = state.node_slots.get(&node)
        && let Some(generation) = nodes.generation(slot)
    {
        return Ok(NodeHandle::new(owner, slot, generation));
    }
    let (slot, generation) = nodes.insert(
        NodeEntry {
            document: document_slot,
            node,
        },
        "node",
    )?;
    state.node_slots.insert(node, slot);
    Ok(NodeHandle::new(owner, slot, generation))
}

fn release_all_nodes(nodes: &mut SlotTable<NodeEntry>, state: &mut DocumentState) {
    for (_, slot) in state.node_slots.drain() {
        nodes.invalidate_slot(slot);
    }
}

fn release_nodes(nodes: &mut SlotTable<NodeEntry>, state: &mut DocumentState, dropped: &[NodeId]) {
    for node in dropped {
        if let Some(slot) = state.node_slots.remove(node) {
            nodes.remove_slot(slot);
        }
    }
}

fn live_node(document: &HtmlDocument, node: NodeId) -> Result<&blitz_dom::Node, CoreError> {
    document
        .get_node(node)
        .ok_or(CoreError::Handle(HandleError::Destroyed))
}

fn require_detached(document: &HtmlDocument, node: NodeId) -> Result<(), CoreError> {
    if live_node(document, node)?.parent.is_some() {
        return Err(CoreError::InvalidMutation {
            reason: "node already has a parent; use move_node".to_owned(),
        });
    }
    Ok(())
}

fn validate_document_source(source: &mut DocumentSource) -> Result<(), CoreError> {
    if let Some(base_uri) = &mut source.base_resource_uri {
        let parsed = url::Url::parse(base_uri).map_err(|error| CoreError::InvalidArgument {
            name: "base resource URI",
            reason: error.to_string(),
        })?;
        if parsed.scheme() != "memory" {
            return Err(CoreError::UnsupportedResourceScheme {
                scheme: parsed.scheme().to_owned(),
            });
        }
        *base_uri = parsed.to_string();
    }
    Ok(())
}

fn validate_resource_source(mut source: ResourceSource) -> Result<ResourceSource, CoreError> {
    let parsed = url::Url::parse(&source.uri).map_err(|error| CoreError::InvalidArgument {
        name: "resource URI",
        reason: error.to_string(),
    })?;
    if parsed.scheme() != "memory" {
        return Err(CoreError::UnsupportedResourceScheme {
            scheme: parsed.scheme().to_owned(),
        });
    }
    source.uri = parsed.to_string();
    Ok(source)
}

fn validate_viewport(viewport: Viewport) -> Result<(), CoreError> {
    for (name, value) in [
        ("viewport width", viewport.width),
        ("viewport height", viewport.height),
        ("viewport scale factor", viewport.scale_factor),
    ] {
        if !value.is_finite() || value <= 0.0 {
            return Err(CoreError::InvalidArgument {
                name,
                reason: "value must be finite and positive".to_owned(),
            });
        }
        let upstream_value = value as f32;
        if !upstream_value.is_finite() || upstream_value <= 0.0 {
            return Err(CoreError::InvalidArgument {
                name,
                reason: "value is not representable by the document engine".to_owned(),
            });
        }
    }
    Ok(())
}

fn validate_markup_name(name: &str, argument: &'static str) -> Result<(), CoreError> {
    if name.is_empty()
        || name
            .chars()
            .any(|character| character.is_ascii_whitespace() || character == '\0')
    {
        Err(CoreError::InvalidArgument {
            name: argument,
            reason: "name must be non-empty and contain no ASCII whitespace or NUL".to_owned(),
        })
    } else {
        Ok(())
    }
}

fn validate_parent(document: &HtmlDocument, node_id: NodeId) -> Result<(), CoreError> {
    validate_element(document, node_id).map_err(|_| CoreError::InvalidMutation {
        reason: "parent must be an element".to_owned(),
    })
}

fn validate_element(document: &HtmlDocument, node_id: NodeId) -> Result<(), CoreError> {
    if live_node(document, node_id)?.is_element() {
        Ok(())
    } else {
        Err(CoreError::InvalidMutation {
            reason: "operation requires an element node".to_owned(),
        })
    }
}

fn validate_insertion(
    document: &HtmlDocument,
    parent_id: NodeId,
    child_id: NodeId,
) -> Result<(), CoreError> {
    if parent_id == child_id || upstream::is_descendant(document, child_id, parent_id) {
        Err(CoreError::InvalidMutation {
            reason: "node cannot be inserted into itself or its descendants".to_owned(),
        })
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_calls_reject_a_non_owning_thread() {
        let other_thread = match thread::spawn(|| thread::current().id()).join() {
            Ok(thread_id) => thread_id,
            Err(payload) => std::panic::resume_unwind(payload),
        };
        let mut core = Core::new(CoreOptions::default()).unwrap();
        core.thread = other_thread;
        assert_eq!(core.drain_diagnostics(), Err(CoreError::WrongThread));
    }
}
