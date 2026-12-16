//! A native `NSStatusItem` and `NSMenu`, because Rune's `TrayItem` cannot draw an image, a
//! section header, an attributed title or a trailing badge (WA-005). macOS 27 hides menu item
//! images by default, so every menu item image forces visibility through a selector that
//! objc2-app-kit 0.3.2 does not bind (WA-006).
//!
//! The header's subtitle under its bold title needs `NSMenuItem.subtitle` (macOS 14.4) and
//! macOS 15, the first to show a subtitle under an attributed title, so `bundle/Info.plist`
//! requires macOS 15.

use std::cell::RefCell;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSAccessibility, NSBitmapFormat, NSBitmapImageRep, NSColor, NSColorSpace,
    NSDeviceRGBColorSpace, NSEventModifierFlags, NSFont, NSFontAttributeName, NSFontWeightRegular,
    NSForegroundColorAttributeName, NSImage, NSImageScaling, NSImageSymbolConfiguration,
    NSImageSymbolScale, NSMenu, NSMenuDelegate, NSMenuItem, NSMenuItemBadge, NSScreen, NSStatusBar,
    NSStatusBarButton, NSStatusItem, NSVariableStatusItemLength,
};
use objc2_foundation::{
    NSArray, NSAttributedString, NSAttributedStringKey, NSDictionary, NSObject, NSObjectProtocol,
    NSSize, NSString,
};

use crate::icon;
use crate::menu::{self, Action, Entry, Row, Tone};
use crate::settings::IconStyle;
use crate::signals::{Light, Signals};
use crate::store::SettingsStore;

const ICON_POINTS: f64 = 18.0;
const HEADER_ICON_POINTS: f64 = 22.0;
const TONE_SYMBOL: &str = "circle.fill";

type SharedSignals = Arc<Mutex<Signals>>;

thread_local! {
    static STATUS_ITEM: RefCell<Option<Native>> = const { RefCell::new(None) };
}

struct TargetIvars {
    signals: SharedSignals,
    store: SettingsStore,
    on_action: Arc<dyn Fn(Action) + Send + Sync>,
    /// The actions of the items last built; each item's tag indexes this list.
    actions: RefCell<Vec<Action>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "MacbarStatusMenuTarget"]
    #[ivars = TargetIvars]
    struct MenuTarget;

    // SAFETY: MenuTarget is a MainThreadOnly NSObject subclass with no thread-affine state.
    unsafe impl NSObjectProtocol for MenuTarget {}

    // SAFETY: menuNeedsUpdate: runs on the main thread and rebuilds the menu from shared signals.
    unsafe impl NSMenuDelegate for MenuTarget {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: &NSMenu) {
            if let Some(mtm) = MainThreadMarker::new() {
                self.rebuild(mtm, menu);
            }
        }
    }

    impl MenuTarget {
        #[unsafe(method(macbarPick:))]
        fn pick(&self, sender: &NSMenuItem) {
            let tag = sender.tag();
            let action = usize::try_from(tag)
                .ok()
                .and_then(|index| self.ivars().actions.borrow().get(index).cloned());
            match action {
                Some(action) => (self.ivars().on_action)(action),
                None => eprintln!("macbar: no action for menu item {tag}"),
            }
        }
    }
);

impl MenuTarget {
    /// Replaces the menu's items with ones built from the shared signals. AppKit
    /// redraws an open menu, so a reading that lands while it is open shows at once.
    fn rebuild(&self, mtm: MainThreadMarker, menu: &NSMenu) {
        let signals = self
            .ivars()
            .signals
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let settings = self.ivars().store.current();
        let entries = menu::build(&signals, &settings, SystemTime::now());
        self.ivars().actions.borrow_mut().clear();
        menu.removeAllItems();
        append_items(mtm, menu, &entries, self);
    }
}

