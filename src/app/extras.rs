//! State and helpers for the grid toolbar (sort / filter chips / card size),
//! multi-selection, the replace-conflict dialog, side-by-side "original vs
//! replaced" previews and the Full Preview viewer tools (mip level, channel
//! isolation, slice / face).
//!
//! Everything here is UI-side: none of it changes how files are parsed,
//! patched or saved.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

use eframe::egui;
use egui::{TextureHandle, Vec2};

use super::preview::{self, DecodedPreview};
use super::settings::Settings;
use super::state::{AppState, Tab};

// ---------------------------------------------------------------------------
// Sorting and filtering
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum SortMode {
    #[default]
    FileOrder,
    Name,
    Size,
    ModifiedFirst,
}

impl SortMode {
    pub(super) const ALL: [Self; 4] =
        [Self::FileOrder, Self::Name, Self::Size, Self::ModifiedFirst];

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::FileOrder => "File order",
            Self::Name => "Name",
            Self::Size => "Largest first",
            Self::ModifiedFirst => "Modified first",
        }
    }

    pub(super) const fn key(self) -> &'static str {
        match self {
            Self::FileOrder => "file",
            Self::Name => "name",
            Self::Size => "size",
            Self::ModifiedFirst => "modified",
        }
    }

    pub(super) fn from_key(key: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|mode| mode.key() == key)
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum FormatFilter {
    #[default]
    Any,
    Dxt1,
    Dxt2,
    Dxt3,
    Dxt4,
    Dxt5,
    Argb,
}

impl FormatFilter {
    /// DXT2 and DXT4 (premultiplied alpha) are obsolete, but the game still
    /// ships textures that use them, so they get their own entries.
    pub(super) const ALL: [Self; 7] = [
        Self::Any,
        Self::Dxt1,
        Self::Dxt2,
        Self::Dxt3,
        Self::Dxt4,
        Self::Dxt5,
        Self::Argb,
    ];

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Any => "Any format",
            Self::Dxt1 => "DXT1 (BC1)",
            Self::Dxt2 => "DXT2 (BC2, premult.)",
            Self::Dxt3 => "DXT3 (BC2)",
            Self::Dxt4 => "DXT4 (BC3, premult.)",
            Self::Dxt5 => "DXT5 (BC3)",
            Self::Argb => "A8R8G8B8",
        }
    }

    fn matches(self, dds_bytes: &[u8]) -> bool {
        let label = preview::format_pixel_format(dds_bytes);
        match self {
            Self::Any => true,
            Self::Dxt1 => label.contains("BC1"),
            Self::Dxt2 => label.contains("DXT2"),
            Self::Dxt3 => label.contains("BC2") && !label.contains("DXT2"),
            Self::Dxt4 => label.contains("DXT4"),
            Self::Dxt5 => label.contains("BC3") && !label.contains("DXT4"),
            Self::Argb => label.contains("A8R8G8B8"),
        }
    }
}

/// Chips above the grid. Every active chip must match (logical AND).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct CardFilter {
    pub(super) modified: bool,
    pub(super) cube: bool,
    pub(super) volume: bool,
    pub(super) format: FormatFilter,
}

impl CardFilter {
    pub(super) fn is_active(&self) -> bool {
        self.modified || self.cube || self.volume || self.format != FormatFilter::Any
    }

    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    fn matches(&self, dds_bytes: &[u8], unsaved: bool) -> bool {
        (!self.modified || unsaved)
            && (!self.cube || is_cubemap(dds_bytes))
            && (!self.volume || super::volume::volume_depth(dds_bytes) > 1)
            && self.format.matches(dds_bytes)
    }
}

/// `DDSCAPS2_CUBEMAP`
pub(super) fn is_cubemap(dds_bytes: &[u8]) -> bool {
    dds_bytes.len() >= 116
        && u32::from_le_bytes([
            dds_bytes[112],
            dds_bytes[113],
            dds_bytes[114],
            dds_bytes[115],
        ]) & 0x200
            != 0
}

/// Small corner badge for textures that are not plain 2D images.
pub(super) fn card_badge(dds_bytes: &[u8]) -> Option<&'static str> {
    if is_cubemap(dds_bytes) {
        Some("CUBE")
    } else if super::volume::volume_depth(dds_bytes) > 1 {
        Some("3D")
    } else {
        None
    }
}

