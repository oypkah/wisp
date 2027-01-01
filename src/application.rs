//! Thin application controller coordinating platform events, background text
//! extraction, action evaluation, and dirty-only Direct2D rendering.

use std::rc::Rc;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, IsWindow, PostMessageW, WM_CONTEXTMENU, WM_HOTKEY, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP,
};
use windows::core::Result;

use crate::actions::action_registry::{ActionRegistry, EvaluatedActionItem};
use crate::actions::selection_action::{ActionEffect, ActionEnvironment};
use crate::constants::layout_metrics::{
    CURSOR_VERTICAL_OFFSET_DIP, MONITOR_EDGE_SAFETY_MARGIN_DIP, PILL_ARROW_HEIGHT_DIP,
    PILL_CORNER_RADIUS_DIP, TOOLTIP_GAP_DIP, TOOLTIP_HEIGHT_DIP,
};
use crate::constants::theme_palette::ThemeColors;
use crate::constants::update_constants::RELEASE_PAGE_URL;
use crate::constants::window_identifiers::{
    WM_APP_BEHAVIOR_CHANGED, WM_APP_DISMISS_OVERLAY, WM_APP_EXCHANGE_RATES_READY, WM_APP_KEYBOARD_SELECTION,
    WM_APP_LANGUAGE_CHANGED, WM_APP_OPEN_SETTINGS, WM_APP_OWN_WINDOW_CLOSED, WM_APP_PASTE_BUTTON_PRESSED,
    WM_APP_PENDING_COPY_CLICK, WM_APP_PENDING_COPY_DECIDED,
    WM_APP_PRACTICE_SUCCEEDED, WM_APP_SCREEN_TEXT_PRACTICE_SUCCEEDED, WM_APP_SCREEN_TEXT_READY,
    WM_APP_SELECTION_GESTURE, WM_APP_SELECTION_READY, WM_APP_TRAY_ICON_EVENT,
    WM_APP_UPDATE_PROGRESS, WM_APP_UPDATE_STATE_CHANGED,
};
use crate::domain::bubble_shape::{ArrowEdge, BubbleShape};
use crate::domain::geometry::{
    LogicalPoint, PhysicalPoint, PhysicalRect, PopupPlacementRequest, place_popup,
};
use crate::domain::keyboard_selection::KeyboardSelectionMode;
use crate::domain::keyboard_shortcut::ShortcutPurpose;
use crate::domain::selection_context::{SelectionContext, SelectionEditability};
use crate::domain::update_mode::UpdateMode;
use crate::exchange_rates::exchange_rate_provider::ExchangeRateProvider;
use crate::localization::ui_text::UiText;
use crate::platform::application_catalog::{executable_names_for_window, is_own_window};
use crate::platform::display_environment::{
    MonitorDescriptor, is_fullscreen_application_active, query_cursor_position,
    query_monitor_at_point, window_at,
};
use crate::platform::global_shortcuts::{GlobalShortcuts, pressed_shortcut};
use crate::platform::keyboard_selection_detector::KeyboardSelectionDetector;
use crate::platform::local_time::today;
use crate::platform::mouse_selection_detector::MouseSelectionDetector;
use crate::platform::overlay_dismissal_watcher::OverlayDismissalWatcher;
use crate::platform::overlay_window::{OverlayWindow, WindowMessageHandler};
use crate::platform::paste_button_press::PasteButtonPress;
use crate::platform::pending_copy_watcher::PendingCopyWatcher;
use crate::platform::shell_launcher::{
    is_application_installed_for, open_file_explorer, open_url,
};
use crate::platform::system_clipboard::write_clipboard_unicode_text;
use crate::platform::system_theme::{is_dark_theme_active, resolve_theme_colors};
use crate::platform::system_tray::{SystemTrayIcon, TrayMenuCommand};
use crate::platform::user_locale::{resolve_ui_text, user_regional_format};
use crate::rendering::action_bar_presenter::{ActionBarLayout, ActionBarPresenter};
use crate::rendering::composition_glass_surface::CompositionGlassSurface;
use crate::rendering::direct2d_canvas::Direct2dCanvas;
use crate::rendering::graphics_device::GraphicsDevice;
use crate::rendering::popup_menu::MenuStyle;
use crate::rendering::tooltip_window::{TooltipAnchor, TooltipWindow};
use crate::screen_text::region_selector::frame_screen_region;
use crate::screen_text::screen_text_reader::ScreenTextReader;
use crate::screen_text::text_recognizer::RecognitionFailure;
use crate::selection::selection_reader::{SelectionGesture, SelectionReader};
use crate::selection::selection_worker::{
    ExtractedSelection, ExtractionRequest, SelectionEdit, SelectionWorker,
};
use crate::settings::settings_store::SettingsStore;
use crate::settings::settings_window::{SettingsWindow, SettingsWindowServices};
use crate::settings::user_settings::{ThemePreference, UserSettings};
use crate::update::executable_replacement::start_downloaded_executable;
use crate::update::updater::{UpdateState, UpdateStep, UpdateTrigger, Updater};
use crate::welcome::welcome_layout::WelcomeStep;
use crate::welcome::welcome_window::WelcomeWindow;

