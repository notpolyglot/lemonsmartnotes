//! Native AppKit UI: a menu bar item that drops down a borderless panel containing
//! a note list (NSTableView) and an editor (NSTextView).

use std::cell::{OnceCell, RefCell};
use std::ptr::NonNull;
use std::time::{Duration, Instant};

use block2::RcBlock;
use chrono::{DateTime, Local};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{Message, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSAutoresizingMaskOptions, NSBezelStyle, NSBox, NSBoxType, NSButton,
    NSCellImagePosition, NSColor, NSControlStateValueOff, NSControlStateValueOn, NSControlTextEditingDelegate, NSEvent, NSEventMask,
    NSEventModifierFlags, NSEventType, NSFont, NSFontWeightMedium, NSFontWeightRegular,
    NSFontWeightSemibold, NSImage, NSImageSymbolConfiguration, NSLineBreakMode, NSMenu,
    NSMenuItem, NSMutableParagraphStyle, NSBackingStoreType, NSPanel, NSPopUpMenuWindowLevel,
    NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView,
    NSWindowCollectionBehavior, NSWindowDelegate, NSWindowStyleMask,
    NSScrollView, NSStatusBar, NSStatusItem, NSTableColumn, NSTableView,
    NSTableViewDataSource, NSTableViewDelegate, NSTableViewSelectionHighlightStyle,
    NSTableViewStyle, NSTextAlignment, NSTextFinderBarContainer, NSTextDelegate, NSTextField, NSTextView,
    NSTextViewDelegate, NSVariableStatusItemLength, NSView,
};
use objc2_foundation::{
    NSInteger, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRange, NSRect,
    NSSize, NSString, ns_string,
};

use crate::store::Store;

const W: f64 = 380.0;
const H: f64 = 520.0;
const HEADER: f64 = 46.0;
const FOOTER: f64 = 34.0;
const ESC: u16 = 53;
const DELETE: u16 = 51;