struct Native {
    bar: Retained<NSStatusBar>,
    item: Retained<NSStatusItem>,
    button: Retained<NSStatusBarButton>,
    menu: Retained<NSMenu>,
    // AppKit holds menu delegates weakly and item targets unretained:
    // https://developer.apple.com/documentation/appkit/nsmenu/delegate
    target: Retained<MenuTarget>,
}

impl Drop for Native {
    fn drop(&mut self) {
        self.item.setMenu(None);
        self.menu.setDelegate(None);
        self.bar.removeStatusItem(&self.item);
    }
}

#[derive(Clone, Copy)]
pub struct StatusItem;

impl StatusItem {
    pub fn new(
        signals: SharedSignals,
        store: SettingsStore,
        on_action: Arc<dyn Fn(Action) + Send + Sync>,
    ) -> Result<Self, String> {
        let mtm = MainThreadMarker::new()
            .ok_or_else(|| "the menu bar item must be created on the main thread".to_owned())?;
        let bar = NSStatusBar::systemStatusBar();
        let item = bar.statusItemWithLength(NSVariableStatusItemLength);
        let button = item
            .button(mtm)
            .ok_or_else(|| "NSStatusItem has no button".to_owned())?;
        button.setImageScaling(NSImageScaling::ScaleProportionallyDown);

        let initial = signals
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let light = initial.light();
        let settings = store.current();
        apply_icon(&button, light, settings.preferences().icon)?;
        button.setToolTip(Some(&NSString::from_str(&initial.summary())));

        // SAFETY: main-thread NSObject initialization immediately after set_ivars.
        let target: Retained<MenuTarget> = unsafe {
            msg_send![
                super(mtm.alloc().set_ivars(TargetIvars {
                    signals,
                    store,
                    on_action,
                    actions: RefCell::default(),
                })),
                init
            ]
        };
        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        menu.setDelegate(Some(ProtocolObject::from_ref(&*target)));
        item.setMenu(Some(&menu));

        STATUS_ITEM.with(|slot| {
            *slot.borrow_mut() = Some(Native {
                bar,
                item,
                button,
                menu,
                target,
            });
        });
        Ok(Self)
    }

    pub fn set_tooltip(&self, tooltip: String) {
        run_on_main(move || {
            with_item(|native| {
                native
                    .button
                    .setToolTip(Some(&NSString::from_str(&tooltip)));
            });
        });
    }

    pub fn set_icon(&self, light: Light, style: IconStyle) {
        run_on_main(move || {
            with_item(|native| {
                if let Err(err) = apply_icon(&native.button, light, style) {
                    eprintln!("macbar: the icon could not change: {err}");
                }
                log_position(native);
            });
        });
    }

    /// Pops the status item's menu open, as a click on the item would.
    pub fn open_menu(&self) {
        run_on_main(|| {
            with_item(|native| {
                // SAFETY: the button is a live NSControl on the main thread and
                // performClick opens its status item menu.
                unsafe {
                    native.button.performClick(None);
                }
            });
        });
    }

    /// Rebuilds the menu, so one that is open when a reading lands shows it.
    pub fn refresh_menu(&self) {
        run_on_main(|| {
            with_item(|native| {
                if let Some(mtm) = MainThreadMarker::new() {
                    native.target.rebuild(mtm, &native.menu);
                }
            });
        });
    }

    pub fn remove(&self) {
        run_on_main(|| {
            STATUS_ITEM.with(|slot| {
                *slot.borrow_mut() = None;
            });
        });
    }
}

fn accessibility_label(light: Light) -> String {
    format!("macbar: {}", light.title())
}

fn apply_icon(button: &NSStatusBarButton, light: Light, style: IconStyle) -> Result<(), String> {
    let label = accessibility_label(light);
    let image = icon_image(light, style, &label)?;
    button.setImage(Some(&image));
    button.setAccessibilityLabel(Some(&NSString::from_str(&label)));
    Ok(())
}

fn run_on_main(work: impl FnOnce() + Send + 'static) {
    if MainThreadMarker::new().is_some() {
        work();
    } else {
        DispatchQueue::main().exec_async(work);
    }
}