/// Indices to show, in display order: search result (if any) -> chips -> sort.
///
/// Sorting is only meaningful for a flat grid. Grouped (multi-file gallery)
/// grids rely on ascending indices to find each file's section, so callers
/// pass `allow_sort = false` there and the order stays ascending.
pub(super) fn visible_indices(
    tab: &Tab,
    search: Option<&[usize]>,
    filter: &CardFilter,
    sort: SortMode,
    allow_sort: bool,
) -> Option<Vec<usize>> {
    let sorting = allow_sort && sort != SortMode::FileOrder;
    if search.is_none() && !filter.is_active() && !sorting {
        return None;
    }
    let total = AppState::total_textures_in_tab(tab);
    let mut indices: Vec<usize> = match search {
        Some(found) => found.to_vec(),
        None => (0..total).collect(),
    };
    if filter.is_active() {
        indices.retain(|&index| {
            AppState::dds_by_index(tab, index).is_some_and(|dds| {
                filter.matches(dds.bytes.as_ref(), AppState::is_index_unsaved(tab, index))
            })
        });
    }
    if sorting {
        let key = |index: usize| AppState::dds_by_index(tab, index);
        match sort {
            SortMode::FileOrder => {}
            SortMode::Name => indices.sort_by_cached_key(|&index| {
                key(index)
                    .map(|d| d.name.to_lowercase())
                    .unwrap_or_default()
            }),
            SortMode::Size => indices.sort_by_key(|&index| {
                std::cmp::Reverse(
                    key(index).map_or(0, |d| u64::from(d.width) * u64::from(d.height)),
                )
            }),
            SortMode::ModifiedFirst => indices
                .sort_by_key(|&index| std::cmp::Reverse(AppState::is_index_unsaved(tab, index))),
        }
    }
    Some(indices)
}

// ---------------------------------------------------------------------------
// Replace conflict (shown before anything is changed)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub(super) struct DdsSummary {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) mips: u32,
    pub(super) format: String,
}

#[derive(Clone, Debug)]
pub(super) struct ReplaceConflict {
    pub(super) tab_id: usize,
    pub(super) index: usize,
    pub(super) path: std::path::PathBuf,
    pub(super) name: String,
    pub(super) original: DdsSummary,
    pub(super) received: DdsSummary,
    pub(super) size_differs: bool,
    pub(super) mips_differ: bool,
    pub(super) format_differs: bool,
    pub(super) is_volume: bool,
    pub(super) is_streamtex: bool,
}

impl ReplaceConflict {
    /// A volume's depth cannot be changed, so no override is offered for it.
    pub(super) fn can_override(&self) -> bool {
        !self.is_volume
    }
}

// ---------------------------------------------------------------------------
// Auxiliary previews (original vs replaced, mip level, channel)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub(super) enum Channel {
    #[default]
    Rgba,
    /// Colour only: alpha forced to opaque.
    Rgb,
    R,
    G,
    B,
    A,
}

impl Channel {
    pub(super) const ALL: [Self; 6] = [Self::Rgba, Self::Rgb, Self::R, Self::G, Self::B, Self::A];

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Rgba => "RGBA",
            Self::Rgb => "RGB",
            Self::R => "R",
            Self::G => "G",
            Self::B => "B",
            Self::A => "A",
        }
    }

    /// Rewrites straight-alpha RGBA pixels in place.
    pub(super) fn apply(self, pixels: &mut [u8]) {
        for px in pixels.as_chunks_mut::<4>().0.iter_mut() {
            let value = match self {
                Self::Rgba => return,
                Self::Rgb => {
                    px[3] = 255;
                    continue;
                }
                Self::R => px[0],
                Self::G => px[1],
                Self::B => px[2],
                Self::A => px[3],
            };
            px[0] = value;
            px[1] = value;
            px[2] = value;
            px[3] = 255;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum AuxKind {
    /// Small preview, like the inspector thumbnail.
    Thumb,
    /// Full-size preview of one mip level with a channel filter.
    Level { level: usize, channel: Channel },
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) struct AuxKey {
    ptr: usize,
    len: usize,
    kind: AuxKind,
}

/// What a caller sees for a requested auxiliary preview.
pub(super) enum AuxView {
    Ready(TextureHandle),
    Loading,
    Failed,
}

pub(super) enum AuxState {
    Loading,
    Ready(TextureHandle),
    Failed,
}

type AuxResult = (AuxKey, Result<DecodedPreview, String>);

const AUX_CACHE_ENTRIES: usize = 10;

/// Decodes extra previews on short-lived worker threads and caches the
/// resulting textures. Keyed by the *identity* of the DDS bytes, so a replaced
/// texture (a new allocation) can never show a stale image.
pub(super) struct Aux {
    map: HashMap<AuxKey, AuxState>,
    order: VecDeque<AuxKey>,
    tx: Sender<AuxResult>,
    rx: Receiver<AuxResult>,
}

impl Default for Aux {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
            tx,
            rx,
        }
    }
}

impl Aux {
    fn key(bytes: &Arc<[u8]>, kind: AuxKind) -> AuxKey {
        AuxKey {
            ptr: Arc::as_ptr(bytes).cast::<u8>() as usize,
            len: bytes.len(),
            kind,
        }
    }

    /// Returns the texture once decoded; starts decoding on first request.
    pub(super) fn get(
        &mut self,
        ctx: &egui::Context,
        bytes: &Arc<[u8]>,
        kind: AuxKind,
    ) -> Option<TextureHandle> {
        match self.get_state(ctx, bytes, kind) {
            AuxView::Ready(texture) => Some(texture),
            AuxView::Loading | AuxView::Failed => None,
        }
    }