enum Row {
    Header { title: &'static str, earlier: bool },
    Note { id: u64, earlier: bool, preview: bool },
}

struct State {
    store: Store,
    rows: Vec<Row>,
    order: Vec<u64>,
    current: Option<u64>,
    dirty: bool,
    last_closed: Option<Instant>,
}

struct Bar {
    status_item: Retained<NSStatusItem>,
    status_menu: Retained<NSMenu>,
    login_item: Retained<NSMenuItem>,
}

/// The panel and everything in it, built the first time it opens.
struct Ui {
    panel: Retained<KeyPanel>,
    list_view: Retained<NSView>,
    edit_view: Retained<NSView>,
    table: Retained<NSTableView>,
    empty: Retained<NSTextField>,
    count: Retained<NSTextField>,
    clear: Retained<NSButton>,
    text: Retained<NSTextView>,
    stamp: Retained<NSTextField>,
    words: Retained<NSTextField>,
    prev: Retained<NSButton>,
    next: Retained<NSButton>,
    done: Retained<NSButton>,
    del: Retained<NSButton>,
}

pub struct Ivars {
    state: RefCell<State>,
    bar: OnceCell<Bar>,
    ui: OnceCell<Ui>,
}

define_class!(
    /// Plain NSView with a top-left origin, so layouts read top to bottom.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "SNFlippedView"]
    struct FlippedView;

    impl FlippedView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

define_class!(
    /// Borderless panels can't take keyboard focus by default; this one can.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "SNKeyPanel"]
    struct KeyPanel;

    impl KeyPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }
    }
);

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SNController"]
    #[ivars = Ivars]
    pub struct Controller;

    impl Controller {
        #[unsafe(method(statusClicked:))]
        fn status_clicked(&self, _sender: Option<&AnyObject>) {
            self.on_status_click();
        }
        #[unsafe(method(newNote:))]
        fn new_note_action(&self, _sender: Option<&AnyObject>) {
            self.show(true);
        }
        #[unsafe(method(back:))]
        fn back_action(&self, _sender: Option<&AnyObject>) {
            self.back();
        }
        #[unsafe(method(prevNote:))]
        fn prev_action(&self, _sender: Option<&AnyObject>) {
            self.step(-1);
        }
        #[unsafe(method(nextNote:))]
        fn next_action(&self, _sender: Option<&AnyObject>) {
            self.step(1);
        }
        #[unsafe(method(toggleCurrent:))]
        fn toggle_current_action(&self, _sender: Option<&AnyObject>) {
            self.toggle_current();
        }
        #[unsafe(method(deleteCurrent:))]
        fn delete_current_action(&self, _sender: Option<&AnyObject>) {
            self.delete_current();
        }
        #[unsafe(method(toggleRow:))]
        fn toggle_row_action(&self, sender: &NSButton) {
            let id = self.note_id_at(sender.tag());
            if let Some(id) = id {
                self.ivars().state.borrow_mut().store.toggle(id);
                self.refresh_list();
            }
        }
        #[unsafe(method(tableClicked:))]
        fn table_clicked(&self, _sender: Option<&AnyObject>) {
            let row = self.ui().table.clickedRow();
            if let Some(id) = self.note_id_at(row) {
                self.open(id);
            }
        }
        #[unsafe(method(clearDone:))]
        fn clear_done_action(&self, _sender: Option<&AnyObject>) {
            self.ivars().state.borrow_mut().store.clear_done();
            self.refresh_list();
        }
        #[unsafe(method(toggleLogin:))]
        fn toggle_login_action(&self, _sender: Option<&AnyObject>) {
            crate::login::set(!crate::login::is_enabled());
        }
        #[unsafe(method(quit:))]
        fn quit_action(&self, _sender: Option<&AnyObject>) {
            self.flush();
            NSApplication::sharedApplication(self.mtm()).terminate(None);
        }
    }

    unsafe impl NSObjectProtocol for Controller {}
    unsafe impl NSControlTextEditingDelegate for Controller {}

    unsafe impl NSTableViewDataSource for Controller {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn number_of_rows(&self, _table: &NSTableView) -> NSInteger {
            self.ivars().state.borrow().rows.len() as NSInteger
        }
    }

    unsafe impl NSTableViewDelegate for Controller {
        #[unsafe(method(tableView:viewForTableColumn:row:))]
        fn view_for_row(
            &self,
            _table: &NSTableView,
            _column: Option<&NSTableColumn>,
            row: NSInteger,
        ) -> *mut NSView {
            Retained::autorelease_return(self.row_view(row as usize))
        }

        #[unsafe(method(tableView:heightOfRow:))]
        fn height_of_row(&self, _table: &NSTableView, row: NSInteger) -> f64 {
            match self.ivars().state.borrow().rows.get(row as usize) {
                Some(Row::Header { .. }) => 30.0,
                Some(Row::Note { preview: true, .. }) => 50.0,
                _ => 34.0,
            }
        }

        #[unsafe(method(tableView:shouldSelectRow:))]
        fn should_select_row(&self, _table: &NSTableView, _row: NSInteger) -> bool {
            false
        }
    }

    unsafe impl NSTextDelegate for Controller {
        #[unsafe(method(textDidChange:))]
        fn text_did_change(&self, _n: &NSNotification) {
            self.ivars().state.borrow_mut().dirty = true;
            self.update_chrome();
        }
    }

    unsafe impl NSTextViewDelegate for Controller {}

    unsafe impl NSWindowDelegate for Controller {
        /// Clicking anywhere else dismisses the panel, like a menu.
        #[unsafe(method(windowDidResignKey:))]
        fn window_did_resign_key(&self, _n: &NSNotification) {
            self.close();
        }
    }
);

// ---------- small AppKit helpers ----------

fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

fn flipped(mtm: MainThreadMarker, frame: NSRect) -> Retained<NSView> {
    let v: Retained<FlippedView> = unsafe { msg_send![FlippedView::alloc(mtm), initWithFrame: frame] };
    Retained::into_super(v)
}

fn symbol(name: &str, size: f64) -> Retained<NSImage> {
    let img = NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), None)
        .expect("SF Symbol exists");
    let cfg = NSImageSymbolConfiguration::configurationWithPointSize_weight(size, unsafe { NSFontWeightMedium });
    img.imageWithSymbolConfiguration(&cfg).unwrap_or(img)
}

fn font(size: f64, weight: f64) -> Retained<NSFont> {
    NSFont::systemFontOfSize_weight(size, weight)
}

fn label(mtm: MainThreadMarker, text: &str, size: f64, weight: f64, color: &NSColor, frame: NSRect) -> Retained<NSTextField> {
    let l = NSTextField::labelWithString(&NSString::from_str(text), mtm);
    l.setFont(Some(&font(size, weight)));
    l.setTextColor(Some(color));
    l.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    l.setFrame(frame);
    l
}

fn separator(mtm: MainThreadMarker, y: f64) -> Retained<NSBox> {
    let b = NSBox::initWithFrame(NSBox::alloc(mtm), rect(0.0, y, W, 1.0));
    b.setBoxType(NSBoxType::Separator);
    b.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
    b
}

fn menu_item(
    mtm: MainThreadMarker,
    title: &str,
    action: Option<Sel>,
    key: &str,
    mods: NSEventModifierFlags,
    target: Option<&AnyObject>,
) -> Retained<NSMenuItem> {
    let item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &NSString::from_str(title),
            action,
            &NSString::from_str(key),
        )
    };
    item.setKeyEquivalentModifierMask(mods);
    unsafe { item.setTarget(target) };
    item
}