fn with_item(work: impl FnOnce(&Native)) {
    STATUS_ITEM.with(|slot| {
        if let Some(native) = slot.borrow().as_ref() {
            work(native);
        }
    });
}

fn log_position(native: &Native) {
    let Some(window) = native.button.window() else {
        eprintln!("macbar: menu bar item position unknown");
        return;
    };
    let frame = window.frame();
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(screen) = NSScreen::screens(mtm).iter().next() else {
        eprintln!("macbar: menu bar item position unknown");
        return;
    };
    let primary_height = screen.frame().size.height;
    let scale = screen.backingScaleFactor();
    let x = (frame.origin.x * scale).round();
    let y = ((primary_height - frame.origin.y - frame.size.height) * scale).round();
    let width = (frame.size.width * scale).round();
    let height = (frame.size.height * scale).round();
    eprintln!("macbar: menu bar item at {x},{y} size {width}x{height}");
}

fn icon_image(light: Light, style: IconStyle, label: &str) -> Result<Retained<NSImage>, String> {
    let glyph = icon::glyph(light, style);
    glyph_image(&glyph.rgba, ICON_POINTS, glyph.template, label)
}

fn header_image(light: Light, label: &str) -> Result<Retained<NSImage>, String> {
    let glyph = icon::glyph(light, IconStyle::Template);
    let color = tone_color(light_tone(light))
        .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
        .ok_or_else(|| "the header tone has no sRGB color".to_owned())?;
    let rgb = [
        color.redComponent(),
        color.greenComponent(),
        color.blueComponent(),
    ]
    .map(|component| (component.clamp(0.0, 1.0) * 255.0).round() as u8);
    let rgba: Vec<u8> = glyph
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| [rgb[0], rgb[1], rgb[2], pixel[3]])
        .collect();
    glyph_image(&rgba, HEADER_ICON_POINTS, false, label)
}

fn light_tone(light: Light) -> Tone {
    match light {
        Light::Problem => Tone::Bad,
        Light::SomethingToDo => Tone::Warn,
        Light::CantTell => Tone::Unknown,
        Light::AllClear => Tone::Good,
    }
}

fn tone_color(tone: Tone) -> Retained<NSColor> {
    match tone {
        Tone::Good => NSColor::systemGreenColor(),
        Tone::Warn => NSColor::systemYellowColor(),
        Tone::Bad => NSColor::systemRedColor(),
        Tone::Unknown => NSColor::systemGrayColor(),
    }
}

fn glyph_image(
    rgba: &[u8],
    points: f64,
    template: bool,
    label: &str,
) -> Result<Retained<NSImage>, String> {
    let rep = bitmap_rep(rgba)?;
    let point_size = NSSize::new(points, points);
    rep.setSize(point_size);
    let image = NSImage::initWithSize(NSImage::alloc(), point_size);
    image.addRepresentation(&rep);
    image.setTemplate(template);
    image.setAccessibilityDescription(Some(&NSString::from_str(label)));
    Ok(image)
}

fn bitmap_rep(rgba: &[u8]) -> Result<Retained<NSBitmapImageRep>, String> {
    let side = icon::SIZE as isize;
    let row_bytes = icon::SIZE as usize * 4;
    // SAFETY: null planes asks NSBitmapImageRep to allocate its own width × height × 4 buffer
    // and NSDeviceRGBColorSpace is an immutable AppKit constant.
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bitmapFormat_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            side,
            side,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            NSBitmapFormat::AlphaNonpremultiplied,
            row_bytes as isize,
            32,
        )
    }
    .ok_or_else(|| "could not allocate the menu bar icon bitmap".to_owned())?;
    let data = rep.bitmapData();
    let stride = rep.bytesPerRow();
    if data.is_null() || stride < row_bytes as isize {
        return Err("the menu bar icon bitmap has no pixels".to_owned());
    }
    if rgba.len() != row_bytes * icon::SIZE as usize {
        return Err(format!(
            "the menu bar icon has {} bytes, not {}",
            rgba.len(),
            row_bytes * icon::SIZE as usize
        ));
    }
    for (y, row) in rgba.chunks_exact(row_bytes).enumerate() {
        // SAFETY: `rep` owns `icon::SIZE` rows of at least `stride` bytes starting at `data`.
        let dst =
            unsafe { std::slice::from_raw_parts_mut(data.offset(y as isize * stride), row_bytes) };
        dst.copy_from_slice(row);
    }
    let rep = rep
        .bitmapImageRepByRetaggingWithColorSpace(&NSColorSpace::sRGBColorSpace())
        .unwrap_or_else(|| {
            eprintln!("macbar: the menu bar icon could not be retagged to sRGB");
            rep
        });
    Ok(rep)
}