/// Text read from the screen cannot be edited where it is.
const NO_TARGET_WINDOW: isize = 0;

struct ActiveOverlaySession {
    /// `None` while the bar only shows a message.
    selection: Option<ExtractedSelection>,
    evaluated_actions: Vec<EvaluatedActionItem>,
    layout: ActionBarLayout,
    shape: BubbleShape,
    arrow_edge: ArrowEdge,
    bounds: PhysicalRect,
    monitor: MonitorDescriptor,
    colors: ThemeColors,
    hovered_slot_index: Option<usize>,
    is_tracking_mouse_leave: bool,
    _dismissal_watcher: OverlayDismissalWatcher,
}

impl ActiveOverlaySession {
    fn slot_index_at(&self, client_x_px: i32, client_y_px: i32) -> Option<usize> {
        let scale = self.monitor.dpi_scale;
        self.layout.find_slot_at_point(LogicalPoint::new(
            scale.physical_to_logical_length(client_x_px),
            scale.physical_to_logical_length(client_y_px) - self.shape.body_top_dip(),
        ))
    }
}

pub struct ApplicationController {
    overlay_window_handle: HWND,
    graphics_device: GraphicsDevice,
    glass_surface: CompositionGlassSurface,
    tooltip_window: TooltipWindow,
    tray_icon: SystemTrayIcon,
    _mouse_detector: MouseSelectionDetector,
    action_registry: Rc<ActionRegistry>,
    selection_worker: SelectionWorker,
    screen_text_reader: ScreenTextReader,
    global_shortcuts: Rc<GlobalShortcuts>,
    /// Only exists while the bar opens by itself for the keyboard.
    keyboard_selection_detector: Option<KeyboardSelectionDetector>,
    updater: Rc<Updater>,
    /// Set while a new version waits until nobody would notice the restart.
    is_restart_pending: bool,
    exchange_rate_provider: ExchangeRateProvider,
    settings_store: Rc<SettingsStore>,
    settings_window_handle: Option<HWND>,
    welcome_window_handle: Option<HWND>,
    active_session: Option<ActiveOverlaySession>,
    /// Only exists while text selected in a text field has not been copied yet.
    pending_copy_watcher: Option<PendingCopyWatcher>,
    is_paused: bool,
}

impl ApplicationController {
    pub fn initialize(
        overlay_window_handle: HWND,
        selection_reader: Box<dyn SelectionReader>,
        action_registry: ActionRegistry,
        settings_store: SettingsStore,
    ) -> Result<Self> {
        let graphics_device = GraphicsDevice::initialize()?;
        let text = resolve_ui_text(settings_store.current().language);
        graphics_device.factories.set_text_locale(text.locale_name);
        let glass_surface =
            CompositionGlassSurface::attach_to_window(&graphics_device, overlay_window_handle)?;
        let tooltip_window = TooltipWindow::create(&graphics_device)?;
        let tray_icon = SystemTrayIcon::create(overlay_window_handle, text)?;
        let mouse_detector = MouseSelectionDetector::install(overlay_window_handle)?;

        let settings_store = Rc::new(settings_store);
        let first_welcome_step = first_welcome_step(&settings_store.current());
        let welcome_window_handle = first_welcome_step.and_then(|first_step| {
            let factories = graphics_device.factories.clone();
            let store = Rc::clone(&settings_store);
            WelcomeWindow::open(first_step, factories, store, overlay_window_handle).ok()
        });

        let mut controller = Self {
            overlay_window_handle,
            graphics_device,
            glass_surface,
            tooltip_window,
            tray_icon,
            _mouse_detector: mouse_detector,
            action_registry: Rc::new(action_registry),
            selection_worker: SelectionWorker::start(overlay_window_handle, selection_reader),
            screen_text_reader: ScreenTextReader::new(overlay_window_handle),
            global_shortcuts: Rc::new(GlobalShortcuts::new(overlay_window_handle)),
            keyboard_selection_detector: None,
            updater: Rc::new(Updater::new(overlay_window_handle)),
            is_restart_pending: false,
            exchange_rate_provider: ExchangeRateProvider::new(overlay_window_handle),
            settings_store,
            settings_window_handle: None,
            welcome_window_handle,
            active_session: None,
            pending_copy_watcher: None,
            is_paused: false,
        };
        controller.apply_behavior_settings();
        Ok(controller)
    }