    /// Like [`Self::get`], but tells "still decoding" apart from "cannot decode".
    pub(super) fn get_state(
        &mut self,
        ctx: &egui::Context,
        bytes: &Arc<[u8]>,
        kind: AuxKind,
    ) -> AuxView {
        let key = Self::key(bytes, kind);
        match self.map.get(&key) {
            Some(AuxState::Ready(texture)) => return AuxView::Ready(texture.clone()),
            Some(AuxState::Loading) => return AuxView::Loading,
            Some(AuxState::Failed) => return AuxView::Failed,
            None => {}
        }
        self.map.insert(key, AuxState::Loading);
        self.order.push_back(key);
        let bytes = bytes.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = crate::runtime::run_guarded(|| match kind {
                AuxKind::Thumb => preview::decode_dds_preview_image(&bytes),
                AuxKind::Level { level, channel } => {
                    let (size, mut pixels) = preview::decode_dds_level(&bytes, level)?;
                    channel.apply(&mut pixels);
                    Ok((size, pixels))
                }
            });
            let _ = tx.send((key, result));
            ctx.request_repaint();
        });
        AuxView::Loading
    }

    /// True while any decode is still running (keeps the UI repainting).
    pub(super) fn is_busy(&self) -> bool {
        self.map.values().any(|s| matches!(s, AuxState::Loading))
    }

    pub(super) fn poll(&mut self, ctx: &egui::Context) {
        while let Ok((key, result)) = self.rx.try_recv() {
            let state = match result {
                Ok((size, pixels)) => {
                    match preview::upload_decoded_preview(ctx, "aux_preview", size, &pixels) {
                        Ok(texture) => AuxState::Ready(texture),
                        Err(_) => AuxState::Failed,
                    }
                }
                Err(_) => AuxState::Failed,
            };
            if let Some(slot) = self.map.get_mut(&key) {
                *slot = state;
            }
        }
        // Keep the cache small: drop the oldest finished entries.
        while self.order.len() > AUX_CACHE_ENTRIES {
            let Some(old) = self.order.pop_front() else {
                break;
            };
            if matches!(self.map.get(&old), Some(AuxState::Loading)) {
                self.order.push_back(old);
                break;
            }
            self.map.remove(&old);
        }
    }
}

// ---------------------------------------------------------------------------
// Full Preview viewer options
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct ViewerOptions {
    pub(super) mip: usize,
    pub(super) channel: Channel,
    /// Slice of a volume or face of a cubemap shown alone (None = everything).
    pub(super) layer: Option<usize>,
}

pub(super) const CUBE_FACE_NAMES: [&str; 6] = ["+X", "-X", "+Y", "-Y", "+Z", "-Z"];
/// Tile (column, row) of each cubemap face inside the 4x3 cross preview.
pub(super) const CUBE_FACE_TILES: [(usize, usize); 6] =
    [(2, 1), (0, 1), (1, 0), (1, 2), (1, 1), (3, 1)];