fn append_items(mtm: MainThreadMarker, menu: &NSMenu, entries: &[Entry], target: &MenuTarget) {
    for entry in entries {
        let item = match entry {
            Entry::Header {
                title,
                subtitle,
                action,
                light,
            } => header_item(mtm, title, subtitle, action, *light, target),
            Entry::Section(title) => {
                NSMenuItem::sectionHeaderWithTitle(&NSString::from_str(title), mtm)
            }
            Entry::Row(row) => row_item(mtm, target, row),
            Entry::Note(text) => note_item(mtm, text),
            Entry::Separator => NSMenuItem::separatorItem(mtm),
        };
        menu.addItem(&item);
    }
}

fn header_item(
    mtm: MainThreadMarker,
    title: &str,
    subtitle: &str,
    action: &Action,
    light: Light,
    target: &MenuTarget,
) -> Retained<NSMenuItem> {
    let item = blank_item(mtm);
    item.setAttributedTitle(Some(&bold_title(title)));
    item.setSubtitle(Some(&NSString::from_str(subtitle)));
    match header_image(light, light.title()) {
        Ok(image) => {
            item.setImage(Some(&image));
            show_image(&item);
        }
        Err(err) => eprintln!("macbar: the header icon could not be drawn: {err}"),
    }
    item.setEnabled(true);
    set_action(&item, target, action);
    item
}

fn row_item(mtm: MainThreadMarker, target: &MenuTarget, row: &Row) -> Retained<NSMenuItem> {
    let item = blank_item(mtm);
    if row.bold {
        item.setAttributedTitle(Some(&bold_title(&row.label)));
    } else {
        item.setTitle(&NSString::from_str(&row.label));
    }
    item.setEnabled(row.enabled);
    if let Some(value) = &row.value {
        let badge =
            NSMenuItemBadge::initWithString(NSMenuItemBadge::alloc(), &NSString::from_str(value));
        item.setBadge(Some(&badge));
    }
    if let Some(image) = row_image(row) {
        item.setImage(Some(&image));
        show_image(&item);
    }
    if let Some(shortcut) = row.shortcut {
        item.setKeyEquivalent(&NSString::from_str(&shortcut.to_string()));
        item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
    }
    if let Some(action) = &row.action {
        set_action(&item, target, action);
    }
    if !row.submenu.is_empty() {
        let child = NSMenu::new(mtm);
        child.setAutoenablesItems(false);
        child.setTitle(&NSString::from_str(&row.label));
        append_items(mtm, &child, &row.submenu, target);
        item.setSubmenu(Some(&child));
    }
    item
}

fn set_action(item: &NSMenuItem, target: &MenuTarget, action: &Action) {
    let mut actions = target.ivars().actions.borrow_mut();
    item.setTag(actions.len() as isize);
    actions.push(action.clone());
    let object: &AnyObject = target;
    // SAFETY: `target` implements `macbarPick:`, and `Native` retains it for as long as the
    // status item and its menu exist, so the unretained target never dangles.
    unsafe {
        item.setAction(Some(sel!(macbarPick:)));
        item.setTarget(Some(object));
    }
}

fn note_item(mtm: MainThreadMarker, text: &str) -> Retained<NSMenuItem> {
    let item = blank_item(mtm);
    item.setTitle(&NSString::from_str(text));
    item.setEnabled(false);
    item
}