    fn apply_behavior_settings(&mut self) {
        self.global_shortcuts.register(self.settings_store.current().active_shortcuts());
        self.update_keyboard_detection();
        PasteButtonPress::choose_button(self.settings_store.current().paste_button);
        self.check_for_update();
        self.install_update_automatically();
        self.respect_changed_update_mode();
    }

    /// Wisp listens to the keyboard only while that can open the bar.
    fn update_keyboard_detection(&mut self) {
        let mode = self.settings_store.current().keyboard_selection;
        let is_needed = mode == KeyboardSelectionMode::Automatic && !self.is_paused;
        if !is_needed {
            self.keyboard_selection_detector = None;
        } else if self.keyboard_selection_detector.is_none() {
            self.keyboard_selection_detector =
                KeyboardSelectionDetector::install(self.overlay_window_handle).ok();
        }
    }

    fn check_for_update(&self) {
        if self.settings_store.current().updates != UpdateMode::Off {
            self.updater.check_if_due();
        }
    }

    /// Only starts when a search has just ended or the settings have changed, so a
    /// download that fails is not repeated all the time.
    fn install_update_automatically(&self) {
        let settings = self.settings_store.current();
        let is_wanted = settings.updates == UpdateMode::Automatic
            && self.updater.newer_version() != settings.attempted_update;
        if is_wanted {
            self.updater.start_download(UpdateTrigger::Automatic);
        }
    }

    /// Offers a new version that is waiting for the restart, if Wisp may not install
    /// it by itself any more.
    fn respect_changed_update_mode(&mut self) {
        let is_automatic = self.settings_store.current().updates == UpdateMode::Automatic;
        if self.is_restart_pending && !is_automatic {
            self.is_restart_pending = false;
            self.updater.abandon_download();
        }
    }

    fn process_update_steps(&mut self) {
        while let Some(step) = self.updater.take_next_step() {
            match step {
                UpdateStep::StateChanged => self.install_update_automatically(),
                UpdateStep::DownloadFailed(trigger) => report_failed_update(trigger),
                UpdateStep::ReadyToRestart(UpdateTrigger::User) => {
                    self.restart_as_new_version(UpdateTrigger::User);
                }
                UpdateStep::ReadyToRestart(UpdateTrigger::Automatic) => {
                    self.is_restart_pending = true;
                    self.respect_changed_update_mode();
                }
            }
            self.notify_settings_window_of_update();
        }
    }

    fn restart_as_new_version(&mut self, trigger: UpdateTrigger) {
        self.is_restart_pending = false;
        if start_downloaded_executable().is_ok() {
            self.quit();
        } else {
            self.updater.abandon_download();
            report_failed_update(trigger);
        }
    }

    /// Finishes an automatic update at a moment when it interrupts nothing. The next
    /// chance is when the bar or a window of Wisp has been closed.
    fn restart_if_unnoticed(&mut self) {
        let is_window_open = [self.settings_window_handle, self.welcome_window_handle]
            .into_iter()
            .flatten()
            .any(|window| unsafe { IsWindow(Some(window)) }.as_bool());
        // The new version would not know that Wisp is paused.
        let is_in_use = self.active_session.is_some()
            || is_window_open
            || self.is_paused
            || self.pending_copy_watcher.is_some()
            || self.selection_worker.is_busy();
        if self.is_restart_pending && !is_in_use {
            let version = self.updater.newer_version();
            self.settings_store.update(|settings| settings.attempted_update = version);
            self.restart_as_new_version(UpdateTrigger::Automatic);
        }
    }

    fn decide_pending_copy(&mut self, is_copy_wanted: bool) {
        self.pending_copy_watcher = None;
        self.selection_worker.decide_pending_copy(is_copy_wanted);
    }

    fn on_click_while_copy_pending(&mut self) {
        let click_point = MouseSelectionDetector::latest_press().point;
        let is_on_text = self
            .pending_copy_watcher
            .as_ref()
            .is_some_and(|watcher| watcher.is_on_text(click_point));
        if !is_on_text {
            self.decide_pending_copy(true);
        }
    }

    fn on_paste_button_pressed(&mut self) {
        let Some(point) = PasteButtonPress::undecided_point() else {
            return;
        };
        let window = window_at(point);
        if is_own_window(window)
            || self.is_application_excluded(window)
            || is_fullscreen_application_active(self.overlay_window_handle)
        {
            self.decide_pending_copy(true);
            PasteButtonPress::pass_on();
        } else {
            self.pending_copy_watcher = None;
            self.selection_worker.request_paste_at_mouse();
        }
    }