fn first_line_and_rest(text: &str) -> (String, String) {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let title = lines.next().unwrap_or("Untitled").to_string();
    let rest = lines.collect::<Vec<_>>().join(" ");
    (title, rest)
}

fn short_time(d: &DateTime<Local>) -> String {
    if d.date_naive() == Local::now().date_naive() {
        d.format("%-I:%M %p").to_string()
    } else {
        d.format("%a").to_string()
    }
}

impl Controller {
    pub fn new(mtm: MainThreadMarker, store: Store) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars {
            state: RefCell::new(State {
                store,
                rows: vec![],
                order: vec![],
                current: None,
                dirty: false,
                last_closed: None,
            }),
            bar: OnceCell::new(),
            ui: OnceCell::new(),
        });
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        this.build_bar(mtm);
        this.install_key_monitor();
        this.refresh_list();
        this
    }

    /// The panel UI, built on first use.
    fn ui(&self) -> &Ui {
        self.ivars().ui.get_or_init(|| self.build_panel(self.mtm()))
    }

    /// The panel UI only if it already exists.
    fn built(&self) -> Option<&Ui> {
        self.ivars().ui.get()
    }

    fn bar(&self) -> &Bar {
        self.ivars().bar.get().expect("status item built")
    }

    fn panel_visible(&self) -> bool {
        self.built().is_some_and(|u| u.panel.isVisible())
    }

    fn target(&self) -> Option<&AnyObject> {
        Some(self.as_ref())
    }

    fn icon_button(&self, mtm: MainThreadMarker, name: &str, tip: &str, action: Sel, x: f64) -> Retained<NSButton> {
        let b = unsafe { NSButton::buttonWithImage_target_action(&symbol(name, 13.0), self.target(), Some(action), mtm) };
        b.setBezelStyle(NSBezelStyle::AccessoryBarAction);
        b.setShowsBorderOnlyWhileMouseInside(true);
        b.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
        b.setToolTip(Some(&NSString::from_str(tip)));
        b.setFrame(rect(x, 9.0, 28.0, 28.0));
        b
    }

    fn build_panel(&self, mtm: MainThreadMarker) -> Ui {
        let secondary = NSColor::secondaryLabelColor();
        let regular = unsafe { NSFontWeightRegular };
        let body_h = H - HEADER - FOOTER;

        // ---- list view ----
        let list_view = flipped(mtm, rect(0.0, 0.0, W, H));
        list_view.addSubview(&label(mtm, "Notes", 15.0, unsafe { NSFontWeightSemibold }, &NSColor::labelColor(), rect(20.0, 13.0, 200.0, 20.0)));
        list_view.addSubview(&self.icon_button(mtm, "square.and.pencil", "New note  ⌘N", sel!(newNote:), W - 44.0));

        let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), rect(0.0, HEADER, W, body_h));
        scroll.setDrawsBackground(false);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        let table = NSTableView::initWithFrame(NSTableView::alloc(mtm), rect(0.0, 0.0, W, body_h));
        let column = NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm), ns_string!("note"));
        column.setWidth(W);
        table.addTableColumn(&column);
        table.setHeaderView(None);
        table.setStyle(NSTableViewStyle::Plain);
        table.setBackgroundColor(&NSColor::clearColor());
        table.setIntercellSpacing(NSSize::new(0.0, 0.0));
        table.setSelectionHighlightStyle(NSTableViewSelectionHighlightStyle::None);
        unsafe {
            table.setDataSource(Some(ProtocolObject::from_ref(self)));
            table.setDelegate(Some(ProtocolObject::from_ref(self)));
            table.setTarget(self.target());
            table.setAction(Some(sel!(tableClicked:)));
        }
        scroll.setDocumentView(Some(&table));
        list_view.addSubview(&scroll);

        let empty = NSTextField::wrappingLabelWithString(
            ns_string!("No notes yet\nPress ⌘N to start one. Anything left open\nis resurfaced the next morning."),
            mtm,
        );
        empty.setAlignment(NSTextAlignment::Center);
        empty.setTextColor(Some(&secondary));
        empty.setFont(Some(&font(12.5, regular)));
        empty.setFrame(rect(40.0, H / 2.0 - 40.0, W - 80.0, 60.0));
        list_view.addSubview(&empty);

        list_view.addSubview(&separator(mtm, H - FOOTER));
        let count = label(mtm, "", 11.0, regular, &secondary, rect(20.0, H - 25.0, 110.0, 16.0));
        list_view.addSubview(&count);
        let clear = unsafe { NSButton::buttonWithTitle_target_action(ns_string!("Clear done"), self.target(), Some(sel!(clearDone:)), mtm) };
        clear.setBordered(false);
        clear.setFont(Some(&font(11.0, regular)));
        clear.setContentTintColor(Some(&secondary));
        clear.setFrame(rect(W / 2.0 - 40.0, H - 26.0, 80.0, 18.0));
        list_view.addSubview(&clear);
        let hint = label(mtm, "⌘N new  ·  esc close", 11.0, regular, &NSColor::tertiaryLabelColor(), rect(W - 170.0, H - 25.0, 150.0, 16.0));
        hint.setAlignment(NSTextAlignment::Right);
        list_view.addSubview(&hint);

        // ---- editor view ----
        let edit_view = flipped(mtm, rect(0.0, 0.0, W, H));
        let back = unsafe {
            NSButton::buttonWithTitle_image_target_action(ns_string!("Notes"), &symbol("chevron.left", 12.0), self.target(), Some(sel!(back:)), mtm)
        };
        back.setBezelStyle(NSBezelStyle::AccessoryBarAction);
        back.setShowsBorderOnlyWhileMouseInside(true);
        back.setImagePosition(NSCellImagePosition::ImageLeft);
        back.setFont(Some(&font(13.0, unsafe { NSFontWeightMedium })));
        back.setToolTip(Some(ns_string!("All notes  esc")));
        back.setFrame(rect(10.0, 9.0, 76.0, 28.0));
        edit_view.addSubview(&back);

        let prev = self.icon_button(mtm, "chevron.up", "Previous note  ⌘[", sel!(prevNote:), W - 152.0);
        let next = self.icon_button(mtm, "chevron.down", "Next note  ⌘]", sel!(nextNote:), W - 122.0);
        let done = self.icon_button(mtm, "checkmark.circle", "Mark done  ⌘D", sel!(toggleCurrent:), W - 80.0);
        let del = self.icon_button(mtm, "trash", "Delete  ⌘⌫", sel!(deleteCurrent:), W - 48.0);
        for b in [&prev, &next, &done, &del] {
            edit_view.addSubview(b);
        }

        let text_scroll = NSTextView::scrollableTextView(mtm);
        text_scroll.setFrame(rect(0.0, HEADER, W, body_h));
        text_scroll.setDrawsBackground(false);
        text_scroll.setAutohidesScrollers(true);
        let text: Retained<NSTextView> = text_scroll
            .documentView()
            .and_then(|v| v.downcast::<NSTextView>().ok())
            .expect("scrollable text view");
        text.setDrawsBackground(false);
        text.setRichText(false);
        text.setAllowsUndo(true);
        text.setUsesFindBar(true);
        text.setFont(Some(&font(14.0, regular)));
        text.setTextColor(Some(&NSColor::labelColor()));
        text.setTextContainerInset(NSSize::new(18.0, 2.0));
        let para = NSMutableParagraphStyle::new();
        para.setLineHeightMultiple(1.18);
        text.setDefaultParagraphStyle(Some(&para));
        text.setDelegate(Some(ProtocolObject::from_ref(self)));
        edit_view.addSubview(&text_scroll);

        edit_view.addSubview(&separator(mtm, H - FOOTER));
        let stamp = label(mtm, "", 11.0, regular, &secondary, rect(20.0, H - 25.0, 220.0, 16.0));
        let words = label(mtm, "", 11.0, regular, &secondary, rect(W - 140.0, H - 25.0, 120.0, 16.0));
        words.setAlignment(NSTextAlignment::Right);
        edit_view.addSubview(&stamp);
        edit_view.addSubview(&words);
        edit_view.setHidden(true);

        // ---- panel ----
        // A plain borderless panel with the system popover material. (NSPopover
        // itself costs ~15 MB resident and a ~65 MB spike the first time it opens.)
        let backdrop = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), rect(0.0, 0.0, W, H));
        backdrop.setMaterial(NSVisualEffectMaterial::Popover);
        backdrop.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        backdrop.setState(NSVisualEffectState::Active);
        backdrop.setWantsLayer(true);
        if let Some(layer) = backdrop.layer() {
            let layer: &AnyObject = layer.as_ref();
            unsafe {
                let _: () = msg_send![layer, setCornerRadius: 12.0f64];
                let _: () = msg_send![layer, setMasksToBounds: true];
            }
        }
        let root = flipped(mtm, rect(0.0, 0.0, W, H));
        root.addSubview(&list_view);
        root.addSubview(&edit_view);
        backdrop.addSubview(&root);

        let panel: Retained<KeyPanel> = unsafe {
            msg_send![
                KeyPanel::alloc(mtm),
                initWithContentRect: rect(0.0, 0.0, W, H),
                styleMask: NSWindowStyleMask::Borderless,
                backing: NSBackingStoreType(2), // buffered
                defer: true
            ]
        };
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(true);
        panel.setLevel(NSPopUpMenuWindowLevel);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::MoveToActiveSpace
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Transient
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        panel.setContentView(Some(&backdrop));
        panel.setDelegate(Some(ProtocolObject::from_ref(self)));

        Ui {
            panel,
            list_view,
            edit_view,
            table,
            empty,
            count,
            clear,
            text,
            stamp,
            words,
            prev,
            next,
            done,
            del,
        }
    }

    fn build_bar(&self, mtm: MainThreadMarker) {
        let status_item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        if let Some(button) = status_item.button(mtm) {
            let img = symbol("note.text", 14.0);
            img.setTemplate(true);
            button.setImage(Some(&img));
            button.setImagePosition(NSCellImagePosition::ImageLeft);
            unsafe {
                button.setTarget(self.target());
                button.setAction(Some(sel!(statusClicked:)));
            }
            button.sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp);
            button.setToolTip(Some(ns_string!("LemonSmartNotes")));
        }

        let status_menu = NSMenu::new(mtm);
        let none = NSEventModifierFlags::empty();
        status_menu.addItem(&menu_item(mtm, "New Note", Some(sel!(newNote:)), "n", NSEventModifierFlags::Control | NSEventModifierFlags::Option, self.target()));
        status_menu.addItem(&NSMenuItem::separatorItem(mtm));
        // Needed for next-morning reminders when the Mac restarts.
        let login_item = menu_item(mtm, "Open at Login", Some(sel!(toggleLogin:)), "", none, self.target());
        status_menu.addItem(&login_item);
        status_menu.addItem(&NSMenuItem::separatorItem(mtm));
        status_menu.addItem(&menu_item(mtm, "Quit LemonSmartNotes", Some(sel!(quit:)), "", none, self.target()));

        let _ = self.ivars().bar.set(Bar { status_item, status_menu, login_item });
    }

    /// Main menu: not visible for a menu bar app, but it's what routes
    /// ⌘Z / ⌘C / ⌘V / ⌘F etc. to the text view.
    pub fn install_main_menu(&self, mtm: MainThreadMarker) {
        let cmd = NSEventModifierFlags::Command;
        let main = NSMenu::new(mtm);

        let app_menu = NSMenu::new(mtm);
        app_menu.addItem(&menu_item(mtm, "Quit LemonSmartNotes", Some(sel!(quit:)), "q", cmd, self.target()));
        let app_item = NSMenuItem::new(mtm);
        app_item.setSubmenu(Some(&app_menu));
        main.addItem(&app_item);

        let edit = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Edit"));
        let items: [(&str, Sel, &str, NSEventModifierFlags); 7] = [
            ("Undo", sel!(undo:), "z", cmd),
            ("Redo", sel!(redo:), "z", cmd | NSEventModifierFlags::Shift),
            ("Cut", sel!(cut:), "x", cmd),
            ("Copy", sel!(copy:), "c", cmd),
            ("Paste", sel!(paste:), "v", cmd),
            ("Paste and Match Style", sel!(pasteAsPlainText:), "v", cmd | NSEventModifierFlags::Option | NSEventModifierFlags::Shift),
            ("Select All", sel!(selectAll:), "a", cmd),
        ];
        for (title, action, key, mods) in items {
            edit.addItem(&menu_item(mtm, title, Some(action), key, mods, None));
        }
        edit.addItem(&NSMenuItem::separatorItem(mtm));
        for (title, key, tag) in [("Find…", "f", 1), ("Find Next", "g", 2), ("Find Previous", "G", 3)] {
            let it = menu_item(mtm, title, Some(sel!(performFindPanelAction:)), key, cmd, None);
            it.setTag(tag);
            edit.addItem(&it);
        }
        let edit_item = NSMenuItem::new(mtm);
        edit_item.setSubmenu(Some(&edit));
        main.addItem(&edit_item);

        NSApplication::sharedApplication(mtm).setMainMenu(Some(&main));
    }

    /// In-panel shortcuts: esc, ⌘N, ⌘[, ⌘], ⌘D, ⌘⌫, ⌘W.
    fn install_key_monitor(&self) {
        let this: Retained<Self> = self.retain();
        let block = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
            let ev = unsafe { event.as_ref() };
            if !this.panel_visible() {
                return event.as_ptr();
            }
            let editing = this.ivars().state.borrow().current.is_some();
            let cmd = ev.modifierFlags().contains(NSEventModifierFlags::Command);
            let key = ev
                .charactersIgnoringModifiers()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let handled = match (ev.keyCode(), cmd, key.as_str()) {
                (ESC, false, _) => {
                    // Let an open find bar take esc first.
                    if editing && this.find_bar_open() {
                        return event.as_ptr();
                    }
                    if editing { this.back() } else { this.close() }
                    true
                }
                (_, true, "n") => { this.new_note(); true }
                (_, true, "w") => { this.close(); true }
                (_, true, "[") if editing => { this.step(-1); true }
                (_, true, "]") if editing => { this.step(1); true }
                (_, true, "d") if editing => { this.toggle_current(); true }
                (DELETE, true, _) if editing => { this.delete_current(); true }
                _ => false,
            };
            if handled { std::ptr::null_mut() } else { event.as_ptr() }
        });
        unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::KeyDown, &block) };

        // Clicks in other apps dismiss the panel, even if it never became key.
        let this: Retained<Self> = self.retain();
        let outside = RcBlock::new(move |_: NonNull<NSEvent>| this.close());
        NSEvent::addGlobalMonitorForEventsMatchingMask_handler(
            NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown,
            &outside,
        );
    }

    fn find_bar_open(&self) -> bool {
        self.ui()
            .text
            .enclosingScrollView()
            .map(|s| s.isFindBarVisible())
            .unwrap_or(false)
    }

    // ---------- showing / hiding ----------

    fn on_status_click(&self) {
        let mtm = self.mtm();
        let app = NSApplication::sharedApplication(mtm);
        let right_click = app.currentEvent().is_some_and(|e| {
            e.r#type() == NSEventType::RightMouseUp
                || e.modifierFlags().contains(NSEventModifierFlags::Control)
        });
        let bar = self.bar();
        if right_click {
            self.close();
            bar.login_item.setState(if crate::login::is_enabled() { NSControlStateValueOn } else { NSControlStateValueOff });
            bar.status_item.setMenu(Some(&bar.status_menu));
            if let Some(b) = bar.status_item.button(mtm) {
                unsafe { b.performClick(None) };
            }
            bar.status_item.setMenu(None);
            return;
        }
        if self.panel_visible() {
            self.close();
            return;
        }
        // The panel closes itself (losing focus) on mouse-down over the icon;
        // don't immediately reopen it on the matching mouse-up.
        let recently_closed = self
            .ivars()
            .state
            .borrow()
            .last_closed
            .is_some_and(|t| t.elapsed() < Duration::from_millis(250));
        if !recently_closed {
            self.show(false);
        }
    }

    /// Show the panel. `new_note` jumps straight into a blank note.
    pub fn show(&self, new_note: bool) {
        let mtm = self.mtm();
        let ui = self.ui();
        if !ui.panel.isVisible() {
            #[allow(deprecated)]
            NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
            self.position_panel();
            ui.panel.makeKeyAndOrderFront(None);
            }
        let current = self.ivars().state.borrow().current;
        if new_note {
            // Reuse an already-open blank note rather than stacking empties.
            if current.is_some() && ui.text.string().to_string().trim().is_empty() {
                self.focus_text();
            } else {
                self.new_note();
            }
        } else if current.is_some() {
            self.focus_text();
        } else {
            self.refresh_list();
        }
    }

    /// Drop the panel down from the menu bar icon, kept on screen.
    fn position_panel(&self) {
        let ui = self.ui();
        let Some(icon) = self.bar().status_item.button(self.mtm()).and_then(|b| b.window()) else {
            return;
        };
        let f = icon.frame();
        let mut x = f.origin.x + f.size.width / 2.0 - W / 2.0;
        let y = f.origin.y - H - 6.0;
        if let Some(screen) = icon.screen() {
            let v = screen.visibleFrame();
            x = x.clamp(v.origin.x + 8.0, v.origin.x + v.size.width - W - 8.0);
        }
        ui.panel.setFrameOrigin(NSPoint::new(x, y));
    }

    fn close(&self) {
        let Some(ui) = self.built() else { return };
        if !ui.panel.isVisible() {
            return;
        }
        ui.panel.orderOut(None);
        self.flush();
        self.ivars().state.borrow_mut().last_closed = Some(Instant::now());
    }

    /// Global hotkey: open on a new note, or close if already open on one.
    pub fn hotkey(&self) {
        let blank = self.built().is_some_and(|ui| {
            ui.panel.isVisible()
                && self.ivars().state.borrow().current.is_some()
                && ui.text.string().to_string().trim().is_empty()
        });
        if blank {
            self.close();
        } else {
            self.show(true);
        }
    }

    fn focus_text(&self) {
        let ui = self.ui();
        if let Some(w) = ui.text.window() {
            w.makeFirstResponder(Some(&ui.text));
        }
    }

    // ---------- list ----------

    fn rebuild_rows(&self) {
        let mut st = self.ivars().state.borrow_mut();
        let today = Local::now().date_naive();
        let recent = |n: &&crate::store::Note| std::cmp::Reverse(n.updated.unwrap_or(n.created));
        let mut earlier: Vec<_> = st.store.notes.iter().filter(|n| n.created.date_naive() < today && !n.done).collect();
        earlier.sort_by_key(recent);
        let mut todays: Vec<_> = st.store.notes.iter().filter(|n| n.created.date_naive() == today).collect();
        todays.sort_by_key(|n| (n.done, std::cmp::Reverse(n.updated.unwrap_or(n.created))));

        let mut rows = vec![];
        let mut order = vec![];
        for (title, group, is_earlier) in [("FROM EARLIER", &earlier, true), ("TODAY", &todays, false)] {
            if group.is_empty() {
                continue;
            }
            rows.push(Row::Header { title, earlier: is_earlier });
            for n in group.iter() {
                let preview = !first_line_and_rest(&n.text).1.is_empty();
                rows.push(Row::Note { id: n.id, earlier: is_earlier, preview });
                order.push(n.id);
            }
        }
        st.rows = rows;
        st.order = order;
    }

    pub fn refresh_list(&self) {
        self.rebuild_rows();
        self.update_status_count();
        let Some(ui) = self.built() else { return };
        ui.table.reloadData();
        let (empty, open, any_done) = {
            let st = self.ivars().state.borrow();
            (
                st.rows.is_empty(),
                st.store.open_count(),
                st.store.notes.iter().any(|n| n.done),
            )
        };
        ui.empty.setHidden(!empty);
        ui.count.setStringValue(&NSString::from_str(&if open > 0 {
            format!("{open} open")
        } else {
            Local::now().format("%a %-d %b").to_string()
        }));
        ui.clear.setHidden(!any_done);
    }

    fn note_id_at(&self, row: NSInteger) -> Option<u64> {
        if row < 0 {
            return None;
        }
        match self.ivars().state.borrow().rows.get(row as usize) {
            Some(Row::Note { id, .. }) => Some(*id),
            _ => None,
        }
    }

    fn row_view(&self, row: usize) -> Retained<NSView> {
        let mtm = self.mtm();
        let st = self.ivars().state.borrow();
        let secondary = NSColor::secondaryLabelColor();
        let regular = unsafe { NSFontWeightRegular };
        match &st.rows[row] {
            Row::Header { title, earlier } => {
                let v = flipped(mtm, rect(0.0, 0.0, W, 30.0));
                let color = if *earlier { NSColor::systemOrangeColor() } else { secondary };
                v.addSubview(&label(mtm, title, 10.5, unsafe { NSFontWeightSemibold }, &color, rect(20.0, 12.0, 200.0, 14.0)));
                v
            }
            Row::Note { id, earlier, preview } => {
                let Some(n) = st.store.notes.iter().find(|n| n.id == *id) else {
                    return flipped(mtm, rect(0.0, 0.0, W, 34.0));
                };
                let h = if *preview { 50.0 } else { 34.0 };
                let v = flipped(mtm, rect(0.0, 0.0, W, h));
                let (title, rest) = first_line_and_rest(&n.text);

                let (img, tint) = if n.done {
                    ("checkmark.circle.fill", NSColor::tertiaryLabelColor())
                } else if *earlier {
                    ("circle", NSColor::systemOrangeColor())
                } else {
                    ("circle", NSColor::tertiaryLabelColor())
                };
                let check = unsafe { NSButton::buttonWithImage_target_action(&symbol(img, 14.0), self.target(), Some(sel!(toggleRow:)), mtm) };
                check.setBordered(false);
                check.setContentTintColor(Some(&tint));
                check.setTag(row as NSInteger);
                check.setToolTip(Some(ns_string!("Mark done")));
                check.setFrame(rect(14.0, 7.0, 20.0, 20.0));
                v.addSubview(&check);

                let title_color = if n.done { secondary.clone() } else { NSColor::labelColor() };
                v.addSubview(&label(mtm, &title, 13.0, unsafe { NSFontWeightMedium }, &title_color, rect(42.0, 9.0, W - 120.0, 17.0)));
                if *preview {
                    v.addSubview(&label(mtm, &rest, 12.0, regular, &secondary, rect(42.0, 27.0, W - 120.0, 16.0)));
                }
                let time = label(mtm, &short_time(&n.updated.unwrap_or(n.created)), 11.0, regular, &NSColor::tertiaryLabelColor(), rect(W - 80.0, 10.0, 60.0, 15.0));
                time.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(11.0, regular)));
                time.setAlignment(NSTextAlignment::Right);
                v.addSubview(&time);
                v
            }
        }
    }

    // ---------- editor ----------

    fn set_editing(&self, editing: bool) {
        let ui = self.ui();
        ui.list_view.setHidden(editing);
        ui.edit_view.setHidden(!editing);
    }

    fn open(&self, id: u64) {
        self.flush();
        let text = {
            let mut st = self.ivars().state.borrow_mut();
            st.current = Some(id);
            st.store.notes.iter().find(|n| n.id == id).map(|n| n.text.clone()).unwrap_or_default()
        };
        let ui = self.ui();
        ui.text.setString(&NSString::from_str(&text));
        if let Some(um) = ui.text.undoManager() {
            um.removeAllActions();
        }
        self.set_editing(true);
        self.update_chrome();
        self.focus_text();
        let end = ui.text.string().length();
        ui.text.setSelectedRange(NSRange::new(end, 0));
        ui.text.scrollRangeToVisible(NSRange::new(end, 0));
    }

    fn new_note(&self) {
        self.flush();
        self.rebuild_rows();
        self.open(Local::now().timestamp_millis() as u64);
    }

    fn back(&self) {
        self.flush();
        self.ivars().state.borrow_mut().current = None;
        self.set_editing(false);
        self.refresh_list();
        if let Some(w) = self.ui().table.window() {
            w.makeFirstResponder(None);
        }
    }

    fn step(&self, dir: isize) {
        self.flush();
        self.rebuild_rows();
        let target = {
            let st = self.ivars().state.borrow();
            let Some(cur) = st.current else { return };
            let Some(i) = st.order.iter().position(|&id| id == cur) else { return };
            st.order.get((i as isize + dir) as usize).copied()
        };
        if let Some(id) = target {
            self.open(id);
        }
    }

    fn toggle_current(&self) {
        self.flush();
        {
            let mut st = self.ivars().state.borrow_mut();
            let Some(id) = st.current else { return };
            st.store.toggle(id);
        }
        self.refresh_list();
        self.update_chrome();
    }

    fn delete_current(&self) {
        {
            let mut st = self.ivars().state.borrow_mut();
            let Some(id) = st.current else { return };
            st.store.delete(id);
            st.dirty = false;
        }
        self.back();
    }

    /// Write the editor's text to disk if it changed.
    pub fn flush(&self) {
        let Some(ui) = self.ivars().ui.get() else { return };
        let mut st = self.ivars().state.borrow_mut();
        if !st.dirty {
            return;
        }
        st.dirty = false;
        if let Some(id) = st.current {
            let text = ui.text.string().to_string();
            st.store.save_note(id, &text);
        }
        drop(st);
        self.rebuild_rows();
        self.update_status_count();
        self.update_chrome();
    }

    fn update_status_count(&self) {
        let open = self.ivars().state.borrow().store.open_count();
        if let Some(b) = self.bar().status_item.button(self.mtm()) {
            let title = if open > 0 { format!(" {open}") } else { String::new() };
            b.setTitle(&NSString::from_str(&title));
        }
    }

    fn update_chrome(&self) {
        let ui = self.ui();
        let (exists, done, idx, len, created, updated) = {
            let st = self.ivars().state.borrow();
            let Some(cur) = st.current else { return };
            let note = st.store.notes.iter().find(|n| n.id == cur);
            (
                note.is_some(),
                note.is_some_and(|n| n.done),
                st.order.iter().position(|&id| id == cur),
                st.order.len(),
                note.map(|n| n.created),
                note.and_then(|n| n.updated),
            )
        };
        ui.prev.setEnabled(idx.is_some_and(|i| i > 0));
        ui.next.setEnabled(idx.is_some_and(|i| i + 1 < len));
        ui.done.setEnabled(exists);
        ui.del.setEnabled(exists);
        ui.done.setImage(Some(&symbol(if done { "checkmark.circle.fill" } else { "checkmark.circle" }, 13.0)));
        let tint = if done { NSColor::systemOrangeColor() } else { NSColor::secondaryLabelColor() };
        ui.done.setContentTintColor(Some(&tint));

        let stamp = match (created, updated) {
            (_, Some(u)) => format!("Edited {}", if u.date_naive() == Local::now().date_naive() { u.format("%-I:%M %p").to_string() } else { u.format("%a %-d %b").to_string() }),
            (Some(c), None) => c.format("%a %-d %b, %-I:%M %p").to_string(),
            (None, None) => "New note".into(),
        };
        ui.stamp.setStringValue(&NSString::from_str(&stamp));
        let n = ui.text.string().to_string().split_whitespace().count();
        let words = if n == 1 { "1 word".to_string() } else { format!("{n} words") };
        ui.words.setStringValue(&NSString::from_str(&words));
    }

    // ---------- reminders ----------

    /// Returns the open notes from previous days that are due a reminder.
    pub fn take_due_reminders(&self) -> Vec<String> {
        let due = self.ivars().state.borrow_mut().store.take_due_reminders();
        if !due.is_empty() {
            self.refresh_list();
        }
        due
    }
}