fn blank_item(mtm: MainThreadMarker) -> Retained<NSMenuItem> {
    // SAFETY: main-thread NSMenuItem initialized with an empty title, no action and no shortcut.
    unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            mtm.alloc(),
            &NSString::from_str(""),
            None,
            &NSString::from_str(""),
        )
    }
}

fn bold_title(text: &str) -> Retained<NSAttributedString> {
    let menu_font = NSFont::menuFontOfSize(0.0);
    attributed(
        text,
        &NSFont::boldSystemFontOfSize(menu_font.pointSize()),
        &NSColor::labelColor(),
    )
}

fn attributed(text: &str, font: &NSFont, color: &NSColor) -> Retained<NSAttributedString> {
    let font_object: &AnyObject = font;
    let color_object: &AnyObject = color;
    // SAFETY: the attribute names are immutable AppKit constants and match the font and color
    // object types.
    let attributes = unsafe {
        NSDictionary::<NSAttributedStringKey, AnyObject>::from_slices(
            &[NSFontAttributeName, NSForegroundColorAttributeName],
            &[font_object, color_object],
        )
    };
    // SAFETY: the string is a live NSString and the attributes map covers the whole string.
    unsafe {
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            &NSString::from_str(text),
            Some(&attributes),
        )
    }
}

fn row_image(row: &Row) -> Option<Retained<NSImage>> {
    let (name, image) = if let Some(symbol) = row.symbol {
        (symbol, symbol_image(symbol))
    } else {
        let tone = row.tone?;
        (TONE_SYMBOL, tone_image(tone))
    };
    match image {
        Some(image) => Some(image),
        None => {
            eprintln!("macbar: no SF Symbol named {name}");
            None
        }
    }
}

fn symbol_image(name: &str) -> Option<Retained<NSImage>> {
    let base = system_symbol(name)?;
    let configuration = sized_configuration(13.0);
    let image = configured_symbol(base, &configuration, name);
    image.setTemplate(true);
    Some(image)
}

fn tone_image(tone: Tone) -> Option<Retained<NSImage>> {
    let base = system_symbol(TONE_SYMBOL)?;
    let color = tone_color(tone);
    let palette =
        NSImageSymbolConfiguration::configurationWithPaletteColors(&NSArray::from_slice(&[
            &*color,
        ]));
    let configuration = sized_configuration(9.0).configurationByApplyingConfiguration(&palette);
    let image = configured_symbol(base, &configuration, TONE_SYMBOL);
    image.setTemplate(false);
    Some(image)
}

fn system_symbol(name: &str) -> Option<Retained<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), None)
}

fn sized_configuration(point_size: f64) -> Retained<NSImageSymbolConfiguration> {
    NSImageSymbolConfiguration::configurationWithPointSize_weight_scale(
        point_size,
        // SAFETY: NSFontWeightRegular is an immutable AppKit font-weight constant.
        unsafe { NSFontWeightRegular },
        NSImageSymbolScale::Medium,
    )
}

fn configured_symbol(
    base: Retained<NSImage>,
    configuration: &NSImageSymbolConfiguration,
    name: &str,
) -> Retained<NSImage> {
    base.imageWithSymbolConfiguration(configuration)
        .unwrap_or_else(|| {
            eprintln!("macbar: SF Symbol {name} ignored its symbol configuration");
            base
        })
}

const IMAGE_VISIBILITY_VISIBLE: isize = 1;

fn show_image(item: &NSMenuItem) {
    let set_visibility = sel!(setPreferredImageVisibility:);
    if item.respondsToSelector(set_visibility) {
        // SAFETY: objc2-app-kit 0.3.2 does not bind this macOS 27 setter; the item responds to
        // it, and it takes NSMenuItemImageVisibility, an NSInteger enum whose Visible is 1.
        unsafe {
            let _: () = msg_send![item, setPreferredImageVisibility: IMAGE_VISIBILITY_VISIBLE];
        }
    }
}