    fn notify_settings_window_of_update(&self) {
        if let Some(settings_window) = self.settings_window_handle {
            notify_window(settings_window, WM_APP_UPDATE_STATE_CHANGED);
        }
    }

    fn quit(&mut self) {
        self.dismiss_overlay();
        OverlayWindow::request_close(self.overlay_window_handle);
    }

    fn ui_text(&self) -> &'static UiText {
        resolve_ui_text(self.settings_store.current().language)
    }

    fn action_environment(&self) -> ActionEnvironment {
        let settings = self.settings_store.current();
        let region = user_regional_format();
        let today = today();
        ActionEnvironment {
            text: resolve_ui_text(settings.language),
            assistant: settings.assistant,
            region,
            calculation_placement: settings.calculation_placement,
            today,
            target_currency: settings.target_currency.unwrap_or(region.currency),
            exchange_rates: self.exchange_rate_provider.availability(today),
        }
    }

    fn theme_colors(&self) -> ThemeColors {
        let settings = self.settings_store.current();
        resolve_theme_colors(settings.theme, settings.accent)
    }

    fn on_selection_gesture_detected(&mut self) {
        if self.is_paused || is_fullscreen_application_active(self.overlay_window_handle) {
            self.decide_pending_copy(true);
            return;
        }

        let snapshot = MouseSelectionDetector::read_latest_gesture_snapshot();
        let source_window = HWND(snapshot.source_window_handle as *mut _);
        if self.is_window_excluded(source_window, snapshot.cursor_point) {
            self.decide_pending_copy(true);
            return;
        }
        self.selection_worker.request_extraction(ExtractionRequest {
            source_window_handle: snapshot.source_window_handle,
            gesture: SelectionGesture::Mouse {
                start_point: snapshot.start_point,
                cursor_point: snapshot.cursor_point,
                is_on_text: snapshot.is_on_text,
            },
            copies_text: self.settings_store.current().copies_selection,
        });
    }

    fn request_keyboard_selection(&self, gesture: SelectionGesture) {
        if self.is_paused || is_fullscreen_application_active(self.overlay_window_handle) {
            return;
        }
        let active_window = unsafe { GetForegroundWindow() };
        if is_own_window(active_window) || self.is_application_excluded(active_window) {
            return;
        }
        self.selection_worker.request_extraction(ExtractionRequest {
            source_window_handle: active_window.0 as isize,
            gesture,
            copies_text: false,
        });
    }

    fn on_shortcut_pressed(&mut self, purpose: ShortcutPurpose) {
        match purpose {
            ShortcutPurpose::ReadScreenText => {
                self.read_screen_text();
                self.process_update_steps();
            }
            ShortcutPurpose::OpenForSelection => {
                self.request_keyboard_selection(SelectionGesture::Shortcut);
            }
        }
    }

    fn is_window_excluded(&self, window: HWND, cursor_point: PhysicalPoint) -> bool {
        if is_own_window(window) {
            return !self.welcome_window_handle.is_some_and(|welcome_window| {
                WelcomeWindow::is_practice_gesture(welcome_window, window, cursor_point)
            });
        }
        self.is_application_excluded(window)
    }

    fn is_application_excluded(&self, window: HWND) -> bool {
        let settings = self.settings_store.current();
        !settings.excluded_applications().is_empty()
            && executable_names_for_window(window)
                .iter()
                .any(|name| settings.is_application_excluded(name))
    }

    fn on_selection_extraction_ready(&mut self) {
        let Some(mut selection) = self.selection_worker.take_latest_result() else {
            return;
        };
        self.pending_copy_watcher = selection.pending_copy_areas.take().map(|text_areas| {
            PendingCopyWatcher::start(
                self.overlay_window_handle,
                selection.target_window_handle,
                text_areas,
            )
        });
        if self.is_paused || is_fullscreen_application_active(self.overlay_window_handle) {
            return;
        }

        let practised_window = self
            .welcome_window_handle
            .filter(|welcome_window| welcome_window.0 as isize == selection.target_window_handle);
        if self.open_bar_for(selection)
            && let Some(welcome_window) = practised_window
        {
            notify_window(welcome_window, WM_APP_PRACTICE_SUCCEEDED);
        }
    }

    /// Works while Wisp is paused and in every application, because the user
    /// asks for it.
    fn read_screen_text(&mut self) {
        self.dismiss_overlay();
        // The frame is drawn on a darkened screen, whatever the theme is.
        let accent = self.settings_store.current().accent;
        let frame_color = resolve_theme_colors(ThemePreference::Dark, accent).accent;
        if let Some(framed) = frame_screen_region(frame_color) {
            self.screen_text_reader.request_recognition(&framed);
        }
    }

    fn on_screen_text_ready(&mut self) {
        let Some(recognized) = self.screen_text_reader.take_latest_result() else {
            return;
        };
        let anchor_point = recognized.anchor_point;
        let context = recognized.text.and_then(|text| {
            SelectionContext::try_new(text, anchor_point).ok_or(RecognitionFailure::NoText)
        });
        match context {
            Ok(context) => {
                let is_bar_open = self.open_bar_for(ExtractedSelection {
                    context: context.with_editability(SelectionEditability::ReadOnly),
                    target_window_handle: NO_TARGET_WINDOW,
                    pending_copy_areas: None,
                });
                if is_bar_open && let Some(welcome_window) = self.welcome_window_handle {
                    notify_window(welcome_window, WM_APP_SCREEN_TEXT_PRACTICE_SUCCEEDED);
                }
            }
            Err(failure) => {
                let text = self.ui_text();
                let message = EvaluatedActionItem::message(match failure {
                    RecognitionFailure::NoText => text.message_no_screen_text,
                    RecognitionFailure::NoLanguage => text.message_no_recognition_language,
                });
                self.open_bar(anchor_point, vec![message], None);
            }
        }
    }

    fn evaluate_actions(&self, context: &SelectionContext) -> Vec<EvaluatedActionItem> {
        let settings = self.settings_store.current();
        self.action_registry.evaluate_for_selection(
            context,
            &self.action_environment(),
            settings.web_buttons(),
            &settings.action_order,
            |identifier| settings.is_action_enabled(identifier),
        )
    }

    fn open_bar_for(&mut self, selection: ExtractedSelection) -> bool {
        let evaluated_actions = self.evaluate_actions(&selection.context);
        if evaluated_actions.iter().any(|item| item.descriptor.needs_exchange_rates) {
            self.exchange_rate_provider.start_download();
        }
        if evaluated_actions.is_empty() {
            self.dismiss_overlay();
            return false;
        }
        let anchor_point = selection.context.anchor_screen_point();
        self.open_bar(anchor_point, evaluated_actions, Some(selection))
    }

    /// Fills in the result that has been waiting for the exchange rates.
    fn on_exchange_rates_ready(&mut self) {
        let Some(session) = &self.active_session else {
            return;
        };
        let (Some(selection), Some(waiting)) = (
            &session.selection,
            session.evaluated_actions.iter().find(|item| item.descriptor.needs_exchange_rates),
        ) else {
            return;
        };
        let identifier = waiting.descriptor.action_identifier;
        let width_sample = waiting.descriptor.width_sample.clone();
        let mut evaluated_actions = self.evaluate_actions(&selection.context);
        if evaluated_actions.is_empty() {
            self.dismiss_overlay();
            return;
        }
        if let Some(item) =
            evaluated_actions.iter_mut().find(|item| item.descriptor.action_identifier == identifier)
        {
            item.descriptor.width_sample = width_sample;
        }
        let factories = &self.graphics_device.factories;
        let layout = ActionBarPresenter::compute_layout(factories, &mut evaluated_actions);
        if layout.pill_width_dip == session.layout.pill_width_dip
            && layout.slots.len() == session.layout.slots.len()
        {
            if let Some(session) = &mut self.active_session {
                session.layout = layout;
                session.evaluated_actions = evaluated_actions;
            }
            self.on_hover_changed();
            return;
        }
        // A result that needs more space than expected moves the other buttons.
        let selection = self.active_session.take().and_then(|session| session.selection);
        if let Some(selection) = selection {
            let anchor_point = selection.context.anchor_screen_point();
            self.open_bar(anchor_point, evaluated_actions, Some(selection));
        }
    }

    fn open_bar(
        &mut self,
        anchor_point: PhysicalPoint,
        mut evaluated_actions: Vec<EvaluatedActionItem>,
        selection: Option<ExtractedSelection>,
    ) -> bool {
        let colors = self.theme_colors();
        let monitor = query_monitor_at_point(anchor_point);
        let factories = &self.graphics_device.factories;
        let layout = ActionBarPresenter::compute_layout(factories, &mut evaluated_actions);
        let (shape, arrow_edge, bounds) = place_bubble(&layout, anchor_point, monitor);

        // Drops the previous session first, so its hooks are removed before new ones start.
        self.active_session = None;
        self.tooltip_window.hide();
        if self
            .glass_surface
            .apply_shape(&self.graphics_device.factories, &shape, monitor.dpi_scale)
            .and_then(|()| self.glass_surface.set_tint(colors.glass_tint))
            .is_err()
        {
            MouseSelectionDetector::update_overlay_visibility(false, None);
            OverlayWindow::hide(self.overlay_window_handle);
            return false;
        }

        self.active_session = Some(ActiveOverlaySession {
            selection,
            evaluated_actions,
            layout,
            shape,
            arrow_edge,
            bounds,
            monitor,
            colors,
            hovered_slot_index: None,
            is_tracking_mouse_leave: false,
            _dismissal_watcher: OverlayDismissalWatcher::start(self.overlay_window_handle),
        });

        self.redraw_active_session();
        OverlayWindow::show_interactive(
            self.overlay_window_handle,
            bounds,
            &shape,
            monitor.dpi_scale,
        );
        MouseSelectionDetector::update_overlay_visibility(true, Some(bounds));
        let _ = self.glass_surface.play_entrance_animation();
        true
    }

    fn on_pointer_moved(&mut self, client_x_px: i32, client_y_px: i32) {
        let Some(session) = &mut self.active_session else {
            return;
        };

        if !session.is_tracking_mouse_leave {
            let mut track_request = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.overlay_window_handle,
                dwHoverTime: 0,
            };
            session.is_tracking_mouse_leave =
                unsafe { TrackMouseEvent(&mut track_request) }.is_ok();
        }

        let hovered_slot_index = session.slot_index_at(client_x_px, client_y_px);
        if hovered_slot_index != session.hovered_slot_index {
            session.hovered_slot_index = hovered_slot_index;
            self.on_hover_changed();
        }
    }

    fn on_pointer_left_window(&mut self) {
        if let Some(session) = &mut self.active_session {
            session.is_tracking_mouse_leave = false;
            if session.hovered_slot_index.take().is_some() {
                self.on_hover_changed();
            }
        }
    }

    fn on_hover_changed(&self) {
        self.redraw_active_session();
        if self.show_tooltip_for_hovered_button().is_none() {
            self.tooltip_window.hide();
        }
    }

    fn show_tooltip_for_hovered_button(&self) -> Option<()> {
        let session = self.active_session.as_ref()?;
        let slot = session.layout.slots.get(session.hovered_slot_index?)?;
        let action = session.evaluated_actions.get(slot.slot_index)?;
        if action.descriptor.tooltip.is_empty() {
            return None;
        }
        let slot_center_dip = slot.bounds_dip.x + slot.bounds_dip.width * 0.5;
        let scale = session.monitor.dpi_scale;
        self.tooltip_window
            .show(
                &self.graphics_device,
                &action.descriptor.tooltip,
                &TooltipAnchor {
                    popup_bounds: session.bounds,
                    popup_arrow_edge: session.arrow_edge,
                    center_x_px: session.bounds.left
                        + scale.logical_to_physical_length(slot_center_dip),
                    monitor: session.monitor,
                },
                &session.colors,
            )
            .ok()
    }

    fn on_left_button_released(&mut self, client_x_px: i32, client_y_px: i32) {
        let Some(identifier) = self.active_session.as_ref().and_then(|session| {
            let slot_index = session.slot_index_at(client_x_px, client_y_px)?;
            Some(session.evaluated_actions.get(slot_index)?.descriptor.action_identifier)
        }) else {
            return;
        };

        // The bar disappears first, so it never covers what the action opens.
        if let Some(selection) = self.dismiss_overlay().and_then(|session| session.selection) {
            let effect = self.action_registry.execute(
                identifier,
                self.settings_store.current().web_buttons(),
                &selection.context,
                &self.action_environment(),
            );
            let is_edit = matches!(
                effect,
                ActionEffect::CutSelection
                    | ActionEffect::PasteClipboard
                    | ActionEffect::ReplaceSelection(_)
            );
            self.decide_pending_copy(!is_edit);
            self.apply_effect(effect, &selection);
        }
    }

    fn apply_effect(&mut self, effect: ActionEffect, selection: &ExtractedSelection) {
        let edit = match effect {
            ActionEffect::None => return,
            ActionEffect::CopyText(text) => {
                write_clipboard_unicode_text(&text);
                return;
            }
            ActionEffect::OpenUrl(url) => return open_url(&url),
            ActionEffect::OpenApplicationOrUrl { application_url, web_url } => {
                let can_open_application = is_application_installed_for(&application_url);
                return open_url(if can_open_application { &application_url } else { &web_url });
            }
            ActionEffect::CopyTextAndOpenUrl { text, url } => {
                write_clipboard_unicode_text(&text);
                return open_url(&url);
            }
            ActionEffect::OpenFileExplorer { arguments } => return open_file_explorer(&arguments),
            ActionEffect::OpenSettings => return self.open_settings(),
            ActionEffect::CutSelection => SelectionEdit::Cut,
            ActionEffect::PasteClipboard => SelectionEdit::Paste,
            ActionEffect::ReplaceSelection(text) => SelectionEdit::Replace {
                text,
                restores_clipboard: selection.context.editability()
                    == SelectionEditability::Editable,
            },
        };
        self.selection_worker
            .request_edit(edit, selection.target_window_handle);
    }

    fn on_tray_interaction(&mut self, event_code: u32) {
        let command = match event_code {
            WM_LBUTTONUP => Some(TrayMenuCommand::OpenSettings),
            WM_RBUTTONUP | WM_CONTEXTMENU => {
                self.check_for_update();
                let shortcuts = self.settings_store.current().shortcuts;
                let shortcut = shortcuts.get(ShortcutPurpose::ReadScreenText);
                let update = match self.updater.state() {
                    UpdateState::Available(version) => Some(version),
                    UpdateState::NoneKnown | UpdateState::Downloading => None,
                };
                let (theme, accent) = {
                    let settings = self.settings_store.current();
                    (settings.theme, settings.accent)
                };
                let style = MenuStyle {
                    factories: &self.graphics_device.factories,
                    colors: resolve_theme_colors(theme, accent),
                    is_dark: is_dark_theme_active(theme),
                };
                let text = self.ui_text();
                self.tray_icon.show_context_menu(self.is_paused, shortcut, update, text, &style)
            }
            _ => None,
        };
        match command {
            Some(TrayMenuCommand::InstallUpdate) => {
                self.updater.start_download(UpdateTrigger::User);
                self.notify_settings_window_of_update();
            }
            Some(TrayMenuCommand::ReadScreenText) => self.read_screen_text(),
            Some(TrayMenuCommand::OpenSettings) => self.open_settings(),
            Some(TrayMenuCommand::TogglePause) => {
                self.is_paused = !self.is_paused;
                MouseSelectionDetector::set_paused(self.is_paused);
                self.update_keyboard_detection();
                self.tray_icon.update_tooltip(self.is_paused, self.ui_text());
                if self.is_paused {
                    self.dismiss_overlay();
                }
            }
            Some(TrayMenuCommand::QuitApplication) => {
                self.quit();
                return;
            }
            None => {}
        }
        // Messages that arrive while the menu is open are dropped.
        self.process_update_steps();
    }

    fn open_settings(&mut self) {
        self.check_for_update();
        let services = SettingsWindowServices {
            factories: self.graphics_device.factories.clone(),
            store: Rc::clone(&self.settings_store),
            action_registry: Rc::clone(&self.action_registry),
            global_shortcuts: Rc::clone(&self.global_shortcuts),
            updater: Rc::clone(&self.updater),
            notified_window: self.overlay_window_handle,
        };
        let existing = self.settings_window_handle;
        self.settings_window_handle =
            SettingsWindow::open(existing, query_cursor_position(), services).ok();
    }

    fn redraw_active_session(&self) {
        let Some(session) = &self.active_session else {
            return;
        };

        let _ = Direct2dCanvas::draw_onto_surface(
            self.glass_surface.drawing_surface(),
            &self.graphics_device.factories,
            session.monitor.dpi_scale,
            session.shape.body_top_dip(),
            |canvas| {
                ActionBarPresenter::render(
                    canvas,
                    &session.shape,
                    &session.layout,
                    &session.evaluated_actions,
                    session.hovered_slot_index,
                    &session.colors,
                );
            },
        );
    }

    fn dismiss_overlay(&mut self) -> Option<ActiveOverlaySession> {
        let session = self.active_session.take()?;
        MouseSelectionDetector::update_overlay_visibility(false, None);
        self.tooltip_window.hide();
        OverlayWindow::hide(self.overlay_window_handle);
        Some(session)
    }
}