/// UV rectangle of one slice (volume strip) or face (cube cross).
pub(super) fn layer_uv(is_cube: bool, depth: u32, layer: usize) -> Option<egui::Rect> {
    if is_cube {
        let (tx, ty) = *CUBE_FACE_TILES.get(layer)?;
        Some(egui::Rect::from_min_max(
            egui::pos2(tx as f32 / 4.0, ty as f32 / 3.0),
            egui::pos2((tx + 1) as f32 / 4.0, (ty + 1) as f32 / 3.0),
        ))
    } else if depth > 1 && (layer as u32) < depth {
        let d = depth as f32;
        Some(egui::Rect::from_min_max(
            egui::pos2(0.0, layer as f32 / d),
            egui::pos2(1.0, (layer + 1) as f32 / d),
        ))
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// The bundle stored in AppState
// ---------------------------------------------------------------------------

#[derive(Default)]
pub(super) struct Extras {
    pub(super) settings: Settings,
    /// 0.0 until the layout is initialised on the first frames.
    pub(super) card_size: f32,
    pub(super) layout_stage: u8,
    pub(super) layout_frames: u32,
    pub(super) auto_zoom: f32,
    pub(super) current_zoom: f32,
    pub(super) window_points: Vec2,
    pub(super) sort: SortMode,
    pub(super) filter: CardFilter,
    pub(super) selection: BTreeSet<usize>,
    pub(super) selection_tab: Option<usize>,
    pub(super) anchor: Option<usize>,
    pub(super) conflict: Option<ReplaceConflict>,
    /// Show the original (pre-replace) texture instead of the current one.
    pub(super) compare_original: bool,
    pub(super) viewer: ViewerOptions,
    pub(super) viewer_for: Option<(usize, usize)>,
    pub(super) aux: Aux,
    pub(super) undo_stack: Vec<(usize, usize)>,
    /// Restricts the next Batch Replace to these texture indices.
    pub(super) batch_only: Option<HashSet<usize>>,
    /// Set by keyboard navigation; the grid scrolls this texture into view.
    pub(super) scroll_to: Option<usize>,
    /// First and one-past-last row drawn last frame (flat grid).
    pub(super) visible_rows: std::cell::Cell<(usize, usize)>,
}

impl AppState {
    // ----- selection ---------------------------------------------------------

    fn selection_matches_tab(&self) -> bool {
        self.x.selection_tab.is_some() && self.x.selection_tab == self.active_tab_id
    }

    /// Indices the toolbar actions apply to: the multi-selection when there is
    /// one, otherwise just the single selected texture.
    pub(super) fn selected_indices(&self) -> Vec<usize> {
        if self.selection_matches_tab() && !self.x.selection.is_empty() {
            return self.x.selection.iter().copied().collect();
        }
        self.active_tab()
            .and_then(|tab| tab.selected_index)
            .into_iter()
            .collect()
    }

    pub(super) fn has_multi_selection(&self) -> bool {
        self.selection_matches_tab() && self.x.selection.len() > 1
    }

    pub(super) fn is_in_selection(&self, index: usize) -> bool {
        self.selection_matches_tab() && self.x.selection.contains(&index)
    }

    /// Click handling: plain = single, Ctrl/Cmd = toggle, Shift = range over the
    /// currently displayed `order`.
    pub(super) fn click_card(&mut self, index: usize, modifiers: egui::Modifiers, order: &[usize]) {
        let Some(tab_id) = self.active_tab_id else {
            return;
        };
        if !self.selection_matches_tab() {
            self.x.selection.clear();
            self.x.selection_tab = Some(tab_id);
            self.x.anchor = None;
        }
        let primary = self.active_tab().and_then(|t| t.selected_index);
        if modifiers.shift {
            let anchor = self.x.anchor.or(primary).unwrap_or(index);
            let a = order.iter().position(|&i| i == anchor);
            let b = order.iter().position(|&i| i == index);
            if let (Some(a), Some(b)) = (a, b) {
                let (lo, hi) = (a.min(b), a.max(b));
                if !modifiers.command {
                    self.x.selection.clear();
                }
                self.x.selection.extend(order[lo..=hi].iter().copied());
            } else {
                self.x.selection.insert(index);
            }
        } else if modifiers.command {
            if self.x.selection.is_empty() {
                if let Some(p) = primary {
                    self.x.selection.insert(p);
                }
            }
            if !self.x.selection.remove(&index) {
                self.x.selection.insert(index);
            }
            self.x.anchor = Some(index);
        } else {
            self.x.selection.clear();
            self.x.anchor = Some(index);
        }
        if self.x.selection.len() <= 1 && !modifiers.command && !modifiers.shift {
            self.x.selection.clear();
        }
        if let Some(tab) = self.active_tab_mut() {
            tab.selected_index = Some(index);
        }
    }

    pub(super) fn select_all(&mut self, order: &[usize]) {
        let Some(tab_id) = self.active_tab_id else {
            return;
        };
        self.x.selection_tab = Some(tab_id);
        self.x.selection = order.iter().copied().collect();
        self.x.anchor = order.first().copied();
        if let Some(first) = order.first().copied() {
            if let Some(tab) = self.active_tab_mut() {
                if tab.selected_index.is_none() {
                    tab.selected_index = Some(first);
                }
            }
        }
    }

    pub(super) fn clear_selection(&mut self) {
        self.x.selection.clear();
        self.x.anchor = None;
    }

    /// Drops multi-selection state that belongs to another tab.
    pub(super) fn sync_selection_tab(&mut self) {
        if self.x.selection_tab != self.active_tab_id {
            self.x.selection.clear();
            self.x.anchor = None;
            self.x.selection_tab = self.active_tab_id;
        }
    }

    // ----- undo / revert -------------------------------------------------------

    /// Restores one texture from its pre-replace backup.
    pub(super) fn revert_index(&mut self, tab_id: usize, index: usize) -> bool {
        let Some(tab) = self.tab_mut_by_id(tab_id) else {
            return false;
        };
        let Some(backup) = tab.replace_backups.remove(&index) else {
            return false;
        };
        let name = backup.name.clone();
        if let Some(entry) = AppState::dds_by_index_mut(tab, index) {
            *entry = backup;
        }
        tab.has_unsaved_changes = !tab.replace_backups.is_empty();
        self.invalidate_preview(tab_id, index);
        self.x
            .undo_stack
            .retain(|&(t, i)| (t, i) != (tab_id, index));
        self.log(&if name.is_empty() {
            "Reverted texture".to_string()
        } else {
            format!("Reverted texture: {name}")
        });
        true
    }

    /// Reverts every selected texture that has unsaved changes.
    pub(super) fn revert_selected(&mut self) {
        let Some(tab_id) = self.active_tab_id else {
            return;
        };
        let mut count = 0;
        for index in self.selected_indices() {
            if self.revert_index(tab_id, index) {
                count += 1;
            }
        }
        if count > 1 {
            self.log(&format!("Reverted {count} textures"));
        }
        self.error_message = None;
    }

    /// Ctrl+Z: undo the most recent replace that is still pending.
    pub(super) fn undo_last_replace(&mut self) {
        while let Some((tab_id, index)) = self.x.undo_stack.pop() {
            let pending = self
                .tab_by_id(tab_id)
                .is_some_and(|tab| tab.replace_backups.contains_key(&index));
            if pending && self.revert_index(tab_id, index) {
                if self.active_tab_id == Some(tab_id) {
                    if let Some(tab) = self.active_tab_mut() {
                        tab.selected_index = Some(index);
                    }
                }
                return;
            }
        }
    }

    // ----- multi export -----------------------------------------------------------

    /// Exports the selected textures into a folder chosen by the user.
    pub(super) fn export_selected_to_folder(&mut self) {
        let indices = self.selected_indices();
        if indices.is_empty() {
            return;
        }
        let mut start = rfd::FileDialog::new().set_title("Export selected textures to");
        if let Some(dir) = &self.x.settings.last_dir {
            start = start.set_directory(dir);
        }
        let Some(folder) = start.pick_folder() else {
            return;
        };
        self.x.settings.last_dir = Some(folder.clone());
        let mut written = 0usize;
        let mut used = HashSet::new();
        let mut failure = None;
        if let Some(tab) = self.active_tab() {
            for index in indices {
                let Some(dds) = AppState::dds_by_index(tab, index) else {
                    continue;
                };
                let mut name = super::widgets::dds_export_name(&dds.name, index);
                if !used.insert(name.to_lowercase()) {
                    let stem = name.trim_end_matches(".dds").trim_end_matches(".DDS");
                    name = format!("{stem}_{index}.dds");
                    used.insert(name.to_lowercase());
                }
                match std::fs::write(folder.join(&name), Self::export_bytes(dds)) {
                    Ok(()) => written += 1,
                    Err(err) => {
                        failure = Some(format!("Could not write {name}: {err}"));
                        break;
                    }
                }
            }
        }
        match failure {
            Some(message) => self.report_error(message),
            None => self.log(&format!(
                "Exported {written} textures to {}",
                folder.display()
            )),
        }
    }

    // ----- replace conflicts --------------------------------------------------------

    /// Builds the conflict description shown before anything is overridden.
    pub(super) fn conflict_from_error(
        &self,
        tab_id: usize,
        index: usize,
        path: &std::path::Path,
        error: &str,
    ) -> Option<ReplaceConflict> {
        let is_mismatch = error.contains("Size mismatch")
            || error.contains("Mip count differs")
            || error.contains("Format mismatch");
        if !is_mismatch {
            return None;
        }
        let tab = self.tab_by_id(tab_id)?;
        let original = AppState::dds_by_index(tab, index)?;
        let file_type = AppState::file_type_by_index(tab, index)?;
        let received_bytes = std::fs::read(path).ok()?;
        let patched = preview::patch_legacy_fourcc(&received_bytes);
        let (w, h, mips, _) = texembed::parse_dds_header(&patched).ok()?;
        let name = if original.name.is_empty() {
            format!("texture_{index}")
        } else {
            original.name.clone()
        };
        Some(ReplaceConflict {
            tab_id,
            index,
            path: path.to_path_buf(),
            name,
            original: DdsSummary {
                width: original.width,
                height: original.height,
                mips: original.mipmap_count,
                format: preview::format_pixel_format(original.bytes.as_ref()),
            },
            received: DdsSummary {
                width: w,
                height: h,
                mips,
                format: preview::format_pixel_format(&patched),
            },
            size_differs: error.contains("Size mismatch"),
            mips_differ: error.contains("Mip count differs"),
            format_differs: error.contains("Format mismatch"),
            is_volume: super::volume::volume_depth(original.bytes.as_ref()) >= 2,
            is_streamtex: matches!(file_type, texembed::FileType::Streamtex),
        })
    }

    /// Enables only the tweaks the conflict needs, then retries the replace.
    pub(super) fn accept_conflict(&mut self) {
        let Some(conflict) = self.x.conflict.take() else {
            return;
        };
        if !conflict.can_override() {
            return;
        }
        if conflict.size_differs || conflict.mips_differ {
            self.resize_on_replace = true;
        } else if conflict.is_streamtex {
            self.streamtex_allow_resize = true;
        } else {
            self.patch_header_on_replace = true;
        }
        if conflict.is_streamtex {
            // Without the sidecar patch the game would read shifted records.
            self.streamtex_patch_sidecar = true;
        }
        self.log(&format!(
            "Allowed a different {} for this replace (Tweaks updated)",
            match (
                conflict.size_differs || conflict.mips_differ,
                conflict.format_differs
            ) {
                (true, true) => "size, mip count and compression",
                (true, false) => "size / mip count",
                _ => "compression",
            }
        ));
        self.replace_from_path(conflict.tab_id, conflict.index, &conflict.path);
    }

    // ----- settings -------------------------------------------------------------------

    /// Collects the live values into `settings` and writes the file.
    pub(super) fn persist_settings(&mut self) {
        let zoom = self.x.current_zoom;
        let user_zoom = zoom > 0.0 && (zoom - self.x.auto_zoom).abs() > 0.01;
        let s = &mut self.x.settings;
        if self.x.card_size > 0.0 {
            s.card_size = Some(self.x.card_size);
        }
        s.transparency = Some(self.show_transparency_bg);
        s.zoom = user_zoom.then_some(zoom);
        if self.x.window_points.x > 0.0 && zoom > 0.0 {
            // Stored in zoom-independent points so a different auto zoom on
            // the next start cannot make the window grow or shrink.
            s.window_size = Some([self.x.window_points.x * zoom, self.x.window_points.y * zoom]);
        }
        s.sort = Some(self.x.sort.key().to_string());
        s.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_isolate_and_opaque() {
        let src = [10u8, 20, 30, 40];
        for (channel, expect) in [
            (Channel::Rgba, [10, 20, 30, 40]),
            (Channel::Rgb, [10, 20, 30, 255]),
            (Channel::R, [10, 10, 10, 255]),
            (Channel::G, [20, 20, 20, 255]),
            (Channel::B, [30, 30, 30, 255]),
            (Channel::A, [40, 40, 40, 255]),
        ] {
            let mut px = src;
            channel.apply(&mut px);
            assert_eq!(px, expect, "{channel:?}");
        }
    }

    #[test]
    fn layer_uv_covers_slices_and_faces() {
        let slice = layer_uv(false, 4, 2).unwrap();
        assert_eq!((slice.min.y, slice.max.y), (0.5, 0.75));
        assert!(layer_uv(false, 4, 4).is_none());
        let face = layer_uv(true, 1, 4).unwrap(); // +Z = centre tile
        assert_eq!((face.min.x, face.min.y), (0.25, 1.0 / 3.0));
        assert!(layer_uv(true, 1, 6).is_none());
    }

    #[test]
    fn sort_keys_round_trip() {
        for mode in SortMode::ALL {
            assert_eq!(SortMode::from_key(mode.key()), mode);
        }
        assert_eq!(SortMode::from_key("nonsense"), SortMode::FileOrder);
    }

    // ----- headless UI tests ---------------------------------------------------

    use std::collections::HashMap;
    use std::path::PathBuf;

    use texembed::{DdsInfo, FileType, TextureFile};

    fn dds_bytes(w: u32, h: u32, fourcc: &[u8; 4], cube: bool) -> Vec<u8> {
        let mut b = vec![0u8; 128 + 64];
        b[0..4].copy_from_slice(b"DDS ");
        b[12..16].copy_from_slice(&h.to_le_bytes());
        b[16..20].copy_from_slice(&w.to_le_bytes());
        b[28..32].copy_from_slice(&1u32.to_le_bytes());
        b[84..88].copy_from_slice(fourcc);
        if cube {
            b[112..116].copy_from_slice(&0x200u32.to_le_bytes());
        }
        b
    }

    fn info(name: &str, w: u32, h: u32, fourcc: &[u8; 4], cube: bool, i: usize) -> DdsInfo {
        DdsInfo {
            name: name.to_string(),
            bytes: dds_bytes(w, h, fourcc, cube).into(),
            width: w,
            height: h,
            mipmap_count: 1,
            pixel_format: u32::from_le_bytes(*fourcc),
            catalog_index: 0,
            entry_index: i,
            modified: false,
        }
    }

    fn test_state() -> AppState {
        let list = vec![
            info("zeta", 64, 64, b"DXT1", false, 0),
            info("Alpha", 256, 128, b"DXT5", false, 1),
            info("sky", 32, 32, b"DXT1", true, 2),
            info("mid", 128, 128, b"DXT5", false, 3),
        ];
        let tab = Tab {
            id: 1,
            file: TextureFile {
                file_type: FileType::Textures,
                path: PathBuf::from("t.textures"),
                dds_list: list,
                original_bytes: Vec::new(),
                streamtex_layout: None,
            },
            selected_index: Some(0),
            has_unsaved_changes: false,
            show_full_preview: false,
            full_preview_zoom: 1.0,
            full_preview_pan: Vec2::ZERO,
            replace_backups: HashMap::new(),
            folder_gallery: None,
        };
        let mut state = AppState {
            active_tab_id: Some(1),
            tabs: vec![tab],
            ..Default::default()
        };
        state.x.card_size = 120.0;
        state.x.selection_tab = Some(1);
        state
    }

    fn frame(ctx: &egui::Context, state: &mut AppState) {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            state.x.aux.poll(ctx);
            super::super::panels_shell::draw(state, ctx);
            super::super::panel_central::draw(state, ctx);
        });
    }

    #[test]
    fn sort_and_filter_chips_pick_the_right_textures() {
        let state = test_state();
        let tab = state.active_tab().unwrap();
        let none = CardFilter::default();
        assert!(visible_indices(tab, None, &none, SortMode::FileOrder, true).is_none());
        assert_eq!(
            visible_indices(tab, None, &none, SortMode::Name, true).unwrap(),
            vec![1, 3, 2, 0] // Alpha, mid, sky, zeta (case-insensitive)
        );
        assert_eq!(
            visible_indices(tab, None, &none, SortMode::Size, true).unwrap(),
            vec![1, 3, 0, 2]
        );
        let cube = CardFilter {
            cube: true,
            ..Default::default()
        };
        assert_eq!(
            visible_indices(tab, None, &cube, SortMode::FileOrder, true).unwrap(),
            vec![2]
        );
        let bc3 = CardFilter {
            format: FormatFilter::Dxt5,
            ..Default::default()
        };
        assert_eq!(
            visible_indices(tab, None, &bc3, SortMode::FileOrder, true).unwrap(),
            vec![1, 3]
        );
        // grouped grids must stay ascending even when a sort is chosen
        assert_eq!(
            visible_indices(tab, None, &bc3, SortMode::Name, false).unwrap(),
            vec![1, 3]
        );
        // search result is narrowed further by chips
        assert_eq!(
            visible_indices(tab, Some(&[0, 1, 2]), &bc3, SortMode::FileOrder, true).unwrap(),
            vec![1]
        );
    }

    #[test]
    fn multi_selection_click_shift_ctrl() {
        let mut state = test_state();
        let order = [0usize, 1, 2, 3];
        let none = egui::Modifiers::NONE;
        let ctrl = egui::Modifiers::COMMAND;
        let shift = egui::Modifiers::SHIFT;
        state.click_card(1, none, &order);
        assert_eq!(state.selected_indices(), vec![1]);
        assert!(!state.has_multi_selection());
        state.click_card(3, shift, &order);
        assert_eq!(state.selected_indices(), vec![1, 2, 3]);
        state.click_card(2, ctrl, &order); // toggle off
        assert_eq!(state.selected_indices(), vec![1, 3]);
        state.click_card(0, none, &order); // plain click resets
        assert_eq!(state.selected_indices(), vec![0]);
        state.select_all(&order);
        assert_eq!(state.selected_indices().len(), 4);
        state.clear_selection();
        assert_eq!(state.selected_indices(), vec![0]);
    }

    #[test]
    fn revert_and_ctrl_z_restore_the_original() {
        let mut state = test_state();
        let original = state.active_tab().unwrap().file.dds_list[1].clone();
        {
            let tab = state.active_tab_mut().unwrap();
            tab.replace_backups.insert(1, original.clone());
            tab.file.dds_list[1].width = 999;
            tab.has_unsaved_changes = true;
        }
        state.x.undo_stack.push((1, 1));
        state.undo_last_replace();
        let tab = state.active_tab().unwrap();
        assert_eq!(tab.file.dds_list[1].width, original.width);
        assert!(!tab.has_unsaved_changes);
        assert!(tab.replace_backups.is_empty());
        // nothing left to undo: harmless
        state.undo_last_replace();
    }

    #[test]
    fn new_ui_renders_in_every_mode_without_panicking() {
        let ctx = egui::Context::default();
        let mut state = test_state();
        frame(&ctx, &mut state);
        for mode in SortMode::ALL {
            state.x.sort = mode;
            frame(&ctx, &mut state);
        }
        state.x.filter = CardFilter {
            cube: true,
            ..Default::default()
        };
        frame(&ctx, &mut state);
        state.x.filter = CardFilter {
            modified: true,
            volume: true,
            ..Default::default()
        };
        frame(&ctx, &mut state); // matches nothing -> empty message
        state.x.filter.clear();
        let order = [0usize, 1, 2, 3];
        state.click_card(1, egui::Modifiers::NONE, &order);
        state.click_card(3, egui::Modifiers::SHIFT, &order);
        frame(&ctx, &mut state);
        // modified card + compare toggle + full preview with every tool
        {
            let tab = state.active_tab_mut().unwrap();
            let backup = tab.file.dds_list[1].clone();
            tab.replace_backups.insert(1, backup);
            tab.has_unsaved_changes = true;
            tab.selected_index = Some(1);
        }
        state.x.compare_original = true;
        frame(&ctx, &mut state);
        state.active_tab_mut().unwrap().show_full_preview = true;
        for channel in Channel::ALL {
            state.x.viewer.channel = channel;
            state.x.viewer.mip = 3;
            frame(&ctx, &mut state);
        }
        state.active_tab_mut().unwrap().selected_index = Some(2); // cubemap
        state.x.viewer.layer = Some(4);
        frame(&ctx, &mut state);
        // conflict dialog
        state.active_tab_mut().unwrap().show_full_preview = false;
        state.x.conflict = Some(ReplaceConflict {
            tab_id: 1,
            index: 0,
            path: PathBuf::from("x.dds"),
            name: "zeta".into(),
            original: DdsSummary {
                width: 64,
                height: 64,
                mips: 1,
                format: "BC1 (DXT1)".into(),
            },
            received: DdsSummary {
                width: 128,
                height: 128,
                mips: 8,
                format: "BC3 (DXT5)".into(),
            },
            size_differs: true,
            mips_differ: true,
            format_differs: true,
            is_volume: false,
            is_streamtex: false,
        });
        frame(&ctx, &mut state);
        assert!(state.x.conflict.is_some());
    }

    /// Real catalog: a mismatching DDS must raise the dialog (not just a log
    /// line), and "Allow and replace" must then complete the replacement.
    #[test]
    fn mismatching_replace_raises_conflict_then_can_be_allowed() {
        let Some(root) = std::env::var_os("TEXEMBED_SAMPLES") else {
            return;
        };
        let path = PathBuf::from(root)
            .join("genrics+volometric-single")
            .join("Musclecar_01_bodyPaint.textures");
        let Ok(file) = texembed::load_textures_file(path) else {
            return;
        };
        let original = file.dds_list[0].clone();
        let mut state = test_state();
        state.active_tab_mut().unwrap().file = file;

        // Same format, half the size.
        let mut bytes = original.bytes.to_vec();
        let (w, h) = (original.width / 2, original.height / 2);
        bytes[12..16].copy_from_slice(&h.to_le_bytes());
        bytes[16..20].copy_from_slice(&w.to_le_bytes());
        let blocks = (w.div_ceil(4) * h.div_ceil(4)) as usize;
        let block = if &bytes[84..88] == b"DXT1" { 8 } else { 16 };
        bytes.truncate(128 + blocks * block);
        bytes[28..32].copy_from_slice(&1u32.to_le_bytes());
        let dir = std::env::temp_dir().join(format!("texembed-conflict-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dds = dir.join("small.dds");
        std::fs::write(&dds, &bytes).unwrap();

        state.replace_from_path(1, 0, &dds);
        let conflict = state
            .x
            .conflict
            .clone()
            .expect("a dialog, not just a log line");
        assert!(conflict.size_differs && conflict.mips_differ);
        assert_eq!((conflict.received.width, conflict.received.height), (w, h));
        assert!(
            state.active_tab().unwrap().replace_backups.is_empty(),
            "nothing changed yet"
        );

        state.accept_conflict();
        assert!(state.resize_on_replace);
        let tab = state.active_tab().unwrap();
        assert!(tab.replace_backups.contains_key(&0));
        assert_eq!(tab.file.dds_list[0].width, w);
        assert!(tab.has_unsaved_changes);
        // and Ctrl+Z brings the original back
        state.undo_last_replace();
        assert_eq!(
            state.active_tab().unwrap().file.dds_list[0].width,
            original.width
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Regression: a long value in a property box (e.g. a cubemap's type) used
    /// to widen every box and button below it past the inspector's edge on
    /// small windows.
    #[test]
    fn long_property_values_do_not_widen_the_column() {
        let ctx = egui::Context::default();
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(600.0, 400.0),
            )),
            ..Default::default()
        };
        let mut widths = Vec::new();
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.scope(|ui| {
                    ui.set_max_width(210.0);
                    ui.columns(2, |cols| {
                        super::super::widgets::property_box(&mut cols[0], "Mipmaps", "8");
                        super::super::widgets::property_box(
                            &mut cols[1],
                            "Type",
                            "Cubemap (6 faces) with a very long description",
                        );
                    });
                    widths.push(ui.available_width());
                    super::super::widgets::property_box(
                        &mut *ui,
                        "Compression",
                        "B8G8R8A8 (A8R8G8B8) with a very long description",
                    );
                    widths.push(ui.available_width());
                    widths.push(ui.min_rect().width());
                })
            });
        });
        assert!(
            widths.iter().all(|w| *w <= 211.0),
            "column widened beyond its 210 px limit: {widths:?}"
        );
    }

    /// The toolbar and inspector must lay out (and wrap) at any window width.
    #[test]
    fn narrow_windows_render_toolbar_and_selection_bar() {
        for width in [560.0_f32, 760.0, 1000.0, 3000.0] {
            let ctx = egui::Context::default();
            let mut state = test_state();
            let order = [0usize, 1, 2, 3];
            state.click_card(0, egui::Modifiers::NONE, &order);
            state.click_card(2, egui::Modifiers::SHIFT, &order);
            state.x.filter.cube = true;
            for _ in 0..3 {
                let raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 640.0),
                    )),
                    ..Default::default()
                };
                let _ = ctx.run(raw, |ctx| {
                    super::super::panels_shell::draw(&mut state, ctx);
                    super::super::panel_central::draw(&mut state, ctx);
                });
            }
        }
    }

    #[test]
    fn format_filter_separates_every_dxt_flavour() {
        let cases: [(&[u8; 4], FormatFilter); 5] = [
            (b"DXT1", FormatFilter::Dxt1),
            (b"DXT2", FormatFilter::Dxt2),
            (b"DXT3", FormatFilter::Dxt3),
            (b"DXT4", FormatFilter::Dxt4),
            (b"DXT5", FormatFilter::Dxt5),
        ];
        for (fourcc, expected) in cases {
            let bytes = dds_bytes(8, 8, fourcc, false);
            for filter in FormatFilter::ALL {
                let should = filter == FormatFilter::Any || filter == expected;
                assert_eq!(
                    filter.matches(&bytes),
                    should,
                    "{} vs {filter:?}",
                    String::from_utf8_lossy(fourcc)
                );
            }
        }
    }
}