/// New users get the whole tour, others only what an update has brought.
fn first_welcome_step(settings: &UserSettings) -> Option<WelcomeStep> {
    if !settings.is_welcome_completed {
        Some(WelcomeStep::Practice)
    } else if settings.has_unseen_news() {
        Some(WelcomeStep::News)
    } else {
        None
    }
}

/// The user can install the new version by hand, but only hears about that after
/// having asked for it.
fn report_failed_update(trigger: UpdateTrigger) {
    if trigger == UpdateTrigger::User {
        open_url(RELEASE_PAGE_URL);
    }
}

fn notify_window(window: HWND, message_id: u32) {
    unsafe {
        // Fails harmlessly when the window has been closed.
        let _ = PostMessageW(Some(window), message_id, WPARAM(0), LPARAM(0));
    }
}

/// Positions the bar near the cursor and aims its arrow at the selection.
fn place_bubble(
    layout: &ActionBarLayout,
    anchor_point: PhysicalPoint,
    monitor: MonitorDescriptor,
) -> (BubbleShape, ArrowEdge, PhysicalRect) {
    let scale = monitor.dpi_scale;
    let shape = BubbleShape {
        width_dip: layout.pill_width_dip,
        body_height_dip: layout.pill_height_dip,
        corner_radius_dip: PILL_CORNER_RADIUS_DIP,
        arrow: None,
    };
    let (bounds, arrow_edge) = place_popup(&PopupPlacementRequest {
        anchor_point,
        popup_width_px: scale.logical_to_physical_length(shape.width_dip),
        popup_height_px: scale
            .logical_to_physical_length(shape.body_height_dip + PILL_ARROW_HEIGHT_DIP),
        anchor_gap_px: scale.logical_to_physical_length(CURSOR_VERTICAL_OFFSET_DIP),
        edge_margin_px: scale.logical_to_physical_length(MONITOR_EDGE_SAFETY_MARGIN_DIP),
        tooltip_reserve_px: scale
            .logical_to_physical_length(TOOLTIP_HEIGHT_DIP + TOOLTIP_GAP_DIP),
        monitor_work_area: monitor.work_area,
    });
    let tip_x_dip = scale.physical_to_logical_length(anchor_point.x - bounds.left);
    (shape.with_arrow(arrow_edge, tip_x_dip), arrow_edge, bounds)
}

impl WindowMessageHandler for ApplicationController {
    fn handle_window_message(
        &mut self,
        _window_handle: HWND,
        message_id: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Option<LRESULT> {
        match message_id {
            WM_APP_SELECTION_GESTURE => self.on_selection_gesture_detected(),
            WM_APP_SELECTION_READY => self.on_selection_extraction_ready(),
            WM_APP_SCREEN_TEXT_READY => self.on_screen_text_ready(),
            WM_HOTKEY => {
                if let Some(purpose) = pressed_shortcut(wparam) {
                    self.on_shortcut_pressed(purpose);
                }
            }
            WM_APP_KEYBOARD_SELECTION => {
                self.request_keyboard_selection(SelectionGesture::SelectionKeys);
            }
            WM_APP_BEHAVIOR_CHANGED => {
                self.apply_behavior_settings();
                self.notify_settings_window_of_update();
            }
            WM_APP_PASTE_BUTTON_PRESSED => self.on_paste_button_pressed(),
            WM_APP_PENDING_COPY_CLICK => self.on_click_while_copy_pending(),
            WM_APP_PENDING_COPY_DECIDED => self.decide_pending_copy(wparam.0 != 0),
            WM_APP_UPDATE_PROGRESS => {
                self.process_update_steps();
                self.restart_if_unnoticed();
            }
            WM_APP_OWN_WINDOW_CLOSED => self.restart_if_unnoticed(),
            WM_APP_EXCHANGE_RATES_READY => self.on_exchange_rates_ready(),
            WM_APP_DISMISS_OVERLAY => {
                self.dismiss_overlay();
                self.check_for_update();
                self.restart_if_unnoticed();
            }
            WM_APP_TRAY_ICON_EVENT => self.on_tray_interaction((lparam.0 as u32) & 0xFFFF),
            WM_APP_OPEN_SETTINGS => self.open_settings(),
            WM_APP_LANGUAGE_CHANGED => {
                self.tray_icon.update_tooltip(self.is_paused, self.ui_text());
            }
            WM_MOUSEMOVE => {
                let (client_x, client_y) = unpack_signed_coordinates(lparam);
                self.on_pointer_moved(client_x, client_y);
            }
            WM_MOUSELEAVE => self.on_pointer_left_window(),
            WM_LBUTTONUP => {
                let (client_x, client_y) = unpack_signed_coordinates(lparam);
                self.on_left_button_released(client_x, client_y);
            }
            _ if self.tray_icon.is_taskbar_created_message(message_id) => {
                self.tray_icon.add_to_taskbar(self.is_paused, self.ui_text());
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }
}

fn unpack_signed_coordinates(lparam: LPARAM) -> (i32, i32) {
    let packed = lparam.0 as u32;
    let x = (packed & 0xFFFF) as i16 as i32;
    let y = ((packed >> 16) & 0xFFFF) as i16 as i32;
    (x, y)
}
